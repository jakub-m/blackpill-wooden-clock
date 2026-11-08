//! MultiMonoFont combines different MonoFonts with different widths.
//! MonoFont uses glyphs from `glyph_mapping`, to find which font handles which character.
//! Then, it displays the text.

use embedded_graphics::{
    mono_font::{MonoFont, MonoTextStyle},
    pixelcolor::PixelColor,
    prelude::*,
    primitives::Rectangle,
    text::{
        renderer::{TextMetrics, TextRenderer},
        Baseline,
    },
};

//pub fn display_time<D>(app_state: &AppState, display: &mut D)
//where
//    D: DrawTarget<Color = BinaryColor>,
//    D::Error: core::fmt::Debug,
//{
//    let style = MonoTextStyle::new(&GOTHIC_20, BinaryColor::On);
//    let style = ();
//    Text::with_alignment(
//        app_state.time_text(),
//        Point::new(64, 38),
//        style,
//        Alignment::Center,
//    )
//    .draw(display)
//    .unwrap();
//}

/// Take many [MonoFont]s, and render text with them. Use the glyphs from the
/// first font that serves that glyph. The use case for [MultiMonoTextStyle] is
/// that there is a font that is not mono-spaced, and is encoded in many
/// [MonoFont]s.
#[derive(Clone, Copy)]
pub struct MultiMonoTextStyle<'a, C> {
    fonts: &'a [&'a MonoFont<'a>],
    text_color: C,
}

impl<'a, C> MultiMonoTextStyle<'a, C>
where
    C: PixelColor,
{
    /// `new` can fail if the glyphs do not have equal height. They must have equal height.
    pub fn new(fonts: &'a [&'a MonoFont<'a>], text_color: C) -> Result<Self, ()> {
        let Some(first) = fonts.first() else {
            return Err(());
        };
        if fonts
            .iter()
            .any(|font| font.character_size.height != first.character_size.height)
        {
            return Err(());
        }
        Ok(Self { fonts, text_color })
    }

    fn font_for(&self, c: char) -> &'a MonoFont<'a> {
        const UNKNOWN_CHAR: char = '\u{10FFFF}';
        self.fonts
            .iter()
            .copied()
            .find(|font| font.glyph_mapping.index(c) != font.glyph_mapping.index(UNKNOWN_CHAR))
            .unwrap_or(self.fonts[0])
    }

    fn text_width(&self, text: &str) -> u32 {
        let mut width = 0;
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            let font = self.font_for(c);
            width += font.character_size.width;
            if chars.peek().is_some() {
                width += font.character_spacing;
            }
        }
        width
    }

    fn line_height_u32(&self) -> u32 {
        self.fonts[0].character_size.height
    }

    // Mirrors MonoTextStyle, which takes the offset from the font's own metrics.
    fn baseline_offset(&self, baseline: Baseline) -> i32 {
        let font = self.fonts[0];
        let height = font.character_size.height;
        match baseline {
            Baseline::Top => 0,
            Baseline::Bottom => height.saturating_sub(1) as i32,
            Baseline::Middle => (height.saturating_sub(1) / 2) as i32,
            Baseline::Alphabetic => font.baseline as i32,
        }
    }
}

impl<C> TextRenderer for MultiMonoTextStyle<'_, C>
where
    C: PixelColor,
{
    type Color = C;

    fn draw_string<D>(
        &self,
        text: &str,
        position: Point,
        baseline: Baseline,
        target: &mut D,
    ) -> Result<Point, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        // This is double loop. If this is too slow, it can be optimised by
        // indexing which glyphs go to which MonoFont.
        let char_count = text.chars().count();
        let mut position = position;
        for (i, c) in text.chars().enumerate() {
            let font = self.font_for(c);
            let mut utf8 = [0u8; 4];
            let glyph = c.encode_utf8(&mut utf8);
            position = MonoTextStyle::new(font, self.text_color)
                .draw_string(glyph, position, baseline, target)?;
            // MonoTextStyle adds no gap after its last glyph, so the gap is added
            // here between glyphs only, as MonoTextStyle does for one font.
            if i + 1 < char_count {
                position.x += font.character_spacing as i32;
            }
        }
        Ok(position)
    }

    fn draw_whitespace<D>(
        &self,
        width: u32,
        position: Point,
        baseline: Baseline,
        target: &mut D,
    ) -> Result<Point, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        MonoTextStyle::new(self.fonts[0], self.text_color)
            .draw_whitespace(width, position, baseline, target)
    }

    fn measure_string(&self, text: &str, position: Point, baseline: Baseline) -> TextMetrics {
        let bb_position = position - Point::new(0, self.baseline_offset(baseline));
        let bb_size = Size::new(self.text_width(text), self.line_height_u32());

        TextMetrics {
            bounding_box: Rectangle::new(bb_position, bb_size),
            next_position: position + bb_size.x_axis(),
        }
    }

    fn line_height(&self) -> u32 {
        self.line_height_u32()
    }
}
