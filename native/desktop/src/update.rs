//! The app brings itself up to date, as the Electron app does: a look shortly after the start and every six hours, the file fetched in the background, installed when the
//! user presses the button. A .deb needs the password, which the desktop asks for (pkexec) or, without that, a terminal window; an AppImage replaces its own file.
//! What is fetched is only used when its SHA-512 is the one the feed names. The feed's address is built in (TM_FEED); a build without one never looks.

use base64::Engine;
use sha2::{Digest, Sha512};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

const FEED: Option<&str> = option_env!("TM_FEED");
const HOURS: u64 = 6 * 3600;
const LARGEST: u64 = 400 << 20;

#[derive(Clone, Debug, PartialEq, Default)]
pub enum State { /** no feed, or not an installed app */ #[default] Off, Idle, Looking, /** nothing newer */ Newest, Getting(String, u8), Ready(String), /** the password is being asked for */ Asking(String), /** what went wrong, and a command that does it by hand */ Failed(String, Option<String>), /** installed: the app starts again */ Again }

#[derive(Clone, Debug, PartialEq)]
pub enum Kind { Deb, AppImage(PathBuf) }
/// How this copy was installed. None: a build that lies in some folder.
fn kind() -> Option<Kind> {
    if let Some(f) = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|f| f.is_file()) { return Some(Kind::AppImage(f)); }
    let me = std::env::current_exe().ok()?;
    let out = Command::new("dpkg-query").args(["-S"]).arg(&me).output().ok()?;
    out.status.success().then_some(())?;
    String::from_utf8_lossy(&out.stdout).starts_with(&format!("{}:", crate::NAME)).then_some(Kind::Deb)
}

