//! What is on the screen: the pages (albums, one album, songs, the queue, the settings), the player bar and the dock, and the sheet for the sound.
//! Only one thing lies over the page at a time: whatever opens closes what it would cover (`clear`).
//! The full-screen player is in full.rs.
//! The page is in egui's Background order, everything on glass in Middle, a menu in Foreground (see glass.rs).

#[path = "full.rs"]
mod full;

use turbo_egui_paint::{Painter, Sent};
use turbo_screens::Window;
use turbomusic_pages::{album, settings, songs};
use crate::shared::{self, Photos};
use crate::app::{App, Part, clock, day};
use crate::dock::{self, Dock, Tab};
use turbomusic_client::sound;
use crate::goo::{Goo, Side};
use crate::icons as ic;
use crate::kit::{self, Glass, GooShape, Kit, Palette, Spring, blend, see, white};
use crate::player::Heard;
use crate::wheel::Wheel;
use egui::{Align2, Color32, Context, CornerRadius, Id, Order, Pos2, Rect, Response, ScrollArea, Sense, Ui, UiBuilder, Vec2, pos2, vec2};
use std::sync::Arc;
use turbomusic_client::net::Server;
use turbomusic_client::home::Section;
use turbomusic_client::menus::{self, Asked, Deed, Icon, Marks, MenuItem, Part as Piece, Shape};
use turbomusic_client::parity::DESKTOP;
use turbomusic_client::places::{self as chosen, place};
use turbomusic_client::{pages, times};
use turbomusic_core::queue::Source;

#[derive(Clone)]
pub enum Act { Open(String), Album(String, bool), Song(Arc<Vec<String>>, String, Source), /** the web app, at this page */ Web(String), /** the songs, what they come from, and whether at the front */ Queue(Vec<String>, Option<String>, bool, /** mixed first */ bool), /** the switch in a list's menu */ Shuffle, Thumb(String, bool), Remember(String, i32), Order(&'static str, /** whether it starts with the highest */ bool), Flip(bool), Preset(usize), Drop(Part, usize), /** a song, from there on, */ Resume(String, f64), /** what to do with another device */ Device(Deed, String) }
/// What a line of a menu is besides a plain one. The switch and the counter leave the menu open, and it is asked for again after them.
#[derive(Clone)]
enum Look { Row, Switch(Arc<Topic>), Counter(Arc<Topic>, i64), Group(Vec<Item>) }
#[derive(Clone)]
pub struct Item { label: String, icon: Option<&'static str>, on: bool, act: Act, look: Look }
impl Item { fn again(&self) -> Option<Arc<Topic>> { match &self.look { Look::Switch(t) | Look::Counter(t, _) => Some(t.clone()), _ => None } } }
fn item(label: &str, icon: &'static str, act: Act) -> Item { Item { label: label.into(), icon: Some(icon), on: false, act, look: Look::Row } }
fn choice(label: &str, on: bool, act: Act) -> Item { Item { label: label.into(), icon: None, on, act, look: Look::Row } }
/// What a menu is about, kept while it is open.
#[derive(Clone)]
pub struct Topic { kind: String, id: String, page: (String, String), marks: Marks, queued: bool, buttons: bool, from: Option<(Arc<Vec<String>>, Source)>, at: Option<(Part, usize)> }
/// The core's menu of a thing. `from`: the list a song stands in, which plays on from there; `at`: its place in the queue.
fn menu_of(app: &App, q: Asked, from: Option<(&Arc<Vec<String>>, &Source)>, at: Option<(Part, usize)>) -> Vec<Item> {
    Arc::new(Topic { kind: q.kind.into(), id: q.id.into(), page: (q.page.0.into(), q.page.1.into()), marks: q.marks, queued: q.queued, buttons: q.buttons, from: from.map(|(l, s)| (l.clone(), s.clone())), at }).items(app)
}
impl Topic {
    fn ids(&self, app: &App) -> Vec<String> { (self.kind == "album").then(|| app.lib.album(&self.id)).flatten().map_or_else(|| vec![self.id.clone()], |a| a.track_ids.clone()) }
    fn items(self: &Arc<Self>, app: &App) -> Vec<Item> {
        let song = self.kind == "song";
        let plays = if song { app.can_play(&self.id) } else { self.ids(app).iter().any(|i| app.can_play(i)) };
        let q = Asked { kind: &self.kind, id: &self.id, page: (&self.page.0, &self.page.1), marks: self.marks, queued: self.queued, buttons: self.buttons, plays, shuffled: app.set.shuffle, memories: if song { app.memories(&self.id) } else { 0 }, ..Default::default() };
        menus::menu(&app.lib, q, &DESKTOP).into_iter().filter_map(|m| self.item(app, m)).collect()
    }
    fn item(self: &Arc<Self>, app: &App, m: MenuItem) -> Option<Item> {
        let (lib, id) = (&app.lib, self.id.clone());
        let album = (self.kind == "album").then(|| lib.album(&id)).flatten();
        let queue = |first| Act::Queue(self.ids(app), album.map(|a| format!("Album: {}", a.title)), first, album.is_some() && app.set.shuffle);
        let act = match m.act.act {
            Deed::Play if album.is_some() => Act::Album(id, app.set.shuffle),
            Deed::Play => match &self.from { Some((list, source)) => Act::Song(list.clone(), id, source.clone()), None => Act::Song(Arc::new(vec![id.clone()]), id.clone(), pages::source_of(lib, "song", &id, None)) },
            Deed::Shuffle => Act::Shuffle,
            Deed::PlayLast => queue(false), Deed::PlayNext => queue(true),
            Deed::ThumbUp => Act::Thumb(id, true), Deed::ThumbDown => Act::Thumb(id, false),
            Deed::Remember => Act::Remember(id, 1), Deed::Forget => Act::Remember(id, -1),
            // albums are the only things with a page here so far, and the core offers no others
            Deed::Go => Act::Open(m.act.of["id"].as_str()?.to_owned()),
            Deed::Web => { app.set.server.as_ref()?; Act::Web(m.act.of["path"].as_str()?.to_owned()) }
            Deed::Unqueue => { let (p, i) = self.at?; Act::Drop(p, i) }
            Deed::Resume => Act::Resume(id, m.act.of["at"].as_f64().unwrap_or(0.0)),
            // not here yet: parity.rs says so
            Deed::Keep | Deed::Drop | Deed::Info | Deed::Timing => return None,
            // only ever pressed on Home
            Deed::Vote | Deed::Another | Deed::Listen => return None,
            // only in the menu of devices, which is made from the client's own description
            Deed::PlayHere | Deed::SendThere | Deed::PlayBoth | Deed::Control | Deed::Disconnect | Deed::PauseThere => return None,
            // the player's own
            Deed::Previous | Deed::Toggle | Deed::Next | Deed::Seek | Deed::Volume | Deed::Face => return None,
        };
        let look = match m.shape {
            None => Look::Row,
            Some(Shape::Switch) => Look::Switch(self.clone()),
            Some(Shape::Counter) => Look::Counter(self.clone(), m.count),
            Some(Shape::Group) => Look::Group(m.under.into_iter().filter_map(|u| self.item(app, u)).collect()),
        };
        Some(Item { label: m.label, icon: Some(ic::of(m.icon)), on: m.on, act, look })
    }
}

/// The menu of the other devices, from the client's description of them.
fn devices_of(app: &App) -> Vec<Item> {
    use turbomusic_client::{connect, player::Key};
    let d = connect::devices(&app.lib, &app.connect);
    let line = |k: &Key| item(&k.label, ic::of(k.icon), Act::Device(k.act.act, k.act.of["device"].as_str().unwrap_or("").to_owned()));
    // the controlled one has its keys at the top, not in a group as well
    let mut items: Vec<Item> = d.pause.iter().chain(&d.here).map(line).collect();
    items.extend(d.rows.iter().filter(|r| !r.remote).map(|r| Item { label: r.name.clone(), icon: Some(ic::of(if r.playing { Icon::Volume2 } else { Icon::Smartphone })), on: false, act: Act::Device(Deed::Control, r.id.clone()), look: Look::Group(r.keys.iter().map(line).collect()) }));
    items
}

/// What the lines of a menu were asked for in this picture.
#[derive(Default)]
struct Told { act: Option<(Act, Option<Arc<Topic>>)>, /** the line under the pointer */ over: Option<usize>, /** a group to open now, and whether from the keyboard */ open: Option<(usize, bool)>, /** back to the line it came from */ back: bool }

struct Menu { goo: Goo, /** a group that is open beside its line */ side: Option<Side>, /** the line under the pointer, and since when */ over: (Option<usize>, f64), /** the first line of the side menu takes the keyboard */ into: bool, worn: Id, face: Option<&'static str>, title: String, items: Vec<Item>, back: Option<Id>, fresh: bool }
/// what asked for a menu; it opens once everything is drawn
struct Ask { from: Rect, worn: Id, face: Option<&'static str>, glass: bool, title: String, items: Vec<Item>, keyboard: bool, /** asked for on the sheet, which then stays */ sheet: bool }
#[derive(Clone, Copy, PartialEq)]
pub enum Sheet { Sound, Queue, Dock }

const WIDE: f32 = 236.0;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page { Home, Albums, Songs, Queue, Settings }
/// The lists of the library that are here, as the switch at the top shows them; their names are the core's.
const SUBS: [(Page, &str); 2] = [(Page::Albums, "albums"), (Page::Songs, "songs")];
fn places(set: &[String]) -> Vec<&'static str> { turbomusic_client::places::dock(set, &DESKTOP) }

const ROW: f32 = 44.0;
const BAR: f32 = 80.0;
/// where a page starts and what it leaves free at its end
const HEAD: f32 = 24.0 + TOP + 18.0;
const EDGE: f32 = 12.0;
/// the block of thumbs, rating and memories
const BLOCK: f32 = 131.0;
/// how far the volume's slider comes out
const OUT: f32 = 136.0;
const TOP: f32 = 50.0;
/// Home: the card of the song that was left, wide and narrow; a heading with what is under it; a song; how far a row's light goes past its column; the picture of a note
const HERO: f32 = 296.0;
/// the question without its two covers, and how large those are beside each other
const DUEL_REST: f32 = HEADING + 46.0 + 10.0 + 44.0 + 8.0 + 44.0;
const DUEL_PIC: f32 = 179.0;
const HERO_LOW: f32 = 210.0;
const HEADING: f32 = 42.0;
const LINE: f32 = 56.0;
const SPILL: f32 = 8.0;
const PIC_NOTE: f32 = 64.0;
/// The songs a section plays, and what they are called in the queue.
fn list_of(app: &App, s: &Section) -> Option<(Vec<String>, Source)> { let of = &s.act.as_ref()?.of; Some((of["ids"].as_array()?.iter().filter_map(|i| i.as_str().map(str::to_owned)).collect(), pages::source_of(&app.lib, "list", "", of["name"].as_str()))) }

pub struct View {
    k: Kit, dressed: String, pub palettes: Vec<(String, Palette)>,
    words: String, album: Option<String>, since: f64, list: (Vec<String>, Arc<Vec<String>>), made_for: (u64, String, String, bool), of: u64, fresh_page: bool,
    pub toolbar: crate::feedback::Toolbar, pub page: Page, /** draws the shared pages inside this window */ painter: Painter, /** the covers it shows */ photos: Photos, /** the page of songs, or of one album, as it was last described */ listed: Listed, /** how often Settings was opened afresh: a new visit starts at the top */ visits: u64, dock: Dock, /** where the open album was opened from */ from: Page, songs: Arc<Vec<String>>, songs_for: (u64, String, String, bool), fresh_songs: bool, fresh_queue: bool, fresh_settings: bool, fresh_home: bool, /** the note on Home shows all of its text */ note_open: bool, /** how far down Home is, and how high its card was */ home_at: (f32, f32), /** the card for going on, as it was last */ card: Option<Section>, /** nothing plays */ quiet: bool, /** the two songs that are asked about, those before them, and when they changed */ duel: (Vec<serde_json::Value>, Vec<serde_json::Value>, f64), /** Home was waiting for what it shows */ held: bool, /** what Home shows, and what it was worked out for */ home: (Option<(u64, u64, u64, Option<String>, bool, u64)>, Arc<Vec<Section>>), full: full::Full,
    /// how the grid lay last: how far down, the first album seen, how many in a row, how high a row; and that album when the list changed under it
    lay: (f32, usize, usize, f32), hold: Option<String>, pub wheel: Wheel, down: bool, noted: (bool, bool), copied: f64,
    menu: Option<Menu>, ask: Option<Ask>, sheet: Option<Sheet>, /** the sound window asked for Settings */ shaping: bool, /** all ten bands are shown there */ all_bands: bool, code_error: bool,
    scrub: Option<(f32, f64)>, drag: Option<Drag>, drags: u64,
    /// what the sheet shows, also while it goes; the page of the dock it was opened from; how far the player bar has come; lineups that are folded
    shown: Sheet, on_sheet: bool, via: &'static str, up: f32, folded: std::collections::HashSet<String>, mover: Option<Drag>,
}
/// A shared page with songs on it: its rows, and the description made of them. Thousands of rows are not worked out again for every picture.
#[derive(Default)]
struct Listed { of: (u64, u64, String, String, bool, u64), on: (Option<String>, bool, Option<String>, bool), songs: songs::State, album: album::State, at: std::collections::HashMap<String, usize>, window: Option<Window>, /** the row whose menu was asked for */ asked: Option<String> }
/// The list a shared page plays from, and the album it is the page of.
struct Listing { ids: Arc<Vec<String>>, source: Source, album: String }
/// A song as the shared pages show it. `under`: what stands under its title.
fn shared_song(app: &App, t: &turbomusic_core::library::Track, under: String) -> songs::Song {
    let badge = pages::badge(t);
    let word = |f: &str| badge[f].as_str().unwrap_or("").to_owned();
    // what was pressed here counts at once
    let count = match (word("count"), app.mark(&t.id).thumbs) { (c, 0) => c, (c, _) if c == "1k+" => c, (c, more) => Some(c.parse::<i32>().unwrap_or(0) + more).filter(|n| *n > 0).map_or(String::new(), |n| n.to_string()) };
    songs::Song { id: t.id.clone(), title: t.title.clone(), under, cover: t.cover.clone().unwrap_or_default(), has: app.can_play(&t.id), playing: None, rating: word("text"), count, band: word("band"), menu: Vec::new() }
}
/// A menu as the shared pages have it.
fn entries(items: &[Item]) -> Vec<songs::Entry> {
    items.iter().map(|i| {
        let kind = match &i.look { Look::Row => songs::Kind::Plain, Look::Switch(_) => songs::Kind::Switch(i.on), Look::Counter(_, n) => songs::Kind::Counter(*n), Look::Group(under) => songs::Kind::Group(entries(under)) };
        songs::Entry { label: i.label.clone(), icon: i.icon.and_then(shared::icon), apart: false, kind }
    }).collect()
}
/// what a tile shows
struct Thing<'a> { kind: &'a str, id: &'a str, title: &'a str, sub: &'a str, cover: Option<&'a str>, badge: Option<serde_json::Value>, average: bool }
impl Thing<'_> {
    /// As the core tells it, so that a tile says the same wherever it stands.
    fn of(row: &serde_json::Value) -> Thing<'_> {
        let word = |f: &str| row[f].as_str().unwrap_or("");
        Thing { kind: word("kind"), id: word("id"), title: word("title"), sub: word("sub"), cover: row["cover"].as_str(), badge: Some(row["badge"].clone()).filter(|b| b.is_object()), average: row["average"] == true }
    }
}
struct Drag { from: usize, grab: f32, y: f32 }
/// How the queue is laid out: in a column of the page, in a half of the player or on the small sheet, which leaves out the names in its headings.
struct Lay { r: Rect, head: f32, foot: f32, wide: f32, name: f32, cards: bool, small: bool }

/// The lines of a menu. `left`, `y`: where they start at rest; `ride`: how far the glass has still to go; `shown`: the line whose group is open; `come`: how far each line has come in.
#[allow(clippy::too_many_arguments)]
fn rows(ui: &mut Ui, k: &Kit, items: &[Item], name: &'static str, left: f32, y: f32, ride: Vec2, clip: Rect, first: bool, shown: Option<usize>, come: impl Fn(usize) -> f32) -> Told {
    let mut told = Told::default();
    let round = k.l.menu - 7.0;
    for (i, it) in items.iter().enumerate() {
        let g = come(i);
        let r = Rect::from_min_size(pos2(left + 7.0, y + i as f32 * ROW), vec2(WIDE - 14.0, ROW));
        if ui.rect_contains_pointer(r) { told.over = Some(i); }
        part(ui, r, (name, i), |ui| {
            ui.set_clip_rect(clip);
            ui.multiply_opacity(g);
            let rest = r.translate(ride + vec2(0.0, (1.0 - g) * 6.0));
            let ink = |ui: &Ui, r: Rect, end: f32| {
                let mut x = r.left() + 12.0;
                if let Some(i) = it.icon { ic::draw(ui.painter(), i, Rect::from_center_size(pos2(x + 9.0, r.center().y), Vec2::splat(18.0)), k.p.fg); x += 28.0; }
                kit::text(ui.painter(), pos2(x, r.center().y), Align2::LEFT_CENTER, &it.label, 15.0, 450.0, k.p.fg, r.right() - end - x);
            };
            if let Look::Counter(topic, n) = &it.look {
                let Act::Remember(id, _) = &it.act else { return };
                ink(ui, rest, 112.0);
                let at = |x: f32| pos2(rest.right() - x, rest.center().y);
                let less = ui.add_enabled_ui(*n > 0, |ui| { if *n < 1 { ui.multiply_opacity(0.4); } kit::key(ui, k, at(88.0), 34.0, ic::MINUS, "Remove a memory", false, true) }).inner;
                kit::text(ui.painter(), at(54.0), Align2::CENTER_CENTER, &n.to_string(), 15.0, 600.0, k.p.fg, 34.0);
                let more = kit::key(ui, k, at(20.0), 34.0, ic::PLUS, "Add a memory", false, true);
                if first && i == 0 { more.request_focus(); }
                if more.clicked() { told.act = Some((Act::Remember(id.clone(), 1), Some(topic.clone()))); }
                if less.clicked() { told.act = Some((Act::Remember(id.clone(), -1), Some(topic.clone()))); }
                return;
            }
            let state = matches!(it.look, Look::Switch(_)).then_some(it.on).or(it.icon.is_none().then_some(it.on));
            let q = kit::named(ui, r, Id::unique((name, i)), &it.label, state, Sense::click());
            if first && i == 0 { q.request_focus(); }
            let group = matches!(it.look, Look::Group(_));
            let s = kit::squeeze(ui, &q, 0.97);
            let r = Rect::from_center_size(rest.center(), rest.size() * s);
            if it.on && it.icon.is_none() { kit::fill(ui.painter(), r, round, see(k.p.accent, 0.22)); }
            let held = kit::ease(ui.ctx(), q.id.with("group"), shown == Some(i), 0.10, 0.18);
            if held > 0.0 { kit::fill(ui.painter(), r, round, white(0.055 * held)); }
            kit::glow(ui, k, &q, r, round);
            ink(ui, r, if matches!(it.look, Look::Switch(_)) { 62.0 } else { 36.0 });
            let end = pos2(r.right() - 20.0, r.center().y);
            match &it.look {
                Look::Switch(_) => {
                    let on = kit::ease(ui.ctx(), q.id.with("on"), it.on, 0.16, 0.16);
                    let t = Rect::from_center_size(pos2(r.right() - 31.0, r.center().y), vec2(38.0, 22.0));
                    kit::fill(ui.painter(), t, 11.0, blend(blend(k.p.surface, k.p.fg, 0.24), k.p.accent, on));
                    kit::fill(ui.painter(), Rect::from_center_size(pos2(t.left() + 11.0 + 16.0 * on, t.center().y), Vec2::splat(16.0)), 8.0, blend(k.p.fg, k.p.accent_ink, on));
                }
                Look::Group(_) => ic::draw(ui.painter(), ic::BESIDE, Rect::from_center_size(end, Vec2::splat(16.0)), k.p.muted),
                _ => if it.on { ic::draw(ui.painter(), ic::CHECK, Rect::from_center_size(end, Vec2::splat(17.0)), k.p.accent); }
            }
            kit::ring(ui, k, &q, r.shrink(3.0), round - 3.0);
            if q.has_focus() {
                use egui::{Key, Modifiers};
                // left and right go in and out of a group, not on to whatever lies there
                ui.memory_mut(|m| m.set_focus_lock_filter(q.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
                if group && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) { told.open = Some((i, true)); }
                if name == "side row" && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) { told.back = true; }
            }
            if q.clicked() {
                // a finger cannot rest on a line: for it a press opens the group, for a mouse and the keyboard it does the first thing in it
                // a device's line has no deed of its own: a click shows what there is to do
                if group && (matches!(it.act, Act::Device(..)) || ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Touch { .. })))) { told.open = Some((i, false)); } else { told.act = Some((it.act.clone(), it.again())); }
            }
        });
    }
    told
}

