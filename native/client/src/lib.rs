//! What every native TurboMusic app does besides drawing. The rules are in `turbomusic-core`; this crate holds what they need around them: a place to
//! keep the library, the connection to its home, the queue as it plays, lyrics, offline copies, and what each page shows. It came out of the egui trial.
pub mod connect;
pub mod follow;
pub mod home;
pub mod layout;
pub mod lineup;
pub mod lyrics;
pub mod marks;
pub mod menus;
pub mod net;
pub mod offline;
pub mod pages;
pub mod parity;
pub mod places;
pub mod past;
pub mod player;
pub mod plays;
pub mod question;
pub mod equaliser;
pub mod sound;
pub mod store;
pub mod times;