#[derive(Debug, PartialEq)]
struct Offer { version: String, url: String, sum: String, size: u64 }
/// The feed is electron-builder's `latest-linux.yml`, so that the Electron app can read it too. Only its plain lines matter here.
fn offer(feed: &str, end: &str) -> Option<Offer> {
    let (mut version, mut file): (Option<String>, Option<Offer>) = (None, None);
    for l in feed.lines() {
        let Some((k, v)) = l.trim().trim_start_matches("- ").split_once(": ") else { continue };
        let v = v.trim().trim_matches(['\'', '"']).to_owned();
        match k {
            "version" => version = Some(v),
            // only below `files:`; the same words at the top are for old readers
            "url" => { if file.is_some() { break; } if v.ends_with(end) { file = Some(Offer { version: String::new(), url: v, sum: String::new(), size: 0 }); } }
            "sha512" if l.starts_with(' ') => if let Some(f) = &mut file { f.sum = v; },
            "size" => if let Some(f) = &mut file { f.size = v.parse().ok()?; },
            _ => {}
        }
    }
    let f = file.filter(|f| !f.sum.is_empty() && f.size > 0 && f.size <= LARGEST)?;
    Some(Offer { version: version.filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.'))?, ..f })
}
fn newer(a: &str, b: &str) -> bool { let n = |s: &str| s.split('.').map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>(); n(a) > n(b) }
fn quoted(p: &Path) -> String { format!("'{}'", p.to_string_lossy().replace('\'', "'\\''")) }
fn sum(f: &Path) -> std::io::Result<String> {
    let (mut h, mut r, mut b) = (Sha512::new(), std::fs::File::open(f)?, vec![0; 1 << 20]);
    loop { let n = r.read(&mut b)?; if n == 0 { break; } h.update(&b[..n]); }
    Ok(base64::engine::general_purpose::STANDARD.encode(h.finalize()))
}

struct Shared { state: Mutex<State>, go: Mutex<bool>, news: Condvar, file: Mutex<Option<PathBuf>>, wake: Box<dyn Fn() + Send + Sync> }
impl Shared {
    fn set(&self, s: State) { let mut m = self.state.lock().expect("update"); if *m != s { *m = s; drop(m); (self.wake)(); } }
    fn get(&self) -> State { self.state.lock().expect("update").clone() }
}
#[derive(Clone)]
pub struct Updates { shared: Arc<Shared>, kind: Option<Kind> }

impl Updates {
    /// Nothing happens until `start`.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Updates { Updates { shared: Arc::new(Shared { state: Mutex::default(), go: Mutex::default(), news: Condvar::new(), file: Mutex::default(), wake: Box::new(wake) }), kind: None } }
    pub fn start(&mut self) {
        let Some(feed) = FEED else { return };
        self.kind = kind();
        let Some(kind) = self.kind.clone() else { return };
        self.shared.set(State::Idle);
        let s = self.shared.clone();
        let first = std::env::args().skip_while(|a| a != "--look-after").nth(1).and_then(|n| n.parse().ok()).unwrap_or(15);
        let _ = std::thread::Builder::new().name("updates".into()).spawn(move || {
            let mut pause = first;
            loop {
                let g = s.go.lock().expect("update");
                *s.news.wait_timeout_while(g, Duration::from_secs(pause), |go| !*go).expect("update").0 = false;
                pause = HOURS;
                if matches!(s.get(), State::Ready(_) | State::Asking(_) | State::Again) || matches!(s.get(), State::Failed(_, Some(_))) { continue; }
                s.set(State::Looking);
                match look(&s, feed, &kind) {
                    Ok(None) => s.set(State::Newest),
                    Ok(Some((version, file))) => { *s.file.lock().expect("update") = Some(file); s.set(State::Ready(version)); }
                    Err(e) => { eprintln!("update: {e}"); s.set(State::Failed(e, None)); }
                }
            }
        });
    }
    pub fn state(&self) -> State { self.shared.get() }
    pub fn look(&self) { *self.shared.go.lock().expect("update") = true; self.shared.news.notify_all(); }
    pub fn install(&self) {
        let (State::Ready(version) | State::Asking(version)) = self.state() else { return };
        if matches!(self.state(), State::Asking(_)) { return; }
        let (Some(kind), Some(file)) = (self.kind.clone(), self.shared.file.lock().expect("update").clone()) else { return };
        self.shared.set(State::Asking(version.clone()));
        let s = self.shared.clone();
        let _ = std::thread::Builder::new().name("install".into()).spawn(move || s.set(match kind {
            Kind::AppImage(me) => swap(&file, &me).map_or_else(|e| State::Failed(format!("The new file could not take the old one's place: {e}"), None), |()| State::Again),
            Kind::Deb => deb(&file, &version),
        }));
    }
    /// Starts the new version. The caller then ends this one.
    pub fn again(&self) {
        let new = match &self.kind { Some(Kind::AppImage(f)) => f.clone(), _ => std::env::current_exe().map(|p| PathBuf::from(p.to_string_lossy().trim_end_matches(" (deleted)"))).unwrap_or_default() };
        if let Err(e) = Command::new(&new).stdin(Stdio::null()).spawn() { eprintln!("could not start again: {e}"); }
    }
}

/// None: this is the newest.
fn look(s: &Shared, feed: &str, kind: &Kind) -> Result<Option<(String, PathBuf)>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(15))).timeout_recv_response(Some(Duration::from_secs(30))).timeout_per_read(Some(Duration::from_secs(30))).build().into();
    let away = |e: ureq::Error| match e { ureq::Error::StatusCode(n) => format!("The updates answered {n}"), e => { eprintln!("update: {e}"); "The updates cannot be reached".into() } };
    let text = agent.get(feed).call().map_err(away)?.body_mut().with_config().limit(64 << 10).read_to_string().map_err(away)?;
    let o = offer(&text, if *kind == Kind::Deb { ".deb" } else { ".AppImage" }).ok_or("The list of updates makes no sense")?;
    if !newer(&o.version, crate::VERSION) { return Ok(None); }
    if feed.starts_with("https:") && !o.url.starts_with("https:") { return Err("The update is not on a safe address".into()); }
    let dir = crate::app::folder("XDG_CACHE_HOME", ".cache").join("updates");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = format!("{}-{}.{}", crate::NAME, o.version, if *kind == Kind::Deb { "deb" } else { "AppImage" });
    let file = dir.join(&name);
    if sum(&file).is_ok_and(|x| x == o.sum) { return Ok(Some((o.version, file))); }
    for old in std::fs::read_dir(&dir).into_iter().flatten().flatten() { if old.file_name().to_string_lossy().starts_with(crate::NAME) { let _ = std::fs::remove_file(old.path()); } }
    let part = dir.join(format!("{name}.part"));
    let mut from = agent.get(&o.url).call().map_err(away)?.into_body().into_reader().take(o.size + 1);
    let mut to = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let (mut done, mut b) = (0u64, vec![0; 256 << 10]);
    loop {
        s.set(State::Getting(o.version.clone(), (done * 100 / o.size).min(100) as u8));
        let n = from.read(&mut b).map_err(|_| "The download stopped")?;
        if n == 0 { break; }
        to.write_all(&b[..n]).map_err(|e| format!("The update could not be kept: {e}"))?;
        done += n as u64;
    }
    to.sync_all().map_err(|e| e.to_string())?;
    if done != o.size || sum(&part).map_err(|e| e.to_string())? != o.sum { let _ = std::fs::remove_file(&part); return Err("The download was damaged. It is tried again later".into()); }
    std::fs::rename(&part, &file).map_err(|e| e.to_string())?;
    Ok(Some((o.version, file)))
}

/// Put beside the old file first: a crash leaves the old app or the new one, never half of one.
fn swap(new: &Path, me: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut tmp = me.as_os_str().to_owned(); tmp.push(".new");
    let tmp = PathBuf::from(tmp);
    std::fs::copy(new, &tmp)?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    std::fs::File::open(&tmp)?.sync_all()?;
    std::fs::rename(tmp, me)
}

