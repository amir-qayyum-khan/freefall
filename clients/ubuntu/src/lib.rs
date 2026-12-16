//! Ubuntu window logic that does not need a display.
//!
//! The GTK shell is `freefall-ubuntu` (`--features desktop`). These modules
//! decide modes, Gemini launch flags, click markers, and PCM16 audio.

pub mod audio;
pub mod brain;
pub mod keys;
pub mod marker;
pub mod view;
