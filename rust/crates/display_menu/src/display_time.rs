use embedded_graphics::{
    mono_font::MonoTextStyle,
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Alignment, Text},
};

use crate::{app_state::AppState, font::gothic_20::GOTHIC_20};

pub fn display_time<D>(app_state: &AppState, display: &mut D)
where
    D: DrawTarget<Color = BinaryColor>,
    D::Error: core::fmt::Debug,
{
    let style = MonoTextStyle::new(&GOTHIC_20, BinaryColor::On);
    Text::with_alignment(
        app_state.time_text(),
        Point::new(64, 38),
        style,
        Alignment::Center,
    )
    .draw(display)
    .unwrap();
}
