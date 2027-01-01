//! G2G, "Second Screen": two GRAVITAS apps on one home network. The game PC sends what the game writes to one other device of the same player.
//! The connection core. notes/g2g-design.md is the design, notes/g2g-build.md says what is where and how the two talk.
//!
//! The app's side of it (settings, the page, which folder the readers read) is second/. The small test program compiles this folder by itself, with `#[path]`.
//! So nothing in here may use `crate::`: everything from outside (folders, "is the game running", the log) comes in through `Config`.
//!
//! Three things are kept apart on purpose:
//!  - `Role`: who has the game (Game sends, Screen receives). The Screen says its version, "I have up to byte N" and
//!    the questions of its pages (ask.rs). What it may ask is decided by the app on the Game side, nothing in here carries out anything.
//!  - `Side`: who listens and who calls. Normally the Game listens and the Screen finds it by itself (find.rs), but it can be turned round.
//!  - `Mode`: pairing (any key may knock, and it can only reach the six digits) or running (only the one saved key gets in).
//!
//! Files: addr.rs (which addresses are allowed), ask.rs (questions of the pages and their answers), find.rs (finding the Game without an address), keys.rs (the own key, the paired device), tls.rs (TLS 1.3 with raw keys), frame.rs (messages),
//! link.rs (one connection that never waits), pair.rs (the sealed numbers and the digits), folder.rs (the Screen's own folder), send.rs (Game),
//! recv.rs (Screen), engine.rs (the one thread).
pub mod addr;
pub mod ask;
pub mod engine;
pub mod find;
pub mod folder;
pub mod frame;
pub mod keys;
pub mod link;
pub mod pair;
pub mod recv;
pub mod send;
pub mod tls;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_bad;
#[cfg(test)]
mod tests_meet;
#[cfg(test)]
mod tests_net;
#[cfg(test)]
mod tests_safe;
#[cfg(test)]
mod tests_pair;

/// The number of our own protocol. It changes only when two versions could no longer understand each other.
pub const PROTO: u16 = 1;
/// The port the listening side uses (the player types only the address). Free in IANA's list of registered ports as far as known, not checked.
pub const PORT: u16 = 47823;

/// Who this device is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// the PC that runs the game: it reads the game's files and sends
    Game,
    /// the second screen: it receives and writes only into its own folder
    Screen,
}

impl Role {
    pub fn other(self) -> Role { if self == Role::Game { Role::Screen } else { Role::Game } }
    pub fn byte(self) -> u8 { if self == Role::Game { 1 } else { 2 } }
    pub fn of(b: u8) -> Option<Role> { match b { 1 => Some(Role::Game), 2 => Some(Role::Screen), _ => None } }
}

/// Why something did not work. The page turns it into a sentence, there is no text and no address in here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// not an address of a home network
    Address,
    /// Windows did not let us listen there (the port is taken, or that address is not ours)
    Listen,
    /// nobody answers there
    NotFound,
    /// the other side ended it, without a reason
    Closed,
    /// the other side has a key we did not pair with
    WrongKey,
    /// something that is not GRAVITAS, or a broken message
    Junk,
    /// the two versions of GRAVITAS do not speak the same protocol
    Protocol,
    /// both sides say they have the game, or both say they are the screen
    SameRole,
    /// one side pairs, the other does not
    NotPairing,
    /// no device is paired
    NotPaired,
    /// the other side was silent for too long
    Silent,
    /// the player removed this device on the other one: there is nothing to wait for any more
    Removed,
    /// the player said the digits differ, or did not answer in time
    Digits,
    /// the pairing window was closed: time is up, or too many tries
    Window,
    /// the folder for the copy is not one we may write to
    Folder,
    /// writing the copy failed (full disk)
    Disk,
    /// the key file could not be read or written
    Keys,
    /// a fault of our own
    Broken,
}
