//! Pie, donut and radar charts (`PieRenderer`, `RadarRenderer`, `ChartLegendBlock`).

use super::{color_of, merged, stereotype_style, text_block};
use crate::chart::ticks::{format_value, value_ticks};
use crate::chart::{ChartAxis, ChartSeries, LegendPosition};
use crate::klimt::color::{HColor, Rgba};
use crate::klimt::drawing::ugraphic::{
    UEllipse, UGraphic, ULine, UPath, UPolygon, URectangle, UStroke, UTranslate,
};
use crate::klimt::font::config::FontConfiguration;
use crate::klimt::font::{Dimension, StringBounder};
use crate::klimt::geom::HorizontalAlignment;
use crate::klimt::shape::TextBlock;
use crate::skin::SkinParam;
use crate::style::{queries, PName, Style};
use std::f64::consts::PI;
use std::rc::Rc;

const RADIUS: f64 = 140.0;
const MARGIN: f64 = 20.0;
const LEGEND_MARGIN: f64 = 20.0;
const PIE_NAME_GAP: f64 = 10.0;
const RADAR_NAME_GAP: f64 = 8.0;
const MARKER_SIZE: f64 = 6.0;
/// Opacity of the inside of a radar series, so that the ones below stay visible.
const FILL_ALPHA: u8 = 64;

const SYMBOL_SIZE: f64 = 12.0;
const TEXT_SPACING: f64 = 5.0;
const ITEM_SPACING: f64 = 15.0;

/// The color of the index-th series or slice when none is given (`getDefaultColor`).
fn default_color(index: usize) -> HColor {
    const COLORS: [&str; 10] = [
        "#1f77b4", "#ff7f0e", "#2ca02c", "#d62728", "#9467bd", "#8c564b", "#e377c2", "#7f7f7f",
        "#bcbd22", "#17becf",
    ];
    HColor::parse(COLORS[index % COLORS.len()]).unwrap_or(HColor::BLACK)
}

/// The point at distance `r` from the center, at an angle measured clockwise from 12 o'clock.
fn polar(r: f64, angle: f64) -> (f64, f64) {
    (r * angle.sin(), -r * angle.cos())
}

/// Top left corner of a text written on the far side of the point at distance `r` and `angle`.
fn outside(r: f64, angle: f64, dim: Dimension) -> (f64, f64) {
    let (x, y) = polar(r, angle);
    (
        x - dim.width / 2.0 * (1.0 - angle.sin()),
        y - dim.height / 2.0 * (1.0 + angle.cos()),
    )
}

/// `{ min_x, min_y, max_x, max_y }`.
type Bounds = [f64; 4];

fn extend(bounds: &mut Bounds, pos: (f64, f64), dim: Dimension) {
    bounds[0] = bounds[0].min(pos.0);
    bounds[1] = bounds[1].min(pos.1);
    bounds[2] = bounds[2].max(pos.0 + dim.width);
    bounds[3] = bounds[3].max(pos.1 + dim.height);
}

/// The legend of a pie or a radar (`ChartLegendBlock`).
struct Legend<'a> {
    skin: &'a SkinParam,
    position: LegendPosition,
    items: Vec<(String, HColor)>,
}

impl Legend<'_> {
    fn vertical(&self) -> bool {
        matches!(self.position, LegendPosition::Left | LegendPosition::Right)
    }

    fn text(&self, name: &str) -> Rc<dyn TextBlock> {
        let font = merged(self.skin, &queries::CHARTDIAG_LEGEND).font_configuration(None);
        text_block(self.skin, name, &font, HorizontalAlignment::Left)
    }

    fn dimension(&self, sb: &dyn StringBounder) -> Dimension {
        let (mut width, mut height): (f64, f64) = (0.0, 0.0);
        for (i, (name, _)) in self.items.iter().enumerate() {
            let dim = self.text(name).calculate_dimension(sb);
            let item_width = SYMBOL_SIZE + TEXT_SPACING + dim.width;
            let item_height = SYMBOL_SIZE.max(dim.height);
            if self.vertical() {
                width = width.max(item_width);
                height += item_height + if i > 0 { ITEM_SPACING / 2.0 } else { 0.0 };
            } else {
                width += item_width + if i > 0 { ITEM_SPACING } else { 0.0 };
                height = height.max(item_height);
            }
        }
        Dimension::new(width, height)
    }

    fn draw(&self, ug: &UGraphic) {
        let sb = ug.string_bounder();
        let (mut x, mut y) = (0.0, 0.0);
        for (name, color) in &self.items {
            let text = self.text(name);
            let dim = text.calculate_dimension(sb);
            let item_height = SYMBOL_SIZE.max(dim.height);
            ug.apply_color(color.clone())
                .apply_back_color(color.clone())
                .apply_translate(UTranslate::new(x, y + (item_height - SYMBOL_SIZE) / 2.0))
                .draw(URectangle::build(SYMBOL_SIZE, SYMBOL_SIZE));
            text.draw(&ug.apply_translate(UTranslate::new(
                x + SYMBOL_SIZE + TEXT_SPACING,
                y + (item_height - dim.height) / 2.0,
            )));
            if self.vertical() {
                y += item_height + ITEM_SPACING / 2.0;
            } else {
                x += SYMBOL_SIZE + TEXT_SPACING + dim.width + ITEM_SPACING;
            }
        }
    }
}

