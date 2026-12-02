//! The ticks of the axes of a chart and how their values are written (`ChartTicks`).
//!
//! They depend only on the axes, not on the way the chart is drawn.

use super::renderer::{java_fixed, java_scientific};
use super::ChartAxis;

/// Number of intervals drawn by the automatic ticks of a value axis.
const TICK_INTERVALS: usize = 5;

/// A tick: its value, its position along the axis from 0 (min) to 1 (max), and its label.
#[derive(Debug, Clone)]
pub(super) struct Tick {
    pub value: f64,
    pub ratio: f64,
    pub label: String,
}

/// The i-th of the automatic ticks (`tickValue`): `range * i` can overflow, so `range / 5 * i` is used then.
fn tick_value(axis: &ChartAxis, range: f64, i: usize) -> f64 {
    let scaled = range * i as f64;
    if scaled.is_infinite() {
        return axis.min + range / TICK_INTERVALS as f64 * i as f64;
    }
    axis.min + scaled / TICK_INTERVALS as f64
}

/// The ticks of a vertical value axis: custom ticks if defined, else every `spacing`, else five intervals.
pub(super) fn value_ticks(axis: &ChartAxis) -> Vec<Tick> {
    let mut result = Vec::new();
    let range = axis.max - axis.min;
    if axis.has_custom_ticks() {
        for (value, label) in axis.custom_ticks.iter().flatten() {
            let ratio = (value - axis.min) / range;
            if (0.0..=1.0).contains(&ratio) {
                result.push(Tick {
                    value: *value,
                    ratio,
                    label: label.clone(),
                });
            }
        }
    } else if axis.has_tick_spacing() {
        let spacing = axis.tick_spacing.unwrap_or(1.0);
        let mut value = (axis.min / spacing).ceil() * spacing;
        while value <= axis.max {
            if value > axis.max + spacing * 0.01 {
                break;
            }
            result.push(Tick {
                value,
                ratio: (value - axis.min) / range,
                label: format_value(value),
            });
            value += spacing;
        }
    } else {
        for i in 0..=TICK_INTERVALS {
            let value = tick_value(axis, range, i);
            result.push(Tick {
                value,
                ratio: i as f64 / TICK_INTERVALS as f64,
                label: format_value(value),
            });
        }
    }
    result
}

/// The ticks of the value axis of a horizontal chart: always five intervals, written as integers.
pub(super) fn horizontal_value_ticks(axis: &ChartAxis) -> Vec<Tick> {
    let range = axis.max - axis.min;
    (0..=TICK_INTERVALS)
        .map(|i| {
            let value = tick_value(axis, range, i);
            Tick {
                value,
                ratio: i as f64 / TICK_INTERVALS as f64,
                label: java_fixed(value, 0),
            }
        })
        .collect()
}

/// The ticks of a numeric h-axis: one every `spacing` when given, else about ten.
pub(super) fn numeric_ticks(axis: &ChartAxis, spacing: Option<i32>) -> Vec<Tick> {
    let mut result = Vec::new();
    let range = axis.max - axis.min;
    let interval = match spacing.filter(|s| *s > 0) {
        Some(s) => f64::from(s),
        None => range / 10.0,
    };
    if interval <= 0.0 || !interval.is_finite() {
        return result;
    }
    let mut value = (axis.min / interval).floor() * interval;
    while value <= axis.max + interval * 0.01 {
        if !(value < axis.min - interval * 0.01 || value > axis.max + interval * 0.01) {
            result.push(Tick {
                value,
                ratio: (value - axis.min) / range,
                label: format_numeric_value(value),
            });
        }
        value += interval;
    }
    result
}

/// A value on a value axis or on a point label: 0.80 is written 0.8 (`formatValue`).
pub(super) fn format_value(value: f64) -> String {
    if value.abs() < 0.01 && value != 0.0 {
        return java_scientific(value);
    }
    if value == (value as i64) as f64 {
        return format!("{}", value as i64);
    }
    java_fixed(value, 2).trim_end_matches('0').to_string()
}

/// A value on a numeric h-axis: one decimal at most.
fn format_numeric_value(value: f64) -> String {
    if value.abs() < 0.01 && value != 0.0 {
        return java_scientific(value);
    }
    if value == (value as i64) as f64 {
        return format!("{}", value as i64);
    }
    java_fixed(value, 1)
}
