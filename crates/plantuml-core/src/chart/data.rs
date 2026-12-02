//! The data of a bar, line, area or scatter written between brackets (`ChartCartesianData`, `ChartNumber`).
//!
//! Each item is a value, optionally preceded by a key, or a coordinate pair for a line or a scatter:
//! `[10, 20, , 40]`, `[Jan: 10, Feb: 20]`, `[(1, 2), (3, 4)]`. The items may be enclosed in brackets, braces or
//! parentheses and values quoted with double or single quotes.

/// A finite number (`ChartNumber.parse`): `NaN`, infinities and literals too large for a double are rejected.
pub(super) fn parse_number(text: &str) -> Option<f64> {
    let t = text.trim();
    let valid = !t.is_empty()
        && t.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E'));
    if !valid {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

pub(super) fn is_opening(c: char) -> bool {
    matches!(c, '[' | '{' | '(')
}

fn closing(open: char) -> char {
    match open {
        '{' => '}',
        '(' => ')',
        _ => ']',
    }
}

/// An error when the brackets, braces or parentheses around data do not match.
pub(super) fn check_delimiters(data: &str) -> Option<String> {
    let chars: Vec<char> = data.chars().collect();
    if chars.len() >= 2 && is_opening(chars[0]) {
        let close = chars[chars.len() - 1];
        if closing(chars[0]) != close {
            return Some(format!(
                "Mismatched '{}' and '{}' around data",
                chars[0], close
            ));
        }
    }
    None
}

/// The data without the brackets, braces or parentheses around it.
pub(super) fn strip_delimiters(data: &str) -> &str {
    let chars: Vec<char> = data.chars().collect();
    if chars.len() >= 2 && is_opening(chars[0]) && closing(chars[0]) == chars[chars.len() - 1] {
        let first = chars[0].len_utf8();
        let last = chars[chars.len() - 1].len_utf8();
        return &data[first..data.len() - last];
    }
    data
}

fn is_quote(c: char) -> bool {
    c == '"' || c == '\''
}

pub(super) fn unquote(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() >= 2 && is_quote(chars[0]) && chars[chars.len() - 1] == chars[0] {
        return chars[1..chars.len() - 1].iter().collect();
    }
    s.to_string()
}

/// A single quote only opens a quoted text where a text starts, so that an apostrophe needs no quoting.
fn starts_text(current: &str) -> bool {
    let before = current.trim();
    match before.chars().last() {
        None => true,
        Some(last) => last == ':' || last == ',' || is_opening(last),
    }
}

/// Splits on a separator outside quotes and outside nested brackets; `None` when unbalanced.
fn split(s: &str, separator: char) -> Option<Vec<String>> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut depth = 0i32;
    for c in s.chars() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '"' || (c == '\'' && starts_text(&current)) {
            quote = Some(c);
        } else if is_opening(c) {
            depth += 1;
        } else if matches!(c, ']' | '}' | ')') {
            depth -= 1;
            if depth < 0 {
                return None;
            }
        } else if c == separator && depth == 0 {
            result.push(std::mem::take(&mut current));
            continue;
        }
        current.push(c);
    }
    if quote.is_some() || depth != 0 {
        return None;
    }
    result.push(current);
    Some(result)
}

/// A parsed `[...]` of a bar, line, area or scatter.
#[derive(Debug, Default)]
pub(super) struct CartesianData {
    pub values: Vec<Option<f64>>,
    pub x_values: Vec<f64>,
    pub keys: Vec<Option<String>>,
    pub pairs: bool,
    pub keyed: bool,
}

impl CartesianData {
    pub fn parse(data: Option<&str>, pairs_allowed: bool) -> Result<Self, String> {
        let mut result = Self::default();
        let Some(data) = data else {
            return Ok(result);
        };
        if let Some(mismatch) = check_delimiters(data) {
            return Err(mismatch);
        }
        let data = strip_delimiters(data);
        if data.trim().is_empty() {
            return Ok(result);
        }
        let items = split(data, ',').ok_or("Unbalanced quotes or brackets in data")?;
        for (i, raw) in items.iter().enumerate() {
            let mut item = raw.trim().to_string();
            let parts = split(&item, ':').unwrap_or_default();
            if parts.len() > 2 {
                return Err(format!("Too many ':' in \"{item}\": quote the key"));
            }
            let key = (parts.len() == 2).then(|| unquote(parts[0].trim()));
            if let Some(k) = &key {
                item = parts[1].trim().to_string();
                if k.is_empty() {
                    return Err(format!("Empty key before the value {item}"));
                }
            }
            if i == 0 {
                result.keyed = key.is_some();
            } else if key.is_some() != result.keyed {
                return Err("Either every value has a key (key: value), or none has".into());
            }
            let has_key = key.is_some();
            result.keys.push(key);
            let pair = item.chars().next().is_some_and(is_opening);
            if pair && has_key {
                return Err(format!(
                    "A coordinate pair cannot have a key: \"{}\"",
                    raw.trim()
                ));
            }
            if pair && !pairs_allowed {
                return Err(format!("Coordinate pairs are not allowed here: \"{item}\""));
            }
            if i == 0 {
                result.pairs = pair;
            } else if pair != result.pairs {
                return Err("Either every item is a coordinate pair (x, y), or none is".into());
            }
            if pair {
                result.add_pair(&item)?;
            } else {
                result.add_value(&item)?;
            }
        }
        Ok(result)
    }