/// Size of a chart around its center, with the legend on one of its sides.
fn framed_dimension(bounds: Bounds, legend: Option<&Legend>, sb: &dyn StringBounder) -> Dimension {
    let mut width = bounds[2] - bounds[0] + 2.0 * MARGIN;
    let mut height = bounds[3] - bounds[1] + 2.0 * MARGIN;
    if let Some(legend) = legend {
        let dim = legend.dimension(sb);
        if legend.vertical() {
            width += dim.width + LEGEND_MARGIN;
            height = height.max(dim.height + 2.0 * MARGIN);
        } else {
            height += dim.height + LEGEND_MARGIN;
            width = width.max(dim.width + 2.0 * MARGIN);
        }
    }
    Dimension::new(width, height)
}

/// Draws the legend and returns the graphic whose origin is the center of the chart.
fn draw_frame(ug: &UGraphic, bounds: Bounds, legend: Option<&Legend>) -> UGraphic {
    let sb = ug.string_bounder();
    let dim = framed_dimension(bounds, legend, sb);
    let box_width = bounds[2] - bounds[0] + 2.0 * MARGIN;
    let box_height = bounds[3] - bounds[1] + 2.0 * MARGIN;
    let mut x = (dim.width - box_width) / 2.0;
    let mut y = (dim.height - box_height) / 2.0;
    if let Some(legend) = legend {
        let l = legend.dimension(sb);
        let (lx, ly) = match legend.position {
            LegendPosition::Left => {
                x = l.width + LEGEND_MARGIN;
                (MARGIN, (dim.height - l.height) / 2.0)
            }
            LegendPosition::Right => {
                x = 0.0;
                (
                    box_width - MARGIN + LEGEND_MARGIN,
                    (dim.height - l.height) / 2.0,
                )
            }
            LegendPosition::Top => {
                y = l.height + LEGEND_MARGIN;
                ((dim.width - l.width) / 2.0, MARGIN)
            }
            _ => {
                y = 0.0;
                (
                    (dim.width - l.width) / 2.0,
                    box_height - MARGIN + LEGEND_MARGIN,
                )
            }
        };
        legend.draw(&ug.apply_translate(UTranslate::new(lx, ly)));
    }
    ug.apply_translate(UTranslate::new(
        x + MARGIN - bounds[0],
        y + MARGIN - bounds[1],
    ))
}

struct Slice {
    name: Option<String>,
    value: f64,
    color: HColor,
    start: f64,
    end: f64,
}

/// A pie or donut (`PieChart` and `PieRenderer`).
pub(in crate::chart) struct PieRenderer {
    skin: Rc<SkinParam>,
    series: ChartSeries,
    legend_position: LegendPosition,
    style: Style,
    slices: Vec<Slice>,
    total: f64,
}

