//! Interface pieces drawn on top of the game.
//!
//! Text is part of the crate: [`Font`] parses a TTF/OTF with `fontdue` and
//! [`Text`] renders a string into pixels that can be drawn directly. Widgets do
//! not need SDL3_ttf or a caller-rendered image, so a caption is a [`Text`] and
//! a button takes one as its label.

mod button;
mod slider;
mod text;

pub use button::{Button, ButtonState};
pub use slider::{Slider, SliderState};
pub use text::{Anchor, Font, Text};
