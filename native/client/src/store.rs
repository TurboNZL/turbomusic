//! The copy of the server's library on this computer: one SQLite file. A page of records and the place it reaches to are saved together, so stopping
//! half way loses nothing, and one kind of record can be read without the others.

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use turbomusic_core::library::Row;
use turbomusic_core::sync::{Record, wins};

/// Goes up when copies of earlier builds cannot be trusted to be complete.
const CHECKED: i64 = 1;

pub struct Store { db: Connection }
type Res<T> = rusqlite::Result<T>;

impl Store {
    /// It is only a copy: one that is damaged is started again.
    pub fn open(file: &Path) -> Result<Store, String> {
        use std::os::unix::fs::OpenOptionsExt;
        if let Some(d) = file.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
        // made here first, so that only the user can read it; SQLite gives its other files the same rights
        std::fs::OpenOptions::new().append(true).create(true).mode(0o600).open(file).map_err(|e| e.to_string())?;
        Store::begin(Connection::open(file)).or_else(|e| {
            use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
            if !matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase)) { return Err(e); }
            let _ = std::fs::write(file, "");
            for end in ["-wal", "-shm"] { let mut f = file.as_os_str().to_owned(); f.push(end); let _ = std::fs::remove_file(f); }
            Store::begin(Connection::open(file))
        }).map_err(|e| e.to_string())
    }
    /// for a disk that cannot be written to: it lasts until the app is closed
    pub fn memory() -> Store { Store::begin(Connection::open_in_memory()).expect("a store in memory") }
    fn begin(db: Res<Connection>) -> Res<Store> {
        let db = db?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA mmap_size=268435456; PRAGMA journal_size_limit=8388608;
            CREATE TABLE IF NOT EXISTS records (n INTEGER PRIMARY KEY, tbl TEXT NOT NULL, id TEXT NOT NULL, at INTEGER NOT NULL, device TEXT NOT NULL, deleted INTEGER NOT NULL, data TEXT NOT NULL, extra TEXT, UNIQUE (tbl, id));
            CREATE INDEX IF NOT EXISTS by_table ON records (tbl);
            CREATE TABLE IF NOT EXISTS reached (one INTEGER PRIMARY KEY CHECK (one = 1), cursor INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS outbox (n INTEGER PRIMARY KEY, record TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS whole (one INTEGER PRIMARY KEY CHECK (one = 1));")?;
        let s = Store { db };
        // Trials 1 and 2 could lose the part before a failed request and still say that they had everything, and trial 3 and 4 took that over.
        // What is here stays and is shown; reading starts at the beginning once more and fills the holes.
        if s.db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? < CHECKED { s.again()?; s.db.pragma_update(None, "user_version", CHECKED)?; }
        Ok(s)
    }
    /// Reads everything from the server again. Nothing that is here is thrown away.
    pub fn again(&self) -> Res<()> { self.db.execute_batch("BEGIN; DELETE FROM reached; DELETE FROM whole; COMMIT;") }
    /// Another library sits at this address now. What was made here and not sent yet still goes there.
    pub fn empty(&self) -> Res<()> { self.db.execute_batch("BEGIN; DELETE FROM records; DELETE FROM reached; DELETE FROM whole; COMMIT;") }
    /// what is not deleted in a table, counted
    pub fn live(&self, table: &str) -> usize { self.db.query_row("SELECT count(*) FROM records WHERE tbl = ? AND deleted = 0", [table], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize }
    /// how far it has read on the server; 0: nothing yet
    pub fn cursor(&self) -> u64 { self.db.query_row("SELECT cursor FROM reached", [], |r| r.get::<_, i64>(0)).unwrap_or(0) as u64 }
    pub fn count(&self) -> usize { self.db.query_row("SELECT count(*) FROM records", [], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize }

    /// whether the server's library has once been read to its end
    pub fn whole(&self) -> bool { self.db.query_row("SELECT 1 FROM whole", [], |_| Ok(())).is_ok() }
    pub fn done(&self) -> Res<()> { self.db.execute("INSERT OR IGNORE INTO whole VALUES (1)", []).map(|_| ()) }

    /// Saves a page and the place it reaches to, both or neither. Answers which tables changed.
    pub fn save(&mut self, records: &[Record], cursor: u64) -> Res<BTreeSet<String>> { self.within(|s| s.put(records, Some(cursor))) }
    /// All of it or nothing, with nobody else writing in between.
    fn within<T>(&mut self, f: impl FnOnce(&Store) -> Res<T>) -> Res<T> {
        self.db.execute_batch("BEGIN IMMEDIATE")?;
        let r = f(self).and_then(|x| self.db.execute_batch("COMMIT").map(|_| x));
        if r.is_err() { let _ = self.db.execute_batch("ROLLBACK"); }
        r
    }
    fn put(&self, records: &[Record], cursor: Option<u64>) -> Res<BTreeSet<String>> {
        let mut changed = BTreeSet::new();
        let t = &self.db;
        {
            let mut old = t.prepare_cached("SELECT at, device FROM records WHERE tbl = ? AND id = ?")?;
            // a record that is replaced keeps its number, so a table stays in the order its records first came
            let mut put = t.prepare_cached("INSERT INTO records (tbl, id, at, device, deleted, data, extra) VALUES (?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT (tbl, id) DO UPDATE SET at = excluded.at, device = excluded.device, deleted = excluded.deleted, data = excluded.data, extra = excluded.extra")?;
            for r in records {
                let was: Option<(i64, String)> = old.query_row(params![r.table, r.id], |x| Ok((x.get(0)?, x.get(1)?))).optional()?;
                if !wins((r.updated_at, &r.device_id), was.as_ref().map(|w| (w.0 as u64, w.1.as_str()))) { continue; }
                let text = |m: &Map<String, Value>| serde_json::to_string(m).unwrap_or_else(|_| "{}".into());
                put.execute(params![r.table, r.id, r.updated_at as i64, r.device_id, r.deleted, text(&r.data), (!r.extra.is_empty()).then(|| text(&r.extra))])?;
                if !changed.contains(&r.table) { changed.insert(r.table.clone()); }
            }
            if let Some(c) = cursor { t.execute("INSERT INTO reached VALUES (1, ?1) ON CONFLICT (one) DO UPDATE SET cursor = ?1", [c as i64])?; }
        }
        Ok(changed)
    }

    /// Keeps a record made on this device, and has it wait for the server.
    pub fn write(&mut self, r: &Record) -> Res<()> {
        self.change(|_| Ok((vec![r.clone()], ())))
    }
    /// Reads what is there and keeps what `f` makes of it, as one step, and has that wait for the server.
    pub fn change<T>(&mut self, f: impl FnOnce(&Store) -> Res<(Vec<Record>, T)>) -> Res<T> {
        self.within(|s| {
            let (made, answer) = f(s)?;
            for r in &made { s.db.prepare_cached("INSERT INTO outbox (record) VALUES (?)")?.execute([json!({ "table": r.table, "id": r.id, "updatedAt": r.updated_at, "deviceId": r.device_id, "deleted": r.deleted, "data": r.data }).to_string()])?; }
            s.put(&made, None)?;
            Ok(answer)
        })
    }
    /// one record, deleted or not
    pub fn get(&self, table: &str, id: &str) -> Res<Option<Record>> {
        self.db.query_row("SELECT at, device, deleted, data, extra FROM records WHERE tbl = ? AND id = ?", [table, id], |r| {
            let text = |s: Option<String>| s.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            Ok(Record { table: table.into(), id: id.into(), updated_at: r.get::<_, i64>(0)? as u64, device_id: r.get(1)?, deleted: r.get(2)?, data: text(r.get(3)?), extra: text(r.get(4)?) })
        }).optional()
    }
    /// The newest recorded memory of a song. None: it has none, or only ones from before their moments were kept.
    pub fn newest_memory(&self, track: &str) -> Res<Option<String>> {
        self.db.query_row("SELECT id FROM records WHERE tbl = 'memoryLogs' AND deleted = 0 AND json_extract(data, '$.trackId') = ? ORDER BY json_extract(data, '$.timestamp') DESC, n LIMIT 1", [track], |r| r.get(0)).optional()
    }
    /// what still has to go to the server, the oldest first
    pub fn waiting(&self) -> usize { self.db.query_row("SELECT count(*) FROM outbox", [], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize }
    pub fn to_send(&self, most: usize) -> Vec<(i64, Value)> {
        let read = || -> Res<Vec<(i64, Value)>> { self.db.prepare_cached("SELECT n, record FROM outbox ORDER BY n LIMIT ?")?.query_map([most as i64], |r| Ok((r.get(0)?, serde_json::from_str(r.get_ref(1)?.as_str()?).unwrap_or_default())))?.collect() };
        read().unwrap_or_default()
    }
    pub fn sent(&self, up_to: i64) -> Res<()> { self.db.execute("DELETE FROM outbox WHERE n <= ?", [up_to]).map(|_| ()) }

    /// The newest plays, newest first. Their ids start with the time: ours are UUIDv7, imported ones `sp-<ms>-`. Reading them this way leaves the
    /// hundreds of thousands of older ones alone.
    pub fn plays(&self, most: usize) -> Vec<Row> {
        let read = |sql: &str| -> Res<Vec<Row>> { self.db.prepare_cached(sql)?.query_map([most as i64], |r| Ok(Row { id: r.get(0)?, data: serde_json::from_str(r.get_ref(1)?.as_str()?).unwrap_or_default() }))?.collect() };
        let mut all = read("SELECT id, data FROM records WHERE tbl = 'playbackLogs' AND id < 'g' AND deleted = 0 ORDER BY id DESC LIMIT ?").unwrap_or_default();
        all.extend(read("SELECT id, data FROM records WHERE tbl = 'playbackLogs' AND id >= 'sp-' AND id < 'sp.' AND deleted = 0 ORDER BY id DESC LIMIT ?").unwrap_or_default());
        let at = |r: &Row| r.data.get("timestamp").and_then(Value::as_f64).unwrap_or(0.0);
        all.sort_by(|a, b| at(b).total_cmp(&at(a)));
        all.truncate(most);
        all
    }
    /// How often one song was played, and when last. Walks over every play, so only ask when somebody looks at that song.
    pub fn played(&self, track: &str) -> (usize, Option<f64>) {
        self.db.query_row("SELECT count(*), max(json_extract(data, '$.timestamp')) FROM records WHERE tbl = 'playbackLogs' AND deleted = 0 AND instr(data, ?1) > 0 AND json_extract(data, '$.trackId') = ?2 AND coalesce(json_extract(data, '$.hidden'), 0) = 0", params![track, track], |r| Ok((r.get::<_, i64>(0)? as usize, r.get(1)?))).unwrap_or((0, None))
    }

    pub fn tables(&self) -> Vec<String> {
        // hops from name to name along the index instead of walking over every record
        let mut out: Vec<String> = Vec::new();
        while let Ok(n) = self.db.query_row("SELECT tbl FROM records WHERE tbl > ? ORDER BY tbl LIMIT 1", [out.last().map_or("", String::as_str)], |r| r.get(0)) { out.push(n); }
        out
    }
    /// What is not deleted in a table, in the order it first came.
    pub fn rows(&self, table: &str) -> Vec<Row> {
        let read = || -> Res<Vec<Row>> {
            let mut q = self.db.prepare_cached("SELECT id, data FROM records INDEXED BY by_table WHERE tbl = ? AND deleted = 0 ORDER BY n")?;
            let rows = q.query_map([table], |r| Ok((r.get::<_, String>(0)?, serde_json::from_str(r.get_ref(1)?.as_str()?).unwrap_or_default())))?;
            rows.map(|r| r.map(|(id, data)| Row { id, data })).collect()
        };
        read().unwrap_or_else(|e| { eprintln!("library: {e}"); Vec::new() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use turbomusic_core::sync::read;
    fn rec(table: &str, id: &str, at: u64, title: &str) -> Record { read(&json!({ "table": table, "id": id, "updatedAt": at, "deviceId": "d", "data": { "title": title }, "newer": 1 })).unwrap() }
    fn folder() -> std::path::PathBuf { let d = std::env::temp_dir().join(format!("tm-trial-{}-{:?}", std::process::id(), std::thread::current().id())); let _ = std::fs::remove_dir_all(&d); d }

    #[test] fn what_was_saved_is_there_after_a_stop() {
        let d = folder();
        let f = d.join("a.db");
        {
            let mut s = Store::open(&f).unwrap();
            assert_eq!((s.cursor(), s.count()), (0, 0));
            s.save(&[rec("tracks", "b", 5, "one"), rec("tracks", "a", 5, "two"), rec("albums", "x", 5, "al")], 3).unwrap();
            let c = s.save(&[rec("tracks", "b", 6, "new"), rec("tracks", "a", 4, "older")], 5).unwrap();
            assert_eq!(c.into_iter().collect::<Vec<_>>(), ["tracks"]);
            assert!(s.save(&[rec("albums", "x", 5, "al")], 6).unwrap().is_empty(), "the same again changes nothing");
        }
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        let s = Store::open(&f).unwrap();
        assert_eq!((s.cursor(), s.count(), s.tables()), (6, 3, vec!["albums".to_string(), "tracks".into()]));
        let t: Vec<_> = s.rows("tracks").into_iter().map(|r| (r.id, r.data["title"].as_str().unwrap().to_owned())).collect();
        assert_eq!(t, [("b".to_string(), "new".to_string()), ("a".into(), "two".into())]);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test] fn a_copy_of_an_earlier_build_is_read_again() {
        let f = folder().with_extension("earlier");
        let _ = std::fs::remove_file(&f);
        { let mut s = Store::open(&f).unwrap(); s.save(&[rec("albums", "x", 5, "al")], 9).unwrap(); s.done().unwrap(); s.db.pragma_update(None, "user_version", 0).unwrap(); }
        let mut s = Store::open(&f).unwrap();
        assert_eq!((s.cursor(), s.count(), s.whole()), (0, 1, false));
        s.save(&[], 9).unwrap(); s.done().unwrap();
        drop(s);
        let s = Store::open(&f).unwrap();
        assert_eq!((s.cursor(), s.whole()), (9, true), "only once");
        std::fs::remove_file(f).unwrap();
    }
    #[test] fn a_damaged_copy_is_started_again() {
        let d = folder().with_extension("damaged");
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.db");
        std::fs::write(&f, "this is no database, however long it goes on. ".repeat(200)).unwrap();
        let mut s = Store::open(&f).unwrap();
        s.save(&[rec("albums", "x", 5, "al")], 3).unwrap();
        assert!(!s.whole()); s.done().unwrap(); s.done().unwrap();
        drop(s);
        let s = Store::open(&f).unwrap();
        assert_eq!((s.cursor(), s.count(), s.whole()), (3, 1, true));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test] fn deleted_records_stay_out() {
        let mut s = Store::begin(Connection::open_in_memory()).unwrap();
        s.save(&[rec("tracks", "a", 1, "x")], 1).unwrap();
        s.save(&[Record { deleted: true, ..rec("tracks", "a", 2, "x") }], 2).unwrap();
        assert!(s.rows("tracks").is_empty());
        // an old edit that comes late does not bring it back
        s.save(&[rec("tracks", "a", 1, "x")], 3).unwrap();
        assert!(s.rows("tracks").is_empty());
    }
}
