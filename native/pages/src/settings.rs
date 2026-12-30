//! The Settings page. `page` describes it from what the platform knows; `heard` turns what comes back into a `Deed` for the platform to do.
//! What a platform cannot do it leaves empty (no update button, no dock), and the part is not there.
use serde_json::Value;
use turbo_screens::*;

pages! { Settings { Server, Looks, About, Feedback, Times } }

/// The home this device is connected to: its name, and what it holds or what is happening.
#[derive(Clone, Default)]
pub struct Home { pub host: String, pub say: String }
/// What the app knows about newer versions of itself. `press`: the one button, and whether it is the thing to do now.
#[derive(Clone, Default)]
pub struct Update { pub say: String, pub failed: bool, pub press: Option<(String, bool)> }

/// The feedback toolbar's card: its switch, where it sends to, and whether a token is kept (never the token itself).
#[derive(Clone, Default)]
pub struct Feedback { pub on: bool, pub repo: String, pub token: bool }

#[derive(Clone, Default)]
pub struct State {
    /// none: not paired yet
    pub home: Option<Home>,
    /// the pairing code last tried was not one
    pub bad_code: bool,
    /// the colours there are: id and accent as #rrggbb
    pub colours: Vec<(String, String)>,
    pub colour: String,
    pub zoom: f32,
    /// "desktop", "full" or "less"
    pub motion: String,
    /// the dock's pages can be chosen here
    pub dock: bool,
    /// the app's name and version
    pub version: String,
    pub update: Update,
    /// how long things took; the first line is the version
    pub times: Vec<String>,
    pub copied: bool,
    pub can_read_again: bool,
    /// none: the platform has no feedback toolbar
    pub feedback: Option<Feedback>,
}

#[derive(Debug, PartialEq)]
pub enum Deed { Disconnect, Connect(String), Colour(String), Zoom(i32), Motion(String), Dock, Update, Web, Copy, ReadAgain, Feedback(bool), Repo(String), Token(String), ForgetToken }

fn server(s: &State) -> Vec<Part> {
    match &s.home {
        Some(h) => vec![text(Tone::Title, &h.host), quiet(&h.say), Part::Buttons { buttons: vec![button("Disconnect", act("disconnect"))] }],
        None => {
            let mut all = vec![text(Tone::Title, "Your server"), quiet("Paste a pairing code: in the web app under Settings, Server, Pair a device. The music here until then is made up.")];
            all.push(Part::Field { field: input("code", "Pairing code", "", Typing::Code), save: Some(button("Connect", act("connect")).strong()), live: None, left: None });
            if s.bad_code { all.push(text(Tone::Bad, "This is not a pairing code: it starts with CUR1-")); }
            all
        }
    }
}

fn looks(s: &State) -> Vec<Part> {
    let z = (s.zoom * 100.0).round();
    let mut all = vec![
        text(Tone::Plain, "Colour"),
        Part::Swatches { options: s.colours.iter().enumerate().map(|(i, (id, c))| Swatch { id: id.clone(), label: format!("Colour {}", i + 1), colour: c.clone(), inner: String::new() }).collect(), on: s.colour.clone(), act: act("colour") },
        Part::Number { label: "Size".into(), note: String::new(), amount: Amount { text: format!("{z}%"), unit: String::new(), of: "Size".into(), less: (z > 50.0).then(|| act("smaller")), more: (z < 250.0).then(|| act("larger")), set: None } },
        pick("Movement", options([("desktop", "As on your desktop"), ("full", "All of it"), ("less", "Less, and no blur")]), s.motion.clone(), act("motion")),
    ];
    if s.dock { all.push(Part::Buttons { buttons: vec![button("Choose the dock's pages", act("dock"))] }); }
    all
}

fn about(s: &State) -> Vec<Part> {
    let mut all = vec![text(Tone::Title, &s.version)];
    if !s.update.say.is_empty() { all.push(text(if s.update.failed { Tone::Bad } else { Tone::Quiet }, &s.update.say)); }
    let mut buttons: Vec<Button> = s.update.press.iter().map(|(label, now)| button(label.clone(), act("update")).tone(if *now { Tone::Strong } else { Tone::Plain })).collect();
    if s.home.is_some() { buttons.push(button("Open the web app", act("web"))); }
    if !buttons.is_empty() { all.push(Part::Buttons { buttons }); }
    if s.home.is_some() { all.push(quiet("Ranking, stats, playlists, notes, editing and imports are in the web app for now.")); }
    all
}

