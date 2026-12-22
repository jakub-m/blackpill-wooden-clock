use embedded_graphics::{
    mono_font::{MonoFont, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::{Alignment, Baseline, Text, TextStyleBuilder},
};

use crate::{
    buf::Buf,
    font::{
        gothic_20::GOTHIC_20, gothic_20_w12::GOTHIC_20_W12, gothic_20_w18::GOTHIC_20_W18,
        gothic_20_w26::GOTHIC_20_W26, gothic_20_w8::GOTHIC_20_W8,
        gothic_40_num_hollow::GOTHIC_40_NUM_HOLLOW,
    },
    multi_mono_text_style::MultiMonoTextStyle,
    traits::{GetTimeStyle, TimeStyle, TimeText},
};

pub fn display_time<D, T: TimeText>(app_state: &T, display: &mut D)
where
    D: DrawTarget<Color = BinaryColor>,
    D::Error: core::fmt::Debug,
{
    let style = MonoTextStyle::new(&GOTHIC_20, BinaryColor::On);
    let mut buf = Buf::new();
    app_state.format_time_text_to(&mut buf);
    let time = core::str::from_utf8(&buf.STR_BUF).expect("time is ASCII");
    Text::with_alignment(time, Point::new(64, 38), style, Alignment::Center)
        .draw(display)
        .unwrap();
}

pub fn display_time_multi_style<D, T: TimeText>(app_state: &T, display: &mut D, negate: bool)
where
    D: DrawTarget<Color = BinaryColor>,
    D::Error: core::fmt::Debug,
{
    const FONTS: &[&MonoFont] = &[
        &GOTHIC_20_W8,
        &GOTHIC_20_W12,
        &GOTHIC_20_W18,
        &GOTHIC_20_W26,
    ];
    let text_color = time_text_color(display, GOTHIC_20_W8.character_size.height, negate);
    let style =
        MultiMonoTextStyle::new(FONTS, text_color).expect("GOTHIC_20 widths share one height");
    let top_style = TextStyleBuilder::new()
        .alignment(Alignment::Center)
        .baseline(Baseline::Top)
        .build();
    let mut buf = Buf::new(); // todo figure if this is what i want.
    app_state.format_time_text_to(&mut buf);
    let time = core::str::from_utf8(&buf.STR_BUF).expect("time is ASCII");
    Text::with_text_style(time, Point::new(64, 0), style, top_style)
        .draw(display)
        .unwrap();
    //Text::with_text_style("Nov 8 Sun", Point::new(64, 32), style, top_style)
    //    .draw(display)
    //    .unwrap();
}

/// Draws the time centered at the top of the display, in the large hollow font.
pub fn display_time_hollow<D, T: TimeText>(app_state: &T, display: &mut D, negate: bool)
where
    D: DrawTarget<Color = BinaryColor>,
    D::Error: core::fmt::Debug,
{
    let text_color = time_text_color(display, GOTHIC_40_NUM_HOLLOW.character_size.height, negate);
    let style = MonoTextStyle::new(&GOTHIC_40_NUM_HOLLOW, text_color);
    let top_style = TextStyleBuilder::new()
        .alignment(Alignment::Center)
        .baseline(Baseline::Top)
        .build();
    let mut buf = Buf::new();
    app_state.format_time_text_to(&mut buf);
    let time = core::str::from_utf8(&buf.STR_BUF).expect("time is ASCII");
    let center_x = display.bounding_box().size.width as i32 / 2;
    Text::with_text_style(time, Point::new(center_x, 0), style, top_style)
        .draw(display)
        .unwrap();
}

/// Draws the time in the style chosen in the settings.
pub fn display_time_styled<D, T: TimeText + GetTimeStyle>(
    app_state: &T,
    display: &mut D,
    negate: bool,
) where
    D: DrawTarget<Color = BinaryColor>,
    D::Error: core::fmt::Debug,
{
    match app_state.get_time_style() {
        TimeStyle::Hollow => display_time_hollow(app_state, display, negate),
        TimeStyle::Full => display_time_multi_style(app_state, display, negate),
    }
}

fn time_text_color<D>(display: &mut D, band_height: u32, negate: bool) -> BinaryColor
where
    D: DrawTarget<Color = BinaryColor>,
    D::Error: core::fmt::Debug,
{
    if !negate {
        return BinaryColor::On;
    }
    let width = display.bounding_box().size.width;
    Rectangle::new(Point::zero(), Size::new(width, band_height))
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
        .draw(display)
        .unwrap();
    BinaryColor::Off
}