impl PieRenderer {
    pub(in crate::chart) fn new(
        skin: Rc<SkinParam>,
        series: ChartSeries,
        angular_labels: &[String],
        legend_position: LegendPosition,
    ) -> Self {
        let style = stereotype_style(&skin, &queries::CHARTDIAG_PIE, series.stereotype.as_ref());
        let mut slices = Vec::new();
        let mut total = 0.0;
        for (i, value) in series.values.iter().enumerate() {
            let Some(value) = value.filter(|v| *v > 0.0) else {
                continue;
            };
            let name = match &series.keys {
                Some(keys) => keys.get(i).cloned(),
                None => angular_labels.get(i).cloned(),
            };
            let color = series.item_color(i).unwrap_or_else(|| default_color(i));
            slices.push(Slice {
                name,
                value,
                color,
                start: 0.0,
                end: 0.0,
            });
            total += value;
        }
        let mut angle = 0.0;
        for slice in &mut slices {
            slice.start = angle;
            angle += 2.0 * PI * slice.value / total;
            slice.end = angle;
        }
        Self {
            skin,
            series,
            legend_position,
            style,
            slices,
            total,
        }
    }

    fn text(&self, s: &str) -> Rc<dyn TextBlock> {
        let font: FontConfiguration = self.style.font_configuration(None);
        text_block(&self.skin, s, &font, HorizontalAlignment::Center)
    }

    fn legend(&self) -> Option<Legend<'_>> {
        (self.legend_position != LegendPosition::None).then(|| Legend {
            skin: &self.skin,
            position: self.legend_position,
            items: self
                .slices
                .iter()
                .filter_map(|s| s.name.clone().map(|n| (n, s.color.clone())))
                .collect(),
        })
    }

    fn name_position(&self, slice: &Slice, dim: Dimension) -> (f64, f64) {
        outside(RADIUS + PIE_NAME_GAP, (slice.start + slice.end) / 2.0, dim)
    }

    fn bounds(&self, sb: &dyn StringBounder) -> Bounds {
        let mut bounds = [-RADIUS, -RADIUS, RADIUS, RADIUS];
        if self.legend_position != LegendPosition::None {
            return bounds;
        }
        for slice in &self.slices {
            let Some(name) = &slice.name else { continue };
            let dim = self.text(name).calculate_dimension(sb);
            extend(&mut bounds, self.name_position(slice, dim), dim);
        }
        bounds
    }

    pub(in crate::chart) fn calculate_dimension(&self, sb: &dyn StringBounder) -> Dimension {
        framed_dimension(self.bounds(sb), self.legend().as_ref(), sb)
    }

    pub(in crate::chart) fn draw_u(&self, ug: &UGraphic) {
        let sb = ug.string_bounder();
        let center = draw_frame(ug, self.bounds(sb), self.legend().as_ref());
        self.draw_slices(&center);
        self.draw_labels(&center);
        if self.legend_position == LegendPosition::None {
            for slice in &self.slices {
                let Some(name) = &slice.name else { continue };
                let text = self.text(name);
                let (x, y) = self.name_position(slice, text.calculate_dimension(sb));
                text.draw(&center.apply_translate(UTranslate::new(x, y)));
            }
        }
    }

    fn draw_slices(&self, ug: &UGraphic) {
        let line_color = color_of(&self.style, PName::LineColor);
        let stroke = UStroke::with_thickness(self.style.value(PName::LineThickness).as_double());
        let inner = RADIUS * self.series.donut_hole;
        for slice in &self.slices {
            ug.apply_back_color(slice.color.clone())
                .apply_color(line_color.clone())
                .apply_stroke(stroke)
                .draw(slice_path(slice.start, slice.end, inner));
        }
    }

    fn label(&self, slice: &Slice) -> String {
        let percent = format_percent(100.0 * slice.value / self.total);
        match (self.series.show_labels, self.series.show_percent) {
            (true, true) => format!("{} ({percent})", format_value(slice.value)),
            (true, false) => format_value(slice.value),
            _ => percent,
        }
    }

    fn draw_labels(&self, ug: &UGraphic) {
        if !self.series.show_labels && !self.series.show_percent {
            return;
        }
        let hole = self.series.donut_hole;
        let r = if hole > 0.0 {
            RADIUS * (1.0 + hole) / 2.0
        } else {
            RADIUS * 0.65
        };
        for slice in &self.slices {
            let text = self.text(&self.label(slice));
            let dim = text.calculate_dimension(ug.string_bounder());
            let (x, y) = if self.slices.len() == 1 && hole == 0.0 {
                (0.0, 0.0)
            } else {
                polar(r, (slice.start + slice.end) / 2.0)
            };
            text.draw(
                &ug.apply_translate(UTranslate::new(x - dim.width / 2.0, y - dim.height / 2.0)),
            );
        }
    }
}

