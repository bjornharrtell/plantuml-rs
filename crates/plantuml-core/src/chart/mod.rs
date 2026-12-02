//! Chart diagrams (`chart` package): bar, line, area and scatter series on axes.

mod commands;
mod data;
mod renderer;
#[cfg(test)]
mod tests;
mod ticks;

use crate::command::common::HasBase;
use crate::command::{create_system, CommandDiagram, CommandExecutionResult, ErrorUml, UmlSource};
use crate::diagram::{Diagram, DiagramBase, DiagramFactory, DiagramType};
use crate::klimt::color::HColor;
use crate::klimt::drawing::ugraphic::UGraphic;
use crate::klimt::font::{Dimension, StringBounder};
use crate::klimt::shape::TextBlock;
use crate::skin::SkinParam;
use crate::stereo::Stereotype;
use renderer::{ChartRenderer, PieRenderer, RadarRenderer};
use std::rc::Rc;

/// Where the axis labels sit (`ChartAxis.LabelPosition`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LabelPosition {
    #[default]
    Default,
    Top,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LegendPosition {
    #[default]
    None,
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridMode {
    #[default]
    Off,
    Major,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StackMode {
    #[default]
    Grouped,
    Stacked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orientation {
    #[default]
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesType {
    Bar,
    Line,
    Area,
    Scatter,
    Pie,
    Radar,
}

/// The family of a keyword: a chart is drawn on cartesian axes, or is a pie, or a radar. `Polar` is a keyword
/// shared by a pie and a radar (`a-axis`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Cartesian,
    Pie,
    Radar,
    Polar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MarkerShape {
    #[default]
    Circle,
    Square,
    Triangle,
}

/// One axis of the chart (`ChartAxis`).
#[derive(Debug, Clone)]
pub struct ChartAxis {
    pub title: String,
    pub min: f64,
    pub max: f64,
    pub auto_scale: bool,
    /// Insertion-ordered `value -> label` pairs (`LinkedHashMap`).
    pub custom_ticks: Option<Vec<(f64, String)>>,
    pub tick_spacing: Option<f64>,
    pub label_position: LabelPosition,
}

impl Default for ChartAxis {
    fn default() -> Self {
        Self {
            title: String::new(),
            min: 0.0,
            max: 100.0,
            auto_scale: true,
            custom_ticks: None,
            tick_spacing: None,
            label_position: LabelPosition::Default,
        }
    }
}

impl ChartAxis {
    /// Axis with a fixed range (`ChartAxis(title, min, max)`).
    pub fn with_range(title: &str, min: f64, max: f64) -> Self {
        Self {
            title: title.to_string(),
            min,
            max,
            auto_scale: false,
            ..Self::default()
        }
    }

    pub fn set_min(&mut self, min: f64) {
        self.min = min;
        self.auto_scale = false;
    }

    pub fn set_max(&mut self, max: f64) {
        self.max = max;
        self.auto_scale = false;
    }

    pub fn value_to_pixel(&self, value: f64, pixel_min: f64, pixel_max: f64) -> f64 {
        if self.max == self.min {
            return pixel_min;
        }
        pixel_min + (value - self.min) / (self.max - self.min) * (pixel_max - pixel_min)
    }

    /// Grows the range to contain `value` while auto-scaled (`includeValue`).
    pub fn include_value(&mut self, value: f64) {
        if self.auto_scale {
            if value < self.min {
                self.min = value;
            }
            if value > self.max {
                self.max = value;
            }
        }
    }

    /// A copy whose range is the smallest round range holding the data and 0, split into five intervals by the
    /// automatic ticks (`ChartAxis.withNiceRange`).
    pub fn with_nice_range(&self, data_min: f64, data_max: f64) -> Self {
        const NICE_STEPS: [f64; 7] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0];
        const TICK_INTERVALS: f64 = 5.0;
        let with_range = |min: f64, max: f64| Self {
            min,
            max,
            auto_scale: false,
            ..self.clone()
        };
        let lo = data_min.min(0.0);
        let hi = data_max.max(0.0);
        if lo.is_nan() || hi.is_nan() {
            return with_range(lo, hi);
        }
        if lo == hi {
            return with_range(self.min, self.max);
        }
        let mut magnitude = 10f64.powf(((hi - lo) / TICK_INTERVALS).log10().floor() - 1.0);
        if magnitude == 0.0 {
            magnitude = f64::from_bits(1);
        }
        while !magnitude.is_infinite() {
            for nice in NICE_STEPS {
                let step = nice * magnitude;
                let start = (lo / step).floor() * step;
                let end = start + TICK_INTERVALS * step;
                if end >= hi && !start.is_infinite() && !end.is_infinite() {
                    return with_range(start, end);
                }
            }
            magnitude *= 10.0;
        }
        with_range(lo, hi)
    }

    pub fn has_custom_ticks(&self) -> bool {
        self.custom_ticks.as_ref().is_some_and(|t| !t.is_empty())
    }

    pub fn has_tick_spacing(&self) -> bool {
        self.tick_spacing.is_some_and(|t| t > 0.0)
    }
}

/// One plotted series (`ChartSeries`). Values may be missing (`None`).
#[derive(Debug, Clone)]
pub struct ChartSeries {
    pub name: String,
    pub series_type: SeriesType,
    pub values: Vec<Option<f64>>,
    /// Present for coordinate-pair data (`x:y`).
    pub x_values: Option<Vec<f64>>,
    pub color: Option<HColor>,
    pub use_secondary_axis: bool,
    pub show_labels: bool,
    pub interpolate: bool,
    pub connect: bool,
    pub marker_shape: MarkerShape,
    pub stereotype: Option<Stereotype>,
    /// Data written as `[key: value, ...]`: the key of each value.
    pub keys: Option<Vec<String>>,
    /// Colors written after values, as in `[Dogs: 386 #3366CC]`.
    pub item_colors: Vec<Option<HColor>>,
    /// Pie only: show percentages, and size of the hole of a donut (0 for a plain pie).
    pub show_percent: bool,
    pub donut_hole: f64,
}

impl ChartSeries {
    /// Index-based series.
    pub fn new(name: &str, series_type: SeriesType, values: Vec<Option<f64>>) -> Self {
        Self {
            name: name.to_string(),
            series_type,
            values,
            x_values: None,
            color: None,
            use_secondary_axis: false,
            show_labels: false,
            interpolate: false,
            connect: false,
            marker_shape: MarkerShape::Circle,
            stereotype: None,
            keys: None,
            item_colors: Vec::new(),
            show_percent: false,
            donut_hole: 0.0,
        }
    }

    /// Coordinate-pair series.
    pub fn with_pairs(
        name: &str,
        series_type: SeriesType,
        x_values: Vec<f64>,
        values: Vec<Option<f64>>,
    ) -> Self {
        let mut s = Self::new(name, series_type, values);
        s.x_values = Some(x_values);
        s
    }

    /// Same series with other x positions (`withXValues`).
    pub fn with_x_values(&self, x_values: Vec<f64>) -> Self {
        let mut s = self.clone();
        s.x_values = Some(x_values);
        s
    }

    /// The same series with other values and no keys (`withValues`).
    pub fn with_values(&self, values: Vec<Option<f64>>) -> Self {
        let mut s = self.clone();
        s.values = values;
        s.keys = None;
        s
    }

    pub fn item_color(&self, i: usize) -> Option<HColor> {
        self.item_colors.get(i).cloned().flatten()
    }

    pub fn has_keys(&self) -> bool {
        self.keys.is_some()
    }

    pub fn has_explicit_x_values(&self) -> bool {
        self.x_values.is_some()
    }
}

/// The x position of an annotation: a category label or a number.
#[derive(Debug, Clone, PartialEq)]
pub enum AnnotationX {
    Label(String),
    Number(f64),
}

/// A text placed on the plot (`ChartAnnotation`).
#[derive(Debug, Clone)]
pub struct ChartAnnotation {
    pub text: String,
    pub x_position: AnnotationX,
    pub y_position: f64,
    pub show_arrow: bool,
}

/// A chart being built by commands (`ChartDiagram`).
#[derive(Debug, Clone)]
pub struct ChartDiagram {
    pub base: DiagramBase,
    x_axis_labels: Vec<String>,
    x_axis_title: Option<String>,
    x_axis_tick_spacing: Option<i32>,
    x_axis_label_position: LabelPosition,
    /// Numeric h-axis (horizontal bar charts and coordinate pairs).
    x_axis: ChartAxis,
    y_axis_labels: Vec<String>,
    series: Vec<ChartSeries>,
    y_axis: ChartAxis,
    y2_axis: Option<ChartAxis>,
    legend_position: LegendPosition,
    x_grid_mode: GridMode,
    y_grid_mode: GridMode,
    stack_mode: StackMode,
    orientation: Orientation,
    annotations: Vec<ChartAnnotation>,
    /// Index of the series written without data, which takes the list items that follow it.
    open_series: Option<usize>,
    /// Pie and radar: the categories around the circle (`a-axis`) and the radial scale (`r-axis`).
    angular_labels: Vec<String>,
    radial_axis: ChartAxis,
    radar_circle_grid: bool,
    kind: Option<Kind>,
    kind_keyword: String,
}

impl ChartDiagram {
    pub fn from_source(source: UmlSource) -> Self {
        Self {
            base: DiagramBase::new(source, DiagramType::Chart),
            x_axis_labels: Vec::new(),
            x_axis_title: None,
            x_axis_tick_spacing: None,
            x_axis_label_position: LabelPosition::Default,
            x_axis: ChartAxis::default(),
            y_axis_labels: Vec::new(),
            series: Vec::new(),
            y_axis: ChartAxis::default(),
            y2_axis: None,
            legend_position: LegendPosition::None,
            x_grid_mode: GridMode::Off,
            y_grid_mode: GridMode::Off,
            stack_mode: StackMode::Grouped,
            orientation: Orientation::Vertical,
            annotations: Vec::new(),
            open_series: None,
            angular_labels: Vec::new(),
            radial_axis: ChartAxis::default(),
            radar_circle_grid: false,
            kind: None,
            kind_keyword: String::new(),
        }
    }

    fn has_coordinate_pairs(&self) -> bool {
        self.series
            .first()
            .is_some_and(ChartSeries::has_explicit_x_values)
    }

    /// Category names: the labels, else the keys of the series and then `n+1..` for the index-based ones
    /// (`getCategories`).
    fn categories(&self, labels: &[String]) -> Vec<String> {
        if !labels.is_empty() || self.series.is_empty() || self.series[0].has_explicit_x_values() {
            return labels.to_vec();
        }
        self.categories_from_keys()
    }

    /// The keys of the series in the order met, then `n+1..` for the series without keys.
    fn categories_from_keys(&self) -> Vec<String> {
        let mut categories: Vec<String> = Vec::new();
        for s in &self.series {
            for key in s.keys.iter().flatten() {
                if !categories.contains(key) {
                    categories.push(key.clone());
                }
            }
        }
        let count = self
            .series
            .iter()
            .filter(|s| !s.has_keys())
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0);
        for i in categories.len() + 1..=count {
            categories.push(i.to_string());
        }
        categories
    }

    /// Keyed values put in the order of the categories, a missing category being a missing value (`alignKeys`).
    fn align_keys(&self, categories: &[String]) -> Vec<ChartSeries> {
        self.series
            .iter()
            .map(|s| {
                let Some(keys) = &s.keys else {
                    return s.clone();
                };
                let mut values = vec![None; categories.len()];
                for (i, key) in keys.iter().enumerate() {
                    if let Some(index) = categories.iter().position(|c| c == key) {
                        values[index] = s.values[i];
                    }
                }
                s.with_values(values)
            })
            .collect()
    }

    /// The labels of the category axis: the h-axis, or the v-axis for a horizontal chart.
    fn category_labels(&self) -> &[String] {
        if self.orientation == Orientation::Horizontal {
            &self.y_axis_labels
        } else {
            &self.x_axis_labels
        }
    }

    /// Keys of a series must be categories of the category axis (`checkCartesianKeys`).
    fn check_cartesian_keys(
        &self,
        keys: &[String],
        labels: &[String],
    ) -> Option<CommandExecutionResult> {
        if self.orientation == Orientation::Vertical && !self.x_axis.auto_scale {
            return Some(CommandExecutionResult::error(
                "Keyed values (key: value) need h-axis categories, not an h-axis range",
            ));
        }
        if !labels.is_empty() {
            for key in keys {
                if !labels.contains(key) {
                    return Some(CommandExecutionResult::error(format!(
                        "\"{key}\" is not in {}",
                        if self.orientation == Orientation::Horizontal {
                            "v-axis"
                        } else {
                            "h-axis"
                        }
                    )));
                }
            }
        }
        None
    }

    /// The h-axis actually used for drawing (`getHAxis`).
    fn h_axis(&self) -> ChartAxis {
        if !self.x_axis.auto_scale || !self.has_coordinate_pairs() {
            return self.x_axis.clone();
        }
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for s in &self.series {
            for &x in s.x_values.iter().flatten() {
                min = min.min(x);
                max = max.max(x);
            }
        }
        if min == max {
            min -= 1.0;
            max += 1.0;
        }
        ChartAxis::with_range(&self.x_axis.title, min, max)
    }

    /// Series with x positions spread over the h-axis range (`getPlottedSeries`).
    fn plotted_series(&self, series: Vec<ChartSeries>) -> Vec<ChartSeries> {
        if self.x_axis.auto_scale
            || !self.x_axis_labels.is_empty()
            || series.is_empty()
            || self.has_coordinate_pairs()
        {
            return series;
        }
        let count = series.iter().map(|s| s.values.len()).max().unwrap_or(0);
        let min = self.x_axis.min;
        let max = self.x_axis.max;
        series
            .iter()
            .map(|s| {
                let xs: Vec<f64> = (0..s.values.len())
                    .map(|i| {
                        if count == 1 {
                            (min + max) / 2.0
                        } else {
                            min + (max - min) * i as f64 / (count - 1) as f64
                        }
                    })
                    .collect();
                s.with_x_values(xs)
            })
            .collect()
    }

    /// The value axis as drawn: an automatic range is fitted to the values drawn against it (`getValueAxis`).
    fn value_axis(&self, axis: &ChartAxis, secondary: bool, all: &[ChartSeries]) -> ChartAxis {
        if !axis.auto_scale {
            return axis.clone();
        }
        let on_axis =
            |s: &&ChartSeries| (s.use_secondary_axis && self.y2_axis.is_some()) == secondary;
        let selected: Vec<&ChartSeries> = all.iter().filter(on_axis).collect();
        let bars: Vec<&ChartSeries> = selected
            .iter()
            .copied()
            .filter(|s| s.series_type == SeriesType::Bar)
            .collect();
        let areas: Vec<&ChartSeries> = selected
            .iter()
            .copied()
            .filter(|s| s.series_type == SeriesType::Area)
            .collect();
        let bar_tops = stack_tops(&bars, false);
        let area_tops = stack_tops(&areas, true);
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let (mut bar_k, mut area_k) = (0, 0);
        for s in selected {
            let (stack, k) = match s.series_type {
                SeriesType::Area => (Some(&area_tops), area_k),
                SeriesType::Bar if self.stack_mode == StackMode::Stacked => {
                    (Some(&bar_tops), bar_k)
                }
                _ => (None, 0),
            };
            match s.series_type {
                SeriesType::Area => area_k += 1,
                SeriesType::Bar => bar_k += 1,
                _ => {}
            }
            for (i, v) in s.values.iter().enumerate() {
                let Some(value) = *v else { continue };
                let reached = stack.map_or(value, |t| t[k][i].unwrap_or(value));
                min = min.min(reached);
                max = max.max(reached);
            }
            if s.series_type == SeriesType::Line && s.interpolate {
                let pts: Vec<(f64, f64)> = s
                    .values
                    .iter()
                    .enumerate()
                    .filter_map(|(i, v)| {
                        let x = s.x_values.as_ref().map_or(i as f64, |xs| xs[i]);
                        v.map(|v| (x, v))
                    })
                    .collect();
                for piece in renderer::natural_spline(&pts) {
                    for k in 1..32 {
                        let y = piece.y_at(f64::from(k) / 32.0);
                        min = min.min(y);
                        max = max.max(y);
                    }
                }
            }
        }
        if min > max {
            return axis.clone();
        }
        if !secondary {
            for a in &self.annotations {
                let y = a.y_position;
                min = min.min(y);
                max = max.max(y);
                if a.show_arrow && self.orientation == Orientation::Vertical {
                    max = max.max(y + 0.25 * (y - min.min(0.0)));
                }
            }
        }
        axis.with_nice_range(min, max)
    }

    fn renderer(&self, skin: &Rc<SkinParam>) -> ChartRenderer {
        let h_axis = self.h_axis();
        if self.orientation == Orientation::Horizontal {
            let categories = self.categories(&self.y_axis_labels);
            let resolved = self.align_keys(&categories);
            let value_axis = if self.has_coordinate_pairs() {
                h_axis.clone()
            } else {
                self.value_axis(&self.x_axis, false, &resolved)
            };
            return ChartRenderer {
                skin: skin.clone(),
                x_axis_labels: categories,
                x_axis_title: Some(self.y_axis.title.clone()),
                x_axis_tick_spacing: None,
                x_axis_label_position: self.x_axis_label_position,
                series: resolved,
                x_axis: h_axis,
                y_axis: value_axis,
                y2_axis: None,
                legend_position: self.legend_position,
                x_grid_mode: self.y_grid_mode,
                y_grid_mode: self.x_grid_mode,
                stack_mode: self.stack_mode,
                orientation: self.orientation,
                annotations: self.annotations.clone(),
            };
        }
        let h_title = if self.x_axis.title.is_empty() {
            self.x_axis_title.clone()
        } else {
            Some(self.x_axis.title.clone())
        };
        let categories = if self.x_axis.auto_scale {
            self.categories(&self.x_axis_labels)
        } else {
            self.x_axis_labels.clone()
        };
        let resolved = self.align_keys(&categories);
        ChartRenderer {
            skin: skin.clone(),
            x_axis_labels: categories,
            x_axis_title: h_title,
            x_axis_tick_spacing: self.x_axis_tick_spacing,
            x_axis_label_position: self.x_axis_label_position,
            y_axis: self.value_axis(&self.y_axis, false, &resolved),
            y2_axis: self
                .y2_axis
                .as_ref()
                .map(|a| self.value_axis(a, true, &resolved)),
            series: self.plotted_series(resolved),
            x_axis: h_axis,
            legend_position: self.legend_position,
            x_grid_mode: self.x_grid_mode,
            y_grid_mode: self.y_grid_mode,
            stack_mode: self.stack_mode,
            orientation: self.orientation,
            annotations: self.annotations.clone(),
        }
    }

    pub fn set_x_axis_labels(&mut self, labels: Vec<String>) -> CommandExecutionResult {
        if !labels.is_empty() && self.x_axis.auto_scale && self.has_coordinate_pairs() {
            return CommandExecutionResult::error(
                "Coordinate pair notation requires numeric h-axis (e.g., h-axis \"x\" -5 --> 5), not categorical labels",
            );
        }
        if self.orientation == Orientation::Vertical {
            for s in &self.series {
                if let Some(keys) = &s.keys {
                    if let Some(error) = self.check_cartesian_keys(keys, &labels) {
                        return error;
                    }
                }
            }
        }
        self.x_axis_labels = labels;
        CommandExecutionResult::ok()
    }

    pub fn set_x_axis_title(&mut self, title: Option<String>) {
        self.x_axis_title = title;
    }

    pub fn set_x_axis_label_position(&mut self, position: LabelPosition) {
        self.x_axis_label_position = position;
    }

    pub fn set_x_axis_tick_spacing(&mut self, spacing: i32) {
        self.x_axis_tick_spacing = Some(spacing);
    }

    pub fn set_x_axis(
        &mut self,
        title: Option<&str>,
        min: Option<f64>,
        max: Option<f64>,
    ) -> CommandExecutionResult {
        if let Some(error) = check_range("h-axis", min, max) {
            return error;
        }
        if (min.is_some() || max.is_some()) && self.x_axis.auto_scale && self.has_coordinate_pairs()
        {
            return CommandExecutionResult::error(
                "h-axis range must be given before coordinate pair data",
            );
        }
        if (min.is_some() || max.is_some())
            && self.orientation == Orientation::Vertical
            && self.series.iter().any(ChartSeries::has_keys)
        {
            return CommandExecutionResult::error(
                "Keyed values (key: value) need h-axis categories, not an h-axis range",
            );
        }
        apply_range(&mut self.x_axis, title, min, max);
        CommandExecutionResult::ok()
    }

    pub fn x_axis_mut(&mut self) -> &mut ChartAxis {
        &mut self.x_axis
    }

    pub fn set_y_axis(
        &mut self,
        title: Option<&str>,
        min: Option<f64>,
        max: Option<f64>,
    ) -> CommandExecutionResult {
        if let Some(error) = check_range("v-axis", min, max) {
            return error;
        }
        apply_range(&mut self.y_axis, title, min, max);
        CommandExecutionResult::ok()
    }

    pub fn y_axis_mut(&mut self) -> &mut ChartAxis {
        &mut self.y_axis
    }

    pub fn set_y_axis_labels(&mut self, labels: Vec<String>) -> CommandExecutionResult {
        if self.orientation == Orientation::Horizontal {
            for s in &self.series {
                if let Some(keys) = &s.keys {
                    if let Some(error) = self.check_cartesian_keys(keys, &labels) {
                        return error;
                    }
                }
            }
        }
        self.y_axis_labels = labels;
        CommandExecutionResult::ok()
    }

    pub fn set_y2_axis(
        &mut self,
        title: Option<&str>,
        min: Option<f64>,
        max: Option<f64>,
    ) -> CommandExecutionResult {
        if let Some(error) = check_range("v2-axis", min, max) {
            return error;
        }
        let axis = self.y2_axis.get_or_insert_with(ChartAxis::default);
        apply_range(axis, title, min, max);
        CommandExecutionResult::ok()
    }

    pub fn y2_axis_mut(&mut self) -> Option<&mut ChartAxis> {
        self.y2_axis.as_mut()
    }

    pub fn series_count(&self) -> usize {
        self.series.len()
    }

    /// Adds a series after checking it against the ones already declared (`addSeries`).
    pub fn add_series(&mut self, series: ChartSeries) -> CommandExecutionResult {
        self.open_series = None;
        if let Err(error) = self.check_series_kind(series.series_type) {
            return error;
        }
        if matches!(series.series_type, SeriesType::Pie | SeriesType::Radar) {
            return self.add_polar_series(series);
        }
        if series.has_explicit_x_values() {
            if series.series_type != SeriesType::Line && series.series_type != SeriesType::Scatter {
                return CommandExecutionResult::error(
                    "Coordinate pair notation (x:y) is only supported for line and scatter charts",
                );
            }
            if !self.x_axis_labels.is_empty() {
                return CommandExecutionResult::error(
                    "Coordinate pair notation requires numeric h-axis (e.g., h-axis \"x\" -5 --> 5), not categorical labels",
                );
            }
            if !self.x_axis.auto_scale && self.x_axis.max == self.x_axis.min {
                return CommandExecutionResult::error(
                    "Coordinate pair notation requires explicit h-axis range (e.g., h-axis \"x\" -5 --> 5)",
                );
            }
            if let Some(first) = self.series.first() {
                if first.has_explicit_x_values() != series.has_explicit_x_values() {
                    return CommandExecutionResult::error(
                        "All series must use the same data format (either all coordinate pairs or all index-based)",
                    );
                }
            }
            let xs = series.x_values.clone().unwrap_or_default();
            for &x in &xs {
                if !self.x_axis.auto_scale && (x < self.x_axis.min || x > self.x_axis.max) {
                    return CommandExecutionResult::error(format!(
                        "X-coordinate {} is outside h-axis range [{}, {}]",
                        java_double(x),
                        java_double(self.x_axis.min),
                        java_double(self.x_axis.max)
                    ));
                }
            }
        } else {
            if let Some(keys) = &series.keys {
                if let Some(error) = self.check_cartesian_keys(keys, self.category_labels()) {
                    return error;
                }
            }
            if let Some(first) = self.series.first() {
                if first.has_explicit_x_values() != series.has_explicit_x_values() {
                    return CommandExecutionResult::error(
                        "All series must use the same data format (either all coordinate pairs or all index-based)",
                    );
                }
            }
        }
        self.series.push(series);
        CommandExecutionResult::ok()
    }

    /// Adds a series written without data: the list items that follow give its values (`openSeries`).
    pub fn open_series(&mut self, series: ChartSeries) -> CommandExecutionResult {
        if let Err(error) = self.check_series_kind(series.series_type) {
            return error;
        }
        if series.series_type == SeriesType::Pie && !self.series.is_empty() {
            return CommandExecutionResult::error("Only one pie is allowed in a chart");
        }
        let cartesian = !matches!(series.series_type, SeriesType::Pie | SeriesType::Radar);
        if cartesian && self.has_coordinate_pairs() {
            return CommandExecutionResult::error(
                "All series must use the same data format (either all coordinate pairs or all index-based)",
            );
        }
        self.series.push(series);
        self.open_series = Some(self.series.len() - 1);
        CommandExecutionResult::ok()
    }

    /// Adds a value written on a list line to the open series (`addItem`).
    pub fn add_item(
        &mut self,
        key: Option<String>,
        value: Option<f64>,
        color: Option<String>,
    ) -> CommandExecutionResult {
        let Some(index) = self.open_series else {
            return CommandExecutionResult::error(
                "A list item must follow a series written without data, as in: pie \"Air\"",
            );
        };
        let open = &self.series[index];
        if !open.values.is_empty() && open.has_keys() != key.is_some() {
            return CommandExecutionResult::error(
                "Either every value has a key (key: value), or none has",
            );
        }
        let polar = matches!(open.series_type, SeriesType::Pie | SeriesType::Radar);
        if open.series_type == SeriesType::Pie {
            if let Some(v) = value.filter(|v| *v < 0.0) {
                return CommandExecutionResult::error(negative_pie_value(v));
            }
        }
        if open.series_type == SeriesType::Radar {
            if let Some(key) = &key {
                if !self.angular_labels.is_empty() && !self.angular_labels.contains(key) {
                    return CommandExecutionResult::error(format!("\"{key}\" is not in a-axis"));
                }
            }
        }
        let item_color = match &color {
            Some(_) if !polar => {
                return CommandExecutionResult::error(format!(
                    "A value of a {} cannot have a color of its own",
                    format!("{:?}", open.series_type).to_lowercase()
                ));
            }
            Some(name) => match HColor::parse(name) {
                Some(c) => Some(c),
                None => return CommandExecutionResult::error(format!("Unknown color {name}")),
            },
            None => None,
        };
        if let Some(key) = key.as_ref().filter(|_| !polar) {
            if let Some(error) =
                self.check_cartesian_keys(std::slice::from_ref(key), self.category_labels())
            {
                return error;
            }
        }
        let open = &mut self.series[index];
        open.values.push(value);
        if item_color.is_some() || !open.item_colors.is_empty() {
            open.item_colors.resize(open.values.len() - 1, None);
            open.item_colors.push(item_color);
        }
        if let Some(key) = key {
            open.keys.get_or_insert_with(Vec::new).push(key);
        }
        CommandExecutionResult::ok()
    }

    /// Checks that a keyword can be used with the ones already written (`checkKind`).
    pub fn check_kind(
        &mut self,
        keyword: &str,
        wanted: Kind,
    ) -> Result<(), CommandExecutionResult> {
        let polar = |k: Kind| matches!(k, Kind::Pie | Kind::Radar);
        match self.kind {
            None => {
                self.kind = Some(wanted);
                self.kind_keyword = keyword.to_string();
            }
            Some(k) if k == wanted || (wanted == Kind::Polar && polar(k)) => {}
            Some(Kind::Polar) if polar(wanted) => {
                self.kind = Some(wanted);
                self.kind_keyword = keyword.to_string();
            }
            Some(_) => {
                return Err(CommandExecutionResult::error(format!(
                    "\"{keyword}\" cannot be used with \"{}\"",
                    self.kind_keyword
                )));
            }
        }
        Ok(())
    }

    fn check_series_kind(&mut self, series_type: SeriesType) -> Result<(), CommandExecutionResult> {
        let kind = match series_type {
            SeriesType::Pie => Kind::Pie,
            SeriesType::Radar => Kind::Radar,
            _ => Kind::Cartesian,
        };
        self.check_kind(&format!("{series_type:?}").to_lowercase(), kind)
    }

    pub fn set_angular_labels(&mut self, labels: Vec<String>) -> CommandExecutionResult {
        if let Err(error) = self.check_kind("a-axis", Kind::Polar) {
            return error;
        }
        for s in &self.series {
            if let Some(error) = check_radar_keys(s, &labels) {
                return error;
            }
        }
        self.angular_labels = labels;
        CommandExecutionResult::ok()
    }

    pub fn set_radial_axis(
        &mut self,
        min: Option<f64>,
        max: Option<f64>,
        custom_ticks: Option<Vec<(f64, String)>>,
        tick_spacing: Option<f64>,
        circle_grid: Option<bool>,
    ) -> CommandExecutionResult {
        if let Err(error) = self.check_kind("r-axis", Kind::Radar) {
            return error;
        }
        if let Some(error) = check_range("r-axis", min, max) {
            return error;
        }
        if let Some(min) = min {
            self.radial_axis.set_min(min);
        }
        if let Some(max) = max {
            self.radial_axis.set_max(max);
        }
        if custom_ticks.is_some() {
            self.radial_axis.custom_ticks = custom_ticks;
        }
        if tick_spacing.is_some() {
            self.radial_axis.tick_spacing = tick_spacing;
        }
        if let Some(circle) = circle_grid {
            self.radar_circle_grid = circle;
        }
        CommandExecutionResult::ok()
    }

    fn add_polar_series(&mut self, series: ChartSeries) -> CommandExecutionResult {
        if series.series_type == SeriesType::Pie {
            if !self.series.is_empty() {
                return CommandExecutionResult::error("Only one pie is allowed in a chart");
            }
            if let Some(error) = check_pie_values(&series) {
                return CommandExecutionResult::error(error);
            }
        } else if let Some(error) = check_radar_keys(&series, &self.angular_labels) {
            return error;
        }
        self.series.push(series);
        CommandExecutionResult::ok()
    }

    /// The categories around a radar: the `a-axis` labels, else the keys of the series, then `n+1..`.
    fn radar_categories(&self) -> Vec<String> {
        if !self.angular_labels.is_empty() {
            return self.angular_labels.clone();
        }
        self.categories_from_keys()
    }

    fn radar_renderer(&self, skin: &Rc<SkinParam>) -> RadarRenderer {
        let categories = self.radar_categories();
        let values = self
            .series
            .iter()
            .map(|s| {
                let mut values = vec![None; categories.len()];
                for (i, v) in s.values.iter().enumerate() {
                    let index = match &s.keys {
                        Some(keys) => categories.iter().position(|c| *c == keys[i]),
                        None => Some(i),
                    };
                    if let Some(slot) = index.and_then(|k| values.get_mut(k)) {
                        *slot = *v;
                    }
                }
                values
            })
            .collect();
        RadarRenderer {
            skin: skin.clone(),
            categories,
            values,
            series: self.series.clone(),
            axis: self.radial_axis_drawn(),
            circle_grid: self.radar_circle_grid,
            legend_position: self.legend_position,
        }
    }

    /// Without an `r-axis` range, the radial scale goes from 0 to a round value above the data.
    fn radial_axis_drawn(&self) -> ChartAxis {
        if !self.radial_axis.auto_scale {
            return self.radial_axis.clone();
        }
        let values = || {
            self.series
                .iter()
                .flat_map(|s| s.values.iter().flatten().copied())
        };
        let min = values().fold(f64::INFINITY, f64::min);
        let max = values().fold(f64::NEG_INFINITY, f64::max);
        if min > max {
            return self.radial_axis.clone();
        }
        self.radial_axis.with_nice_range(min, max)
    }

    fn chart_block(&self, skin: &Rc<SkinParam>) -> ChartBlock {
        match (self.kind, self.series.first()) {
            (Some(Kind::Pie), Some(first)) => ChartBlock::Pie(PieRenderer::new(
                skin.clone(),
                first.clone(),
                &self.angular_labels,
                self.legend_position,
            )),
            (Some(Kind::Radar), _) => ChartBlock::Radar(self.radar_renderer(skin)),
            _ => ChartBlock::Cartesian(self.renderer(skin)),
        }
    }

    /// Checks done once every line is read (`checkFinalError`).
    fn final_error(&self) -> Option<String> {
        const TOO_LARGE: &str = "The values are too large to be drawn";
        let drawable = |a: &ChartAxis| {
            let span = a.max - a.min;
            span >= 0.0 && !span.is_infinite()
        };
        if let Some(error) = self
            .series
            .iter()
            .filter(|s| s.series_type == SeriesType::Pie)
            .find_map(check_pie_values)
        {
            return Some(error);
        }
        match self.kind {
            Some(Kind::Pie) => None,
            Some(Kind::Radar) => (!drawable(&self.radial_axis_drawn())).then(|| TOO_LARGE.into()),
            _ => {
                let h = self.h_axis();
                let categories = self.categories(self.category_labels());
                let resolved = self.align_keys(&categories);
                let value = if self.orientation == Orientation::Horizontal {
                    self.value_axis(&self.x_axis, false, &resolved)
                } else {
                    self.value_axis(&self.y_axis, false, &resolved)
                };
                let second = self
                    .y2_axis
                    .as_ref()
                    .map(|a| self.value_axis(a, true, &resolved));
                (!drawable(&h) || !drawable(&value) || second.is_some_and(|a| !drawable(&a)))
                    .then(|| TOO_LARGE.into())
            }
        }
    }

    pub fn set_legend_position(&mut self, position: LegendPosition) {
        self.legend_position = position;
    }

    pub fn set_grid_mode(&mut self, mode: GridMode) {
        self.x_grid_mode = mode;
        self.y_grid_mode = mode;
    }

    pub fn set_x_grid_mode(&mut self, mode: GridMode) {
        self.x_grid_mode = mode;
    }

    pub fn set_y_grid_mode(&mut self, mode: GridMode) {
        self.y_grid_mode = mode;
    }

    pub fn set_stack_mode(&mut self, mode: StackMode) {
        self.stack_mode = mode;
    }

    pub fn set_orientation(&mut self, orientation: Orientation) {
        self.orientation = orientation;
    }

    pub fn add_annotation(&mut self, annotation: ChartAnnotation) {
        self.annotations.push(annotation);
    }
}

/// Applies the optional title and range of a `v-axis` or `h-axis` command.
/// Where stacked values lie, in values (`StackLayout`): the top of each value, `None` for a missing one.
fn stack_tops(series: &[&ChartSeries], areas: bool) -> Vec<Vec<Option<f64>>> {
    let mut up: Vec<f64> = Vec::new();
    let mut down: Vec<f64> = Vec::new();
    let mut result = Vec::new();
    for s in series {
        let mut tops = Vec::new();
        for (i, v) in s.values.iter().enumerate() {
            let Some(value) = *v else {
                tops.push(None);
                continue;
            };
            let totals = if areas || value >= 0.0 {
                &mut up
            } else {
                &mut down
            };
            while totals.len() <= i {
                totals.push(0.0);
            }
            totals[i] += value;
            tops.push(Some(totals[i]));
        }
        result.push(tops);
    }
    result
}

/// The base of each area (`StackLayout.getAreaBaseline`): the top of the previous areas at the indexes where one of
/// them has a value. `None` for the first area, which lies on the bottom of the plot.
fn area_baselines(areas: &[&ChartSeries]) -> Vec<Option<Vec<Option<f64>>>> {
    let mut totals: Vec<Option<f64>> = Vec::new();
    let mut result = Vec::new();
    for (k, s) in areas.iter().enumerate() {
        let count = s.values.len();
        result.push((k > 0).then(|| {
            (0..count)
                .map(|i| totals.get(i).copied().flatten())
                .collect()
        }));
        for (i, v) in s.values.iter().enumerate() {
            if totals.len() <= i {
                totals.push(None);
            }
            if let Some(v) = v {
                totals[i] = Some(totals[i].unwrap_or(0.0) + v);
            }
        }
    }
    result
}

fn negative_pie_value(value: f64) -> String {
    format!("A pie cannot have a negative value: {}", java_double(value))
}

/// The values of a pie cannot be negative, and one at least must be greater than 0.
fn check_pie_values(s: &ChartSeries) -> Option<String> {
    if let Some(v) = s.values.iter().flatten().find(|v| **v < 0.0) {
        return Some(negative_pie_value(*v));
    }
    (!s.values.iter().flatten().any(|v| *v > 0.0))
        .then(|| "A pie needs at least one value greater than 0".into())
}

/// The keys of a radar series must be categories of the `a-axis`, when it is given.
fn check_radar_keys(s: &ChartSeries, labels: &[String]) -> Option<CommandExecutionResult> {
    if s.series_type != SeriesType::Radar || labels.is_empty() {
        return None;
    }
    s.keys
        .iter()
        .flatten()
        .find(|k| !labels.contains(k))
        .map(|k| CommandExecutionResult::error(format!("\"{k}\" is not in a-axis")))
}

/// An empty or reversed range gives no position to the values, so it is refused on the axis line (`checkRange`).
fn check_range(axis: &str, min: Option<f64>, max: Option<f64>) -> Option<CommandExecutionResult> {
    let (min, max) = (min?, max?);
    if min >= max {
        return Some(CommandExecutionResult::error(format!(
            "{axis} range must go from a lower to a higher value"
        )));
    }
    (max - min)
        .is_infinite()
        .then(|| CommandExecutionResult::error(format!("{axis} range is too large to be drawn")))
}

fn apply_range(axis: &mut ChartAxis, title: Option<&str>, min: Option<f64>, max: Option<f64>) {
    if let Some(t) = title {
        axis.title = t.to_string();
    }
    if let Some(min) = min {
        axis.set_min(min);
    }
    if let Some(max) = max {
        axis.set_max(max);
    }
}

/// Formats a double the way Java's `Double.toString` does for the common cases.
fn java_double(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e7 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

/// Text block of the whole chart (`ChartDiagram.getTextBlock`).
enum ChartBlock {
    Cartesian(ChartRenderer),
    Pie(PieRenderer),
    Radar(RadarRenderer),
}

impl TextBlock for ChartBlock {
    fn calculate_dimension(&self, sb: &dyn StringBounder) -> Dimension {
        match self {
            ChartBlock::Cartesian(r) => r.calculate_dimension(sb),
            ChartBlock::Pie(r) => r.calculate_dimension(sb),
            ChartBlock::Radar(r) => r.calculate_dimension(sb),
        }
    }

    fn draw(&self, ug: &UGraphic) {
        match self {
            ChartBlock::Cartesian(r) => r.draw_u(ug),
            ChartBlock::Pie(r) => r.draw_u(ug),
            ChartBlock::Radar(r) => r.draw_u(ug),
        }
    }
}

impl Diagram for ChartDiagram {
    fn base(&self) -> &DiagramBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DiagramBase {
        &mut self.base
    }

    fn text_block(&self, _sb: &Rc<dyn StringBounder>, skin: &Rc<SkinParam>) -> Rc<dyn TextBlock> {
        Rc::new(self.chart_block(skin))
    }
}

impl HasBase for ChartDiagram {
    fn base_mut(&mut self) -> &mut DiagramBase {
        &mut self.base
    }
}

impl CommandDiagram for ChartDiagram {
    fn check_final_error(&self) -> Option<String> {
        self.final_error()
    }
}

pub struct ChartDiagramFactory;

impl DiagramFactory for ChartDiagramFactory {
    fn diagram_type(&self) -> DiagramType {
        DiagramType::Chart
    }

    fn create(&self, source: &UmlSource) -> Result<Box<dyn Diagram>, ErrorUml> {
        let diagram = create_system(
            &commands::commands(),
            ChartDiagram::from_source(source.clone()),
            source,
        )?;
        Ok(Box::new(diagram))
    }
}
