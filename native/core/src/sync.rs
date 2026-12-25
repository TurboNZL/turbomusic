//! Syncing: what a record is, which of two wins, and both ends of the conversation: the `node` that hands out records and the `Replica` a player keeps.
//! From `packages/core/src/sync.ts`, `packages/server/src/db.ts` and `apps/web/src/lib/store.ts`.
//!
//! Every store holds records of MANY libraries, told apart by a library id, because several people in one house each have their own on one node (owner,
//! 25 Dec 2026). Nothing crosses from one to another. Today's server has one library; `ONLY` is its name here.
use crate::js;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

pub type LibraryId = String;
/// the library of a server from before there could be several
pub const ONLY: &str = "";

/// The tables today's apps know. A record of another table is kept and passed on all the same: a newer app wrote it.
pub const TABLES: [&str; 17] = ["artists", "eras", "albums", "releases", "tracks", "playlists", "groups", "genres", "roleCategories", "timeline", "votes", "playbackLogs", "profiles", "notes", "noteCategories", "releaseNames", "memoryLogs"];

/// `data` is whatever the app that wrote it put there; nothing here reads or changes it. `extra` is the same for fields beside it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub table: String,
    pub id: String,
    pub updated_at: u64,
    #[serde(default)] pub device_id: String,
    #[serde(default)] pub deleted: bool,
    #[serde(default)] pub data: Map<String, Value>,
    #[serde(flatten)] pub extra: Map<String, Value>,
}

/// True if `incoming` replaces `existing`: the newest wins, a tie goes to the higher device id, so every device ends up with the same.
pub fn wins(incoming: (u64, &str), existing: Option<(u64, &str)>) -> bool {
    match existing { None => true, Some((at, device)) => if incoming.0 != at { incoming.0 > at } else { js::compare(incoming.1, device).is_gt() } }
}
fn stamp(r: &Record) -> (u64, &str) { (r.updated_at, &r.device_id) }