fn feedback(s: &State) -> Vec<Part> {
    let Some(f) = &s.feedback else { return Vec::new() };
    let mut all = vec![Part::Switch { label: "Feedback toolbar".into(), note: "Draw on the app and send it to a private repository of yours".into(), on: f.on, act: act("feedback") }];
    if f.on {
        all.push(Part::Field { field: input("repo", "Repository", &f.repo, Typing::Address), save: Some(button("Save", act("feedback repo"))), live: None, left: None });
        all.push(Part::Field { field: input("token", "GitHub token", "", Typing::Secret), save: Some(button("Save", act("feedback token"))), live: None, left: None });
        all.push(quiet(if f.token { "A token is kept on this computer." } else { "Use a fine-grained token that can write to that repository and nothing else." }));
        if f.token { all.push(Part::Buttons { buttons: vec![button("Forget the token", act("forget token"))] }); }
    }
    all
}

fn times(s: &State) -> Vec<Part> {
    let mut all = vec![text(Tone::Title, "Loading times")];
    // the version is on the card above; it is in what gets copied
    all.extend(s.times.iter().skip(1).map(quiet));
    let mut buttons = vec![button(if s.copied { "Copied" } else { "Copy" }, act("copy"))];
    if s.home.is_some() && s.can_read_again { buttons.push(button("Read everything again", act("read again"))); }
    all.push(Part::Buttons { buttons });
    all
}

pub fn page(s: &State) -> Screen {
    let mut screen = Screen {
        title: "Settings".into(),
        sections: vec![named(Settings::Server, "", Set::Card, server(s)), named(Settings::Looks, "", Set::Card, looks(s)), named(Settings::About, "", Set::Card, about(s)), named(Settings::Times, "", Set::Card, times(s))],
        ..Screen::default()
    };
    if s.feedback.is_some() { screen.sections.insert(3, named(Settings::Feedback, "", Set::Card, feedback(s))); }
    screen
}

/// What the painter sent back, as something to do. None: not an action of this page, or nothing to do with it.
pub fn heard(act: &str, value: &Value, fields: &std::collections::BTreeMap<String, String>) -> Option<Deed> {
    let word = || value.as_str().map(str::to_owned);
    Some(match act {
        "disconnect" => Deed::Disconnect,
        "connect" => Deed::Connect(fields.get("code").cloned().or_else(word)?.trim().to_owned()),
        "colour" => Deed::Colour(word()?),
        "smaller" => Deed::Zoom(-1),
        "larger" => Deed::Zoom(1),
        "motion" => Deed::Motion(word()?),
        "dock" => Deed::Dock,
        "update" => Deed::Update,
        "web" => Deed::Web,
        "copy" => Deed::Copy,
        "read again" => Deed::ReadAgain,
        "feedback" => Deed::Feedback(value.as_bool().unwrap_or(false)),
        "feedback repo" => Deed::Repo(fields.get("repo").cloned().or_else(word)?.trim().to_owned()),
        "feedback token" => Deed::Token(fields.get("token").cloned().or_else(word)?.trim().to_owned()),
        "forget token" => Deed::ForgetToken,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn states() -> Vec<State> {
        let bare = State { zoom: 1.0, motion: "desktop".into(), version: "TurboMusic 1".into(), ..State::default() };
        let full = State { home: Some(Home { host: "music.local".into(), say: "2 albums, 9 songs".into() }), colours: vec![("purple".into(), "#8855ff".into())], colour: "purple".into(), dock: true, update: Update { say: "2 is ready".into(), failed: false, press: Some(("Restart to update".into(), true)) }, times: vec!["TurboMusic 1".into(), "Opened in 80 ms".into()], can_read_again: true, feedback: Some(Feedback { on: true, repo: "a/b".into(), token: true }), ..bare.clone() };
        vec![bare.clone(), State { bad_code: true, ..bare }, full]
    }

    #[test]
    fn every_section_has_a_name_and_every_name_is_on_the_page() {
        let mut seen = std::collections::BTreeSet::new();
        for s in states() { let p = page(&s); assert!(unnamed::<Settings>(&p).is_empty()); seen.extend(names_on(&p)); }
        assert!(unseen::<Settings>(&seen).is_empty());
    }

    #[test]
    fn everything_that_can_be_pressed_means_something() {
        for s in states() {
            let shown = serde_json::to_string(&page(&s)).unwrap();
            let fields = [("code".to_owned(), " CUR1-x ".to_owned())].into();
            for a in shown.split("\"act\":\"").skip(1).map(|r| &r[..r.find('"').unwrap()]) { assert!(heard(a, &Value::String("x".into()), &fields).is_some(), "{a} does nothing"); }
        }
        assert_eq!(heard("connect", &Value::Null, &[("code".into(), " CUR1-x ".into())].into()), Some(Deed::Connect("CUR1-x".into())));
    }
}
