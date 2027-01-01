//! What the engine's painter needs from this window to draw the shared pages (`turbomusic-pages`): the app's drawings, its covers, and room for its own bar.

use crate::{covers::Covers, icons as ic};
use egui::{Context, TextureId, load::SizedTexture, vec2};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use turbo_egui_paint::Kitchen;
use turbo_screens::{Icon, Words};
use turbomusic_client::menus;

/// The covers the painter asked for in the last picture, and those of them that are here.
#[derive(Default, Clone)]
pub struct Photos { wanted: Rc<RefCell<Vec<String>>>, here: Rc<RefCell<HashMap<String, TextureId>>> }
impl Photos {
    /// Before the painter draws.
    pub fn ready(&self, covers: &mut Covers, now: f64) {
        let mut here = self.here.borrow_mut();
        here.clear();
        for url in self.wanted.borrow_mut().drain(..) { if let Some(t) = picture(covers, &url, now) { here.insert(url, t); } }
    }
    /// After it has drawn: what it wanted for the first time is asked for.
    pub fn ask(&self, ctx: &Context, covers: &mut Covers, now: f64) {
        for url in self.wanted.borrow().iter() { if !self.here.borrow().contains_key(url) && picture(covers, url, now).is_some() { ctx.request_repaint(); } }
    }
}

/// The address of a large cover: its own name is that of the small one.
pub fn large(cover: &str) -> String { format!("{cover}{LARGE}") }
const LARGE: &str = "@large";
fn picture(covers: &mut Covers, url: &str, now: f64) -> Option<TextureId> {
    let (id, side) = url.strip_suffix(LARGE).map_or((url, crate::covers::SMALL), |id| (id, 640));
    // the small one stands in until the large one is here
    covers.get(id, side, now).or_else(|| (side > crate::covers::SMALL).then(|| covers.get(id, crate::covers::SMALL, now)).flatten()).map(|c| c.0)
}
/// `under`: how much of the top of a page lies behind the window's bar.
pub fn kitchen(photos: &Photos, under: f32) -> Kitchen {
    let p = photos.clone();
    Kitchen {
        icon: drawing,
        photo: Box::new(move |_, url| { p.wanted.borrow_mut().push(url.to_owned()); p.here.borrow().get(url).map(|t| SizedTexture::new(*t, vec2(1.0, 1.0))) }),
        own: Box::new(move |_, _, _| under),
        ..Kitchen::new(Words::of("TurboMusic"))
    }
}
/// The painter's name for a drawing is Lucide's, written like `listEnd`.
fn drawing(name: &str) -> Option<&'static str> {
    menus::Icon::ALL.iter().find(|i| { let n = i.name(); n[..1].eq_ignore_ascii_case(&name[..1.min(name.len())]) && name.get(1..) == n.get(1..) }).map(|i| ic::of(*i))
}
/// The shared pages' name for a drawing of this app.
pub fn icon(drawn: &str) -> Option<Icon> {
    use menus::Icon as M;
    Some(match *menus::Icon::ALL.iter().find(|i| ic::of(**i) == drawn)? {
        M::House => Icon::House, M::Library => Icon::Library, M::Disc3 => Icon::Disc3, M::Disc => Icon::Disc, M::User => Icon::User, M::Music => Icon::Music, M::Clock => Icon::Clock, M::ListMusic => Icon::ListMusic, M::ListOrdered => Icon::ListOrdered, M::Settings => Icon::Settings,
        M::Play => Icon::Play, M::Shuffle => Icon::Shuffle, M::ListEnd => Icon::ListEnd, M::ListStart => Icon::ListStart, M::ArrowDownToLine => Icon::ArrowDownToLine, M::Trash2 => Icon::Trash2, M::ThumbsUp => Icon::ThumbsUp, M::ThumbsDown => Icon::ThumbsDown,
        M::Plus => Icon::Plus, M::Minus => Icon::Minus, M::Info => Icon::Info, M::ExternalLink => Icon::ExternalLink, M::X => Icon::X, M::Timer => Icon::Timer, M::Brain => Icon::Brain, M::RefreshCw => Icon::RefreshCw, M::Pause => Icon::Pause, M::SkipBack => Icon::SkipBack, M::SkipForward => Icon::SkipForward, M::MicVocal => Icon::MicVocal, M::Volume2 => Icon::Volume2, M::ChartColumn => Icon::ChartColumn,
        // only the devices menu draws these, and the shared painter has no drawing of them
        M::Cast | M::Copy | M::Smartphone => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test] fn every_drawing_has_a_name_both_ways() {
        use turbomusic_client::menus::Icon as M;
        // no shared page shows these
        for i in M::ALL.iter().filter(|i| !matches!(i, M::Cast | M::Copy | M::Smartphone)) {
            let name = serde_json::to_value(super::icon(crate::icons::of(*i)).expect("named")).unwrap();
            assert!(super::drawing(name.as_str().unwrap()).is_some(), "{name}");
        }
    }
}
