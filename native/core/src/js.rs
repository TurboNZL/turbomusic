//! Reading records the way the web app reads them. The data was written by many versions of an app in JavaScript: a field can be missing, null, or of
//! another type than expected, and every one of those already has a meaning there. These keep that meaning.
use serde_json::{Map, Value};
use std::cmp::Ordering;

pub type Data = Map<String, Value>;

pub fn truthy(v: Option<&Value>) -> bool {
    match v { None | Some(Value::Null) => false, Some(Value::Bool(b)) => *b, Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0), Some(Value::String(s)) => !s.is_empty(), Some(_) => true }
}
/// a text that is there and not empty (`x || ...`)
pub fn text<'a>(d: &'a Data, k: &str) -> Option<&'a str> { d.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()) }
/// a text, or "" when it is missing
pub fn words<'a>(d: &'a Data, k: &str) -> &'a str { d.get(k).and_then(Value::as_str).unwrap_or("") }
pub fn num(d: &Data, k: &str) -> Option<f64> { d.get(k).and_then(Value::as_f64) }
pub fn flag(d: &Data, k: &str) -> bool { truthy(d.get(k)) }
/// `x ?? other` for a yes/no field
pub fn flag_or(d: &Data, k: &str, other: bool) -> bool { match d.get(k) { None | Some(Value::Null) => other, v => truthy(v) } }
pub fn texts(d: &Data, k: &str) -> Vec<String> { d.get(k).map(list).unwrap_or_default() }
pub fn list(v: &Value) -> Vec<String> { v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default() }
pub fn items<'a>(d: &'a Data, k: &str) -> &'a [Value] { d.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) }

/// JavaScript's `trim()`: also takes a byte order mark, and leaves U+0085 alone.
pub fn trim(s: &str) -> &str { s.trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')) }
/// JavaScript's `<` on texts: by UTF-16 unit, which differs from ours for emoji and the like. Devices have to agree on who wins, so this matters.
pub fn compare(a: &str, b: &str) -> Ordering { a.encode_utf16().cmp(b.encode_utf16()) }
/// JavaScript's `length`
pub fn length(s: &str) -> usize { s.encode_utf16().count() }
/// `a || b || c` in a sort: the first that decides. NaN (a missing number) decides nothing.
pub fn order(x: f64) -> Ordering { if x > 0.0 { Ordering::Greater } else if x < 0.0 { Ordering::Less } else { Ordering::Equal } }
/// keeps the first of each, in order
pub fn unique(xs: impl IntoIterator<Item = String>) -> Vec<String> { let mut seen = std::collections::HashSet::new(); xs.into_iter().filter(|x| seen.insert(x.clone())).collect() }