/// A share written with one decimal at most: 33.3%, 50%, 0.4%.
fn format_percent(percent: f64) -> String {
    let s = super::java_fixed(percent, 1);
    format!("{}%", s.strip_suffix(".0").unwrap_or(&s))
}

/// The outline of a slice: along the outer circle, then back along the inner circle of a donut, or to the center.
fn slice_path(start: f64, end: f64, inner: f64) -> UPath {
    let mut path = UPath::new();
    let first = polar(RADIUS, start);
    path.move_to(first.0, first.1);
    add_arc(&mut path, RADIUS, start, end, true);
    let whole = end - start > 2.0 * PI - 1e-9;
    if inner > 0.0 {
        let p = polar(inner, end);
        path.line_to(p.0, p.1);
        add_arc(&mut path, inner, end, start, false);
    } else if !whole {
        path.line_to(0.0, 0.0);
    }
    path.line_to(first.0, first.1);
    path
}

/// An arc, split in arcs of at most a half turn so that a whole turn is drawn too.
fn add_arc(path: &mut UPath, r: f64, from: f64, to: f64, clockwise: bool) {
    let count = ((to - from).abs() / PI - 1e-9).ceil() as usize;
    for i in 1..=count {
        let (x, y) = polar(r, from + (to - from) * i as f64 / count as f64);
        path.arc_to(r, r, 0.0, false, clockwise, x, y);
    }
}

/// A radar chart (`RadarRenderer`).
pub(in crate::chart) struct RadarRenderer {
    pub(in crate::chart) skin: Rc<SkinParam>,
    pub(in crate::chart) categories: Vec<String>,
    /// For each series, its value for each category.
    pub(in crate::chart) values: Vec<Vec<Option<f64>>>,
    pub(in crate::chart) series: Vec<ChartSeries>,
    pub(in crate::chart) axis: ChartAxis,
    pub(in crate::chart) circle_grid: bool,
    pub(in crate::chart) legend_position: LegendPosition,
}

impl RadarRenderer {
    fn angle(&self, i: usize) -> f64 {
        2.0 * PI * i as f64 / self.categories.len() as f64
    }

    fn radius(&self, value: f64) -> f64 {
        let range = self.axis.max - self.axis.min;
        if range <= 0.0 {
            return 0.0;
        }
        RADIUS * ((value - self.axis.min) / range).clamp(0.0, 1.0)
    }

    fn text(&self, s: &str) -> Rc<dyn TextBlock> {
        let font = merged(&self.skin, &queries::CHARTDIAG_AXIS).font_configuration(None);
        text_block(&self.skin, s, &font, HorizontalAlignment::Center)
    }

    fn style(&self, s: &ChartSeries) -> Style {
        stereotype_style(&self.skin, &queries::CHARTDIAG_RADAR, s.stereotype.as_ref())
    }

    /// A color set by the style of a series, `None` when it is only the one inherited from the diagram.
    fn styled_color(&self, s: &ChartSeries, name: PName) -> Option<HColor> {
        let color = color_of(&self.style(s), name);
        let inherited = color_of(&merged(&self.skin, &queries::CHARTDIAG), name);
        (color != inherited).then_some(color)
    }

    fn line_color(&self, index: usize) -> HColor {
        let s = &self.series[index];
        s.color
            .clone()
            .or_else(|| self.styled_color(s, PName::LineColor))
            .unwrap_or_else(|| default_color(index))
    }

    fn fill_color(&self, index: usize, line: &HColor) -> HColor {
        if let Some(color) = self.styled_color(&self.series[index], PName::BackGroundColor) {
            return color;
        }
        match line {
            HColor::Simple { color, .. } => HColor::simple(Rgba {
                a: FILL_ALPHA,
                ..*color
            }),
            _ => HColor::TRANSPARENT,
        }
    }

