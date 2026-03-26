use embedded_graphics::{
    mono_font::{MonoFont, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{Polyline, PrimitiveStyle},
    text::Text,
};

pub struct HorizontalMenu<'a> {
    pub text: &'a str,
    pub font: &'a MonoFont<'a>,
    pub point: Point,
}

impl<'a> Drawable for HorizontalMenu<'a> {
    type Color = BinaryColor;
    type Output = ();

    fn draw<D>(&self, display: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let font = self.font;
        let h = font.character_size.height as i32;
        let h2 = h / 2;
        let h4 = h / 4;
        let w = font.character_size.width as i32;
        let w2 = w / 2;
        let w4 = w / 4;
        let text_style = MonoTextStyle::new(font, BinaryColor::On);
        let point = self.point;
        let line_style = PrimitiveStyle::with_stroke(BinaryColor::On, 1);
        let p = |x, y| Point::new(x, y);
        Polyline::new(&[p(w2 * 0, h2), p(w2 * 1, h2), p(w2, 0), p(w2 * 2, 0)])
            .translate(point + p(-w - w2, 1 * -h4))
            .into_styled(line_style)
            .draw(display)?;
        Text::new(self.text, point, text_style).draw(display)?;
        Ok(())
    }
}

/// Print a vertical list of selectable options. The selected option is centered.
pub struct VerticalMenu<'a> {
    pub texts: &'a [&'a str],
    pub font: &'a MonoFont<'a>,
}

impl<'a> Drawable for VerticalMenu<'a> {
    type Color = BinaryColor;
    type Output = ();

    fn draw<D>(&self, display: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        let display_size = display.bounding_box().size;
        let font_size = self.font.character_size;
        let text_style = MonoTextStyle::new(self.font, BinaryColor::On);
        let total_offset = Point::new(0, 0);
        let h_space = 0;
        for (i, text) in self.texts.iter().enumerate() {
            let point = Point::new(0, (font_size.height as i32 + h_space) * (i + 1) as i32);
            Text::new(text, point, text_style).draw(display)?;
        }
        Ok(())
    }
}