/// Reads a record as today's server does: a table it knows, an id of 1 to 64, whole numbers. None = refused.
pub fn check(v: &Value) -> Option<Record> {
    let r = read(v)?;
    if !TABLES.contains(&r.table.as_str()) { return None; }
    Some(Record { extra: Map::new(), ..r })
}
/// The same without refusing what is newer than this app.
pub fn read(v: &Value) -> Option<Record> {
    let o = v.as_object()?;
    let at = &o.get("updatedAt")?;
    // 5.0 is a whole number in JavaScript
    let updated_at = at.as_u64().or_else(|| at.as_f64().filter(|x| x.fract() == 0.0 && *x >= 0.0).map(|x| x as u64))?;
    let r = Record {
        table: o.get("table")?.as_str()?.into(), id: o.get("id")?.as_str()?.into(), updated_at,
        device_id: match o.get("deviceId") { None => String::new(), Some(d) => d.as_str()?.into() },
        deleted: match o.get("deleted") { None => false, Some(d) => d.as_bool()? },
        data: match o.get("data") { None => Map::new(), Some(d) => d.as_object()?.clone() },
        extra: o.iter().filter(|(k, _)| !["table", "id", "updatedAt", "deviceId", "deleted", "data"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect(),
    };
    ((1..=64).contains(&js::length(&r.id)) && js::length(&r.device_id) <= 64).then_some(r)
}

/// A time-ordered id that is safe to make offline (UUID version 7). `random` is ten random bytes.
pub fn new_id(now_ms: u64, random: [u8; 10]) -> String {
    let ts = format!("{now_ms:012x}");
    let r: String = random.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-7{}-{:02x}{}-{}", &ts[..8], &ts[8..12], &r[..3], (random[2] & 0x3f) | 0x80, &r[6..8], &r[8..20])
}

// ---- the node's side

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Stored { #[serde(flatten)] pub record: Record, /** the order things reached this node in; what a device pulls by */ pub seq: u64 }

/// Where a node keeps its records. A host hands in SQLite; `Memory` is for tests. Every question names the library.
pub trait Storage {
    fn get(&self, library: &str, table: &str, id: &str) -> Option<Stored>;
    fn put(&mut self, library: &str, stored: Stored);
    /// the last number given out in this library
    fn cursor(&self, library: &str) -> u64;
    /// records after `seq`, in order, `limit` at most
    fn after(&self, library: &str, seq: u64, limit: usize) -> Vec<Stored>;
    /// what is not deleted, as (table, id)
    fn live(&self, library: &str) -> Vec<(String, String)>;
}

#[derive(Default)]
struct Shelf { by_seq: BTreeMap<u64, Stored>, at: HashMap<(String, String), u64>, /** in the order they first came */ first: Vec<(String, String)>, last: u64 }
#[derive(Default)]
pub struct Memory { libraries: HashMap<LibraryId, Shelf> }
impl Storage for Memory {
    fn get(&self, library: &str, table: &str, id: &str) -> Option<Stored> { let s = self.libraries.get(library)?; s.by_seq.get(s.at.get(&(table.into(), id.into()))?).cloned() }
    fn put(&mut self, library: &str, stored: Stored) {
        let s = self.libraries.entry(library.into()).or_default();
        let key = (stored.record.table.clone(), stored.record.id.clone());
        match s.at.insert(key.clone(), stored.seq) { Some(old) => { s.by_seq.remove(&old); } None => s.first.push(key) }
        s.last = s.last.max(stored.seq); s.by_seq.insert(stored.seq, stored);
    }
    fn cursor(&self, library: &str) -> u64 { self.libraries.get(library).map_or(0, |s| s.last) }
    fn after(&self, library: &str, seq: u64, limit: usize) -> Vec<Stored> { self.libraries.get(library).map(|s| s.by_seq.range(seq + 1..).take(limit).map(|(_, r)| r.clone()).collect()).unwrap_or_default() }
    fn live(&self, library: &str) -> Vec<(String, String)> { self.libraries.get(library).map(|s| s.first.iter().filter(|k| s.at.get(*k).and_then(|q| s.by_seq.get(q)).is_some_and(|r| !r.record.deleted)).cloned().collect()).unwrap_or_default() }
}

pub mod node {
    use super::*;
    #[derive(Debug, PartialEq, Serialize)] pub struct Pushed { pub applied: usize, pub cursor: u64 }
    #[derive(Debug, PartialEq, Serialize)] pub struct Page { pub records: Vec<Stored>, /** what to ask from next time */ pub cursor: u64, pub more: bool }
    #[derive(Debug, PartialEq, Serialize)] pub struct Replaced { pub written: usize, pub removed: usize }

    /// Merges a batch. The host makes it all-or-nothing. Records that lose are left out, which is not an error.
    pub fn push(store: &mut impl Storage, library: &str, records: Vec<Record>) -> Pushed {
        let mut applied = 0;
        for r in records {
            if !wins(stamp(&r), store.get(library, &r.table, &r.id).as_ref().map(|s| stamp(&s.record))) { continue; }
            let seq = store.cursor(library) + 1;
            store.put(library, Stored { record: r, seq });
            applied += 1;
        }
        Pushed { applied, cursor: store.cursor(library) }
    }
    pub fn pull(store: &impl Storage, library: &str, since: u64, limit: usize) -> Page {
        let mut records = store.after(library, since, limit + 1);
        let more = records.len() > limit; records.truncate(limit);
        Page { cursor: records.last().map_or(since, |r| r.seq), records, more }
    }
    /// A restore: the library becomes exactly `records`. The rest is marked deleted and all of it stamped `now`, so no device brings back what was removed.
    pub fn replace(store: &mut impl Storage, library: &str, records: Vec<Record>, now: u64) -> Replaced {
        let incoming: HashSet<(String, String)> = records.iter().map(|r| (r.table.clone(), r.id.clone())).collect();
        let gone: Vec<_> = store.live(library).into_iter().filter(|k| !incoming.contains(k)).collect();
        let out = Replaced { written: records.len(), removed: gone.len() };
        let tombs = gone.into_iter().map(|(table, id)| Record { table, id, updated_at: 0, device_id: String::new(), deleted: true, data: Map::new(), extra: Map::new() });
        for r in tombs.chain(records) { let seq = store.cursor(library) + 1; store.put(library, Stored { record: Record { updated_at: now, device_id: "restore".into(), ..r }, seq }); }
        out
    }
}

// ---- the player's side

/// What a player keeps of ONE library: all its records in memory, what still has to go to a node, and how far it has read there. Every change comes back
/// as `Write`s for the host to save, in one go.
#[derive(Default)]
pub struct Replica { pub library: LibraryId, pub device_id: String, rows: HashMap<String, Rows>, outbox: Vec<(String, String)>, waiting: HashSet<(String, String)>, pub cursor: u64 }
/// the records of one table, in the order they first came
#[derive(Default)]
struct Rows { list: Vec<Record>, at: HashMap<String, usize> }
impl Rows { fn get(&self, id: &str) -> Option<&Record> { self.at.get(id).map(|&i| &self.list[i]) } fn set(&mut self, r: Record) { match self.at.get(&r.id) { Some(&i) => self.list[i] = r, None => { self.at.insert(r.id.clone(), self.list.len()); self.list.push(r); } } } }

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Write { pub library: LibraryId, pub record: Record, /** true: it has to go to a node; false: it came from one, so nothing is left to send for it */ pub outbox: bool }

impl Replica {
    /// From what the host saved: records, the ones not sent yet, and the cursor.
    pub fn load(library: &str, device_id: &str, records: Vec<Record>, outbox: Vec<(String, String)>, cursor: u64) -> Replica {
        let mut me = Replica { library: library.into(), device_id: device_id.into(), cursor, ..Default::default() };
        for r in records { me.rows.entry(r.table.clone()).or_default().set(r); }
        for k in outbox { me.queue(k); }
        me
    }
    fn queue(&mut self, k: (String, String)) { if self.waiting.insert(k.clone()) { self.outbox.push(k); } }
    fn unqueue(&mut self, k: &(String, String)) { if self.waiting.remove(k) { self.outbox.retain(|x| x != k); } }
    pub fn get(&self, table: &str, id: &str) -> Option<&Record> { self.rows.get(table)?.get(id) }
    /// every record of a table, deleted ones too
    pub fn table(&self, table: &str) -> &[Record] { self.rows.get(table).map_or(&[], |r| &r.list) }
    pub fn waiting(&self) -> usize { self.outbox.len() }

    /// Creates or replaces a record. Fields beside `data` that a newer app wrote stay.
    pub fn put(&mut self, table: &str, id: &str, data: Map<String, Value>, now: u64) -> Write { self.write(table, id, data, false, now) }
    /// Changes some fields and leaves the rest, unknown ones included. None when there is no such record.
    pub fn patch(&mut self, table: &str, id: &str, fields: Map<String, Value>, now: u64) -> Option<Write> {
        let mut data = self.get(table, id).filter(|r| !r.deleted)?.data.clone(); data.extend(fields); Some(self.put(table, id, data, now))
    }
    pub fn remove(&mut self, table: &str, id: &str, now: u64) -> Option<Write> { let data = self.get(table, id)?.data.clone(); Some(self.write(table, id, data, true, now)) }
    fn write(&mut self, table: &str, id: &str, data: Map<String, Value>, deleted: bool, now: u64) -> Write {
        let extra = self.get(table, id).map(|r| r.extra.clone()).unwrap_or_default();
        let r = Record { table: table.into(), id: id.into(), updated_at: now, device_id: self.device_id.clone(), deleted, data, extra };
        self.rows.entry(table.into()).or_default().set(r.clone()); self.queue((table.into(), id.into()));
        Write { library: self.library.clone(), record: r, outbox: true }
    }

    /// The next records to send.
    pub fn to_push(&self, limit: usize) -> Vec<Record> { self.outbox.iter().take(limit).filter_map(|(t, id)| self.get(t, id).cloned()).collect() }
    /// The node has them. One that was edited meanwhile stays waiting. Returns what the host can take off its list.
    pub fn pushed(&mut self, sent: &[Record]) -> Vec<(String, String)> {
        let done: Vec<_> = sent.iter().filter(|s| self.get(&s.table, &s.id).is_none_or(|r| r.updated_at == s.updated_at)).map(|s| (s.table.clone(), s.id.clone())).collect();
        for k in &done { self.unqueue(k); }
        done
    }
    /// A page from a node. Returns only what changed here (our own push coming back changes nothing).
    pub fn pulled(&mut self, records: Vec<Record>, cursor: u64) -> Vec<Write> {
        let mut out = Vec::new();
        for r in records {
            if !wins(stamp(&r), self.get(&r.table, &r.id).map(stamp)) { continue; }
            self.unqueue(&(r.table.clone(), r.id.clone()));
            self.rows.entry(r.table.clone()).or_default().set(r.clone());
            out.push(Write { library: self.library.clone(), record: r, outbox: false });
        }
        self.cursor = cursor;
        out
    }
}

pub(crate) fn call(op: &str, q: &Value) -> Option<Value> {
    Some(match op {
        "sync.wins" => { let side = |v: &Value| (v["updatedAt"].as_u64().unwrap_or(0), v["deviceId"].as_str().unwrap_or("").to_owned()); let (a, b) = (side(&q["incoming"]), side(&q["existing"])); json!(wins((a.0, &a.1), (!q["existing"].is_null()).then_some((b.0, &b.1)))) }
        "sync.check" => match check(&q["record"]) { Some(r) => json!({ "ok": true, "record": r }), None => json!({ "ok": false }) },
        "sync.newId" => { let b: Vec<u8> = q["random"].as_array()?.iter().map(|x| x.as_u64().unwrap_or(0) as u8).collect(); json!(new_id(q["now"].as_u64()?, b.try_into().ok()?)) }
        "sync.node" => {
            let mut store = Memory::default();
            let records = |v: &Value| v.as_array().map(|a| a.iter().filter_map(read).collect::<Vec<_>>()).unwrap_or_default();
            Value::Array(q["steps"].as_array()?.iter().map(|s| if !s["push"].is_null() { json!(node::push(&mut store, ONLY, records(&s["push"]))) }
                else if !s["pull"].is_null() { json!(node::pull(&store, ONLY, s["pull"]["since"].as_u64().unwrap_or(0), s["pull"]["limit"].as_u64().unwrap_or(1000) as usize)) }
                else { json!(node::replace(&mut store, ONLY, records(&s["replace"]), s["now"].as_u64().unwrap_or(0))) }).collect())
        }
        _ => return None,
    })
}
