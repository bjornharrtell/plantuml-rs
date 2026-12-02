//! The time axis (`TimingRuler`).

use super::tick::{Decimal, TimeTick, TimingFormat};
use crate::klimt::color::HColor;
use crate::klimt::creole::display::Display;
use crate::klimt::drawing::ugraphic::{UGraphic, ULine, UPath, UStroke, UTranslate};
use crate::klimt::font::StringBounder;
use crate::klimt::geom::HorizontalAlignment;
use crate::klimt::shape::TextBlock;
use crate::skin::SkinParam;
use crate::style::{queries, PName, Style, StyleQuery};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// How the time axis is labelled (`TimeAxisStategy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeAxisStrategy {
    Automatic,
    Hidden,
    Manual,
}

const TICK_HEIGHT: f64 = 5.0;
const UNIT_GAP: f64 = 6.0;
/// Minimal horizontal space between two time labels of the axis.
const LABEL_GAP: f64 = 4.0;
/// Width of a break, in tick intervals.
const BREAK_IN_TICKS: f64 = 0.5;
/// Amplitude of the zigzag edges of a break.
const BREAK_MARK: f64 = 3.0;

/// A discontinuity of the time axis: the range between `from` and `to` is squeezed into half a tick interval.
#[derive(Debug, Clone, Copy)]
struct Break {
    from: f64,
    to: f64,
}

struct TimeLabel {
    text: Rc<dyn TextBlock>,
    x: f64,
    width: f64,
}

impl TimeLabel {
    fn right(&self) -> f64 {
        self.x + self.width
    }

    fn overlaps(&self, other: &TimeLabel) -> bool {
        self.x < other.right() + LABEL_GAP && other.x < self.right() + LABEL_GAP
    }
}

#[derive(Debug, Clone)]
pub struct TimingRuler {
    unit: RefCell<Option<String>>,
    breaks: RefCell<Vec<Break>>,
    times: RefCell<Vec<TimeTick>>,
    tick_interval_in_pixels: Cell<i64>,
    forced_tick_unitary: Cell<i64>,
    format: RefCell<TimingFormat>,
    hcf: Cell<i64>,
}

impl Default for TimingRuler {
    fn default() -> Self {
        Self {
            unit: RefCell::new(None),
            breaks: RefCell::new(Vec::new()),
            times: RefCell::new(Vec::new()),
            tick_interval_in_pixels: Cell::new(50),
            forced_tick_unitary: Cell::new(0),
            format: RefCell::new(TimingFormat::Decimal),
            hcf: Cell::new(-1),
        }
    }
}

fn style(skin: &SkinParam, q: &StyleQuery) -> Style {
    skin.style_builder()
        .merged_style(q)
        .expect("timing diagram style")
}

/// Stroke and color of the dashed vertical grid lines (`applyForVLines`).
pub fn apply_for_vlines(ug: &UGraphic, style: &Style) -> UGraphic {
    let stroke = UStroke::new(3.0, 5.0, 0.5);
    let color = style.value(PName::LineColor).as_color();
    ug.apply_stroke(stroke).apply_color(color)
}

impl TimingRuler {
    pub fn ensure_not_empty(&self) {
        if self.times.borrow().is_empty() {
            self.insert(TimeTick::new(Decimal::ZERO, TimingFormat::Decimal));
        }
        if self.max().time().signum() > 0 && self.min().time().signum() < 0 {
            self.insert(TimeTick::new(Decimal::ZERO, TimingFormat::Decimal));
        }
    }

    /// Adds to the sorted set; a tick equal to an existing one is dropped (`TreeSet.add`).
    fn insert(&self, time: TimeTick) {
        let mut times = self.times.borrow_mut();
        match times.binary_search_by(|t| t.compare(&time)) {
            Ok(_) => {}
            Err(i) => times.insert(i, time),
        }
    }

    pub fn scale_in_pixels(&self, tick: i64, pixel: i64) {
        self.tick_interval_in_pixels.set(pixel);
        self.forced_tick_unitary.set(tick);
    }

    fn interval(&self) -> f64 {
        self.tick_interval_in_pixels.get() as f64
    }

