//! The answers of the TypeScript, asked of the Rust. See `packages/core/test/vectors.ts` for how the files are made.
use serde_json::{json, Value};
use std::{fs, path::PathBuf};

fn file(name: &str) -> Value { let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/core/test").join(name); serde_json::from_str(&fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).unwrap() }

/// Equal, except that numbers may differ in the last digits. A missing field and one that is null are different answers.
fn near(got: &Value, want: &Value, at: &str) -> Result<(), String> {
    match (got, want) {
        (Value::Number(g), Value::Number(w)) => { let (g, w) = (g.as_f64().unwrap(), w.as_f64().unwrap()); if (g - w).abs() <= 1e-7 * w.abs().max(1.0) { Ok(()) } else { Err(format!("{at}: {g} instead of {w}")) } }
        (Value::Array(g), Value::Array(w)) => { if g.len() != w.len() { return Err(format!("{at}: {} entries instead of {}: {got} / {want}", g.len(), w.len())); } g.iter().zip(w).enumerate().try_for_each(|(i, (g, w))| near(g, w, &format!("{at}[{i}]"))) }
        (Value::Object(g), Value::Object(w)) => { for k in g.keys().chain(w.keys()) { match (g.get(k), w.get(k)) { (Some(a), Some(b)) => near(a, b, &format!("{at}.{k}"))?, (a, b) => return Err(format!("{at}.{k}: {a:?} instead of {b:?}")) } } Ok(()) }
        _ if got == want => Ok(()),
        _ => Err(format!("{at}: {got} instead of {want}")),
    }
}

fn run(name: &str) {
    let all = file(name); let all = all.as_array().unwrap();
    assert!(!all.is_empty());
    let wrong: Vec<String> = all.iter().enumerate().filter_map(|(i, v)| near(&turbomusic_core::call(v["op"].as_str().unwrap(), &v["in"]), &v["out"], &format!("{} #{i}", v["op"].as_str().unwrap())).err()).collect();
    assert!(wrong.is_empty(), "{} of {} wrong\n{}", wrong.len(), all.len(), wrong.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

#[test] fn queue() { run("queue.vectors.json"); }
#[test] fn sync() { run("sync.vectors.json"); }

/// the questions of this file are about the libraries it starts with
#[test]
fn library() { about_libraries(&file("library.vectors.json")) }

/// `scripts/check-core.sh`: the answers the TypeScript gave about a copy of a real library
#[test]
#[ignore]
fn library_copy() { about_libraries(&serde_json::from_slice(&std::fs::read(std::env::var("TURBOMUSIC_LIBRARY_ANSWERS").expect("run scripts/check-core.sh")).unwrap()).unwrap()) }

fn about_libraries(all: &Value) {
    use turbomusic_core::library::{Library, Tables};
    let (mut libs, mut wrong, mut n) = (Vec::new(), Vec::new(), 0);
    for (i, v) in all.as_array().unwrap().iter().enumerate() {
        let op = v["op"].as_str().unwrap(); n += 1;
        let got = if op == "library.build" { let l = Library::build(Tables::read(&v["in"]["tables"])); let j = l.json(); libs.push(l); j }
            else if let Some(k) = v["in"]["library"].as_u64() { libs[k as usize].ask(op, &v["in"]).unwrap_or_else(|| panic!("{op} is not answered")) } else { turbomusic_core::call(op, &v["in"]) };
        if let Err(e) = near(&got, &v["out"], &format!("{op} #{i}")) { wrong.push(format!("{e}   <- {}", if op == "library.build" { String::new() } else { v["in"].to_string().chars().take(200).collect() })); }
    }
    println!("{n} questions; tracks per library: {:?}", libs.iter().map(|l| l.tracks().count()).collect::<Vec<_>>());
    assert!(wrong.is_empty(), "{} of {n} wrong\n{}", wrong.len(), wrong.iter().take(25).cloned().collect::<Vec<_>>().join("\n"));
}

/// this file is older than the others and has a shape of its own
#[test]
fn ratings() {
    let f = file("ratings.vectors.json");
    for a in f["albumStarts"].as_array().unwrap() { near(&turbomusic_core::call("ratings.albumStart", &json!({ "elo": a["from"] })), &a["to"], "album start").unwrap(); }
    for c in f["cases"].as_array().unwrap() {
        let map = |k: &str| Value::Object(c[k].as_array().unwrap().iter().map(|x| (x["id"].as_str().unwrap().to_owned(), x["value"].clone())).collect());
        for model in ["elo", "preference"] {
            let got = turbomusic_core::call("ratings.rate", &json!({ "model": model, "ids": c["ids"], "votes": c["votes"], "starts": map("starts"), "floors": map("floors") }));
            for (i, want) in c[model].as_array().unwrap().iter().enumerate() { for (k, w) in want.as_object().unwrap() { if k != "id" { near(&got[k][i], w, &format!("{} {model} {} {k}", c["name"], want["id"])).unwrap(); } } }
        }
    }
}
