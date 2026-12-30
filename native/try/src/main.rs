//! The Settings page as the shared painter draws it, with made-up facts. `cargo run -p turbomusic-try` opens it; `-- --shot out.png` draws it without a window;
//! built for wasm32 and run through wasm-bindgen it is a page in a browser.
use egui::Context;
use turbo_egui::{Page, kit::{Glass, Kit, Palette}};
use turbo_egui_paint::{Kitchen, Painter};
use turbo_screens::{Icon, Tab, Tabs, Window, Words, say};
use turbomusic_pages::settings::{self, Deed, Home, State, Update};

struct Try { painter: Painter, state: State }

impl Page for Try {
    fn palette(&self) -> &Palette { &self.painter.k.p }
    fn draw(&mut self, ui: &mut egui::Ui) -> Glass {
        let tab = |id: &str, label: &str, icon| Tab { id: id.into(), label: label.into(), icon, count: String::new() };
        let window = Window { key: "settings".into(), depth: 0, tab: "settings".into(), tabs: Tabs::new(vec![tab("home", "Home", Icon::House), tab("library", "Library", Icon::Library), tab("songs", "Tracks", Icon::Music)], Icon::Settings, &Words::of("TurboMusic")), screen: settings::page(&self.state), running: Vec::new(), again: None };
        let (glass, sent) = self.painter.draw(ui, &window);
        if !sent.is_empty() { ui.ctx().request_repaint(); }
        for s in sent {
            let Some(deed) = settings::heard(&s.act, &s.value, &s.fields) else { if s.act == "tab" { self.painter.say(say("Only Settings is here to try", None)); } continue };
            match deed {
                Deed::Disconnect => self.state.home = None,
                Deed::Connect(code) => { self.state.bad_code = !code.starts_with("CUR1-"); if !self.state.bad_code { self.state.home = Some(made_up_home()); } }
                Deed::Colour(c) => { self.state.colour = c.clone(); self.painter.k = Kit::new(&c); self.painter.k.dress(ui.ctx()); }
                Deed::Zoom(by) => { self.state.zoom = ((self.state.zoom * 10.0).round() + by as f32).clamp(5.0, 25.0) / 10.0; ui.ctx().set_zoom_factor(self.state.zoom); }
                Deed::Motion(m) => self.state.motion = m,
                Deed::Copy => { ui.ctx().copy_text(self.state.times.join("\n")); self.state.copied = true; }
                Deed::Update => self.painter.say(say("In the app this looks for a newer version", None)),
                Deed::Web => self.painter.say(say("In the app this opens the web app", None)),
                Deed::Dock => self.painter.say(say("In the app this opens the dock's pages", None)),
                Deed::ReadAgain => self.painter.say(say("In the app this reads the library again", None)),
                Deed::Feedback(on) => if let Some(f) = &mut self.state.feedback { f.on = on },
                Deed::Repo(r) => if let Some(f) = &mut self.state.feedback { f.repo = r },
                Deed::Token(t) => if let Some(f) = &mut self.state.feedback { f.token |= !t.is_empty() },
                Deed::ForgetToken => if let Some(f) = &mut self.state.feedback { f.token = false },
            }
        }
        glass
    }
}

fn made_up_home() -> Home { Home { host: "music.example".into(), say: "500 albums, 5,000 songs".into() } }

fn make(ctx: &Context) -> Try {
    let colours = Palette::all().iter().filter(|p| p.1.dark).map(|(id, p)| (id.clone(), format!("#{:02x}{:02x}{:02x}", p.accent.r(), p.accent.g(), p.accent.b()))).collect();
    let state = State { home: Some(made_up_home()), colours, colour: "purple".into(), zoom: 1.0, motion: "desktop".into(), dock: true, version: "TurboMusic, a try-out".into(), update: Update { say: "This is the newest".into(), failed: false, press: Some(("Look for updates".into(), false)) }, times: vec!["TurboMusic".into(), "These times are made up".into(), "Library read in 120 ms".into()], can_read_again: true, ..State::default() };
    Try { painter: Painter::new(ctx, "purple", Kitchen::new(Words::of("TurboMusic"))), state }
}

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let word = |w: &str| args.iter().position(|a| a == w).and_then(|i| args.get(i + 1)).cloned();
        if let Some(file) = word("--shot") {
            let size = word("--size").and_then(|s| s.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))).unwrap_or([1133.0, 717.0]);
            let mut s = turbo_egui::shot::Shot::new(size, word("--scale").and_then(|s| s.parse().ok()).unwrap_or(1.2), make);
            s.run(1.0);
            s.steps(&word("--steps").unwrap_or_default());
            s.png(&file);
            return;
        }
    }
    turbo_egui::window::run("TurboMusic: Settings", make);
}