    fn optimal_tick_unit(&self) -> i64 {
        let forced = self.forced_tick_unitary.get();
        if forced != 0 {
            return forced;
        }
        let hcf = self.highest_common_factor();
        let max_diagram_width = 4000.0;
        if hcf == 1 && self.diagram_width(hcf) > max_diagram_width {
            let breaks: f64 = self.breaks.borrow().iter().map(|b| b.to - b.from).sum();
            let range = self.max().time().to_f64() - self.min().time().to_f64() - breaks;
            return (1.0 + (self.interval() * range / max_diagram_width) + 0.5).floor() as i64;
        }
        hcf
    }

    pub fn width(&self) -> f64 {
        if self.times.borrow().is_empty() {
            return 100.0;
        }
        self.diagram_width(self.optimal_tick_unit())
    }

    fn diagram_width(&self, tick_unitary: i64) -> f64 {
        (self.pos_in_ticks(self.max().time().to_f64(), tick_unitary) + 1.0) * self.interval()
    }

    /// Position of a time in tick intervals from the smallest time; a break takes `BREAK_IN_TICKS` whatever its
    /// duration.
    fn pos_in_ticks(&self, time: f64, tick_unitary: i64) -> f64 {
        let min = self.min().time().to_f64();
        let unit = tick_unitary as f64;
        let mut shift = 0.0;
        for b in self.breaks.borrow().iter() {
            if time <= b.from {
                break;
            }
            if time < b.to {
                return (b.from - min) / unit
                    + shift
                    + BREAK_IN_TICKS * (time - b.from) / (b.to - b.from);
            }
            shift += BREAK_IN_TICKS - (b.to - b.from) / unit;
        }
        (time - min) / unit + shift
    }

    pub fn set_unit(&self, unit: &str) {
        *self.unit.borrow_mut() = Some(unit.to_string());
    }

    /// Adds a break; `false` when it overlaps another one.
    pub fn add_break(&self, from: TimeTick, to: TimeTick) -> bool {
        let added = Break {
            from: from.time().to_f64(),
            to: to.time().to_f64(),
        };
        {
            let mut breaks = self.breaks.borrow_mut();
            if breaks
                .iter()
                .any(|o| added.from < o.to && o.from < added.to)
            {
                return false;
            }
            breaks.push(added);
            breaks.sort_by(|a, b| a.from.total_cmp(&b.from));
        }
        self.add_time(from);
        self.add_time(to);
        true
    }

    fn break_containing(&self, time: f64) -> Option<Break> {
        self.breaks
            .borrow()
            .iter()
            .find(|b| time > b.from && time < b.to)
            .copied()
    }

    /// Regularly spaced times from `first`, jumping over breaks, up to the end of the axis.
    fn regular_times(&self, first: f64) -> Vec<f64> {
        let unit = self.optimal_tick_unit().max(1) as f64;
        let width = self.width();
        let mut result = Vec::new();
        let mut i = 0i64;
        while result.len() <= 1000 {
            let time = first + i as f64 * unit;
            if self.pos_in_pixel_internal(time) > width {
                break;
            }
            match self.break_containing(time) {
                None => {
                    result.push(time);
                    i += 1;
                }
                Some(b) => i = (i + 1).max(((b.to - first) / unit).ceil() as i64),
            }
        }
        result
    }

    fn highest_common_factor(&self) -> i64 {
        if self.hcf.get() == -1 {
            for tick in self.absolute_ticks() {
                if self.hcf.get() == -1 {
                    self.hcf.set(tick);
                } else {
                    self.hcf.set(gcd(self.hcf.get(), tick));
                }
            }
        }
        self.hcf.get()
    }

    /// Distinct non-zero absolute values, largest first.
    fn absolute_ticks(&self) -> Vec<i64> {
        let mut v: Vec<i64> = self
            .times
            .borrow()
            .iter()
            .map(|t| t.time().to_i64().abs())
            .filter(|&x| x > 0)
            .collect();
        v.sort_unstable_by(|a, b| b.cmp(a));
        v.dedup();
        v
    }

    fn nb_tick(&self) -> i64 {
        if self.times.borrow().is_empty() {
            return 1;
        }
        let delta = self.max().time().to_i64() - self.min().time().to_i64();
        let unit = self.optimal_tick_unit();
        if unit == 0 {
            return 1000;
        }
        1000.min(1 + delta / unit)
    }

    pub fn pos_in_pixel(&self, when: &TimeTick) -> f64 {
        self.pos_in_pixel_internal(when.time().to_f64())
    }

    pub fn pos_in_pixel_f64(&self, time: f64) -> f64 {
        self.pos_in_pixel_internal(time)
    }

