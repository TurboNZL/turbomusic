//! The engine's drawings, and the name the core has for each.
pub use turbo_egui::icons::*;

/// The core's names for them (`menus::Icon`).
pub fn of(i: turbomusic_client::menus::Icon) -> &'static str {
    use turbomusic_client::menus::Icon as I;
    match i {
        I::House => HOUSE, I::Library => LIBRARY, I::Disc3 => DISC_3, I::Disc => DISC, I::User => USER, I::Music => SONGS, I::Clock => CLOCK, I::ListMusic => LIST_MUSIC, I::ListOrdered => QUEUE, I::Settings => SETTINGS,
        I::Play => PLAY, I::Shuffle => SHUFFLE, I::ListEnd => PLAY_LAST, I::ListStart => PLAY_NEXT, I::ArrowDownToLine => ARROW_DOWN_TO_LINE, I::Trash2 => REMOVE, I::ThumbsUp => THUMB_UP, I::ThumbsDown => THUMB_DOWN,
        I::Plus => PLUS, I::Minus => MINUS, I::Info => INFO, I::ExternalLink => OUT, I::X => CLOSE, I::Timer => TIMER, I::Brain => BRAIN, I::RefreshCw => REFRESH_CW, I::Pause => PAUSE, I::SkipBack => BACK, I::SkipForward => NEXT, I::MicVocal => LYRICS, I::Volume2 => VOLUME,
        // not one of the engine's drawings yet: Lucide's
        I::ChartColumn => "M3 3v16a2 2 0 0 0 2 2h16M18 17V9M13 17V5M8 17v-3",
    }
}
