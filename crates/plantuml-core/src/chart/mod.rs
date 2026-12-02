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
use renderer::ChartRenderer;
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
        if self.has_coordinate_pairs() {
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
        if color.is_some() {
            return CommandExecutionResult::error(format!(
                "A value of a {} cannot have a color of its own",
                format!("{:?}", open.series_type).to_lowercase()
            ));
        }
        if let Some(key) = &key {
            if let Some(error) =
                self.check_cartesian_keys(std::slice::from_ref(key), self.category_labels())
            {
                return error;
            }
        }
        let open = &mut self.series[index];
        open.values.push(value);
        if let Some(key) = key {
            open.keys.get_or_insert_with(Vec::new).push(key);
        }
        CommandExecutionResult::ok()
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
struct ChartBlock {
    renderer: ChartRenderer,
}

impl TextBlock for ChartBlock {
    fn calculate_dimension(&self, sb: &dyn StringBounder) -> Dimension {
        self.renderer.calculate_dimension(sb)
    }

    fn draw(&self, ug: &UGraphic) {
        self.renderer.draw_u(ug);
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
        Rc::new(ChartBlock {
            renderer: self.renderer(skin),
        })
    }
}

impl HasBase for ChartDiagram {
    fn base_mut(&mut self) -> &mut DiagramBase {
        &mut self.base
    }
}

impl CommandDiagram for ChartDiagram {}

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