    fn pos_in_pixel_internal(&self, time: f64) -> f64 {
        self.pos_in_ticks(time, self.optimal_tick_unit()) * self.interval()
    }

    pub fn add_time(&self, time: TimeTick) {
        self.hcf.set(-1);
        if *time.format() != TimingFormat::Decimal {
            *self.format.borrow_mut() = time.format().clone();
        }
        self.insert(time);
    }

    fn time_text_block(&self, skin: &SkinParam, text: &str) -> Rc<dyn TextBlock> {
        let st = style(skin, &queries::TIMINGDIAG_TIMELINE);
        Display::with_newlines(Some(text)).create_simple_block(
            &st.font_configuration(None),
            HorizontalAlignment::Left,
            &skin.skin_simple(),
        )
    }

    pub fn draw_time_axis(
        &self,
        ug: &UGraphic,
        strategy: TimeAxisStrategy,
        codes: &[(String, TimeTick)],
        skin: &SkinParam,
    ) {
        if strategy == TimeAxisStrategy::Hidden {
            return;
        }
        let timeline = style(skin, &queries::TIMINGDIAG_TIMELINE);
        let color = timeline.value(PName::LineColor).as_color();
        let ug = ug.apply_stroke(timeline.stroke()).apply_color(color);
        if strategy == TimeAxisStrategy::Automatic {
            self.draw_automatic(&ug);
        } else {
            self.draw_manual(&ug);
        }
        for label in self.time_labels(ug.string_bounder(), strategy, codes, skin) {
            label
                .text
                .draw(&ug.apply_translate(UTranslate::new(label.x, TICK_HEIGHT + 1.0)));
        }
    }

    fn first_positive_or_zero(&self) -> f64 {
        self.times
            .borrow()
            .iter()
            .find(|t| t.time().signum() >= 0)
            .map_or(0.0, |t| t.time().to_f64())
    }

    fn first_tick_position(&self) -> f64 {
        self.pos_in_pixel_internal(self.first_positive_or_zero())
    }

    fn axis_end(&self, strategy: TimeAxisStrategy) -> f64 {
        if strategy == TimeAxisStrategy::Automatic && !self.breaks.borrow().is_empty() {
            let last = self.regular_times(self.first_positive_or_zero()).pop();
            return self.pos_in_pixel_internal(last.unwrap_or(0.0));
        }
        let first = self.first_tick_position();
        let mut nb = 0;
        while first + f64::from(nb) * self.interval() <= self.width() {
            nb += 1;
        }
        first + f64::from(nb - 1) * self.interval()
    }

    fn draw_manual(&self, ug: &UGraphic) {
        let first = self.first_tick_position();
        self.draw_axis_line(ug, first, self.axis_end(TimeAxisStrategy::Manual) - first);
        let times = self.times.borrow().clone();
        for tick in &times {
            if self.break_containing(tick.time().to_f64()).is_none() {
                ug.apply_translate(UTranslate::dx(self.pos_in_pixel(tick)))
                    .draw(ULine::vline(TICK_HEIGHT));
            }
        }
    }

    fn draw_automatic(&self, ug: &UGraphic) {
        let line = ULine::vline(TICK_HEIGHT);
        let first = self.first_tick_position();
        let tick_at = |x: f64| ug.apply_translate(UTranslate::dx(x)).draw(line.clone());
        if self.breaks.borrow().is_empty() {
            let end = self.axis_end(TimeAxisStrategy::Automatic);
            let mut i = 0;
            while first + f64::from(i) * self.interval() <= end {
                tick_at(first + f64::from(i) * self.interval());
                i += 1;
            }
            ug.apply_translate(UTranslate::dx(first))
                .draw(ULine::hline(end - first));
        } else {
            let ticks = self.regular_times(self.first_positive_or_zero());
            for time in &ticks {
                tick_at(self.pos_in_pixel_internal(*time));
            }
            let breaks = self.breaks.borrow().clone();
            for b in breaks {
                tick_at(self.pos_in_pixel_internal(b.from));
                tick_at(self.pos_in_pixel_internal(b.to));
            }
            let start = self.pos_in_pixel_internal(ticks.first().copied().unwrap_or(0.0));
            self.draw_axis_line(
                ug,
                start,
                self.axis_end(TimeAxisStrategy::Automatic) - start,
            );
        }
    }