fn installed() -> String { Command::new("dpkg-query").args(["-W", "-f=${Version}", crate::NAME]).output().map_or(String::new(), |o| String::from_utf8_lossy(&o.stdout).trim().into()) }
/// dpkg, then apt for what is missing: the same words the Electron app uses (`debInstall.ts`).
fn deb(file: &Path, version: &str) -> State {
    let script = format!("dpkg -i {f} || apt-get install -f -y", f = quoted(file));
    let by_hand = Some(format!("sudo apt install {}", quoted(file)));
    // a process with this flag, and all it starts, can never ask for a password
    let sealed = std::fs::read_to_string("/proc/self/status").is_ok_and(|s| s.lines().any(|l| l.starts_with("NoNewPrivs:") && l.ends_with('1')));
    if !sealed {
        match Command::new("pkexec").args(["/bin/sh", "-c", &script]).stdin(Stdio::null()).output() {
            Ok(o) if o.status.success() && installed() == version => return State::Again,
            // the question was closed: nothing is wrong, the button is there again
            Ok(o) if o.status.code() == Some(126) => return State::Ready(version.into()),
            Ok(o) if o.status.code() != Some(127) => { eprintln!("update: {}", String::from_utf8_lossy(&o.stderr)); return State::Failed("The update could not be installed".into(), by_hand); }
            _ => {}
        }
    }
    let shown = format!("echo 'Installing the TurboMusic update.'; echo; sudo sh -c {}; c=$?; echo; [ $c -eq 0 ] && echo 'Done. TurboMusic starts again.' || echo \"It did not work (code $c).\"; printf 'Press Enter to close this window '; read _; exit $c", quoted(Path::new(&script)));
    for (bin, args) in [("x-terminal-emulator", &["-e"][..]), ("gnome-terminal", &["--wait", "--"]), ("konsole", &["--nofork", "-e"]), ("xfce4-terminal", &["--disable-server", "-x"]), ("kitty", &[]), ("alacritty", &["-e"]), ("xterm", &["-e"])] {
        if !on_path(bin) { continue; }
        let mut c;
        if sealed {
            // started by the user's own systemd, outside of what is sealed
            c = Command::new("systemd-run");
            c.args(["--user", "--collect", "--wait", "--quiet"]);
            for v in ["DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS", "XDG_SESSION_TYPE", "XDG_CURRENT_DESKTOP"] { if std::env::var_os(v).is_some() { c.arg(format!("--setenv={v}")); } }
            c.args(["--", bin]);
        } else { c = Command::new(bin); }
        let ran = c.args(args).args(["sh", "-c", &shown]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        if ran.is_ok() { return if installed() == version { State::Again } else { State::Failed("The update was not installed".into(), by_hand) }; }
    }
    State::Failed("Your desktop did not ask for the password".into(), by_hand)
}
fn on_path(bin: &str) -> bool { std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file())) }

#[cfg(test)]
mod test {
    use super::*;
    const YML: &str = "version: 2026.12.170\nfiles:\n  - url: https://x/turbomusic-2026.12.170.AppImage\n    sha512: AAA=\n    size: 12\n    blockMapSize: 3\n  - url: https://x/turbomusic-2026.12.170.deb\n    sha512: BBB=\n    size: 34\npath: https://x/turbomusic-2026.12.170.AppImage\nsha512: AAA=\nreleaseDate: '2026-12-26T02:02:42.097Z'\n";
    #[test] fn reads_the_feed_the_electron_app_reads() {
        assert_eq!(offer(YML, ".deb"), Some(Offer { version: "2026.12.170".into(), url: "https://x/turbomusic-2026.12.170.deb".into(), sum: "BBB=".into(), size: 34 }));
        assert_eq!(offer(YML, ".AppImage").map(|o| (o.sum, o.size)), Some(("AAA=".into(), 12)));
        assert_eq!(offer(YML, ".exe"), None);
        assert_eq!(offer("<!doctype html>", ".deb"), None);
        assert_eq!(offer(&YML.replace("2026.12.170\n", "../../x\n"), ".deb"), None);
    }
    #[test] fn knows_what_is_newer() { assert!(newer("2026.12.170", "2026.12.99")); assert!(newer("2027.1.0", "2026.12.170")); assert!(!newer("2026.12.170", "2026.12.170")); assert!(!newer("2026.12.9", "2026.12.10")); }
    #[test] fn an_appimage_takes_its_own_place() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("tm-swap-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (old, new) = (d.join("It's TurboMusic.AppImage"), d.join("new"));
        std::fs::write(&old, "old").unwrap(); std::fs::write(&new, "new").unwrap();
        swap(&new, &old).unwrap();
        assert_eq!(std::fs::read(&old).unwrap(), b"new");
        assert_eq!(std::fs::metadata(&old).unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(quoted(Path::new("/a/It's")), "'/a/It'\\''s'");
        std::fs::remove_dir_all(d).unwrap();
    }
}
