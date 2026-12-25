//! TurboMusic's rules, once, for every app (docs/development/NATIVE_PLAN.md). Plain data in, plain data out; storage, the clock and chance are handed in.
//!
//! Every piece answers questions by name: `call("queue.advance", {...}) -> {...}`. The files in `packages/core/test/*.vectors.json` hold such questions with
//! the answers the TypeScript gives, and `tests/vectors.rs` runs them all, so a piece can be swapped for one in another language without touching the rest.
pub mod js;
#[cfg(feature = "library")]
pub mod library;
#[cfg(feature = "queue")]
pub mod queue;
pub mod ratings;
#[cfg(feature = "sync")]
pub mod sync;

use serde_json::{json, Value};

/// Answers one question. Never panics on bad input: the answer is then `{"error": "..."}`.
pub fn call(op: &str, input: &Value) -> Value {
    let answer = match op.split('.').next().unwrap_or("") {
        "ratings" => ratings::call(op, input),
        #[cfg(feature = "queue")]
        "queue" => queue::call(op, input),
        #[cfg(feature = "sync")]
        "sync" => sync::call(op, input),
        #[cfg(feature = "library")]
        "library" => library::call(op, input),
        _ => None,
    };
    answer.unwrap_or_else(|| json!({ "error": format!("unknown question: {op}") }))
}

/// The same with text on both sides, for a host in another language.
pub fn call_text(op: &str, input: &str) -> String {
    match serde_json::from_str(input) { Ok(v) => call(op, &v).to_string(), Err(e) => json!({ "error": format!("not JSON: {e}") }).to_string() }
}