    /// The horizontal line of the axis, interrupted over each break.
    fn draw_axis_line(&self, ug: &UGraphic, x: f64, length: f64) {
        let end = x + length;
        let mut current = x;
        let segment = |from: f64, len: f64| {
            ug.apply_translate(UTranslate::dx(from))
                .draw(ULine::hline(len));
        };
        let breaks = self.breaks.borrow().clone();
        for b in breaks {
            let start = self.pos_in_pixel_internal(b.from);
            let stop = self.pos_in_pixel_internal(b.to);
            if stop <= current || start >= end {
                continue;
            }
            if start > current {
                segment(current, start - current);
            }
            current = stop;
        }
        if current == x {
            segment(x, length);
        } else if end > current {
            segment(current, end - current);
        }
    }

    /// Labels are centred on their tick, except at the edges of a break where they are pushed away from it.
    fn label_x(&self, time: f64, width: f64) -> f64 {
        let x = self.pos_in_pixel_internal(time);
        let breaks = self.breaks.borrow();
        if breaks.iter().any(|b| time == b.to) {
            x
        } else if breaks.iter().any(|b| time == b.from) {
            x - width
        } else {
            x - width / 2.0
        }
    }

    fn time_labels(
        &self,
        sb: &dyn StringBounder,
        strategy: TimeAxisStrategy,
        codes: &[(String, TimeTick)],
        skin: &SkinParam,
    ) -> Vec<TimeLabel> {
        let moments: Vec<(f64, String)> = if strategy == TimeAxisStrategy::Automatic {
            let format = self.format.borrow().clone();
            self.round_values()
                .into_iter()
                .map(|r| (r as f64, format.format_time(r)))
                .collect()
        } else {
            let times = self.times.borrow().clone();
            times
                .iter()
                .filter(|t| self.break_containing(t.time().to_f64()).is_none())
                .map(|t| (t.time().to_f64(), self.label(t, codes)))
                .filter(|(_, l)| !l.is_empty())
                .collect()
        };
        let make = |text: &str, x: &dyn Fn(f64) -> f64| {
            let text = self.time_text_block(skin, text);
            let width = text.calculate_dimension(sb).width;
            TimeLabel {
                x: x(width),
                text,
                width,
            }
        };
        let breaks = self.breaks.borrow().clone();
        let all: Vec<(TimeLabel, bool)> = moments
            .iter()
            .map(|(time, text)| {
                let edge = breaks.iter().any(|b| *time == b.from || *time == b.to);
                (make(text, &|w| self.label_x(*time, w)), edge)
            })
            .collect();
        // going from left to right, a label overlapping the previous one is skipped; the labels of break edges are
        // always kept, the regular ones give way to them
        let edges: Vec<(f64, f64)> = all
            .iter()
            .filter(|(_, edge)| *edge)
            .map(|(l, _)| (l.x, l.right()))
            .collect();
        let mut result: Vec<TimeLabel> = Vec::new();
        for (label, edge) in all {
            if !edge
                && (result.last().is_some_and(|l| l.overlaps(&label))
                    || edges.iter().any(|(x, right)| {
                        *x < label.right() + LABEL_GAP && label.x < right + LABEL_GAP
                    }))
            {
                continue;
            }
            result.push(label);
        }
        if let Some(unit) = self.unit.borrow().clone() {
            // the unit is right aligned on the last tick, and the time values it would overlap are removed
            let end = self.axis_end(strategy);
            let label = make(&unit, &|w| end - w);
            while result
                .last()
                .is_some_and(|l| l.right() + UNIT_GAP > label.x)
            {
                result.pop();
            }
            result.push(label);
        }
        result
    }

    fn label(&self, tick: &TimeTick, codes: &[(String, TimeTick)]) -> String {
        for (code, t) in codes {
            if tick.same(t) {
                return code.clone();
            }
        }
        self.format.borrow().format_decimal(tick.time())
    }

    fn round_values(&self) -> Vec<i64> {
        let mut result: Vec<i64> = Vec::new();
        let forced = self.forced_tick_unitary.get();
        if forced == 0 {
            for tick in self.times.borrow().iter() {
                result.push(tick.time().to_i64());
            }
        } else if self.breaks.borrow().is_empty() {
            let nb = self.nb_tick();
            let min = self.min().time().to_i64();
            for i in 0..=nb {
                result.push(forced * i + min);
            }
        } else {
            for time in self.regular_times(self.min().time().to_f64()) {
                if !self.is_too_close_to_break(time) {
                    result.push(time as i64);
                }
            }
        }
        result.sort_unstable();
        result.dedup();
        if let (Some(&first), Some(&last)) = (result.first(), result.last()) {
            if first < 0 && last > 0 {
                result.push(0);
                result.sort_unstable();
                result.dedup();
            }
        }
        for b in self.breaks.borrow().iter() {
            result.push(b.from as i64);
            result.push(b.to as i64);
        }
        result.sort_unstable();
        result.dedup();
        result.retain(|v| self.break_containing(*v as f64).is_none());
        result
    }

