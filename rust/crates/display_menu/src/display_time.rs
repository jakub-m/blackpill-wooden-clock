use embedded_graphics::{
    mono_font::{ascii, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Alignment, Text},
};

use crate::{
    app_state::AppState,
    menu::{DateTimeDrawableWithHighlight, Highlight},
};

pub fn display_time<D>(app_state: &AppState, display: &mut D)
where
    D: DrawTarget<Color = BinaryColor>,
    D::Error: core::fmt::Debug,
{
    // FONT_10X20 is the largest mono font. Eight characters of time fit in the
    // 128 px width, and the date (10 characters) fits too.
    let style = MonoTextStyle::new(&ascii::FONT_10X20, BinaryColor::On);
    Text::with_alignment(
        app_state.time_text(),
        Point::new(64, 24),
        style,
        Alignment::Center,
    )
    .draw(display)
    .unwrap();
    DateTimeDrawableWithHighlight {
        date_time: app_state.now,
        style: Highlight::Date,
    }
    .draw(&mut display.translated(Point::new(34, 40)))
    .unwrap();
}