fn dim(ctx: &Context) -> f32 { ctx.data(|d| d.get_temp(Id::unique("dim"))).unwrap_or(1.0) }
fn layer<R>(ctx: &Context, id: &str, order: Order, r: Rect, f: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Area::new(Id::unique(id)).order(order).fixed_pos(r.min).constrain(false).fade_in(false).show(ctx, |ui| {
        ui.set_clip_rect(ctx.content_rect());
        ui.allocate_rect(r, Sense::click_and_drag());
        // what goes away while the full-screen player comes
        ui.multiply_opacity(dim(ctx));
        f(ui)
    }).inner
}
/// a part of the page on its own, for what fades or is cut off
fn part<R>(ui: &mut Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug, f: impl FnOnce(&mut Ui) -> R) -> R { ui.scope_builder(UiBuilder::new().max_rect(r).id_salt(id), f).inner }
/// how far a spring (damping .7, stiffness 420) that started `t` seconds ago has come
/// A key as the core describes it, without a ground of its own.
fn told_key(ui: &Ui, k: &Kit, at: Pos2, size: f32, key: &turbomusic_client::player::Key) -> Response { kit::key(ui, k, at, size, ic::of(key.icon), &key.label, key.on, true) }
fn came(t: f32) -> f32 { if t <= 0.0 { return 0.0; } let (z, w) = (0.7f32, 420f32.sqrt()); let d = w * (1.0 - z * z).sqrt(); 1.0 - (-z * w * t).exp() * ((d * t).cos() + z * w / d * (d * t).sin()) }
fn plural(n: usize) -> String { if n == 1 { "1 song".into() } else { format!("{n} songs") } }

impl View {
    pub fn new(ctx: &Context, app: &App) -> View {
        kit::fonts(ctx);
        let k = Kit::new(&app.set.palette);
        k.dress(ctx);
        ctx.set_zoom_factor(app.set.zoom);
        let photos = Photos::default();
        View { toolbar: Default::default(), painter: Painter::inside(Kit::new(&app.set.palette), shared::kitchen(&photos, HEAD - 10.0)), photos, listed: Listed::default(), visits: 0, k, note_open: false, home_at: (0.0, 0.0), card: None, quiet: true, duel: (Vec::new(), Vec::new(), -9.0), dressed: app.set.palette.clone(), palettes: Palette::all().into_iter().filter(|p| p.1.dark).collect(), words: String::new(), album: None, since: 0.0, list: Default::default(), made_for: (u64::MAX, String::new(), String::new(), false), of: 0, fresh_page: true, page: if places(&app.set.dock).first() == Some(&"home") { Page::Home } else { Page::Albums }, dock: Dock::default(), from: Page::Albums, songs: Default::default(), songs_for: (u64::MAX, String::new(), String::new(), false), fresh_songs: true, fresh_queue: true, fresh_settings: true, fresh_home: true, held: true, home: Default::default(), full: Default::default(), lay: (0.0, 0, 1, 1.0), hold: None, wheel: Wheel::default(), down: true, noted: (false, false), copied: -9.0, menu: None, ask: None, sheet: None, shaping: false, all_bands: false, code_error: false, scrub: None, drag: None, drags: 0, shown: Sheet::Sound, on_sheet: false, via: "library", up: 0.0, folded: Default::default(), mover: None }
    }
    /// what is open, for tries by script
    pub fn open(&self) -> String { format!("page {:?}{}, open: {}", self.page, if self.album.is_some() && self.page == Page::Albums { " (one album)" } else { "" }, [(self.sheet == Some(Sheet::Sound), "sound"), (self.sheet == Some(Sheet::Queue), "queue"), (self.sheet == Some(Sheet::Dock), "pages"), (self.menu.as_ref().is_some_and(|m| !m.goo.closing()), "menu"), (self.full.open, "player")].iter().filter(|x| x.0).map(|x| x.1).collect::<Vec<_>>().join(" + ")) }
    /// what the player bar and the dock take at the foot of the window
    fn low(&self) -> f32 { EDGE + dock::HIGH + (8.0 + BAR) * self.up }
    fn foot(&self) -> f32 { self.low() + EDGE + 8.0 }
    pub fn palette(&self) -> &Palette { &self.k.p }

    pub fn draw(&mut self, ui: &mut Ui, app: &mut App) -> Glass {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        if app.set.palette != self.dressed { self.k = Kit::new(&app.set.palette); self.k.dress(&ctx); self.painter.k = Kit::new(&app.set.palette); self.dressed = app.set.palette.clone(); }
        app.set.zoom = ctx.zoom_factor();
        kit::CALM.store(match app.set.motion.as_str() { "less" => true, "full" => false, _ => crate::calm::STILL.load(std::sync::atomic::Ordering::Relaxed) }, std::sync::atomic::Ordering::Relaxed);
        let heard = app.tick(now);
        // the wheel's way in this picture; egui hands it to whatever lies under the pointer
        let by = if ctx.current_pass_index() == 0 { let (dt, scale) = ctx.input(|i| (i.stable_dt, i.pixels_per_point)); self.wheel.step(dt.min(0.05), scale) } else { 0.0 };
        if by != 0.0 { ctx.input_mut(|i| i.smooth_scroll_delta.y += by); }
        if self.wheel.busy() { ctx.request_repaint(); }
        app.covers.turn(&ctx, self.wheel.busy() || ctx.input(|i| i.smooth_scroll_delta.y != 0.0));
        if self.since == 0.0 { self.since = now; }
        let mut glass = Glass::default();
        let all = ctx.content_rect();
        self.keys(&ctx, app);
        // egui hides an area in the first picture it is ever in; what opens later is shown to it now, empty
        if !self.noted.0 { for (id, order) in [("menu", Order::Foreground), ("full player", Order::Middle), ("a sheet", Order::Middle), ("back", Order::Middle), ("notice", Order::Middle)] { egui::Area::new(Id::unique(id)).order(order).fixed_pos(all.min).constrain(false).interactable(false).show(&ctx, |_| {}); } }

        let made = (app.version, self.words.clone(), app.set.sort.clone(), app.set.down);
        if self.made_for != made {
            // another order or server lets the list come in again; new words, and what is new on the server, change it in place
            let again = self.of != app.which() || self.list.0.is_empty() || (&self.made_for.2, self.made_for.3) != (&made.2, made.3);
            if self.made_for.1 == made.1 { if again { self.since = now; self.fresh_page = true; } else if self.lay.0 > self.lay.3 / 2.0 { self.hold = self.list.0.get(self.lay.1).cloned(); } }
            let (albums, songs) = app.shown(&self.words);
            self.list = (albums, Arc::new(songs));
            (self.made_for, self.of) = (made, app.which());
        }
        if self.album.as_ref().is_some_and(|a| app.lib.album(a).is_none()) { self.album = None; }

        // without a song there is no player bar
        self.up = kit::spring(&ctx, Id::unique("player bar up"), if app.current().is_some() { 1.0 } else { 0.0 }, (0.86, 340.0)).x;
        if app.current().is_none() && matches!(self.sheet, Some(Sheet::Sound | Sheet::Queue)) { self.sheet = None; }

        // the full-screen player over it: 0 closed, 1 open. While it covers everything, the page and its bars are not drawn at all.
        let over = self.full.come(&ctx, app);
        if self.page != Page::Home || over > 0.5 { app.hush(); }
        if over < 1.0 {
            part(ui, all, "page", |ui| {
                if over > 0.0 { ui.disable(); ui.set_opacity(1.0); }
                match (self.page, self.album.clone()) { (Page::Albums, Some(_)) => {} (Page::Albums, None) => self.grid(ui, app, all, now), (Page::Home, _) => self.home_page(ui, app, all, now), (Page::Queue, _) => self.queue_page(ui, app, all), (Page::Settings | Page::Songs, _) => {} }
            });
        }
        // a shared page is drawn into the window itself; a sheet or a question of its own lies over the app's bars, which are then left out
        let covered = over < 1.0 && match self.page { Page::Settings => self.settings_page(ui, app, &mut glass, all, now, over == 0.0), Page::Songs => self.song_page(ui, app, &mut glass, all, now, over == 0.0), Page::Albums => match self.album.clone() { Some(a) => self.album_page(ui, app, &mut glass, all, &a, now, over == 0.0), None => false }, _ => false };
        // after the shared page: a menu of its own takes Escape first
        self.escape(&ctx);
        crate::glass::mark(&ctx, Order::Background);

        if over < 1.0 && !covered {
            // they are gone before the player's own controls come
            glass.dim = (1.0 - over * 2.4).max(0.0);
            ctx.data_mut(|d| d.insert_temp(Id::unique("dim"), glass.dim));
            self.top(&ctx, app, &mut glass, all);
            self.bar(&ctx, app, &mut glass, all, &heard, now);
            self.elsewhere(&ctx, app, &mut glass, all);
            self.docked(&ctx, app, &mut glass, all);
            self.sheets(&ctx, app, &mut glass, all);
            glass.dim = 1.0;
            ctx.data_mut(|d| d.insert_temp(Id::unique("dim"), 1f32));
        }
        if over > 0.0 { self.player(&ctx, app, &mut glass, all, &heard, now, over); }
        self.pill(&ctx, app, &mut glass, all);
        crate::glass::mark(&ctx, Order::Middle);
        self.menus(&ctx, app, &mut glass, all);
        // the feedback toolbar, told which page it is drawn on; before the marks, so its layers are painted with the rest
        let page = if self.full.open { "Now playing" } else { match (self.sheet, self.page) { (Some(Sheet::Sound), _) => "Sound", (Some(Sheet::Queue), _) | (None, Page::Queue) => "Queue", (Some(Sheet::Dock), _) => "The dock's pages", (None, Page::Home) => "Home", (None, Page::Albums) if self.album.is_some() => "Library / Album", (None, Page::Albums) => "Library / Albums", (None, Page::Songs) => "Library / Tracks", (None, Page::Settings) => "Settings" } };
        self.toolbar.draw(&ctx, &self.k, app, page);
        crate::glass::mark(&ctx, Order::Foreground);
        crate::glass::mark(&ctx, Order::Tooltip);

        app.covers.ask();
        if let Some(s) = app.covers.again(now) { ctx.request_repaint_after_secs(s as f32); }
        if !std::mem::replace(&mut self.noted.0, true) { times::note("The window is drawn"); }
        if app.ready && !std::mem::replace(&mut self.noted.1, true) { times::note(format!("The albums are on the screen: {}", times::thousands(self.list.0.len()))); }

        // while a song plays the time goes on; nothing else redraws by itself
        if app.playing() { ctx.request_repaint_after_secs(0.25); }
        if app.notice.is_some() || app.unsaved() { ctx.request_repaint_after_secs(0.8); }
        glass
    }

