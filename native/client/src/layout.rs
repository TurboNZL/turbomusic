//! Where each app has what a page offers. The pages are described once (`home.rs`, `menus.rs`, ...); a layout only places those features by name, or says why one is not there.
//! A feature that a layout forgets stops the build, so an app may look different and still cannot lose anything quietly (the owner, 2026-12-27).

use crate::menus::Feature::{self, *};

/// One part of a page and what stands in it, in this order.
pub type Slot = (&'static str, &'static [Feature]);
#[derive(Clone, Copy)]
pub struct Layout {
    pub home: &'static [Slot], pub player: &'static [Slot],
    /// what is not there. None: not built yet, the table calls it missing; else why it never will be
    pub left: &'static [(Feature, Option<&'static str>)],
}
impl Layout {
    pub fn has(&self, f: Feature) -> bool { [self.home, self.player].iter().any(|p| p.iter().any(|s| s.1.contains(&f))) }
    /// not there yet, and not left out on purpose
    pub fn misses(&self, f: Feature) -> bool { self.left.iter().any(|l| l.0 == f && l.1.is_none()) }
}


pub const PHONE: Layout = Layout {
    home: &[("page", &[HomeResume, HomeRecent, HomeQuestion, HomeSomethingNew, HomeRediscover, HomeOnThisDay, HomeAdded, HomeNotes, HomeEmpty])],
    player: &[("top", &[PlayerClose, PlayerDevice, PlayerMenu]), ("middle", &[PlayerCover]), ("name", &[PlayerName, PlayerAlbum, PlayerArtist, PlayerThumbs, PlayerMemories]), ("controls", &[PlayerSeek, PlayerPrevious, PlayerPlay, PlayerNext]), ("foot", &[PlayerLyrics, PlayerQueue]), ("menu", &[PlayerLyricsTiming]), ("queue", &[PlayerShuffleRest]), ("in Settings, Sound", &[PlayerEqualiser])],
    left: &[(HomeLastDays, None), (HomeRecap, None), (HomeDiscover, None),
        (PlayerVolume, Some("the phone has keys for it")), (PlayerCrossfade, None)],
};
pub const DESKTOP: Layout = Layout {
    // the question stands beside the card, and beside what was played lately while there is no card; left and right stand beside each other when the window is wide enough
    home: &[("top", &[HomeResume]), ("beside", &[HomeQuestion]), ("middle", &[HomeRecent]), ("left", &[HomeRediscover]), ("right", &[HomeSomethingNew, HomeOnThisDay, HomeNotes]), ("end", &[HomeAdded, HomeEmpty])],
    player: &[("top", &[PlayerClose, PlayerVolume]), ("middle", &[PlayerCover]), ("name", &[PlayerName]), ("controls", &[PlayerSeek, PlayerShuffleRest, PlayerPrevious, PlayerPlay, PlayerNext, PlayerAlbum]), ("marks", &[PlayerThumbs, PlayerMemories]), ("foot", &[PlayerLyrics, PlayerQueue]), ("sound sheet of the player bar", &[PlayerDevice, PlayerCrossfade, PlayerEqualiser])],
    left: &[(HomeLastDays, None), (HomeRecap, None), (HomeDiscover, None),
        (PlayerMenu, None), (PlayerArtist, None), (PlayerLyricsTiming, None)],
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn everything_has_a_place_or_a_reason() {
        for (name, l) in [("Phone", PHONE), ("Desktop", DESKTOP)] {
            for f in Feature::ALL {
                let left = l.left.iter().filter(|x| x.0 == *f).count();
                assert!(l.has(*f) != (left > 0) && left < 2, "{name}, {}: it needs a place in the layout, or a line in `left`, and not both", f.name());
            }
            for (page, slots) in [("Home", l.home), ("Player", l.player)] { for f in slots.iter().flat_map(|s| s.1) { assert!(f.name().starts_with(page), "{name}: {} is not of {page}", f.name()); } }
        }
    }
}
