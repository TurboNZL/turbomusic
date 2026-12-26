//! One window: started a second time, the app brings the one that is there to the front.
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

fn door() -> Option<PathBuf> { std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute()).map(|p| p.join(format!("{}.sock", crate::NAME))) }
/// True: there is one already, and it was told.
pub fn there() -> bool {
    let Some(mut s) = door().and_then(|d| UnixStream::connect(d).ok()) else { return false };
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(3)));
    let mut ok = [0];
    // one that hangs does not answer: then this one starts
    s.write_all(b"f").is_ok() && s.read_exact(&mut ok).is_ok()
}
pub fn listen(front: impl Fn() + Send + 'static) {
    let Some(d) = door() else { return };
    let _ = std::fs::remove_file(&d);
    let Ok(l) = UnixListener::bind(&d).map_err(|e| eprintln!("one window: {e}")) else { return };
    let _ = std::thread::Builder::new().name("one window".into()).spawn(move || for c in l.incoming().flatten() {
        let mut c = c;
        let _ = c.set_read_timeout(Some(std::time::Duration::from_secs(1)));
        let mut b = [0];
        if c.read_exact(&mut b).is_ok() { let _ = c.write_all(b"k"); front(); }
    });
}
/// Before another version starts: it must not find this one.
pub fn leave() { if let Some(d) = door() { let _ = std::fs::remove_file(d); } }
