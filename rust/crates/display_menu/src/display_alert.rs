use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Baseline, Text},
};

use crate::{
    display_environment::ENV_Y,
    traits::{AlertRingState, GetAlert},
};

pub fn display_alert<D, S: GetAlert>(alert: &S, display: &mut D)
where
    D: DrawTarget<Color = BinaryColor>,
    D::Error: core::fmt::Debug,
{
    if alert.get_alert_ring_state() != AlertRingState::Ringing {
        return;
    }
    let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    Text::with_baseline(
        "A",
        Point::new(0, ENV_Y - FONT_6X10.character_size.height as i32),
        style,
        Baseline::Top,
    )
    .draw(display)
    .unwrap();
}