    fn legend(&self) -> Option<Legend<'_>> {
        (self.legend_position != LegendPosition::None && !self.series.is_empty()).then(|| Legend {
            skin: &self.skin,
            position: self.legend_position,
            items: self
                .series
                .iter()
                .enumerate()
                .map(|(i, s)| (s.name.clone(), self.line_color(i)))
                .collect(),
        })
    }

    fn bounds(&self, sb: &dyn StringBounder) -> Bounds {
        let mut bounds = [-RADIUS, -RADIUS, RADIUS, RADIUS];
        for (i, name) in self.categories.iter().enumerate() {
            let dim = self.text(name).calculate_dimension(sb);
            extend(
                &mut bounds,
                outside(RADIUS + RADAR_NAME_GAP, self.angle(i), dim),
                dim,
            );
        }
        bounds
    }

    pub(in crate::chart) fn calculate_dimension(&self, sb: &dyn StringBounder) -> Dimension {
        framed_dimension(self.bounds(sb), self.legend().as_ref(), sb)
    }

    pub(in crate::chart) fn draw_u(&self, ug: &UGraphic) {
        let center = draw_frame(ug, self.bounds(ug.string_bounder()), self.legend().as_ref());
        self.draw_grid(&center);
        for i in 0..self.series.len() {
            self.draw_series(&center, i);
        }
        // the value of each ring, just inside it on the right of the first spoke; the center is not labelled
        for tick in value_ticks(&self.axis) {
            if tick.ratio <= 0.0 {
                continue;
            }
            self.text(&tick.label)
                .draw(&center.apply_translate(UTranslate::new(3.0, -RADIUS * tick.ratio)));
        }
    }

    fn polygon(&self, r: f64) -> UPolygon {
        UPolygon::new(
            (0..self.categories.len())
                .map(|i| polar(r, self.angle(i)))
                .collect(),
        )
    }

    fn draw_grid(&self, ug: &UGraphic) {
        let grid_style = merged(&self.skin, &queries::CHARTDIAG_GRID);
        let grid_color = color_of(&grid_style, PName::LineColor);
        let grid = ug
            .apply_color(grid_color)
            .apply_back_color(HColor::TRANSPARENT)
            .apply_stroke(UStroke::with_thickness(
                grid_style.value(PName::LineThickness).as_double(),
            ));
        for tick in value_ticks(&self.axis) {
            let r = RADIUS * tick.ratio;
            if r <= 0.0 {
                continue;
            }
            if self.circle_grid || self.categories.len() < 3 {
                grid.apply_translate(UTranslate::new(-r, -r))
                    .draw(UEllipse::build(2.0 * r, 2.0 * r));
            } else {
                grid.draw(self.polygon(r));
            }
        }
        let axis_style = merged(&self.skin, &queries::CHARTDIAG_AXIS);
        let spokes = ug
            .apply_color(color_of(&axis_style, PName::LineColor))
            .apply_stroke(UStroke::with_thickness(
                axis_style.value(PName::LineThickness).as_double(),
            ));
        for (i, name) in self.categories.iter().enumerate() {
            let (x, y) = polar(RADIUS, self.angle(i));
            spokes.draw(ULine::new(x, y));
            let text = self.text(name);
            let dim = text.calculate_dimension(ug.string_bounder());
            let (tx, ty) = outside(RADIUS + RADAR_NAME_GAP, self.angle(i), dim);
            text.draw(&ug.apply_translate(UTranslate::new(tx, ty)));
        }
    }

    fn draw_series(&self, ug: &UGraphic, index: usize) {
        if self.categories.is_empty() {
            return;
        }
        let s = &self.series[index];
        let values = &self.values[index];
        let line = self.line_color(index);
        let fill = self.fill_color(index, &line);
        let thickness = self.style(s).value(PName::LineThickness).as_double();
        // a missing value is drawn at the center
        let points: Vec<(f64, f64)> = (0..self.categories.len())
            .map(|i| polar(values[i].map_or(0.0, |v| self.radius(v)), self.angle(i)))
            .collect();
        ug.apply_color(line.clone())
            .apply_back_color(fill)
            .apply_stroke(UStroke::with_thickness(thickness))
            .draw(UPolygon::new(points.clone()));
        let marker = ug.apply_color(line.clone()).apply_back_color(line);
        for (i, (x, y)) in points.into_iter().enumerate() {
            let Some(value) = values[i] else { continue };
            marker
                .apply_translate(UTranslate::new(
                    x - MARKER_SIZE / 2.0,
                    y - MARKER_SIZE / 2.0,
                ))
                .draw(UEllipse::build(MARKER_SIZE, MARKER_SIZE));
            if s.show_labels {
                let text = self.text(&format_value(value));
                let dim = text.calculate_dimension(ug.string_bounder());
                let (tx, ty) = outside(self.radius(value) + MARKER_SIZE, self.angle(i), dim);
                text.draw(&ug.apply_translate(UTranslate::new(tx, ty)));
            }
        }
    }
}