    fn keys(&mut self, ctx: &Context, app: &mut App) {
        use egui::{Key, Modifiers};
        let typing = ctx.egui_wants_keyboard_input();
        let idle = ctx.memory(|m| m.focused().is_none());
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) { self.clear(ctx); self.full.close(ctx); ctx.memory_mut(|m| m.request_focus(Id::unique("search"))); }
        if idle && !typing && self.menu.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space)) { app.toggle(); }
        if !typing { if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::ArrowRight)) { app.skip(); } if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::ArrowLeft)) { app.back(); } if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) { app.undo(); } }
    }
    fn escape(&mut self, ctx: &Context) {
        if ctx.input_mut(|i| i.key_pressed(egui::Key::Escape)) {
            if let Some(m) = &mut self.menu { m.goo.close(); } else if self.drag.take().is_some() {} else if self.full.open { self.full.close(ctx); } else if self.sheet.is_some() { self.sheet = None; } else if !self.words.is_empty() { self.words.clear(); } else if self.page == Page::Albums && self.album.is_some() { self.leave(ctx); }
        }
    }
    fn leave(&mut self, ctx: &Context) { self.wheel.stop(); self.album = None; self.page = self.from; self.since = ctx.input(|i| i.time); }
    /// Something else opens: what lies over the page goes.
    fn clear(&mut self, ctx: &Context) { self.sheet = None; (self.drag, self.mover) = (None, None); self.ask = None; if let Some(m) = &mut self.menu && !m.goo.closing() { m.goo.close(); ctx.request_repaint(); } }
    /// Which of the dock's places is open.
    fn spot(&self, dock: &[&str]) -> &'static str {
        let own = match self.page { Page::Home => "home", Page::Queue => "queue", Page::Settings => "settings", Page::Songs => "songs", Page::Albums => "albums" };
        if matches!(self.page, Page::Albums | Page::Songs) {
            if (self.via == "library" || self.via == own) && dock.contains(&self.via) { return self.via; }
            if dock.contains(&"library") { return "library"; }
        }
        own
    }
    /// A place of the dock, or the start of it when it is open.
    fn go(&mut self, ctx: &Context, app: &mut App, place: &'static str) {
        let dock = places(&app.set.dock);
        let here = self.spot(&dock) == place;
        let page = match place { "library" if here => self.page, "library" => SUBS.iter().find(|x| x.1 == app.set.sub).map_or(Page::Albums, |x| x.0), "home" => Page::Home, "songs" => Page::Songs, "queue" => Page::Queue, "settings" => Page::Settings, _ => Page::Albums };
        self.via = place;
        self.visit(ctx, page, here);
    }
    fn visit(&mut self, ctx: &Context, p: Page, again: bool) {
        self.wheel.stop();
        self.since = ctx.input(|i| i.time);
        self.clear(ctx);
        if p != self.page || !again { self.page = p; if p == Page::Albums && !again && self.album.is_some() && self.from != Page::Albums { self.album = None; self.from = Page::Albums; } return; }
        match p { Page::Albums if self.album.is_some() => { self.album = None; self.from = Page::Albums; } Page::Albums => self.fresh_page = true, Page::Songs => self.fresh_songs = true, Page::Home => self.fresh_home = true, Page::Queue => self.fresh_queue = true, Page::Settings => self.fresh_settings = true }
    }
    fn open_album(&mut self, ctx: &Context, id: &str) { self.clear(ctx); self.full.close(ctx); if self.page != Page::Albums || self.album.is_none() { self.from = self.page; } self.page = Page::Albums; self.wheel.stop(); self.album = Some(id.into()); self.since = ctx.input(|i| i.time); self.fresh_page = true; }

    fn act(&mut self, ctx: &Context, app: &mut App, a: Act) {
        match a {
            Act::Open(id) => { if self.page == Page::Albums { self.words.clear(); } self.open_album(ctx, &id); }
            Act::Album(id, mixed) => app.play_album(&id, None, mixed),
            Act::Song(list, id, source) => app.play_list(&list, Some(&id), source, false),
            Act::Queue(ids, from, first, mixed) => app.enqueue(&ids, from.as_deref(), first, mixed),
            Act::Device(deed, id) => app.on_device(deed, &id),
            Act::Shuffle => app.set.shuffle = !app.set.shuffle,
            Act::Thumb(id, up) => app.thumb(&id, up),
            Act::Remember(id, by) => app.remember(&id, by),
            Act::Order(o, down) if self.page == Page::Songs => { if app.set.song_sort != o { app.set.song_down = down; } app.set.song_sort = o.into(); }
            Act::Flip(d) if self.page == Page::Songs => app.set.song_down = d,
            Act::Order(o, down) => { if app.set.sort != o { app.set.down = down; } app.set.sort = o.into(); }
            Act::Flip(d) => app.set.down = d,
            Act::Web(at) => app.web(&at),
            Act::Preset(i) => { let mut s = app.set.sound; s.on = true; s.take(sound::PRESETS[i].id); app.sound(s); }
            Act::Drop(p, i) => app.clear(p, i, 1),
            Act::Resume(id, at) => app.resume(&id, at),
        }
    }

    fn cover(&self, ui: &Ui, app: &mut App, id: Option<&str>, r: Rect, round: f32, big: bool) { self.cover_of(ui, app, id, r, round, if big { 640 } else { 256 }); }
    fn cover_of(&self, ui: &Ui, app: &mut App, id: Option<&str>, r: Rect, round: f32, side: u32) {
        let p = ui.painter();
        let now = ui.input(|i| i.time);
        let got = id.and_then(|c| app.covers.get(c, side, now).or_else(|| (side > 256).then(|| app.covers.get(c, 256, now)).flatten()));
        let seen = got.map_or(0.0, |g| (g.1 / 0.18).min(1.0));
        if seen < 1.0 {
            kit::fill(p, r, round, see(self.k.p.raised, 0.8));
            if got.is_none() { ic::draw(p, ic::DISC, Rect::from_center_size(r.center(), Vec2::splat(r.width() * 0.32)), see(self.k.p.muted, 0.6)); } else { ui.ctx().request_repaint(); }
        }
        if let Some((tex, _)) = got { p.add(egui::epaint::RectShape::filled(r, CornerRadius::same(round as u8), white(seen)).with_texture(tex, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)))); }
    }

    /// A right click, or the menu key's stand-in on the keyboard.
    fn context(&mut self, ui: &Ui, q: &Response, title: &str, items: impl FnOnce() -> Vec<Item>) {
        let keyboard = q.has_focus() && ui.input(|i| i.modifiers.shift && i.key_pressed(egui::Key::F10));
        if !q.secondary_clicked() && !keyboard { return; }
        let at = if keyboard { q.rect.center() } else { q.interact_pointer_pos().unwrap_or(q.rect.center()) };
        self.ask = Some(Ask { from: Rect::from_center_size(at, Vec2::splat(14.0)), worn: q.id, face: None, glass: false, title: title.into(), items: items(), keyboard, sheet: self.on_sheet });
    }
    fn from_key(&mut self, q: &Response, face: &'static str, glass: bool, title: &str, items: Vec<Item>) {
        self.ask = Some(Ask { from: Rect::from_center_size(q.rect.center(), q.rect.size()), worn: q.id, face: Some(face), glass, title: title.into(), items, keyboard: q.has_focus(), sheet: false });
    }
    fn worn(&self, id: Id) -> bool { self.menu.as_ref().is_some_and(|m| m.worn == id && m.face.is_some()) }
    /// a key that opens a menu: its face lies on the menu's glass while that hangs on it
    fn menu_key(&self, ui: &Ui, at: Pos2, size: f32, icon: &'static str, label: &str) -> Response {
        let id = ui.scope_id().with(("key", label));
        if self.worn(id) { return kit::press(ui, Rect::from_center_size(at, Vec2::splat(size)), id, label); }
        kit::key(ui, &self.k, at, size, icon, label, false, true)
    }

    // ---- the page

    /// A page with nothing on it says why.
    fn nothing(&self, ui: &Ui, all: Rect, say: &str) {
        let wide = (all.width() - 80.0).min(520.0);
        let mut j = kit::wrapped(say, 17.0, 500.0, self.k.p.muted, wide);
        j.halign = egui::Align::Center;
        let g = ui.painter().layout_job(j);
        ui.painter().galley(pos2(all.center().x, (all.top() + HEAD + all.bottom() - self.foot() - g.size().y) / 2.0), g, self.k.p.muted);
    }

    /// A cover with its name, on a card: the same wherever a thing is shown as a picture. `place`: where, since a thing can be on one page twice. `g`: how far it has come in.
    fn tile(&mut self, ui: &mut Ui, app: &mut App, place: &str, t: &Thing, home: Rect, g: f32, bare: bool) -> Response {
        let k = self.k.clone();
        let r = Rect::from_center_size(home.center() + vec2(0.0, (1.0 - g) * 34.0), home.size() * (0.92 + 0.08 * g));
        part(ui, r, ("tile", place, t.id), |ui| {
            ui.multiply_opacity((g * 1.4).min(1.0));
            let song = t.kind == "song";
            let q = kit::press(ui, home, Id::unique((t.kind, place, t.id)), &format!("{}{}, {}", if song { "Play " } else { "" }, t.title, t.sub));
            let s = kit::squeeze(ui, &q, 0.96);
            let r = Rect::from_center_size(r.center(), r.size() * s);
            // in a shelf the cover is all there is; in a grid each stands on its card
            let (edge, inset, round) = if bare { (0.0, 0.0, k.l.card.min(14.0)) } else { (8.0, 14.0, k.l.card - 8.0) };
            if !bare { kit::card(ui.painter(), &k, r, k.l.card); }
            let pic = Rect::from_min_size(r.min + Vec2::splat(edge), Vec2::splat(r.width() - 2.0 * edge));
            self.cover(ui, app, t.cover, pic, round, false);
            let p = ui.painter();
            let rw = t.badge.as_ref().filter(|_| !bare).map_or(0.0, |v| kit::badge(p, &k, r.right() - 10.0, pic.bottom() + 36.0, v, t.average, 0) + 4.0);
            kit::text(p, pos2(r.left() + inset, pic.bottom() + 9.0), Align2::LEFT_TOP, t.title, 15.0, 600.0, k.p.fg, r.width() - 2.0 * inset);
            kit::text(p, pos2(r.left() + inset, pic.bottom() + 29.0), Align2::LEFT_TOP, t.sub, 13.0, 400.0, k.p.muted, r.width() - 2.0 * inset - rw);
            let (lit, round) = if bare { (pic, round) } else { (r, k.l.card) };
            kit::glow(ui, &k, &q, lit, round);
            kit::ring(ui, &k, &q, lit, round);
            let play = |app: &mut App| if song { app.play_list(&[t.id.to_owned()], Some(t.id), pages::source_of(&app.lib.clone(), "song", t.id, None), false) } else { app.play_album(t.id, None, false) };
            let over = ui.rect_contains_pointer(home) && self.menu.is_none();
            let show = kit::ease(ui.ctx(), q.id.with("play"), over, 0.12, 0.16);
            if show > 0.0 {
                let mut played = false;
                part(ui, r, "play", |ui| { ui.multiply_opacity(show); played = kit::key(ui, &k, pic.max - Vec2::splat(27.0), 40.0, ic::PLAY, &format!("Play {}", t.title), true, false).clicked(); });
                if played { play(app); }
            }
            if q.clicked() { if song { play(app); } else { self.open_album(ui.ctx(), t.id); } }
            self.context(ui, &q, t.title, || menu_of(app, Asked { kind: t.kind, id: t.id, ..Default::default() }, None, None));
            q
        })
    }

    /// Home: the sections the core has for it, each in the part of the page that the layout gives it.
    fn home_page(&mut self, ui: &mut Ui, app: &mut App, all: Rect, now: f64) {
        let made = (app.version, app.pasts, app.which(), app.shown_id(), app.playing(), app.asked());
        // what was heard comes a moment after the library, and much of Home hangs on it: drawn before, it would move when that came
        let all_here = app.ready && app.heard_known();
        if self.home.0.as_ref() != Some(&made) || self.held == all_here { self.home = (Some(made), if all_here { Arc::new(app.home()) } else { Arc::default() }); }
        if std::mem::replace(&mut self.held, !all_here) && all_here { self.since = now; }
        let list = self.home.1.clone();
        if !all_here { let say = if app.status.is_empty() { "Opening your library…".into() } else { app.status.clone() }; return self.nothing(ui, all, &say); }
        if let [s] = &list[..] && s.part == Piece::Blank { return self.nothing(ui, all, &s.title); }
        let ctx = ui.ctx().clone();
        // the card folds away when something plays, also when the page no longer has it
        let card = list.iter().find(|s| s.part == Piece::Resume);
        let folds = {
            // a song that is only tried pauses the music, and the page stays as it is meanwhile
            if app.trying().is_none() { self.quiet = !app.playing(); }
            kit::ease(&ctx, Id::unique("resume is there"), card.is_some_and(|s| !s.quiet || self.quiet), 0.18, 0.18)
        };
        if let Some(s) = card { self.card = Some(s.clone()); }
        let list = if card.is_none() && folds > 0.005 && let Some(s) = &self.card { Arc::new(std::iter::once(s.clone()).chain(list.iter().cloned()).collect::<Vec<_>>()) } else { list.clone() };
        const SIDE: f32 = 28.0;
        /// between two columns, and the width of the right one
        const AISLE: f32 = 40.0;
        const RIGHT: f32 = 372.0;
        let wide = all.width() - SIDE * 2.0;
        let (gap, cols) = (14.0, ((wide + 14.0) / (162.0 + 14.0)).floor().max(2.0));
        let tile = (wide - gap * (cols - 1.0)) / cols;
        let big = wide >= 620.0;
        // left and right beside each other, everything else over the whole width
        let two = wide >= 860.0 && ["left", "right"].iter().all(|x| list.iter().any(|s| s.slot == *x));
        let wide_of = |s: &Section| match s.slot { "right" if two => RIGHT, "left" if two => wide - RIGHT - AISLE, _ => wide };
        // the question stands beside the card, and beside what was played lately once the card is gone: the two take turns in that place
        let shelf = list.iter().find(|s| s.slot == "middle" && s.part == Piece::Shelf);
        let ask = wide >= 860.0 && list.iter().any(|s| s.part == Piece::Duel);
        let (under, beside) = if ask && shelf.is_some() { (((folds - 0.5) * 2.0).clamp(0.0, 1.0), ((0.5 - folds) * 2.0).clamp(0.0, 1.0)) } else { (1.0, 0.0) };
        let hero = if ask { DUEL_REST + DUEL_PIC } else if big { HERO } else { HERO_LOW };
        let left = wide - RIGHT - AISLE;
        let few = ((left + gap) / (162.0 + gap)).floor().max(2.0);
        let slim = (left - gap * (few - 1.0)) / few;
        let wide_of = |s: &Section| match s.part { Piece::Resume if ask => left, Piece::Duel => if ask { RIGHT } else { wide.min(RIGHT) }, _ => wide_of(s) };
        let high: Vec<f32> = list.iter().map(|s| match s.part {
            Piece::Resume if ask => hero + 36.0,
            Piece::Duel => DUEL_REST + (wide_of(s) - 14.0) / 2.0 + 36.0,
            Piece::Shelf if ask && s.slot == "middle" => (HEADING + tile + 47.0 + 34.0) * folds,
            Piece::Resume => (if big { HERO } else { HERO_LOW } + 36.0) * folds,
            Piece::Shelf => HEADING + tile + 47.0 + 34.0,
            Piece::Rows => HEADING + s.rows.len() as f32 * LINE + 30.0,
            Piece::Mix => 56.0 + 36.0,
            Piece::Note => HEADING + self.note_high(&ctx, s, wide_of(s)) + 34.0,
            Piece::Blank => 0.0,
        }).collect();
        // where each stands
        let (mut y, mut l, mut r) = (0f32, 0f32, 0f32);
        let mut at = Vec::new();
        for (s, h) in list.iter().zip(&high) {
            match s.slot {
                "top" if ask => at.push(vec2(0.0, 0.0)),
                "beside" if ask => { at.push(vec2(if shelf.is_some() || folds > 0.0 { wide - RIGHT } else { 0.0 }, 0.0)); y = *h; }
                "left" if two => { at.push(vec2(0.0, y + l)); l += h; }
                "right" if two => { at.push(vec2(wide - RIGHT, y + r)); r += h; }
                _ => { y += l.max(r); (l, r) = (0.0, 0.0); at.push(vec2(0.0, y)); y += h; }
            }
        }
        y += l.max(r);
        let mut s = ScrollArea::vertical().id_salt("home").auto_shrink(false);
        // what is under the pointer stays there while the card above folds away
        let card: f32 = list.iter().zip(&high).filter(|(s, _)| if ask { s.slot == "middle" } else { s.part == Piece::Resume }).map(|(_, h)| *h).sum();
        let (seen, was) = self.home_at;
        self.home_at.1 = card;
        if std::mem::take(&mut self.fresh_home) { s = s.vertical_scroll_offset(0.0); } else if seen > 0.0 && was != card { s = s.vertical_scroll_offset((seen + card - was).max(0.0)); }
        let shown = s.show(ui, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(all.width(), HEAD + y + self.foot()), Sense::hover());
            for (n, (s, (h, at))) in list.iter().zip(high.iter().zip(&at)).enumerate() {
                let g = came((now - self.since) as f32 - 0.05 * n as f32);
                if g < 0.999 && now - self.since < 1.5 { ui.ctx().request_repaint(); }
                let at = r.min + vec2(SIDE, HEAD) + *at;
                let own = Rect::from_min_size(at, vec2(wide_of(s), *h));
                if !ui.clip_rect().expand(400.0).intersects(own) && s.part != Piece::Rows { continue; }
                if s.part == Piece::Shelf && ask && s.slot == "middle" {
                    if under > 0.0 { part(ui, ui.max_rect(), "under", |ui| { ui.multiply_opacity(under); self.shelf(ui, app, s, at, vec2(tile, tile + 47.0), gap, cols as usize, now, n); }); }
                    if beside > 0.0 {
                        let place = Rect::from_min_max(pos2(ui.max_rect().left(), r.top()), pos2(r.left() + SIDE + left + SPILL, r.bottom()));
                        part(ui, place, "beside", |ui| { ui.set_clip_rect(ui.clip_rect().intersect(place)); ui.multiply_opacity(beside); self.shelf(ui, app, s, r.min + vec2(SIDE, HEAD), vec2(slim, slim + 47.0), gap, few as usize, now, n); });
                    }
                    continue;
                }
                if s.part == Piece::Shelf { self.shelf(ui, app, s, at, vec2(tile, tile + 47.0), gap, cols as usize, now, n); continue; }
                let seen = if s.part == Piece::Resume && ask { if shelf.is_some() { under } else { folds } } else if s.part == Piece::Resume { h / (if big { HERO } else { HERO_LOW } + 36.0) } else { 1.0 };
                if seen < 0.01 { continue; }
                part(ui, own, ("home", s.id.name()), |ui| {
                    ui.multiply_opacity((g * 1.4).min(1.0) * seen * seen);
                    let own = own.translate(vec2(0.0, (1.0 - g) * 34.0));
                    match s.part {
                        Piece::Resume => self.resume(ui, app, s, Rect::from_min_size(own.min, vec2(own.width(), hero)), big),
                        Piece::Duel => self.duel(ui, app, s, own, now),
                        Piece::Rows => self.rows(ui, app, s, own),
                        Piece::Mix => self.mix(ui, app, s, own),
                        Piece::Note => self.note(ui, app, s, own),
                        Piece::Shelf | Piece::Blank => {}
                    }
                });
            }
        });
        self.home_at.0 = shown.state.clamped_offset().y;
    }
    /// Two covers beside each other: pressed, a few seconds of the song are heard. Under them what can be answered.
    fn duel(&mut self, ui: &mut Ui, app: &mut App, s: &Section, home: Rect, now: f64) {
        let k = self.k.clone();
        let mut pressed = None;
        self.heading(ui, s, home.min, home.width(), 21.0);
        // the next two come in where these were, and nothing around them moves
        let ids = |v: &[serde_json::Value]| v.iter().map(|r| r["id"].as_str().unwrap_or("").to_owned()).collect::<Vec<_>>();
        if ids(&self.duel.0) != ids(&s.rows) { let old = std::mem::replace(&mut self.duel.0, s.rows.clone()); self.duel.1 = old; self.duel.2 = now; } else { self.duel.0.clone_from(&s.rows); }
        let t = if kit::calm() || self.duel.1.is_empty() { 1.0 } else { ((now - self.duel.2) / 0.22).clamp(0.0, 1.0) as f32 };
        if t < 1.0 { ui.ctx().request_repaint(); }
        let side = (home.width() - 14.0) / 2.0;
        for (rows, seen, live) in [(self.duel.1.clone(), 1.0 - t, false), (s.rows.clone(), t, true)] {
            if seen <= 0.0 { continue; }
            for (i, row) in rows.iter().enumerate() {
                let r = Rect::from_min_size(home.min + vec2(i as f32 * (side + 14.0), HEADING), vec2(side, side + 46.0));
                part(ui, r, ("side", live, i), |ui| { ui.multiply_opacity(seen); self.duelist(ui, app, s, row, r, live); });
            }
        }
        // each answer for a song is the width of its cover, right under it; "Skip" is between them, a row lower
        let y = home.top() + HEADING + side + 46.0 + 10.0;
        let words = &s.picks;
        for (n, p) in words.iter().enumerate() {
            let skip = p.act.of["winner"].is_null();
            let r = if skip { let wide = kit::button_wide(ui, &k, &p.label) + 24.0; Rect::from_min_size(pos2(home.center().x - wide / 2.0, y + 52.0), vec2(wide, 44.0)) }
                else { Rect::from_min_size(pos2(home.left() + if n == 0 { 0.0 } else { side + 14.0 }, y), vec2(side, 44.0)) };
            let q = part(ui, home, ("answer", n), |ui| kit::chip(ui, &k, r, Id::unique(("answer", n)), &p.label, None, false));
            q.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, p.said.clone()));
            if q.clicked() { pressed = Some(p); }
        }
        if let Some(p) = pressed {
            let of = |f: &str| p.act.of[f].as_str();
            match p.act.act { Deed::Vote => if let (Some(a), Some(b)) = (of("a"), of("b")) { app.vote(a, b, of("winner")); }, Deed::Another => app.another(), _ => {} }
        }
    }
    /// `live`: it is one of the two that are asked about now, not one that is just leaving.
    fn duelist(&mut self, ui: &mut Ui, app: &mut App, s: &Section, row: &serde_json::Value, home: Rect, live: bool) {
        let k = self.k.clone();
        let word = |f: &str| row[f].as_str().unwrap_or("");
        let id = word("id");
        let trying = app.trying().filter(|t| t.0 == id).map(|t| t.1);
        let q = live.then(|| kit::named(ui, home, Id::unique(("duel", id)), &format!("{} {}, {}", s.label, word("title"), word("artist")), Some(trying.is_some()), Sense::click()));
        let r = Rect::from_center_size(home.center(), home.size() * q.as_ref().map_or(1.0, |q| kit::squeeze(ui, q, 0.96)));
        let pic = Rect::from_min_size(r.min, Vec2::splat(r.width()));
        let round = k.l.card.min(14.0);
        self.cover(ui, app, row["cover"].as_str(), pic, round, false);
        kit::text(ui.painter(), pos2(r.left(), pic.bottom() + 9.0), Align2::LEFT_TOP, word("title"), 15.0, 650.0, k.p.fg, r.width());
        kit::text(ui.painter(), pos2(r.left(), pic.bottom() + 29.0), Align2::LEFT_TOP, word("artist"), 13.0, 400.0, k.p.muted, r.width());
        let Some(q) = q else { return };
        kit::glow(ui, &k, &q, pic, round);
        kit::ring(ui, &k, &q, pic, round);
        // how much of it has been heard, round a sign that it can be stopped
        let on = kit::ease(ui.ctx(), q.id.with("heard"), trying.is_some(), 0.15, 0.18);
        if on > 0.0 { part(ui, pic, "heard", |ui| {
            ui.multiply_opacity(on);
            let (p, c) = (ui.painter(), pic.center());
            p.circle_filled(c, 32.0, Color32::from_black_alpha(140));
            let line = |from: f32, to: f32, ink: Color32| { let n = ((to - from) * 60.0).ceil().max(1.0) as usize; p.add(egui::Shape::line((0..=n).map(|i| { let a = (from + (to - from) * i as f32 / n as f32 - 0.25) * std::f32::consts::TAU; c + 26.0 * vec2(a.cos(), a.sin()) }).collect(), egui::Stroke::new(3.0, ink))); };
            line(0.0, 1.0, kit::white(0.25));
            match trying { Some(Some(share)) => if share > 0.0 { line(0.0, share, Color32::WHITE); }, _ => { let t = ui.input(|i| i.time) as f32 * 0.9; line(t, t + 0.22, Color32::WHITE); } }
            ic::draw(p, ic::PAUSE, Rect::from_center_size(c, Vec2::splat(20.0)), Color32::WHITE);
            ui.ctx().request_repaint();
        }); }
        if q.clicked() { app.listen(id); }
        self.context(ui, &q, word("title"), || menu_of(app, Asked { kind: "song", id, ..Default::default() }, None, None));
    }
    fn heading(&self, ui: &Ui, s: &Section, at: Pos2, wide: f32, size: f32) {
        let r = kit::text(ui.painter(), at, Align2::LEFT_TOP, &s.title, size, 650.0, self.k.p.fg, wide);
        ui.interact(r, Id::unique(("heading", s.id.name())), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, s.title.clone()));
    }
    /// Songs that play as one list, from the one that is pressed.
    fn rows(&mut self, ui: &mut Ui, app: &mut App, s: &Section, home: Rect) {
        self.heading(ui, s, home.min, home.width(), 21.0);
        let Some((ids, source)) = list_of(app, s) else { return };
        self.song_rows(ui, app, Rect::from_min_size(home.min + vec2(-SPILL, HEADING), vec2(home.width() + 2.0 * SPILL, s.rows.len() as f32 * LINE)), &Arc::new(ids), source, true, Some(&s.rows));
    }
    /// A few covers over each other, what they are, and one button.
    fn mix(&mut self, ui: &mut Ui, app: &mut App, s: &Section, home: Rect) {
        const PIC: f32 = 56.0;
        const STEP: f32 = PIC * 0.58;
        let k = self.k.clone();
        for (i, row) in s.rows.iter().enumerate() {
            let r = Rect::from_min_size(home.min + vec2(i as f32 * STEP, 0.0), Vec2::splat(PIC));
            if i > 0 { kit::fill(ui.painter(), r.expand(3.0), 13.0, k.p.bg); }
            self.cover(ui, app, row["cover"].as_str(), r, 10.0, false);
        }
        let x = home.left() + PIC + STEP * (s.rows.len().max(1) - 1) as f32 + 16.0;
        let room = home.right() - 48.0 - 16.0 - x;
        self.heading(ui, s, pos2(x, home.top() + 6.0), room, 18.0);
        kit::text(ui.painter(), pos2(x, home.top() + 33.0), Align2::LEFT_TOP, &s.text, 13.0, 400.0, k.p.muted, room);
        // beside its words when there is a lot of room, at the end of its column when there is not
        let at = pos2(home.right().min(x + 300.0) - 24.0, home.top() + PIC / 2.0);
        if kit::key(ui, &k, at, 48.0, ic::PLAY, &s.label, true, false).clicked() && let Some((ids, source)) = list_of(app, s) { app.play_list(&ids, None, source, false); }
    }
    fn note_text(&self, ctx: &Context, s: &Section, wide: f32, most: Option<usize>) -> Arc<egui::Galley> {
        let mut j = kit::wrapped(&s.text, 14.0, 400.0, blend(self.k.p.fg, self.k.p.muted, 0.35), wide - PIC_NOTE - 14.0);
        if let Some(n) = most { j.wrap.max_rows = n; }
        for x in &mut j.sections { x.format.line_height = Some(20.0); }
        ctx.fonts_mut(|f| f.layout_job(j))
    }
    fn note_high(&self, ctx: &Context, s: &Section, wide: f32) -> f32 {
        let (few, whole) = (self.note_text(ctx, s, wide, Some(3)).size().y, self.note_text(ctx, s, wide, None).size().y);
        let open = kit::spring(ctx, Id::unique("note is open"), if self.note_open { 1.0 } else { 0.0 }, (0.9, 260.0)).x;
        PIC_NOTE.max(24.0 + few + (whole - few) * open)
    }
    /// A note: three lines of it, and the rest where it stands when it is pressed.
    fn note(&mut self, ui: &mut Ui, app: &mut App, s: &Section, home: Rect) {
        let k = self.k.clone();
        let Some(row) = s.rows.first() else { return };
        self.heading(ui, s, home.min, home.width(), 21.0);
        let title = row["title"].as_str().unwrap_or("").to_owned();
        let r = Rect::from_min_size(home.min + vec2(0.0, HEADING), vec2(home.width(), self.note_high(ui.ctx(), s, home.width())));
        let (few, whole) = (self.note_text(ui.ctx(), s, home.width(), Some(3)), self.note_text(ui.ctx(), s, home.width(), None));
        let more = whole.rows.len() > few.rows.len();
        let around = r.expand2(vec2(SPILL, 8.0));
        let q = kit::named(ui, around, Id::unique("the note"), &format!("{title}. {}", s.text), more.then_some(self.note_open), if more { Sense::click() } else { Sense::hover() });
        if more { kit::glow(ui, &k, &q, around, k.l.card); kit::ring(ui, &k, &q, around, k.l.card); }
        self.cover(ui, app, row["cover"].as_str(), Rect::from_min_size(r.min, Vec2::splat(PIC_NOTE)), 10.0, false);
        let x = r.left() + PIC_NOTE + 14.0;
        kit::text(ui.painter(), pos2(x, r.top()), Align2::LEFT_TOP, &title, 15.0, 650.0, k.p.fg, r.right() - x);
        let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r.with_min_y(r.top() + 22.0)));
        let open = kit::spring(ui.ctx(), Id::unique("note is open"), if self.note_open { 1.0 } else { 0.0 }, (0.9, 260.0)).x;
        p.galley(pos2(x, r.top() + 24.0), if open > 0.01 { whole } else { few }, k.p.fg);
        if more && q.clicked() { self.note_open = !self.note_open; }
    }
    /// Where you were, in the colours of its cover: one press goes on from there.
    fn resume(&mut self, ui: &mut Ui, app: &mut App, s: &Section, home: Rect, big: bool) {
        let k = self.k.clone();
        let Some(row) = s.rows.first() else { return };
        let word = |f: &str| row[f].as_str().unwrap_or("").to_owned();
        let q = kit::press(ui, home, Id::unique("resume"), &format!("{}: {}, {}", s.label, word("title"), word("artist")));
        let by = kit::squeeze(ui, &q, 0.985);
        let r = Rect::from_center_size(home.center(), home.size() * by);
        let round = k.l.card.max(4.0) * 1.2;
        // the cover's colours come in when it is there
        let ink = |m: crate::mood::Mood, i: usize| { let c = crate::mood::behind_text(m[i].0, 0.09).map(|x| (x * 255.0) as u8); Color32::from_rgb(c[0], c[1], c[2]) };
        let mood = row["cover"].as_str().and_then(|c| app.covers.mood(c));
        let there = kit::ease(ui.ctx(), Id::unique("resume has its colours"), mood.is_some(), 0.4, 0.4);
        let plain = blend(k.p.surface, Color32::BLACK, 0.35);
        // three that differ, as far as it has them
        let mut own: Vec<Color32> = Vec::new();
        if let Some(m) = mood { for i in 0..m.len() { let c = ink(m, i); if !own.contains(&c) { own.push(c); } } }
        let [a, b, c] = [0, 1, 2].map(|i| blend(plain, own.get(i).or(own.last()).copied().unwrap_or(plain), there));
        // the first lies over the middle, the others come in from two corners
        kit::shade(ui.painter(), r, round, |p| {
            let (x, y) = ((p.x - r.left()) / r.width(), (p.y - r.top()) / r.height());
            let near = |u: f32, v: f32| { let t = (1.0 - ((x - u).powi(2) + (y - v).powi(2)).sqrt() / 0.95).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
            blend(blend(a, b, near(0.0, 0.0)), c, near(1.0, 1.0))
        });
        let (pad, side) = if big { (30.0, r.height() - 60.0) } else { (18.0, 112.0) };
        let pic = Rect::from_min_size(r.min + Vec2::splat(pad), Vec2::splat(side));
        let ink = Color32::WHITE;
        let soft = kit::white(0.82);
        let p = ui.painter().clone();
        let words = |x: f32, y: f32, room: f32, sizes: [f32; 3]| {
            kit::text(&p, pos2(x, y), Align2::LEFT_TOP, &s.title, sizes[0], 600.0, soft, room);
            let t = kit::text(&p, pos2(x, y + sizes[0] + 10.0), Align2::LEFT_TOP, &word("title"), sizes[1], 730.0, ink, room);
            kit::text(&p, pos2(x, t.bottom() + 4.0), Align2::LEFT_TOP, &word("artist"), sizes[2], 450.0, soft, room).bottom()
        };
        let x = pic.right() + if big { 32.0 } else { 16.0 };
        let room = r.right() - pad - x;
        let button = if big { let y = words(x, r.center().y - 78.0, room, [14.0, 38.0, 17.0]); pos2(x, y + 20.0) } else { words(x, pic.top() + 14.0, room, [13.0, 23.0, 14.0]); pos2(pic.left(), pic.bottom() + 16.0) };
        self.cover(ui, app, row["cover"].as_str(), pic, (round - 6.0).max(0.0), big);
        // drawn as a button; the whole card is one
        let g = p.layout_job(kit::job(&s.label, 15.0, 700.0, Color32::from_rgb(27, 15, 28), 240.0));
        let pill = Rect::from_min_size(button, vec2(g.size().x + 64.0, 46.0));
        kit::fill(&p, pill, k.l.card.min(23.0) * 23.0 / k.l.card.clamp(1.0, 23.0), Color32::WHITE);
        ic::draw(&p, ic::PLAY, Rect::from_center_size(pos2(pill.left() + 27.0, pill.center().y), Vec2::splat(18.0)), Color32::from_rgb(27, 15, 28));
        p.galley(pos2(pill.left() + 43.0, pill.center().y - g.size().y / 2.0), g, ink);
        kit::glow(ui, &k, &q, r, round);
        kit::ring(ui, &k, &q, r, round);
        if q.clicked() && let Some(a) = &s.act { self.act(ui.ctx(), app, Act::Resume(a.of["id"].as_str().unwrap_or("").into(), a.of["at"].as_f64().unwrap_or(0.0))); }
        self.context(ui, &q, &word("title"), || menu_of(app, Asked { kind: "song", id: row["id"].as_str().unwrap_or(""), ..Default::default() }, None, None));
    }
    /// A row of things that runs on past the edge of the window.
    #[allow(clippy::too_many_arguments)]
    fn shelf(&mut self, ui: &mut Ui, app: &mut App, s: &Section, at: Pos2, tile: Vec2, gap: f32, cols: usize, now: f64, nth: usize) {
        let k = self.k.clone();
        let (step, name) = (tile.x + gap, s.id.name());
        let wide = step * cols as f32 - gap;
        let far = (step * s.rows.len() as f32 - gap - wide).max(0.0);
        let id = Id::unique(("shelf", name));
        let mut to = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0).min(far);
        let area = Rect::from_min_size(pos2(ui.max_rect().left(), at.y + HEADING), vec2(ui.max_rect().width(), tile.y));
        // two fingers on a touchpad, or Shift and the wheel: it follows at once
        if far > 0.0 && ui.rect_contains_pointer(area) && self.menu.is_none() {
            let by = ui.input(|i| i.smooth_scroll_delta.x);
            if by != 0.0 { to = (to - by).clamp(0.0, far); ui.data_mut(|d| d.insert_temp(id.with("is"), Spring::at(to))); }
        }
        kit::text(ui.painter(), pos2(at.x, at.y), Align2::LEFT_TOP, &s.title, 21.0, 650.0, k.p.fg, wide - 100.0);
        if far > 0.0 {
            for (x, icon, label, by) in [(wide - 54.0, ic::LEFT, "Back", -1.0), (wide - 18.0, ic::RIGHT, "Further", 1.0)] {
                let can = if by < 0.0 { to > 0.5 } else { to < far - 0.5 };
                ui.add_enabled_ui(can, |ui| part(ui, area, (name, label), |ui| if kit::key(ui, &k, pos2(at.x + x, at.y + 14.0), 34.0, icon, &format!("{label}: {}", s.title), false, true).clicked() { to = (to + by * step * (cols as f32 - 1.0).max(1.0)).clamp(0.0, far); }));
            }
        }
        let x = kit::spring(ui.ctx(), id.with("is"), to, (0.9, 170.0)).x;
        for (i, row) in s.rows.iter().enumerate() {
            let home = Rect::from_min_size(pos2(at.x + i as f32 * step - x, area.top()), tile);
            // one more than is seen, so that the keyboard can go on
            if home.right() < area.left() - step || home.left() > area.right() + step { continue; }
            let g = came((now - self.since) as f32 - 0.05 * nth as f32 - 0.024 * i.min(11) as f32);
            if g < 0.999 && now - self.since < 1.5 { ui.ctx().request_repaint(); }
            let q = self.tile(ui, app, name, &Thing::of(row), home, g, true);
            if q.gained_focus() { ui.scroll_to_rect(home.expand2(vec2(0.0, 90.0)).with_min_x(area.left()).with_max_x(area.right()), None); let i = i as f32; to = to.clamp(((i + 1.0) * step - gap - wide).max(0.0).min(far), (i * step).min(far).max(((i + 1.0) * step - gap - wide).max(0.0).min(far))); }
        }
        ui.data_mut(|d| d.insert_temp(id, to));
    }

    fn grid(&mut self, ui: &mut Ui, app: &mut App, all: Rect, now: f64) {
        let lib = app.lib.clone();
        let k = self.k.clone();
        if !app.ready || (self.list.0.is_empty() && self.list.1.is_empty()) {
            let say = if !app.ready && app.status.is_empty() { "Opening your library…".into() } else if !app.ready { app.status.clone() } else if self.words.is_empty() { "There are no albums here".into() } else { format!("Nothing called “{}”", self.words.trim()) };
            return self.nothing(ui, all, &say);
        }
        let side = 24.0;
        let gap = 14.0;
        let wide = all.width() - side * 2.0;
        let cols = ((wide + gap) / (176.0 + gap)).floor().max(2.0) as usize;
        let tile = (wide - gap * (cols as f32 - 1.0)) / cols as f32;
        let high = tile + 51.0;
        let rows = self.list.0.len().div_ceil(cols);
        let head = HEAD;
        let albums = rows as f32 * (high + gap);
        let songs = if self.list.1.is_empty() { 0.0 } else { 44.0 + self.list.1.len() as f32 * 52.0 + 24.0 };
        let foot = self.foot();
        let mut s = ScrollArea::vertical().id_salt("albums").auto_shrink(false);
        let held = self.hold.take().and_then(|id| self.list.0.iter().position(|a| *a == id));
        if std::mem::take(&mut self.fresh_page) { self.wheel.stop(); s = s.vertical_scroll_offset(0.0); }
        // albums came in above: the one that was looked at stays where it is
        else if let Some(i) = held { let rows = (i / cols) as f32 - (self.lay.1 / self.lay.2) as f32; if rows != 0.0 { s = s.vertical_scroll_offset((self.lay.0 + rows * (high + gap)).max(0.0)); } }
        s.show_viewport(ui, |ui, view| {
            let (r, _) = ui.allocate_exact_size(vec2(all.width(), head + albums + songs + foot), Sense::hover());
            let at = |i: usize| Rect::from_min_size(pos2(r.left() + side + (i % cols) as f32 * (tile + gap), r.top() + head + (i / cols) as f32 * (high + gap)), vec2(tile, high));
            // one row more than is seen, so that the keyboard can go on
            let first = (((view.top() - head) / (high + gap)).floor() as isize - 1).max(0) as usize;
            let last = ((view.bottom() - head) / (high + gap)).ceil().max(0.0) as usize + 1;
            let seen = ((view.top() - head) / (high + gap)).floor().max(0.0) as usize * cols;
            for i in first * cols..(last * cols).min(self.list.0.len()) {
                let id = self.list.0[i].clone();
                let Some(a) = lib.album(&id) else { continue };
                let g = came((now - self.since) as f32 - 0.024 * i.saturating_sub(seen).min(11) as f32);
                if g < 0.999 && now - self.since < 1.5 { ui.ctx().request_repaint(); }
                let row = app.tells().album(a);
                let q = self.tile(ui, app, "", &Thing::of(&row), at(i), g, false);
                if q.gained_focus() { ui.scroll_to_rect(at(i).expand2(vec2(0.0, 90.0)), None); }
            }
            // what comes next: a screen and a quarter ahead, nearest first, and half a screen behind
            if view.top() != self.lay.0 { self.down = view.top() > self.lay.0; }
            self.lay = (view.top(), seen, cols, high + gap);
            let row = |y: f32| ((y - head) / (high + gap)).max(0.0) as usize;
            let (from, to) = (row(view.top()), row(view.bottom()));
            let ahead = |down: bool, far: f32| -> Vec<usize> { if down { (to + 1..=row(view.bottom() + far)).collect() } else { (row(view.top() - far)..from).rev().collect() } };
            for i in ahead(self.down, view.height() * 1.25).into_iter().chain(ahead(!self.down, view.height() * 0.5)) {
                for id in self.list.0.iter().skip(i * cols).take(cols) { if let Some(c) = lib.album(id).and_then(|a| a.cover.as_deref()) { app.covers.soon(c, now); } }
            }
            if songs > 0.0 {
                let y = r.top() + head + albums;
                kit::text(ui.painter(), pos2(r.left() + side + 4.0, y + 12.0), Align2::LEFT_TOP, "Tracks", 17.0, 650.0, k.p.fg, wide);
                let ids = self.list.1.clone();
                let box_ = Rect::from_min_size(pos2(r.left() + side, y + 44.0), vec2(wide, ids.len() as f32 * 52.0 + 12.0));
                self.songs(ui, app, box_, &ids, Source { kind: "search".into(), id: Some(self.words.trim().into()) }, true);
            }
        });
    }

    /// Every song there is, or those that match the words in the search box: a shared page, drawn by the engine's painter. Answers whether something of it lies over the window.
    fn song_page(&mut self, ui: &mut Ui, app: &mut App, glass: &mut Glass, all: Rect, now: f64, live: bool) -> bool {
        let made = (app.version, self.words.clone(), app.set.song_sort.clone(), app.set.song_down);
        if self.songs_for != made {
            if (&self.songs_for.1, &self.songs_for.2, self.songs_for.3) != (&made.1, &made.2, made.3) { self.fresh_songs = true; }
            self.songs = Arc::new(app.songs(&self.words));
            self.songs_for = made;
        }
        if std::mem::take(&mut self.fresh_songs) { self.wheel.stop(); self.visits += 1; self.listed.asked = None; }
        let source = if self.words.trim().is_empty() { Source { kind: "songs".into(), id: None } } else { Source { kind: "search".into(), id: Some(self.words.trim().into()) } };
        let listing = Listing { ids: self.songs.clone(), source, album: String::new() };
        self.shared_page(ui, app, glass, all, now, live, &listing)
    }
    /// One album: a shared page too.
    fn album_page(&mut self, ui: &mut Ui, app: &mut App, glass: &mut Glass, all: Rect, id: &str, now: f64, live: bool) -> bool {
        if std::mem::take(&mut self.fresh_page) { self.wheel.stop(); self.visits += 1; self.listed.asked = None; }
        let Some(ids) = app.lib.album(id).map(|a| a.track_ids.clone()) else { return false };
        let listing = Listing { ids: Arc::new(ids), source: Source { kind: "album".into(), id: Some(id.into()) }, album: id.into() };
        self.shared_page(ui, app, glass, all, now, live, &listing)
    }
    #[allow(clippy::too_many_arguments)]
    fn shared_page(&mut self, ui: &mut Ui, app: &mut App, glass: &mut Glass, all: Rect, now: f64, live: bool, listing: &Listing) -> bool {
        let ctx = ui.ctx().clone();
        self.describe(app, listing);
        let Some(window) = self.listed.window.take() else { return false };
        let g = came((now - self.since) as f32);
        if g < 0.999 && now - self.since < 1.5 { ctx.request_repaint(); }
        let room = all.translate(vec2(0.0, (1.0 - g) * 34.0));
        let foot = self.foot();
        self.photos.ready(&mut app.covers, now);
        let sent = ui.scope(|ui| { if !live { ui.disable(); } ui.multiply_opacity((g * 1.4).min(1.0)); self.painter.draw_in(ui, room, foot, glass, &window) }).inner;
        self.photos.ask(&ctx, &mut app.covers, now);
        let covered = self.painter.covers(&window);
        self.listed.window = Some(window);
        self.page_heard(&ctx, app, listing, sent);
        covered
    }
    fn song_menu(&self, app: &App, listing: &Listing, id: &str) -> Vec<Item> { menu_of(app, Asked { kind: "song", id, page: ("album", &listing.album), ..Default::default() }, Some((&listing.ids, &listing.source)), None) }
    fn album_menu(&self, app: &App, id: &str) -> Vec<Item> { menu_of(app, Asked { kind: "album", id, page: ("album", id), buttons: true, ..Default::default() }, None, None) }
    fn describe(&mut self, app: &App, listing: &Listing) {
        let of = (app.version, app.marked, if listing.album.is_empty() { self.words.clone() } else { listing.album.clone() }, app.set.song_sort.clone(), app.set.song_down, self.visits);
        let on = (app.shown_id(), app.playing(), self.listed.asked.clone(), app.set.shuffle);
        if self.listed.window.is_some() && self.listed.of == of && self.listed.on == on { return; }
        let lib = app.lib.clone();
        let album = lib.album(&listing.album);
        if self.listed.window.is_none() || self.listed.of != of {
            let tells = app.tells();
            // in an album the year is the album's; everywhere else the core says what stands under a title
            let rows: Vec<songs::Song> = if !app.ready { Vec::new() } else { listing.ids.iter().filter_map(|id| lib.track(id)).map(|t| shared_song(app, t, if album.is_some() { t.artist_name.clone() } else { tells.song(t)["sub"].as_str().unwrap_or("").to_owned() })).collect() };
            self.listed.at = rows.iter().enumerate().map(|(i, r)| (r.id.clone(), i)).collect();
            if let Some(a) = album {
                let facts: Vec<String> = [a.release_date.as_deref().map(day), Some(plural(a.track_ids.len()))].into_iter().flatten().collect();
                let average = a.rating.and_then(pages::average).map(|v| (v["text"].as_str().unwrap_or("").to_owned(), v["band"].as_str().unwrap_or("").to_owned()));
                self.listed.album = album::State { id: a.id.clone(), title: a.title.clone(), by: a.artist_name.clone(), facts: facts.join(" · "), cover: a.cover.as_deref().map(shared::large).unwrap_or_default(), average, menu: Vec::new(), songs: rows };
            } else {
                let empty = if !app.ready && app.status.is_empty() { "Opening your library…".into() } else if !app.ready { app.status.clone() } else if self.words.is_empty() { "There are no songs here".into() } else { format!("Nothing called “{}”", self.words.trim()) };
                self.listed.songs = songs::State { rows, empty };
            }
        }
        // only the rows that were on, or had the menu, and those that are now
        let was = std::mem::replace(&mut self.listed.on, on.clone());
        let items = album.map(|a| entries(&self.album_menu(app, &a.id)));
        let menu = on.2.as_ref().map(|id| (id.clone(), entries(&self.song_menu(app, listing, id))));
        let rows = if album.is_some() { &mut self.listed.album.songs } else { &mut self.listed.songs.rows };
        for id in [was.0, was.2].into_iter().flatten() { if let Some(r) = self.listed.at.get(&id).and_then(|&i| rows.get_mut(i)) { r.playing = None; r.menu.clear(); } }
        if let Some(r) = on.0.as_ref().and_then(|id| self.listed.at.get(id)).and_then(|&i| rows.get_mut(i)) { r.playing = Some(on.1); }
        if let Some((id, m)) = menu && let Some(r) = self.listed.at.get(&id).and_then(|&i| rows.get_mut(i)) { r.menu = m; }
        self.listed.of = of;
        let mut screen = match items { Some(m) => { self.listed.album.menu = m; album::page(&self.listed.album) } None => songs::page(&self.listed.songs) };
        screen.top = vec![turbo_screens::own(turbo_screens::OwnPart::UnderTheBar)];
        self.listed.window = Some(Window { key: format!("songs {} {}", listing.album, self.visits), depth: 0, screen, running: Vec::new(), tabs: turbo_screens::Tabs::none(), tab: String::new(), again: None });
    }
    /// The line of a menu that was chosen, done.
    fn chose(&mut self, ctx: &Context, app: &mut App, mut items: Vec<Item>, id: String, path: Vec<usize>, by: i32) {
        let mut chosen = None;
        for i in path { if i >= items.len() { return; } let it = items.swap_remove(i); if let Look::Group(under) = &it.look { items = under.clone(); } chosen = Some(it); }
        if let Some(it) = chosen { let act = if matches!(it.look, Look::Counter(..)) { Act::Remember(id, by) } else { it.act }; self.act(ctx, app, act); }
    }
    fn page_heard(&mut self, ctx: &Context, app: &mut App, listing: &Listing, sent: Vec<Sent>) {
        for s in sent {
            ctx.request_repaint();
            match songs::heard(&s.act, &s.of) {
                Some(songs::Deed::Play(id)) => if app.shown_id().as_deref() == Some(id.as_str()) { app.toggle(); } else { app.play_list(&listing.ids, Some(&id), listing.source.clone(), false); },
                Some(songs::Deed::Menu(id)) => self.listed.asked = Some(id),
                Some(songs::Deed::Choose { id, path, by }) => { let items = self.song_menu(app, listing, &id); self.chose(ctx, app, items, id, path, by); }
                None => match album::heard(&s.act, &s.of) {
                    Some(album::Deed::PlayAll) => app.play_album(&listing.album, None, false),
                    Some(album::Deed::ShuffleAll) => app.play_album(&listing.album, None, true),
                    Some(album::Deed::Choose { path, by }) => { let items = self.album_menu(app, &listing.album); self.chose(ctx, app, items, listing.album.clone(), path, by); }
                    None => {}
                },
            }
        }
    }

    /// A card with a row for each song.
    fn songs(&mut self, ui: &mut Ui, app: &mut App, r: Rect, ids: &Arc<Vec<String>>, source: Source, covers: bool) {
        kit::card(ui.painter(), &self.k, r, self.k.l.card);
        self.song_rows(ui, app, r.shrink(6.0), ids, source, covers, None);
    }
    /// `rows`: as the core tells them for the page they stand on; these are a little larger.
    #[allow(clippy::too_many_arguments)]
    fn song_rows(&mut self, ui: &mut Ui, app: &mut App, r: Rect, ids: &Arc<Vec<String>>, source: Source, covers: bool, rows: Option<&[serde_json::Value]>) {
        let k = self.k.clone();
        let lib = app.lib.clone();
        let side = if rows.is_some() { 46.0 } else { 38.0 };
        let (high, seen) = (r.height() / ids.len().max(1) as f32, ui.clip_rect().expand(60.0));
        // only those that are seen: there can be many thousands
        let first = ((seen.top() - r.top()) / high).floor().max(0.0) as usize;
        let many = (seen.height() / high).ceil() as usize + 2;
        for (i, id) in ids.iter().enumerate().skip(first).take(many) {
            let row = Rect::from_min_size(pos2(r.left(), r.top() + i as f32 * high), vec2(r.width(), high));
            let Some(t) = lib.track(id) else { continue };
            if !seen.intersects(row) { continue; }
            let has = app.can_play(id);
            let now = app.shown_id().as_deref() == Some(id);
            let q = kit::named(ui, row, Id::unique(("song", covers, rows.map(|_| &source.id), i, id)), &format!("{}{}, {}{}", if covers { String::new() } else { format!("{}. ", i + 1) }, t.title, t.artist_name, if has { "" } else { ", no sound file" }), Some(now), Sense::click());
            if q.gained_focus() { ui.scroll_to_rect(row.expand(90.0), None); }
            kit::glow(ui, &k, &q, row, k.l.card - 6.0);
            let ink = if now { k.p.accent } else if has { k.p.fg } else { see(k.p.muted, 0.7) };
            let y = row.center().y;
            let mut x = row.left() + 12.0;
            if covers { self.cover(ui, app, t.cover.as_deref(), Rect::from_min_size(pos2(x - 4.0, y - side / 2.0), Vec2::splat(side)), 9.0, false); x += side + 8.0; }
            else if now { ic::draw(ui.painter(), if app.playing() { ic::VOLUME } else { ic::PAUSE }, Rect::from_center_size(pos2(x + 9.0, y), Vec2::splat(16.0)), ink); x += 34.0; }
            else { kit::text(ui.painter(), pos2(x + 9.0, y), Align2::CENTER_CENTER, &format!("{}", i + 1), 13.0, 500.0, k.p.muted, 34.0); x += 34.0; }
            let end = row.right() - 48.0;
            let rw = kit::badge(ui.painter(), &k, end, y, &pages::badge(t), false, app.mark(id).thumbs) + 12.0;
            kit::text(ui.painter(), pos2(x, y - 9.0), Align2::LEFT_CENTER, &t.title, 15.0, 550.0, ink, end - x - rw);
            // in an album the year is the album's; everywhere else the core says what stands here
            let told = if let Some(r) = rows { r[i]["sub"].as_str().unwrap_or("").to_owned() } else if covers { app.tells().song(t)["sub"].as_str().unwrap_or("").to_owned() } else { t.artist_name.clone() };
            let under = if has { told } else { format!("{told} · no sound file") };
            kit::text(ui.painter(), pos2(x, y + 10.0), Align2::LEFT_CENTER, &under, 12.5, 400.0, k.p.muted, end - x - rw);
            kit::ring(ui, &k, &q, row.shrink(3.0), k.l.card - 9.0);
            let here = self.album.as_deref().filter(|_| self.page == Page::Albums).unwrap_or("");
            let items = || menu_of(app, Asked { kind: "song", id, page: ("album", here), ..Default::default() }, Some((ids, &source)), None);
            let made = items();
            let more = self.menu_key(ui, pos2(row.right() - 24.0, y), 36.0, ic::MORE, &format!("More for {}", t.title));
            if more.clicked() { self.from_key(&more, ic::MORE, false, &t.title, made); } else { self.context(ui, &q, &t.title, || made); }
            if q.clicked() { if now { app.toggle(); } else { app.play_list(ids, Some(id), source.clone(), false); } }
        }
    }

    // ---- on glass

    fn top(&mut self, ctx: &Context, app: &mut App, glass: &mut Glass, all: Rect) {
        let k = self.k.clone();
        let y = all.top() + EDGE;
        let mut left = all.left() + EDGE;
        if self.page == Page::Albums && self.album.is_some() {
            let r = Rect::from_min_size(pos2(left, y), Vec2::splat(TOP));
            glass.bar(&k, r, 100.0);
            if layer(ctx, "back", Order::Middle, r, |ui| kit::key(ui, &k, r.center(), TOP, ic::LEFT, match self.from { Page::Home => "Back to Home", Page::Albums => "Back to the albums", Page::Songs => "Back to the tracks", Page::Queue => "Back to the queue", Page::Settings => "Back to the settings" }, false, true)).clicked() { self.leave(ctx); }
            left += TOP + 8.0;
        }
        let mut right = all.right() - EDGE;
        // the queue has the order you give it
        if matches!(self.page, Page::Albums | Page::Songs) {
            let r = Rect::from_min_size(pos2(right - TOP, y), Vec2::splat(TOP));
            right -= TOP + 8.0;
            let q = layer(ctx, "order", Order::Middle, r, |ui| {
                if !self.worn(ui.scope_id().with(("key", "Order"))) { glass.bar(&k, r, 100.0); }
                self.menu_key(ui, r.center(), TOP, ic::SORT, "Order")
            });
            if q.clicked() {
                let songs = self.page == Page::Songs;
                let (now, down) = if songs { (app.set.song_sort.clone(), app.set.song_down) } else { (app.set.sort.clone(), app.set.down) };
                let orders = pages::orders(if songs { "songs" } else { "albums" }).unwrap_or(&[]);
                let mut v: Vec<Item> = orders.iter().map(|o| choice(o.1, now == o.0, Act::Order(o.0, o.2))).collect();
                v.push(item("Turn the order round", ic::SORT, Act::Flip(!down)));
                self.from_key(&q, ic::SORT, true, "Order", v);
            }
        }
        // the lists of the library have their switch after the search, which stays where it is on every page
        let each = 74.0;
        let switch = matches!(self.page, Page::Albums | Page::Songs) && self.album.is_none() && self.spot(&places(&app.set.dock)) == "library";
        let room = if switch { each * SUBS.len() as f32 + 16.0 } else { 0.0 };
        let r = Rect::from_min_max(pos2(left, y), pos2((right - room).min(left + 620.0), y + TOP));
        glass.bar(&k, r, 100.0);
        layer(ctx, "search bar", Order::Middle, r, |ui| {
            ic::draw(ui.painter(), ic::SEARCH, Rect::from_center_size(pos2(r.left() + 25.0, r.center().y), Vec2::splat(18.0)), k.p.muted);
            let id = Id::unique("search");
            let q = kit::field(ui, &k, Rect::from_min_max(pos2(r.left() + 46.0, r.top()), pos2(r.right() - 48.0, r.bottom())), id, &mut self.words, "Search albums and songs", true);
            if q.changed() { self.album = None; self.fresh_page = true; if matches!(self.page, Page::Home | Page::Queue | Page::Settings) { self.visit(ui.ctx(), Page::Albums, false); } }
            if !self.words.is_empty() && kit::key(ui, &k, pos2(r.right() - 25.0, r.center().y), 38.0, ic::CLOSE, "Clear the search", false, true).clicked() { self.words.clear(); self.fresh_page = true; ui.memory_mut(|m| m.request_focus(id)); }
        });
        if switch {
            let r = Rect::from_min_size(pos2(r.right() + 8.0, y), vec2(each * SUBS.len() as f32 + 8.0, TOP));
            glass.bar(&k, r, 100.0);
            let on = SUBS.iter().position(|x| x.0 == self.page).unwrap_or(0);
            let got = layer(ctx, "library pages", Order::Middle, r, |ui| {
                let x = kit::spring(ctx, Id::unique("library page"), on as f32, (0.78, 420.0)).x;
                let lit = Rect::from_min_size(pos2(r.left() + 4.0 + x * each, r.top() + 4.0), vec2(each, TOP - 8.0));
                kit::fill(ui.painter(), lit, 100.0, see(k.p.fg, 0.13));
                kit::rim(ui.painter(), lit, 100.0, 1.0, |t| white(0.22 - 0.16 * t));
                let mut got = None;
                for (i, s) in SUBS.iter().enumerate() {
                    let name = place(s.1).map_or("", |p| p.label);
                    let b = Rect::from_min_size(pos2(r.left() + 4.0 + i as f32 * each, r.top() + 4.0), vec2(each, TOP - 8.0));
                    let q = kit::named(ui, b, Id::unique(("library page", i)), name, Some(i == on), Sense::click());
                    if i != on { kit::glow(ui, &k, &q, b, 100.0); }
                    let near = (1.0 - (x - i as f32).abs()).clamp(0.0, 1.0);
                    kit::text(ui.painter(), b.center(), Align2::CENTER_CENTER, name, 14.0, 600.0, blend(k.p.muted, k.p.fg, near), each);
                    kit::ring(ui, &k, &q, b, 100.0);
                    if q.clicked() { got = Some(i); }
                }
                got
            });
            if let Some(i) = got { app.set.sub = SUBS[i].1.into(); self.via = "library"; self.visit(ctx, SUBS[i].0, i == on); }
        }
    }
    fn flip(&mut self, ctx: &Context, s: Sheet) { let open = self.sheet != Some(s); self.clear(ctx); if open { self.sheet = Some(s); } }

    /// The volume, as TurboMusic has it (VolumeButton.tsx): a click mutes and nothing comes out; held and pulled sideways it is a slider for as long as it is held.
    /// The keyboard opens it too. Answers how far the slider has come out to its left.
    fn volume(&self, ui: &mut Ui, app: &mut App, k: &Kit, glass: &mut Glass, at: Pos2, size: f32) -> f32 {
        #[derive(Clone, Copy)] struct Hold { x: f32, from: f32, moved: bool }
        let v = app.loudness();
        let id = ui.scope_id().with("volume");
        let (hold_id, slider) = (id.with("hold"), id.with("slider"));
        let label = if v > 0.0 { "Mute" } else { "Unmute" };
        let r = Rect::from_center_size(at, Vec2::splat(size));
        let q = ui.interact(r, id, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
        q.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let mut hold: Option<Hold> = ui.data(|d| d.get_temp(hold_id)).flatten();
        let (down, x) = (q.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down()), ui.input(|i| i.pointer.latest_pos()).map(|p| p.x));
        let mut mute = false;
        match (&mut hold, down, x) {
            (None, true, Some(x)) => hold = Some(Hold { x, from: v, moved: false }),
            (Some(h), true, Some(x)) => { h.moved |= (x - h.x).abs() >= 8.0; if h.moved { app.volume((h.from + (x - h.x) / 112.0).clamp(0.0, 1.0)); } }
            (Some(h), false, _) => { mute = !h.moved && q.contains_pointer(); hold = None; }
            // Enter, Space or a screen reader
            (None, ..) => mute = q.clicked() && !ui.input(|i| i.pointer.any_released()),
            _ => {}
        }
        ui.data_mut(|d| d.insert_temp(hold_id, hold));
        if mute { View::mute(ui.ctx(), app); }
        let pulled = hold.is_some_and(|h| h.moved);
        let out = kit::ease(ui.ctx(), id.with("out"), pulled || q.has_focus() || ui.memory(|m| m.has_focus(slider)), 0.2, 0.2);
        let s = kit::squeeze(ui, &q, if pulled { 1.0 } else { 0.88 });
        let round = Rect::from_center_size(at, Vec2::splat(size * s));
        kit::glow(ui, k, &q, round, size / 2.0 * s);
        let now = app.loudness();
        let icon = if now == 0.0 { ic::MUTED } else if now < 0.5 { ic::QUIET } else { ic::VOLUME };
        ic::draw(ui.painter(), icon, Rect::from_center_size(at, Vec2::splat(size * 0.46 * s)), if pulled || q.hovered() { k.p.fg } else { blend(k.p.muted, k.p.fg, 0.35) });
        kit::ring(ui, k, &q, round, size / 2.0);
        if out > 0.0 {
            let far = r.left() - 14.0;
            let line = Rect::from_min_max(pos2(far - (OUT - 30.0) * out, at.y - 14.0), pos2(far, at.y + 14.0));
            part(ui, line, "volume out", |ui| {
                ui.multiply_opacity(out);
                if let Some(s) = kit::slider(ui, k, glass, line, slider, now, "Volume", &|v| format!("{:.0}%", v * 100.0), 0.05, false) { app.volume(s.value); }
            });
        }
        out
    }
    fn docked(&mut self, ctx: &Context, app: &mut App, glass: &mut Glass, all: Rect) {
        let k = self.k.clone();
        let dock = places(&app.set.dock);
        let r = Rect::from_center_size(pos2(all.center().x, all.bottom() - EDGE - dock::HIGH / 2.0), vec2((all.width() - EDGE * 2.0).min(130.0 * dock.len() as f32), dock::HIGH));
        let spot = self.spot(&dock);
        let at = dock.iter().position(|p| *p == spot).unwrap_or(0);
        let tabs: Vec<Tab> = dock.iter().filter_map(|p| place(p)).map(|x| Tab { icon: ic::of(x.icon), label: x.label, count: "" }).collect();
        let got = layer(ctx, "dock", Order::Middle, r, |ui| self.dock.draw(ui, &k, glass, r, at, &tabs));
        if let Some(i) = got { self.go(ctx, app, dock[i]); }
        if std::mem::take(&mut self.dock.asked) { self.flip(ctx, Sheet::Dock); }
    }
    /// With nothing chosen here there is no player bar, so the way to another device's song is a button of its own.
    fn elsewhere(&mut self, ctx: &Context, app: &mut App, glass: &mut Glass, all: Rect) {
        if app.current().is_some() || app.connect.others().next().is_none() { return; }
        let k = self.k.clone();
        const SIDE: f32 = 52.0;
        let half = (all.width() - EDGE * 2.0).min(130.0 * places(&app.set.dock).len() as f32) / 2.0;
        let mut at = pos2(all.right() - EDGE - SIDE / 2.0, all.bottom() - EDGE - dock::HIGH / 2.0);
        // in a narrow window it goes over the dock
        if at.x - SIDE / 2.0 < all.center().x + half + 8.0 { at.y -= (dock::HIGH + SIDE) / 2.0 + 8.0; }
        let r = Rect::from_center_size(at, Vec2::splat(SIDE));
        glass.bar(&k, r, SIDE / 2.0);
        let got = layer(ctx, "elsewhere", Order::Middle, r, |ui| kit::key(ui, &k, at, 42.0, ic::of(Icon::Cast), "Play on a device", false, true));
        if got.clicked() { self.ask = Some(Ask { from: got.rect, worn: got.id, face: None, glass: false, title: "Play on a device".into(), items: devices_of(app), keyboard: got.has_focus(), sheet: false }); }
    }
    /// Which pages are in the dock, and their order.
    fn dock_sheet(&mut self, ui: &mut Ui, app: &mut App, at: Pos2, wide: f32) {
        const HIGH: f32 = 50.0;
        let k = self.k.clone();
        let list = chosen::choices(&app.set.dock, &DESKTOP);
        let n = list.iter().filter(|c| c.on).count();
        let (mut done, mut into) = (None, None);
        if let (Some(d), Some(p)) = (&mut self.mover, ui.input(|i| i.pointer.latest_pos())) { d.y = p.y - at.y - d.grab; into = Some(((d.y / HIGH).round().max(0.0) as usize).min(n - 1)); }
        let held = self.mover.as_ref().map(|d| (d.from, d.y));
        for i in (0..list.len()).filter(|i| held.is_none_or(|h| h.0 != *i)).chain(held.map(|h| h.0)) {
            let chosen::Choice { tab, on: chosen, fixed, full } = list[i];
            let id = tab.id;
            let mine = held.is_some_and(|h| h.0 == i);
            let to = match (held, into) { (Some((f, _)), Some(t)) if !mine && i < n => if f < i && i <= t { i - 1 } else if t <= i && i < f { i + 1 } else { i }, _ => i };
            let y = if mine { held.map_or(0.0, |h| h.1) } else { kit::spring(ui.ctx(), Id::unique(("dock page", id)), to as f32 * HIGH, (0.75, 500.0)).x };
            let row = Rect::from_min_size(pos2(at.x, at.y + y), vec2(wide, HIGH));
            let q = kit::named(ui, row, Id::unique(("dock choice", id)), &format!("{}{}", tab.label, if fixed { ", always in the dock" } else { "" }), Some(chosen), if fixed || full { Sense::hover() } else { Sense::click() });
            if mine { kit::fill(ui.painter(), row, 16.0, blend(k.p.surface, k.p.fg, 0.10)); kit::rim(ui.painter(), row, 16.0, 1.0, |t| white(0.28 - 0.2 * t)); } else if !fixed && !full { kit::glow(ui, &k, &q, row, 16.0); }
            let ink = if chosen { k.p.fg } else { k.p.muted };
            ic::draw(ui.painter(), ic::of(tab.icon), Rect::from_center_size(pos2(row.left() + 24.0, row.center().y), Vec2::splat(20.0)), ink);
            kit::text(ui.painter(), pos2(row.left() + 48.0, row.center().y), Align2::LEFT_CENTER, tab.label, 15.0, 550.0, ink, 160.0);
            if chosen { ic::draw(ui.painter(), ic::CHECK, Rect::from_center_size(pos2(row.right() - 66.0, row.center().y), Vec2::splat(18.0)), if fixed { see(k.p.muted, 0.6) } else { k.p.accent }); }
            kit::ring(ui, &k, &q, row.shrink(3.0), 13.0);
            if q.clicked() { app.set.dock = chosen::flip(&app.set.dock, &DESKTOP, id).into_iter().map(String::from).collect(); }
            if chosen {
                let grip = Rect::from_center_size(pos2(row.right() - 24.0, row.center().y), vec2(40.0, HIGH - 6.0));
                let g = kit::named(ui, grip, Id::unique(("dock grip", id)), &format!("Move {}: drag, or Alt and an arrow key", tab.label), None, Sense::drag()).on_hover_cursor(egui::CursorIcon::Grab);
                ic::draw(ui.painter(), ic::GRIP, Rect::from_center_size(grip.center(), Vec2::splat(18.0)), if mine || g.hovered() { k.p.fg } else { k.p.muted });
                kit::ring(ui, &k, &g, grip, 14.0);
                if g.drag_started() { let p = g.interact_pointer_pos().unwrap_or(row.center()); self.mover = Some(Drag { from: i, grab: p.y - row.top(), y: i as f32 * HIGH }); ui.ctx().request_repaint(); }
                if g.drag_stopped() && let (Some(d), Some(t)) = (self.mover.take(), into) { done = Some((d.from, t)); }
                if g.has_focus() || q.has_focus() {
                    let by = ui.input_mut(|k| k.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown) as isize - k.consume_key(egui::Modifiers::ALT, egui::Key::ArrowUp) as isize);
                    if by != 0 && (0..n as isize).contains(&(i as isize + by)) { done = Some((i, (i as isize + by) as usize)); }
                }
            }
        }
        if self.mover.is_some() && !ui.input(|i| i.pointer.any_down()) { self.mover = None; }
        if let Some((f, t)) = done { app.set.dock = chosen::shift(&app.set.dock, &DESKTOP, list[f].tab.id, t).into_iter().map(String::from).collect(); }
    }
    /// Thumb down, the rating, thumb up; and the memories, over them in the same width or beside them.
    fn rate(&mut self, ui: &mut Ui, app: &mut App, k: &Kit, id: &str, at: Pos2, big: f32, beside: bool) {
        let lib = app.lib.clone();
        let (Some(t), Some(d)) = (lib.track(id), app.described(id).map(|d| d.thumbs)) else { return };
        let m = app.mark(id);
        let half = BLOCK / 2.0 * big;
        let (thumbs, counter) = if beside { (at - vec2(half + 14.0 * big, 0.0), at + vec2(half + 14.0 * big, 0.0)) } else { (at + vec2(0.0, 15.0), at - vec2(0.0, 15.0)) };
        let end = half - 15.0 * big;
        for (x, key, up, ink) in [(-end, &d.down, false, self.k.p.bad), (end, &d.up, true, self.k.p.good)] {
            let on = key.on;
            // what is on is filled
            let icon = if !on { ic::of(key.icon) } else if up { ic::THUMB_UP_ON } else { ic::THUMB_DOWN_ON };
            let mut k = k.clone();
            if on { k.p.accent = ink; }
            // each press gives a little jump
            let jump = kit::spring(ui.ctx(), Id::unique(("thumb", up, beside)), if on { m.thumbs as f32 } else { 0.0 }, (0.35, 500.0));
            let q = kit::key(ui, &k, thumbs + vec2(x, -(jump.v * 0.12).clamp(-3.0, 3.0)), 30.0 * big, icon, &key.label, on, true);
            if q.clicked() { app.press(key); }
        }
        // the badge has one size everywhere; its colours are the app's own on any background
        kit::badge(ui.painter(), &self.k, thumbs.x + kit::BADGE / 2.0, thumbs.y, &pages::badge(t), false, m.thumbs);
        let n = &d.memories;
        ui.add_enabled_ui(n.less.enabled, |ui| if told_key(ui, k, counter - vec2(end, 0.0), 28.0 * big, &n.less).clicked() { app.press(&n.less); });
        let r = kit::text(ui.painter(), counter, Align2::CENTER_CENTER, &n.count.to_string(), 13.0 * big, 650.0, k.p.fg, 60.0);
        ui.interact(r.expand(6.0), Id::unique(("memories", beside)), Sense::hover()).on_hover_text("Memories").widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &n.said));
        if told_key(ui, k, counter + vec2(end, 0.0), 28.0 * big, &n.more).clicked() { app.press(&n.more); }
    }
    fn mute(ctx: &Context, app: &mut App) {
        let was = Id::unique("loud before");
        let v = app.loudness();
        if v > 0.0 { ctx.data_mut(|d| d.insert_temp(was, v)); app.volume(0.0); } else { let b = ctx.data(|d| d.get_temp(was)).unwrap_or(0.7); app.volume(b); }
    }

    fn bar(&mut self, ctx: &Context, app: &mut App, glass: &mut Glass, all: Rect, h: &Heard, now: f64) {
        let Some(t) = app.current().cloned() else { return };
        let Some(d) = app.described(&t.id) else { return };
        let k = self.k.clone();
        let r = Rect::from_min_size(pos2(all.left() + EDGE, all.bottom() - EDGE - dock::HIGH - 8.0 - BAR + (1.0 - self.up) * 40.0), vec2(all.width() - EDGE * 2.0, BAR));
        let seen = std::mem::replace(&mut glass.dim, 0.0);
        glass.dim = seen * self.up.clamp(0.0, 1.0);
        glass.bar(&k, r, k.l.bar);
        layer(ctx, "player", Order::Middle, r, |ui| {
            ui.multiply_opacity(self.up.clamp(0.0, 1.0));
            // pulled or scrolled up it becomes the full-screen player; what lies on it takes its own presses
            let pull = ui.interact(r, Id::unique("pull the bar"), Sense::drag());
            if pull.drag_started() { self.full.fresh(); }
            if (pull.dragged() || pull.drag_stopped()) && self.full.pulled(ctx, &pull, all.height(), false) && (self.sheet.is_some() || self.menu.is_some()) { self.clear(ctx); }
            if ui.rect_contains_pointer(r) && ctx.input(|i| i.smooth_scroll_delta.y) > 6.0 && !self.full.open { self.wheel.stop(); self.clear(ctx); self.full.show(None); ctx.request_repaint(); }
            let y = r.center().y;
            let side = (r.width() * 0.22).clamp(170.0, 330.0);
            let block = r.width() >= 960.0;
            let pic = Rect::from_min_size(pos2(r.left() + 12.0, y - 28.0), Vec2::splat(56.0));
            self.full.home = pic;
            // while the player opens or closes, the cover is on its way there
            if seen >= 1.0 { self.cover(ui, app, t.cover.as_deref(), pic, 16.0, false); }
            let area = Rect::from_min_max(pic.min, pos2(r.left() + side, pic.bottom()));
            let q = kit::press(ui, area, ui.scope_id().with("now"), &format!("Now playing: {}, {}. Open the player", t.title, t.artist_name));
            let x = pic.right() + 13.0;
            kit::text(ui.painter(), pos2(x, y - 10.0), Align2::LEFT_CENTER, &t.title, 15.0, 600.0, k.p.fg, area.right() - x);
            let on = turbomusic_client::connect::playing_on(&app.connect);
            kit::text(ui.painter(), pos2(x, y + 11.0), Align2::LEFT_CENTER, on.as_deref().unwrap_or(&t.artist_name), 13.0, if on.is_some() { 600.0 } else { 400.0 }, if on.is_some() { k.p.accent } else { k.p.muted }, area.right() - x);
            kit::ring(ui, &k, &q, area, 16.0);
            if q.clicked() { self.clear(ctx); self.full.show(q.has_focus().then_some(q.id)); ctx.request_repaint(); }
            self.context(ui, &q, &t.title, || menu_of(app, Asked { kind: "song", id: &t.id, buttons: true, marks: if block { Marks::None } else { Marks::All }, ..Default::default() }, None, None));
            // over the press on the cover and title, so that the line has its own
            if let Some(on) = &on {
                let l = kit::press(ui, Rect::from_min_max(pos2(x, y + 1.0), pos2(area.right(), pic.bottom())), ui.scope_id().with("where"), &format!("{on}. Play on a device"));
                kit::ring(ui, &k, &l, l.rect, 8.0);
                if l.clicked() { self.ask = Some(Ask { from: l.rect, worn: l.id, face: None, glass: false, title: "Play on a device".into(), items: devices_of(app), keyboard: l.has_focus(), sheet: false }); }
            }
            if block { self.rate(ui, app, &k, &t.id, pos2(r.left() + side + 12.0 + BLOCK / 2.0, y), 1.0, false); }
            // the right end
            let mut x = r.right() - 12.0 - 21.0;
            if kit::key(ui, &k, pos2(x, y), 42.0, ic::SOUND, "Sound", self.sheet == Some(Sheet::Sound), true).clicked() { self.flip(ctx, Sheet::Sound); }
            x -= 44.0;
            if kit::key(ui, &k, pos2(x, y), 42.0, ic::QUEUE, "Queue", self.sheet == Some(Sheet::Queue), true).clicked() { self.flip(ctx, Sheet::Queue); }
            let line = if r.width() > 860.0 { 104.0 } else { 70.0 };
            let v = app.loudness();
            let end = x - 21.0 - 12.0;
            if let Some(s) = kit::slider(ui, &k, glass, Rect::from_min_max(pos2(end - line, y - 14.0), pos2(end, y + 14.0)), Id::unique("bar volume"), v, "Volume", &|v| format!("{:.0}%", v * 100.0), 0.05, false) { app.volume(s.value); }
            x = end - line - 12.0 - 18.0;
            if kit::key(ui, &k, pos2(x, y), 36.0, if v == 0.0 { ic::MUTED } else if v < 0.5 { ic::QUIET } else { ic::VOLUME }, if v > 0.0 { "Mute" } else { "Unmute" }, false, true).clicked() { View::mute(ctx, app); }
            x -= 18.0;
            // the middle: the same way from both sides where there is room
            let (lo, hi) = (r.left() + side + 14.0 + if block { BLOCK + 12.0 } else { 0.0 }, x - 8.0);
            let mid = if r.center().x > lo + 130.0 && r.center().x < hi - 130.0 { r.center().x } else { (lo + hi) / 2.0 };
            let half = (mid - lo).min(hi - mid).min(290.0);
            let up = y - 12.0;
            let keys = &d.transport;
            if told_key(ui, &k, pos2(mid - 52.0, up), 40.0, &keys.back).clicked() { app.press(&keys.back); }
            let toggle = if app.playing() { &keys.toggle.pause } else { &keys.toggle.play };
            if kit::key(ui, &k, pos2(mid, up), 44.0, ic::of(toggle.icon), &toggle.label, true, false).clicked() { app.press(toggle); }
            if told_key(ui, &k, pos2(mid + 52.0, up), 40.0, &keys.next).clicked() { app.press(&keys.next); }
            let y = r.bottom() - 18.0;
            let long = if app.stopped() { 0.0 } else { h.length };
            // a moment after letting go the player still says the old place
            if self.scrub.is_some_and(|s| s.1 > 0.0 && (now - s.1 > 0.6 || (h.pos / long.max(0.1) - s.0 as f64).abs() < 0.01)) { self.scrub = None; }
            let at = self.scrub.map_or(if long > 0.0 { (h.pos / long) as f32 } else { 0.0 }, |s| s.0).clamp(0.0, 1.0);
            let t = Rect::from_min_max(pos2(mid - half + 54.0, y - 14.0), pos2(mid + half - 54.0, y + 14.0));
            kit::text(ui.painter(), pos2(t.left() - 18.0, y), Align2::RIGHT_CENTER, &clock(at as f64 * long), 12.0, 500.0, k.p.muted, 50.0);
            kit::text(ui.painter(), pos2(t.right() + 18.0, y), Align2::LEFT_CENTER, &if h.loading && !app.stopped() { "…".into() } else { clock(long) }, 12.0, 500.0, k.p.muted, 50.0);
            ui.add_enabled_ui(long > 0.0, |ui| {
                if let Some(s) = kit::slider(ui, &k, glass, t, Id::unique("seek"), at, d.seek.label, &|v| format!("{} of {}", clock(v as f64 * long), clock(long)), if long > 0.0 { (5.0 / long) as f32 } else { 0.05 }, false) {
                    if s.done { app.seek(s.value as f64 * long); self.scrub = Some((s.value, now)); } else { self.scrub = Some((s.value, 0.0)); }
                }
            });
        });
        glass.dim = seen;
    }

    fn pill(&mut self, ctx: &Context, app: &mut App, glass: &mut Glass, all: Rect) {
        // while the library comes in for the first time, that is said quietly
        let quiet = app.notice.is_none();
        let s = match &app.notice { Some((s, _)) => s.clone(), None if app.ready && app.reading && self.sheet.is_none() && self.page != Page::Settings => app.status.clone(), _ => return };
        let k = self.k.clone();
        let ink = if quiet { k.p.muted } else { k.p.fg };
        let g = ctx.fonts_mut(|f| f.layout_job(kit::job(&s, if quiet { 13.0 } else { 14.0 }, 550.0, ink, all.width() - 100.0)));
        let r = Rect::from_center_size(pos2(all.center().x, if self.full.open { all.bottom() - 34.0 } else { all.bottom() - self.low() - 30.0 - if self.sheet == Some(Sheet::Dock) { 74.0 + DESKTOP.places.len() as f32 * 50.0 + 4.0 } else { 0.0 } }), vec2(g.size().x + 40.0, 40.0));
        glass.bar(&k, r, 100.0);
        layer(ctx, "notice", Order::Middle, r, |ui| {
            let q = ui.interact(r, ui.scope_id().with("text"), Sense::hover());
            q.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &s));
            ui.painter().galley(r.center() - g.size() / 2.0, g, ink);
        });
    }

    fn sheets(&mut self, ctx: &Context, app: &mut App, glass: &mut Glass, all: Rect) {
        let open = self.sheet.is_some();
        let id = Id::unique("sheet");
        // it springs in and goes quickly
        let g = if open { kit::spring(ctx, id, 1.0, (0.78, 420.0)).x } else {
            let mut x: f32 = ctx.data_mut(|d| d.get_temp_mut_or(id, kit::Spring { x: 0.0, v: 0.0 }).x).min(1.0);
            x = (x - kit::dt(ctx) / 0.21).max(0.0);
            ctx.data_mut(|d| d.insert_temp(id, kit::Spring { x, v: 0.0 }));
            if x > 0.0 { ctx.request_repaint(); }
            x
        };
        if g <= 0.001 { return; }
        if let Some(s) = self.sheet { self.shown = s; }
        let what = self.shown;
        let wide = 388f32.min(all.width() - EDGE * 2.0);
        let top = all.top() + EDGE + TOP + 8.0;
        let foot = all.bottom() - self.low() - 8.0;
        let high = match what { Sheet::Sound => 324f32, Sheet::Queue => 560.0, Sheet::Dock => 74.0 + DESKTOP.places.len() as f32 * 50.0 }.min(foot - top);
        // the pages of the dock are chosen over the dock, the rest over the end of the player bar
        let x = if what == Sheet::Dock { all.center().x - wide / 2.0 } else { all.right() - EDGE - wide };
        let home = Rect::from_min_size(pos2(x, foot - high), vec2(wide, high));
        let r = home.translate(vec2(0.0, (1.0 - g) * 60.0));
        let seen = (g * 1.3).clamp(0.0, 1.0);
        glass.sheet(&self.k, r, 34.0, seen);
        let mut shut = false;
        layer(ctx, "a sheet", Order::Middle, r, |ui| {
            ui.multiply_opacity(seen);
            ui.set_clip_rect(r);
            let k = self.k.clone();
            kit::text(ui.painter(), pos2(r.left() + 24.0, r.top() + 34.0), Align2::LEFT_CENTER, match what { Sheet::Sound => "Sound", Sheet::Queue => "Queue", Sheet::Dock => "Pages in the dock" }, 20.0, 700.0, k.p.fg, r.width() - 130.0);
            shut = kit::key(ui, &k, pos2(r.right() - 32.0, r.top() + 34.0), 40.0, ic::CLOSE, "Close", false, true).clicked();
            self.on_sheet = true;
            if what == Sheet::Queue {
                let r = Rect::from_min_max(pos2(r.left(), r.top() + 58.0), pos2(r.right(), r.bottom() - 3.0));
                self.queue(ui, app, &k, Lay { r, head: 0.0, foot: 8.0, wide: r.width() - 20.0, name: 40.0, cards: false, small: true });
            } else if what == Sheet::Dock {
                self.dock_sheet(ui, app, pos2(r.left() + 12.0, r.top() + 62.0), r.width() - 24.0);
            } else {
                // on a small window the rest is scrolled to
                let body = Rect::from_min_max(pos2(r.left(), r.top() + 58.0), pos2(r.right(), r.bottom() - 6.0));
                let need = 260.0;
                part(ui, body, "body", |ui| { ui.set_clip_rect(body); ScrollArea::vertical().id_salt("sheet").auto_shrink(false).show(ui, |ui| {
                    let (b, _) = ui.allocate_exact_size(vec2(body.width(), need), Sense::hover());
                    let r = Rect::from_min_size(b.min - vec2(0.0, 58.0), r.size());
                    self.sound(ui, app, glass, r);
                }) });
            }
            self.on_sheet = false;
        });
        if std::mem::take(&mut self.shaping) { self.go(ctx, app, "settings"); shut = true; }
        if shut { self.sheet = None; }
    }

    fn queue_page(&mut self, ui: &mut Ui, app: &mut App, all: Rect) {
        let k = self.k.clone();
        self.queue(ui, app, &k, Lay { r: all, head: HEAD, foot: self.foot(), wide: (all.width() - 48.0).min(980.0), name: 48.0, cards: true, small: false });
    }
    /// What comes next, in `lay.r`. Used by the page and by the full-screen player.
    fn queue(&mut self, ui: &mut Ui, app: &mut App, k: &Kit, lay: Lay) {
        const HIGH: f32 = 52.0;
        // a card is a little larger than the rows on it, and the next heading stands clear of it
        let (pad, apart) = if lay.cards { (6.0, 18.0) } else { (0.0, 0.0) };
        let lib = app.lib.clone();
        let body = lay.r;
        let groups = app.lineups();
        if groups.is_empty() {
            let say = "Nothing is queued after this song";
            if lay.cards { self.nothing(ui, body, if app.current().is_some() { say } else { "The queue is empty" }); }
            else { kit::text(ui.painter(), body.center(), Align2::CENTER_CENTER, say, 15.0, 500.0, k.p.muted, body.width()); }
            return;
        }
        // where everything is: each lineup has a heading, and its songs unless it is folded
        struct Group { y: f32, open: f32, fold: String }
        let (mut heads, mut rows, mut end) = (Vec::with_capacity(groups.len()), Vec::new(), 0.0);
        let mut twice = std::collections::HashMap::new();
        for (gi, g) in groups.iter().enumerate() {
            if gi > 0 { end += apart; }
            let of = format!("{} {}", g.heading(false), g.name);
            let nth = twice.entry(of.clone()).and_modify(|n| *n += 1).or_insert(0);
            let fold = format!("{of} {nth}");
            let open = kit::ease(ui.ctx(), Id::unique(("fold", lay.cards, lay.small, &fold)), !self.folded.contains(&fold), 0.18, 0.18);
            let open = open * open * (3.0 - 2.0 * open);
            heads.push(Group { y: end, open, fold });
            end += lay.name;
            if open > 0.0 { rows.extend((0..g.ids.len()).map(|j| (end + pad + j as f32 * HIGH, gi, j))); }
            end += (g.ids.len() as f32 * HIGH + pad * 2.0) * open;
        }
        let all = rows.len();
        let place = |i: usize| rows[i].0;
        let split = |i: usize| { let (_, g, j) = rows[i]; (groups[g].part, groups[g].from + j) };
        let (mut done, mut act, mut mix, mut clear, mut fold, mut open) = (None, None, None, None, None, None);
        let salt = (lay.cards, lay.small);
        part(ui, body, ("queue", salt), |ui| {
            ui.set_clip_rect(body.intersect(ui.clip_rect()));
            let mut s = ScrollArea::vertical().id_salt(("queue", salt)).auto_shrink(false);
            if lay.cards && std::mem::take(&mut self.fresh_queue) { self.wheel.stop(); s = s.vertical_scroll_offset(0.0); }
            s.show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(body.width(), lay.head + end + 12.0 + lay.foot), Sense::hover());
                let r = Rect::from_min_size(pos2(r.center().x - lay.wide / 2.0, r.top() + lay.head), vec2(lay.wide, end));
                let window = ui.clip_rect();
                for (gi, (h, g)) in heads.iter().zip(groups.iter()).enumerate() {
                    let top = Rect::from_min_size(pos2(r.left(), r.top() + h.y), vec2(r.width(), lay.name));
                    if lay.cards && h.open > 0.0 { let high = (g.ids.len() as f32 * HIGH + pad * 2.0) * h.open; if high > 8.0 { kit::card(ui.painter(), k, Rect::from_min_size(top.left_bottom(), vec2(r.width(), high)), k.l.card.min(high / 2.0)); } }
                    if !window.intersects(top) { continue; }
                    part(ui, top, ("lineup", gi), |ui| {
                        let many = g.ids.len() > 1;
                        let y = top.center().y;
                        let words = g.heading(lay.small);
                        let q = kit::named(ui, top.with_max_x(top.right() - if many { 84.0 } else { 44.0 }), Id::unique(("lineup", salt, gi)), &format!("{words} {}, {}", if lay.small { "" } else { &g.name }, plural(g.ids.len())), Some(h.open > 0.5), Sense::click());
                        // the arrow turns as the lineup folds
                        let (c, turn) = (pos2(top.left() + 14.0, y), egui::emath::Rot2::from_angle((h.open - 1.0) * std::f32::consts::FRAC_PI_2));
                        let ink = if q.hovered() { k.p.fg } else { k.p.muted };
                        ui.painter().add(egui::Shape::line([vec2(-4.2, -2.1), vec2(0.0, 2.1), vec2(4.2, -2.1)].map(|v| c + turn * v).into(), egui::Stroke::new(1.6, ink)));
                        let w = kit::text(ui.painter(), pos2(top.left() + 28.0, y), Align2::LEFT_CENTER, &words, 11.5, 650.0, ink, q.rect.right() - top.left() - 34.0);
                        if !lay.small {
                            let room = q.rect.right() - w.right() - 8.0;
                            let to = if g.kind.as_deref() == Some("Album") { g.ids.first().and_then(|i| lib.track(i)).and_then(|t| t.album_id.clone()).filter(|a| lib.album(a).is_some_and(|a| a.title == g.name)) } else { None };
                            let n = kit::text(ui.painter(), pos2(w.right() + 7.0, y), Align2::LEFT_CENTER, &g.name, 14.5, 600.0, k.p.fg, room);
                            if let Some(a) = to {
                                let l = kit::press(ui, n.expand2(vec2(4.0, 8.0)), Id::unique(("lineup from", salt, gi)), &format!("Go to {}", g.name));
                                if l.hovered() || l.has_focus() { ui.painter().hline(n.x_range(), n.bottom() - 1.0, egui::Stroke::new(1.0, k.p.fg)); }
                                if l.clicked() { open = Some(a); }
                            }
                        }
                        kit::ring(ui, k, &q, q.rect.shrink(4.0), 12.0);
                        if q.clicked() { fold = Some(h.fold.clone()); }
                        if many && kit::key(ui, k, pos2(top.right() - 62.0, y), 38.0, ic::SHUFFLE, "Shuffle this lineup", false, true).clicked() { mix = Some(gi); }
                        if kit::key(ui, k, pos2(top.right() - 22.0, y), 38.0, ic::REMOVE, "Clear this lineup", false, true).clicked() { clear = Some(gi); }
                    });
                }
                let pointer = ui.input(|i| i.pointer.latest_pos());
                let mut into = None;
                if let (Some(d), Some(p)) = (&mut self.drag, pointer) {
                    d.y = p.y - r.top() - d.grab;
                    let c = d.y + HIGH / 2.0;
                    into = (0..all).min_by(|a, b| (place(*a) + HIGH / 2.0 - c).abs().total_cmp(&(place(*b) + HIGH / 2.0 - c).abs()));
                    // near an edge the list goes along
                    let (hi, lo) = (body.top() + lay.head.min(80.0) + 40.0, body.bottom() - lay.foot * 0.9 - 40.0);
                    let pull = ((hi - p.y).max(0.0) - (p.y - lo).max(0.0)).clamp(-40.0, 40.0);
                    if pull != 0.0 { ui.scroll_with_delta(vec2(0.0, pull * 14.0 * kit::dt(ui.ctx()))); ui.ctx().request_repaint(); }
                }
                let held = self.drag.as_ref().map(|d| (d.from, d.y));
                // only those that are seen: there can be many thousands
                let first = rows.partition_point(|x| r.top() + x.0 < window.top() - HIGH * 2.0);
                let last = rows.partition_point(|x| r.top() + x.0 < window.bottom() + HIGH);
                let order: Vec<usize> = (first..last).filter(|i| held.is_none_or(|h| h.0 != *i)).chain(held.map(|h| h.0).filter(|h| *h < all)).collect();
                for i in order {
                    let (p, j) = split(i);
                    let (_, gi, at) = rows[i];
                    let id = groups[gi].ids[at].clone();
                    let mine = held.is_some_and(|h| h.0 == i);
                    // the others make room
                    let to = match (held, into) { (Some((f, _)), Some(t)) if !mine => if f < i && i <= t { place(i - 1) } else if t <= i && i < f { place(i + 1) } else { place(i) }, _ => place(i) } - place(i);
                    let off = kit::spring(ui.ctx(), Id::unique(("queue row", salt, self.drags, i)), to, (0.75, 500.0)).x;
                    let y = if mine { held.map_or(0.0, |h| h.1) } else { place(i) + off };
                    let row = Rect::from_min_size(pos2(r.left() + pad, r.top() + y), vec2(r.width() - pad * 2.0, HIGH));
                    if !mine && !body.expand(HIGH).intersects(row) { continue; }
                    let Some(t) = lib.track(&id) else { continue };
                    let h = &heads[gi];
                    ui.set_clip_rect(if h.open < 1.0 { let top = r.top() + h.y + lay.name; window.intersect(Rect::from_x_y_ranges(window.x_range(), top..=top + (groups[gi].ids.len() as f32 * HIGH + pad * 2.0) * h.open)) } else { window });
                    let q = kit::press(ui, row, Id::unique(("queue song", salt, i)), &format!("{}, {}, number {} in the queue", t.title, t.artist_name, i + 1));
                    if q.gained_focus() { ui.scroll_to_rect(row.expand2(vec2(0.0, 90.0)), None); }
                    if mine { for i in 1..6 { kit::fill(ui.painter(), row.translate(vec2(0.0, 3.0)).expand(i as f32 * 2.0), 16.0 + i as f32 * 2.0, Color32::from_black_alpha(14)); } kit::fill(ui.painter(), row, 16.0, blend(k.p.surface, k.p.fg, 0.10)); kit::rim(ui.painter(), row, 16.0, 1.0, |t| white(0.28 - 0.2 * t)); } else { kit::glow(ui, k, &q, row, 16.0); }
                    self.cover(ui, app, t.cover.as_deref(), Rect::from_min_size(pos2(row.left() + 7.0, row.center().y - 19.0), Vec2::splat(38.0)), 9.0, false);
                    let x = row.left() + 56.0;
                    kit::text(ui.painter(), pos2(x, row.center().y - 9.0), Align2::LEFT_CENTER, &t.title, 14.5, 550.0, k.p.fg, row.right() - 48.0 - x);
                    kit::text(ui.painter(), pos2(x, row.center().y + 10.0), Align2::LEFT_CENTER, &t.artist_name, 12.5, 400.0, k.p.muted, row.right() - 48.0 - x);
                    kit::ring(ui, k, &q, row.shrink(3.0), 13.0);
                    let grip = Rect::from_center_size(pos2(row.right() - 24.0, row.center().y), vec2(40.0, HIGH - 6.0));
                    let g = kit::named(ui, grip, Id::unique(("grip", salt, i)), &format!("Move {}: drag, or Alt and an arrow key", t.title), None, Sense::drag()).on_hover_cursor(if held.is_some() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
                    ic::draw(ui.painter(), ic::GRIP, Rect::from_center_size(grip.center(), Vec2::splat(18.0)), if mine || g.hovered() { k.p.fg } else { k.p.muted });
                    kit::ring(ui, k, &g, grip, 14.0);
                    if g.drag_started() { let p = g.interact_pointer_pos().unwrap_or(row.center()); self.drag = Some(Drag { from: i, grab: p.y - row.top(), y: place(i) }); ui.ctx().request_repaint(); }
                    if g.drag_stopped() { if let (Some(d), Some(t)) = (self.drag.take(), into) { done = Some((d.from, t)); ui.memory_mut(|m| m.request_focus(Id::unique(("grip", salt, t)))); } }
                    if (q.has_focus() || g.has_focus()) && self.menu.is_none() {
                        let by = ui.input_mut(|k| k.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown) as isize - k.consume_key(egui::Modifiers::ALT, egui::Key::ArrowUp) as isize);
                        let to = i as isize + by;
                        if by != 0 && (0..all as isize).contains(&to) { done = Some((i, to as usize)); let id = Id::unique((if g.has_focus() { "grip" } else { "queue song" }, salt, to as usize)); ui.memory_mut(|m| m.request_focus(id)); }
                    }
                    if q.clicked() { act = Some((p, j)); }
                    self.context(ui, &q, &t.title, || menu_of(app, Asked { kind: "song", id: &t.id, queued: true, ..Default::default() }, None, Some((p, j))));
                }
                ui.set_clip_rect(window);
            });
        });
        if let Some(f) = fold && !self.folded.remove(&f) { self.folded.insert(f); }
        if let Some(g) = mix.map(|i| &groups[i]) { app.mix(g.part, g.from, g.ids.len()); self.drags += 1; }
        if let Some(g) = clear.map(|i| &groups[i]) { app.clear(g.part, g.from, g.ids.len()); self.drags += 1; }
        if let Some(a) = open { self.open_album(ui.ctx(), &a); }
        if self.drag.is_some() && !ui.input(|i| i.pointer.any_down()) { self.drag = None; self.drags += 1; }
        // counted without the song itself, in the lineup of the one it goes before or after
        if let Some((f, t)) = done { self.drags += 1; let (a, b) = (split(f), split(t)); app.shift(a, (b.0, b.1 + usize::from(a.0 != b.0 && t > f))); }
        if let Some((p, j)) = act { app.jump(p, j); self.drags += 1; }
    }

    fn sound(&mut self, ui: &mut Ui, app: &mut App, glass: &mut Glass, r: Rect) {
        let k = self.k.clone();
        let set = app.set.sound;
        let now = set.preset().and_then(|p| sound::PRESETS.iter().position(|x| x.id == p.id));
        let name = if !set.on { "Off" } else { now.map_or("Your own", |i| sound::PRESETS[i].label) };
        let (q, _) = kit::button(ui, &k, pos2(r.left() + 20.0, r.top() + 64.0), &format!("Equaliser: {name}"), Some(ic::SOUND), false);
        if q.clicked() { self.ask = Some(Ask { from: q.rect, worn: q.id, face: None, glass: false, title: "Equaliser".into(), items: sound::PRESETS.iter().enumerate().map(|(i, p)| choice(p.label, set.on && now == Some(i), Act::Preset(i))).collect(), keyboard: q.has_focus(), sheet: true }); }
        let (more, _) = kit::button(ui, &k, pos2(r.left() + 20.0, r.top() + 120.0), "All sound settings", None, false);
        if more.clicked() { self.ask = None; self.shaping = true; }
        // there is no other device without a server
        if !app.connect.me.is_empty() {
            let (other, _) = kit::button(ui, &k, pos2(r.left() + 20.0, r.top() + 176.0), "Play on a device", Some(ic::of(Icon::Cast)), false);
            if other.clicked() {
                let items = devices_of(app);
                if items.is_empty() { app.say(turbomusic_client::connect::EMPTY); } else { self.ask = Some(Ask { from: other.rect, worn: other.id, face: None, glass: false, title: "Play on a device".into(), items, keyboard: other.has_focus(), sheet: true }); }
            }
        }
        let y = r.top() + 240.0;
        kit::text(ui.painter(), pos2(r.left() + 24.0, y), Align2::LEFT_CENTER, "Crossfade", 15.0, 600.0, k.p.fg, 200.0);
        let sec = app.set.crossfade;
        let says = |v: f32| { let s = (v * 24.0).round() / 2.0; if s == 0.0 { "Off, songs follow without a gap".to_string() } else { format!("{s} s") } };
        kit::text(ui.painter(), pos2(r.right() - 24.0, y), Align2::RIGHT_CENTER, &says(sec as f32 / 12.0), 13.0, 500.0, k.p.muted, 230.0);
        if let Some(s) = kit::slider(ui, &k, glass, Rect::from_min_max(pos2(r.left() + 30.0, y + 14.0), pos2(r.right() - 30.0, y + 42.0)), Id::unique("crossfade"), sec as f32 / 12.0, "Crossfade", &says, 1.0 / 24.0, false) { let v = (s.value as f64 * 24.0).round() / 2.0; if v != sec { app.crossfade(v); } }
        let d = app.player.device();
        kit::text(ui.painter(), pos2(r.left() + 24.0, y + 60.0), Align2::LEFT_CENTER, &if d.is_empty() { "The sound card is opened when something plays".into() } else if d.starts_with("no sound") { "No sound card was found: songs run in silence".into() } else { format!("Playing through {d}") }, 12.0, 400.0, k.p.muted, r.width() - 48.0);
    }

    /// Settings is a shared page (`turbomusic-pages`), drawn by the engine's painter inside this window; here are only what it shows and what its actions do.
    fn settings_window(&self, app: &App, now: f64) -> Window {
        use crate::update::State as S;
        let title = format!("{} {}", crate::TITLE, crate::VERSION);
        let home = app.set.server.as_ref().map(|s| {
            let n = times::thousands;
            let many = |c: usize, of: &str| format!("{} {of}{}", n(c), if c == 1 { "" } else { "s" });
            let say = if app.status.is_empty() { format!("{}, {}", many(app.lib.albums.len(), "album"), many(app.lib.tracks().count(), "song")) } else { app.status.clone() };
            settings::Home { host: s.url.split("//").nth(1).unwrap_or(&s.url).to_owned(), say }
        });
        let state = app.updates.state();
        let say = match &state { S::Off | S::Idle => String::new(), S::Looking => "Looking for a newer one…".into(), S::Newest => "This is the newest".into(), S::Getting(v, n) => format!("Getting {v}: {n}%"), S::Ready(v) => format!("{v} is ready"), S::Asking(_) => "Waiting for your password…".into(), S::Again => "Starting again…".into(), S::Failed(e, None) => e.clone(), S::Failed(e, Some(c)) => format!("{e}. In a terminal: {c}") };
        let press = match &state { S::Ready(_) | S::Asking(_) | S::Again => Some("Restart to update"), S::Failed(_, Some(_)) => Some("Copy the command"), S::Off => None, _ => Some("Look for updates") };
        let update = settings::Update { say, failed: matches!(state, S::Failed(..)), press: press.map(|p| (p.to_owned(), matches!(state, S::Ready(_)))) };
        let mut lines = times::lines(&title);
        if app.covers.gone() > 0 { lines.push(format!("Covers that could not be had so far: {}", times::thousands(app.covers.gone()))); }
        let colours = self.palettes.iter().map(|(id, p)| (id.clone(), format!("#{:02x}{:02x}{:02x}", p.accent.r(), p.accent.g(), p.accent.b()))).collect();
        let shown = settings::State { home, bad_code: self.code_error, colours, colour: app.set.palette.clone(), zoom: app.set.zoom, motion: app.set.motion.clone(), dock: true, sound: Some(self.sound_card(app)), version: title, update, times: lines, copied: now - self.copied < 2.0, can_read_again: !app.reading, feedback: Some(settings::Feedback { on: app.set.feedback, repo: app.set.feedback_repo.clone(), token: !app.set.feedback_token.is_empty() }) };
        let mut screen = settings::page(&shown);
        // the search box stands where a title would
        screen.title.clear();
        Window { key: format!("settings {}", self.visits), depth: 0, tab: "settings".into(), tabs: turbo_screens::Tabs::none(), screen, running: Vec::new(), again: None }
    }

    fn sound_card(&self, app: &App) -> settings::Sound {
        let s = app.set.sound;
        let named = |hz: f32| if hz >= 1000.0 { format!("{} kHz", hz / 1000.0) } else { format!("{hz} Hz") };
        settings::Sound { on: s.on, preset: s.preset().map(|p| p.id.to_owned()), presets: sound::PRESETS.iter().map(|p| (p.id.to_owned(), p.label.to_owned())).collect(), bands: sound::FREQS.iter().zip(s.bands).map(|(hz, db)| (named(*hz), db)).collect(), range: sound::RANGE, bass: (s.bass, sound::BASS_MOST), soft: (s.soft, sound::SOFT_MOST), level: s.preamp, open: self.all_bands, changed: s.changed() }
    }

    fn settings_heard(&mut self, ctx: &Context, app: &mut App, sent: Vec<Sent>, now: f64) {
        use crate::update::State as S;
        use settings::Deed;
        for s in sent {
            let Some(deed) = settings::heard(&s.act, &s.value, &s.fields) else { continue };
            ctx.request_repaint();
            match deed {
                Deed::Disconnect => { app.connect(None); self.album = None; }
                Deed::Connect(code) => match Server::from_code(&code) { Some(x) => { app.connect(Some(x)); self.code_error = false; self.album = None; self.words.clear(); } None => self.code_error = true },
                Deed::Colour(c) => app.set.palette = c,
                Deed::Zoom(by) => ctx.set_zoom_factor(((app.set.zoom + by as f32 * 0.1) * 10.0).round().clamp(5.0, 25.0) / 10.0),
                Deed::Motion(m) => app.set.motion = m,
                Deed::Dock => self.flip(ctx, Sheet::Dock),
                Deed::Update => match app.updates.state() { S::Ready(_) => app.updates.install(), S::Failed(_, Some(c)) => ctx.copy_text(c), S::Asking(_) | S::Again => {} _ => app.updates.look() },
                Deed::Web => app.web("/"),
                Deed::Copy => { let mut lines = times::lines(&format!("{} {}", crate::TITLE, crate::VERSION)); if app.covers.gone() > 0 { lines.push(format!("Covers that could not be had so far: {}", times::thousands(app.covers.gone()))); } ctx.copy_text(lines.join("\n")); self.copied = now; }
                Deed::ReadAgain => app.read_again(),
                Deed::Feedback(on) => app.set.feedback = on,
                Deed::Repo(r) => app.set.feedback_repo = r,
                // an empty box with "Save" keeps the one there is
                Deed::Token(t) => if !t.is_empty() { app.set.feedback_token = t },
                Deed::ForgetToken => app.set.feedback_token.clear(),
                Deed::Bands(open) => self.all_bands = open,
                Deed::Equaliser(on) => app.sound(sound::Sound { on, ..app.set.sound }),
                Deed::Preset(id) => { let mut s = app.set.sound; s.take(&id); app.sound(s); }
                Deed::Bass(v) => app.sound(sound::Sound { bass: v.round().clamp(0.0, sound::BASS_MOST), ..app.set.sound }),
                Deed::Soft(v) => app.sound(sound::Sound { soft: v.round().clamp(0.0, sound::SOFT_MOST), ..app.set.sound }),
                Deed::Level(v) => app.sound(sound::Sound { preamp: v.round().clamp(-sound::RANGE, sound::RANGE), ..app.set.sound }),
                Deed::Band(i, v) => { let mut s = app.set.sound; if let Some(b) = s.bands.get_mut(i) { *b = ((v * 2.0).round() / 2.0).clamp(-sound::RANGE, sound::RANGE); } app.sound(s); }
                Deed::Flat => { let mut s = app.set.sound; s.reset(); app.sound(s); }
            }
        }
        // "Copied" goes back to "Copy" by itself
        if now - self.copied < 2.0 { ctx.request_repaint_after_secs(0.5); }
    }

    fn settings_page(&mut self, ui: &mut Ui, app: &mut App, glass: &mut Glass, all: Rect, now: f64, live: bool) -> bool {
        let ctx = ui.ctx().clone();
        if std::mem::take(&mut self.fresh_settings) { self.wheel.stop(); self.visits += 1; }
        let window = self.settings_window(app, now);
        let g = came((now - self.since) as f32);
        if g < 0.999 && now - self.since < 1.5 { ctx.request_repaint(); }
        let room = Rect::from_min_max(pos2(all.left(), all.top() + HEAD - 14.0), all.max).translate(vec2(0.0, (1.0 - g) * 34.0));
        let foot = self.foot();
        let sent = ui.scope(|ui| { if !live { ui.disable(); } ui.multiply_opacity((g * 1.4).min(1.0)); self.painter.draw_in(ui, room, foot, glass, &window) }).inner;
        self.settings_heard(&ctx, app, sent, now);
        self.painter.covers(&window)
    }

    fn menus(&mut self, ctx: &Context, app: &mut App, glass: &mut Glass, all: Rect) {
        let ask = self.ask.take();
        if ask.as_ref().is_some_and(|a| !a.sheet) { self.sheet = None; self.drag = None; }
        // pressed again while it goes back: it turns round where it is
        if let (Some(a), Some(m)) = (&ask, &mut self.menu) && m.goo.closing() { if m.worn == a.worn && m.face.is_some() { m.goo.again(); m.items = a.items.clone(); } else { self.menu = None; } }
        if let (Some(a), None) = (ask, &self.menu) {
            let high = 14.0 + if a.title.is_empty() { 0.0 } else { 32.0 } + a.items.len() as f32 * ROW;
            let panel = turbo_egui::goo::place(a.from, vec2(WIDE, high.min(all.height() - 20.0)), all, self.k.l.glass);
            self.menu = Some(Menu { goo: Goo::new(a.from, panel, self.k.l.menu, a.glass), side: None, over: (None, 0.0), into: false, worn: a.worn, face: a.face, title: a.title, items: a.items, back: a.keyboard.then_some(a.worn), fresh: a.keyboard });
            ctx.request_repaint();
        }
        let Some(mut m) = self.menu.take() else { return };
        if !m.goo.step(kit::dt(ctx)) { if let Some(b) = m.back { ctx.memory_mut(|x| x.request_focus(b)); } ctx.request_repaint(); return; }
        if m.goo.closing() && let Some(s) = &mut m.side { s.follow(m.goo.menu_rect()); }
        if let Some(s) = &mut m.side { if !s.step(kit::dt(ctx)) { m.side = None; } else if s.moving() { ctx.request_repaint(); } }
        if m.goo.moving() { ctx.request_repaint(); }
        let k = self.k.clone();
        // a side menu takes the place of what hung on the button, which is gone by then
        let (body, neck) = m.side.as_ref().map_or((m.goo.tail, m.goo.neck), |s| (s.blob, s.neck));
        glass.goo = Some(GooShape { body, menu: m.goo.menu, neck, fill: see(k.p.surface, if k.p.dark { 0.40 } else { 0.60 }), bend: m.goo.bend(), loose: m.goo.loose() });
        let (mut told, mut beside) = (Told::default(), Told::default());
        let mut out = false;
        let now = ctx.input(|i| i.time);
        egui::Area::new(Id::unique("menu")).order(Order::Foreground).fixed_pos(all.min).constrain(false).fade_in(false).interactable(!m.goo.closing()).show(ctx, |ui| {
            let layer = ui.layer_id();
            // on its way back it is no longer in the way of anything
            let open = !m.goo.closing();
            if open { ctx.memory_mut(|x| x.set_modal_layer(layer)); }
            ui.set_clip_rect(all);
            let q = ui.allocate_rect(all, if open { Sense::click() } else { Sense::hover() });
            out = q.clicked() || q.secondary_clicked();
            // what lay on the button goes along and fades
            if let Some(f) = m.face && m.goo.face() > 0.0 { ic::draw(ui.painter(), f, Rect::from_center_size(m.goo.home() + m.goo.along(), Vec2::splat(m.goo.size() * 0.46)), see(k.p.fg, m.goo.face())); }
            let p = m.goo.panel;
            if open { ui.interact(p, ui.scope_id().with("panel"), Sense::click()); }
            ui.set_clip_rect(m.goo.menu_rect().intersect(all));
            // the rows ride along with the glass
            let ride = m.goo.ride();
            let mut y = p.top() + 7.0;
            if !m.title.is_empty() { kit::text(ui.painter(), pos2(p.left() + 19.0, y + 16.0) + ride, Align2::LEFT_CENTER, &m.title, 12.0, 550.0, see(k.p.muted, m.goo.row(0)), WIDE - 38.0); y += 32.0; }
            let first = std::mem::take(&mut m.fresh);
            let open_side = m.side.as_ref().filter(|s| s.want).map(|s| s.row);
            told = rows(ui, &k, &m.items, "menu row", p.left(), y, ride, m.goo.menu_rect().intersect(all), first, open_side, |i| m.goo.row(i));
            if let Some(s) = &m.side && let Some(Item { look: Look::Group(under), .. }) = m.items.get(s.row) {
                if open && s.want { ui.interact(s.panel, ui.scope_id().with("side panel"), Sense::click()); }
                let into = std::mem::take(&mut m.into);
                beside = rows(ui, &k, under, "side row", s.panel.left(), s.panel.top() + 7.0, Vec2::ZERO, s.rect().intersect(all), into, None, |i| s.row(i));
                // on the way over to it the pointer may cross other lines
                if ui.rect_contains_pointer(s.panel.expand(8.0)) { told.over = Some(s.row); }
            }
        });
        if !m.goo.closing() {
            if told.over != m.over.0 { m.over = (told.over, now); }
            let since = now - m.over.1;
            let group = |i: usize| matches!(m.items.get(i), Some(Item { look: Look::Group(_), .. }));
            let shown = m.side.as_ref().filter(|s| s.want).map(|s| s.row);
            // the pointer rests on a line: its group opens, or another line's closes
            let rests = m.over.0.filter(|i| shown != Some(*i)).filter(|i| if since >= if shown.is_some() { 0.22 } else { 0.12 } { true } else { if group(*i) || shown.is_some() { ctx.request_repaint(); } false });
            let ask = told.open.or(rests.filter(|i| group(*i) && !m.goo.moving()).map(|i| (i, false)));
            if let Some((i, keyboard)) = ask {
                match &mut m.side {
                    Some(s) if s.row == i => { s.want = true; m.into |= keyboard; }
                    // one at a time: the other goes in first
                    Some(s) => { s.want = false; ctx.request_repaint(); }
                    None => if let Look::Group(under) = &m.items[i].look {
                        let p = m.goo.panel;
                        let line = Rect::from_min_size(pos2(p.left(), p.top() + 7.0 + if m.title.is_empty() { 0.0 } else { 32.0 } + i as f32 * ROW), vec2(WIDE, ROW));
                        let high = 14.0 + under.len() as f32 * ROW;
                        let x = if p.right() + 6.0 + WIDE <= all.right() - 10.0 || p.left() < WIDE + 16.0 { p.right() + 6.0 } else { p.left() - 6.0 - WIDE };
                        let y = (line.top() - 7.0).min(all.bottom() - 10.0 - high).max(all.top() + 10.0);
                        m.side = Some(Side::new(i, line, Rect::from_min_size(pos2(x, y), vec2(WIDE, high)), k.l.menu));
                        m.into = keyboard;
                        ctx.request_repaint();
                    }
                }
            } else if beside.back && let Some(s) = &mut m.side { s.want = false; ctx.memory_mut(|x| x.request_focus(Id::unique(("menu row", s.row)))); }
            else if rests.is_some() && let Some(s) = &mut m.side { s.want = false; ctx.request_repaint(); }
        }
        let chosen = beside.act.or(told.act).filter(|_| !m.goo.closing());
        if out || chosen.as_ref().is_some_and(|c| c.1.is_none()) { m.goo.close(); ctx.request_repaint(); }
        if let Some((a, again)) = chosen {
            self.act(ctx, app, a);
            // the switch and the counter stay, and the lines follow them
            if let Some(t) = again { m.items = t.items(app); }
        }
        self.menu = Some(m);
    }
}
