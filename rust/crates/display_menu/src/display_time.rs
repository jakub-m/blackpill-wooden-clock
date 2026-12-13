use embedded_graphics::{
    mono_font::{MonoFont, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Alignment, Baseline, Text, TextStyleBuilder},
};

use crate::{
    buf::Buf,
    font::{
        gothic_20::GOTHIC_20, gothic_20_w12::GOTHIC_20_W12, gothic_20_w18::GOTHIC_20_W18,
        gothic_20_w26::GOTHIC_20_W26, gothic_20_w8::GOTHIC_20_W8,
    },
    multi_mono_text_style::MultiMonoTextStyle,
    traits::TimeText,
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

pub fn display_time_multi_style<D, T: TimeText>(app_state: &T, display: &mut D)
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
    let style =
        MultiMonoTextStyle::new(FONTS, BinaryColor::On).expect("GOTHIC_20 widths share one height");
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
