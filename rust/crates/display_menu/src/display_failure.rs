use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Baseline, Text},
};

use crate::traits::Diagnostics;

/// Draws "F" in the bottom left corner of the display if any of the "failed" flags
/// is set. The flags themselves are shown on the system screen of the menu.
pub fn display_failure<D, S: Diagnostics>(diagnostics: &S, display: &mut D)
where
    D: DrawTarget<Color = BinaryColor>,
    D::Error: core::fmt::Debug,
{
    if !diagnostics.any_failed() {
        return;
    }
    let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    let height = display.bounding_box().size.height as i32;
    Text::with_baseline(
        "F",
        Point::new(0, height - FONT_6X10.character_size.height as i32),
        style,
        Baseline::Top,
    )
    .draw(display)
    .unwrap();
}