    fn add_value(&mut self, item: &str) -> Result<(), String> {
        let text = unquote(item);
        let text = text.trim();
        if text.is_empty() {
            self.values.push(None);
            return Ok(());
        }
        let value = parse_number(text).ok_or_else(|| format!("Invalid number \"{text}\""))?;
        self.values.push(Some(value));
        Ok(())
    }

    fn add_pair(&mut self, item: &str) -> Result<(), String> {
        if let Some(mismatch) = check_delimiters(item) {
            return Err(mismatch.replace("around data", "around a coordinate pair"));
        }
        let invalid = || format!("Invalid coordinate pair \"{item}\"");
        let coords = split(strip_delimiters(item), ',').ok_or_else(invalid)?;
        if coords.len() != 2 {
            return Err(invalid());
        }
        let x = parse_number(unquote(coords[0].trim()).trim());
        let y = parse_number(unquote(coords[1].trim()).trim());
        let (Some(x), Some(y)) = (x, y) else {
            return Err(invalid());
        };
        self.x_values.push(x);
        self.values.push(Some(y));
        Ok(())
    }
}

/// Splits on a separator outside quotes only (`ChartDataItems.split`); `None` when a quote is not closed.
/// A single quote only opens a quoted text at the start of an item, so that an apostrophe needs no quoting.
fn split_quoted(s: &str, separator: char) -> Option<Vec<String>> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for c in s.chars() {
        if quote.is_none() && (c == '"' || (c == '\'' && current.trim().is_empty())) {
            quote = Some(c);
        } else if Some(c) == quote {
            quote = None;
        }
        if c == separator && quote.is_none() {
            result.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    if quote.is_some() {
        return None;
    }
    result.push(current);
    Some(result)
}

/// One item of a list line: `key: value #color` (`ChartDataItems.parseSingle`).
#[derive(Debug)]
pub(super) struct ListItem {
    pub key: Option<String>,
    pub value: Option<f64>,
    /// The color name written after the value, with its `#`.
    pub color: Option<String>,
}

pub(super) fn parse_list_item(item: &str) -> Result<ListItem, String> {
    if split_quoted(item, ':').is_none() {
        return Err(format!("Unbalanced quotes in: {item}"));
    }
    let parts = split_quoted(item.trim(), ':').unwrap_or_default();
    if parts.len() > 2 {
        return Err(format!(
            "Too many ':' in \"{}\": quote the key",
            item.trim()
        ));
    }
    let mut key = None;
    let mut rest = item.trim().to_string();
    if parts.len() == 2 {
        let k = unquote(parts[0].trim());
        if k.is_empty() {
            return Err(format!("Empty key in \"{}\"", item.trim()));
        }
        key = Some(k);
        rest = parts[1].trim().to_string();
    }
    let mut color = None;
    if let Some(sharp) = rest.find('#') {
        color = Some(rest[sharp..].trim().to_string());
        rest = rest[..sharp].trim().to_string();
    }
    let text = unquote(&rest);
    let text = text.trim();
    let value = if text.is_empty() {
        None
    } else {
        Some(parse_number(text).ok_or_else(|| format!("Invalid number \"{text}\""))?)
    };
    Ok(ListItem { key, value, color })
}

/// The data of a pie or a radar between brackets (`ChartDataItems`).
#[derive(Debug, Default)]
pub(super) struct DataItems {
    pub items: Vec<ListItem>,
}

impl DataItems {
    pub fn parse(data: Option<&str>) -> Result<Self, String> {
        let mut result = Self::default();
        let Some(data) = data else {
            return Ok(result);
        };
        if let Some(mismatch) = check_delimiters(data) {
            return Err(mismatch);
        }
        let data = strip_delimiters(data);
        if data.trim().is_empty() {
            return Ok(result);
        }
        let items = split_quoted(data, ',').ok_or("Unbalanced quotes in data")?;
        for item in items {
            let parsed = parse_list_item(item.trim())?;
            if let Some(first) = result.items.first() {
                if first.key.is_some() != parsed.key.is_some() {
                    return Err("Either every value has a key (key: value), or none has".into());
                }
            }
            result.items.push(parsed);
        }
        Ok(result)
    }
}

/// A list of labels, as in `a-axis [Dev, "Ops, Run", QA]`; `None` when a quote is not closed.
pub(super) fn parse_label_list(data: &str) -> Option<Vec<String>> {
    if data.trim().is_empty() {
        return Some(Vec::new());
    }
    Some(
        split_quoted(data, ',')?
            .iter()
            .map(|part| unquote(part.trim()))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_keyed_and_pairs() {
        let d = CartesianData::parse(Some("[10, , 30]"), false).unwrap();
        assert_eq!(d.values, vec![Some(10.0), None, Some(30.0)]);
        let d = CartesianData::parse(Some("{Jan: '10', \"Feb\": 20}"), false).unwrap();
        assert!(d.keyed);
        assert_eq!(d.keys, vec![Some("Jan".into()), Some("Feb".into())]);
        let d = CartesianData::parse(Some("[(1, 2), [3, \"4\"]]"), true).unwrap();
        assert!(d.pairs);
        assert_eq!(d.x_values, vec![1.0, 3.0]);
        assert_eq!(d.values, vec![Some(2.0), Some(4.0)]);
    }

    #[test]
    fn rejects() {
        assert!(CartesianData::parse(Some("[1, NaN]"), false).is_err());
        assert!(CartesianData::parse(Some("[1e999]"), false).is_err());
        assert!(CartesianData::parse(Some("[a: 1, 2]"), false).is_err());
        assert!(CartesianData::parse(Some("[(1,2)]"), false).is_err());
        assert!(CartesianData::parse(Some("[1, 2)"), false).is_err());
    }
}