    /// A regular label that would collide with the label of a break edge.
    fn is_too_close_to_break(&self, time: f64) -> bool {
        let unit = self.optimal_tick_unit() as f64;
        self.breaks.borrow().iter().any(|b| {
            (time != b.from && (time - b.from).abs() < unit)
                || (time != b.to && (time - b.to).abs() < unit)
        })
    }

    pub fn draw_vlines(&self, ug: &UGraphic, height: f64, skin: &SkinParam) {
        let ug = apply_for_vlines(ug, &style(skin, &queries::TIMINGDIAG_TIMEGRID));
        let line = ULine::vline(height);
        if self.breaks.borrow().is_empty() {
            for i in 0..=self.nb_tick() {
                ug.apply_translate(UTranslate::dx(self.interval() * i as f64))
                    .draw(line.clone());
            }
        } else {
            for time in self.regular_times(self.min().time().to_f64()) {
                ug.apply_translate(UTranslate::dx(self.pos_in_pixel_internal(time)))
                    .draw(line.clone());
            }
        }
    }

    /// Masks the squeezed part of each break over a player area and draws its two zigzag edges.
    pub fn draw_breaks(&self, ug: &UGraphic, height: f64, back: &HColor, skin: &SkinParam) {
        let timeline = style(skin, &queries::TIMINGDIAG_TIMELINE);
        let color = timeline.value(PName::LineColor).as_color();
        let breaks = self.breaks.borrow().clone();
        for b in breaks {
            let left = zigzag(self.pos_in_pixel_internal(b.from), height);
            let right = zigzag(self.pos_in_pixel_internal(b.to), height);
            let mut mask = UPath::new();
            for (i, (x, y)) in left.iter().chain(right.iter().rev()).enumerate() {
                if i == 0 {
                    mask.move_to(*x, *y);
                } else {
                    mask.line_to(*x, *y);
                }
            }
            mask.close_path();
            ug.apply_color(back.clone())
                .apply_back_color(back.clone())
                .draw(mask);
            let edge = ug
                .apply_stroke(timeline.stroke())
                .apply_color(color.clone());
            edge.draw(polyline(&left));
            edge.draw(polyline(&right));
        }
    }

    pub fn height(&self, sb: &dyn StringBounder, skin: &SkinParam) -> f64 {
        self.time_text_block(skin, "0")
            .calculate_dimension(sb)
            .height
    }

    fn max(&self) -> TimeTick {
        self.times
            .borrow()
            .last()
            .cloned()
            .unwrap_or_else(|| TimeTick::new(Decimal::ZERO, TimingFormat::Decimal))
    }

    fn min(&self) -> TimeTick {
        self.times
            .borrow()
            .first()
            .cloned()
            .unwrap_or_else(|| TimeTick::new(Decimal::ZERO, TimingFormat::Decimal))
    }
}

fn zigzag(x: f64, height: f64) -> Vec<(f64, f64)> {
    let nb = 1.max((height / (2.0 * BREAK_MARK)).round() as i64);
    (0..=nb)
        .map(|i| {
            let dx = if i == 0 || i == nb {
                0.0
            } else if i % 2 == 0 {
                -BREAK_MARK / 2.0
            } else {
                BREAK_MARK / 2.0
            };
            (x + dx, height * i as f64 / nb as f64)
        })
        .collect()
}

fn polyline(points: &[(f64, f64)]) -> UPath {
    let mut path = UPath::new();
    for (i, (x, y)) in points.iter().enumerate() {
        if i == 0 {
            path.move_to(*x, *y);
        } else {
            path.line_to(*x, *y);
        }
    }
    path
}

fn gcd(a: i64, b: i64) -> i64 {
    let (mut a, mut b) = (a, b);
    let mut r = a;
    while r != 0 {
        if b == 0 {
            break;
        }
        r = a % b;
        a = b;
        b = r;
    }
    a.abs()
}
