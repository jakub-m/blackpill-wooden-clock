use embedded_graphics::{
    mono_font::{iso_8859_1::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Alignment, Baseline, Text, TextStyleBuilder},
};

use crate::{buf::write_into, traits::Environment};

/// The row sits under the large time, at the bottom of the 64 px display, 10 px tall.
pub(crate) const ENV_Y: i32 = 54;
/// Leaves the bottom left corner to the failure indicator.
const ENV_LEFT_X: i32 = 8;

// `as` saturates and `f32::round` is not in core, so round half away from zero by hand.
fn round_to_i32(value: f32) -> i32 {
    if value >= 0.0 {
        (value + 0.5) as i32
    } else {
        (value - 0.5) as i32
    }
}

fn draw_line<D>(
    display: &mut D,
    text: &str,
    position: Point,
    alignment: Alignment,
) -> Result<(), D::Error>
where
    D: DrawTarget<Color = BinaryColor>,
{
    let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    let text_style = TextStyleBuilder::new()
        .alignment(alignment)
        .baseline(Baseline::Top)
        .build();
    Text::with_text_style(text, position, style, text_style)
        .draw(display)
        .map(|_| ())
}

/// Draws temperature, pressure and humidity on one row, below the time drawn by
/// [crate::display_time::display_time_hollow].
pub fn display_environment<D, E: Environment>(environment: &E, display: &mut D)
where
    D: DrawTarget<Color = BinaryColor>,
    D::Error: core::fmt::Debug,
{
    let width = display.bounding_box().size.width as i32;

    // `°` is 2 bytes in UTF-8, the buffers have room for that.
    let mut temp_buf = [0u8; 12];
    let len = write_into(
        &mut temp_buf,
        format_args!("{}°", round_to_i32(environment.temp_c())),
    );
    let temp = core::str::from_utf8(&temp_buf[..len]).expect("temperature is valid UTF-8");

    let mut humidity_buf = [0u8; 12];
    let len = write_into(
        &mut humidity_buf,
        format_args!("{}%", round_to_i32(environment.humidity_pct())),
    );
    let humidity = core::str::from_utf8(&humidity_buf[..len]).expect("humidity is ASCII");

    let mut pressure_buf = [0u8; 16];
    let len = write_into(
        &mut pressure_buf,
        format_args!("{}hPa", round_to_i32(environment.pressure_pa() / 100.0)),
    );
    let pressure = core::str::from_utf8(&pressure_buf[..len]).expect("pressure is ASCII");

    draw_line(
        display,
        temp,
        Point::new(ENV_LEFT_X, ENV_Y),
        Alignment::Left,
    )
    .unwrap();
    draw_line(
        display,
        humidity,
        Point::new(width - 1, ENV_Y),
        Alignment::Right,
    )
    .unwrap();
    draw_line(
        display,
        pressure,
        Point::new(width / 2, ENV_Y),
        Alignment::Center,
    )
    .unwrap();
}
