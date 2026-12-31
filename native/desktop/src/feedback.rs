//! The feedback toolbar (the engine's `feedback-toolbar`, a featured plugin and no part of the app's own features): the owner draws on the
//! app and sends it to a private repository. It is only there while its switch in Settings is on.
use crate::app::{App, folder};
use crate::kit::Kit;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use turbo_feedback::Feedback;

#[derive(Default)]
pub struct Toolbar { fb: Option<Box<Feedback>>, sending: Option<Receiver<Result<(), String>>>, logged: bool }

impl Toolbar {
    pub fn draw(&mut self, ctx: &egui::Context, k: &Kit, app: &mut App, page: &str) {
        if !app.set.feedback { self.fb = None; self.sending = None; self.logged = false; return; }
        let keep = app.keep;
        let fb = self.fb.get_or_insert_with(|| Box::new(Feedback::new("TurboMusic", keep.then(|| folder("XDG_CONFIG_HOME", ".config").join("feedback.json")))));
        // how long things took goes along; it names no server and nothing from the library
        if app.ready && !std::mem::replace(&mut self.logged, true) { for line in turbomusic_client::times::lines(&format!("{} {}", crate::TITLE, crate::VERSION)) { fb.log(&line); } }
        if let Some(r) = &self.sending {
            match r.try_recv() {
                Ok(how) => { fb.sent(how); self.sending = None; ctx.request_repaint(); }
                Err(TryRecvError::Disconnected) => { fb.sent(Err("Sending stopped".into())); self.sending = None; }
                Err(TryRecvError::Empty) => {}
            }
        }
        fb.draw(ctx, k, page);
        // thrown away with the toolbar's own button: its switch goes off with it
        if fb.closed() { app.set.feedback = false; (self.fb, self.sending, self.logged) = (None, None, false); ctx.request_repaint(); return; }
        if let Some(out) = fb.take_outbox() {
            let (tell, hear) = channel();
            let (repo, token, ctx) = (app.set.feedback_repo.clone(), app.set.feedback_token.clone(), ctx.clone());
            std::thread::spawn(move || {
                let how = if token.is_empty() { Err("No token yet: put one in under Settings".into()) } else { out.send(&repo, &token) };
                let _ = tell.send(how);
                ctx.request_repaint();
            });
            self.sending = Some(hear);
        }
    }
    pub fn wants_shot(&mut self) -> bool { self.fb.as_mut().is_some_and(|f| f.wants_shot()) }
    pub fn shot(&mut self, rgba: Vec<u8>, size: [u32; 2]) { if let Some(f) = &mut self.fb { f.shot(rgba, size) } }
}
