//! Everything the Android app knows and decides, behind one question: `ask(op, json) -> json`. The app draws, plays sound and nothing else.
//! `engine` works without Android, so it is tested here; `bridge` is the thin layer Kotlin calls.

pub mod bridge;
pub mod engine;
