// TODO remove this, not needed, will do it differently.
use embedded_graphics::{
    mono_font::{MonoFont, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{Polyline, PrimitiveStyle, PrimitiveStyleBuilder, Rectangle},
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
        // let w4 = w / 4;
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
    texts: &'a [&'a str],
    font: &'a MonoFont<'a>,
    selected: Option<usize>,
}

pub enum Dir {
    Next,
    Prev,
}

impl<'a> VerticalMenu<'a> {
    pub fn new(font: &'a MonoFont<'a>, texts: &'a [&'a str]) -> Self {
        VerticalMenu {
            texts,
            font,
            selected: if texts.is_empty() { None } else { Some(0) },
        }
    }

    pub fn change_selection(&mut self, dir: Dir) -> Option<usize> {
        let updated = if let Some(curr) = self.selected {
            match dir {
                Dir::Prev => {
                    if curr > 0 {
                        Some(curr - 1)
                    } else {
                        Some(curr)
                    }
                }
                Dir::Next => {
                    if curr < self.texts.len() - 1 {
                        Some(curr + 1)
                    } else {
                        Some(curr)
                    }
                }
            }
        } else {
            None
        };
        self.selected = updated;
        self.selected
    }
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
        let text_style_off = MonoTextStyle::new(self.font, BinaryColor::Off);
        let total_offset = Point::new(0, 0);
        let h_space: u32 = 0;
        for (i, text) in self.texts.iter().enumerate() {
            let point = Point::new(0, ((font_size.height + h_space) * (i as u32 + 1)) as i32);
            match self.selected {
                Some(selected) if selected == i => {
                    let rect_h = font_size.height + 1;
                    let rect_w = font_size.width * text.len() as u32;
                    let point0 = Point::new(0, (font_size.height * i as u32 + 2) as i32);
                    Rectangle::new(point0, Size::new(rect_w, rect_h))
                        .into_styled(
                            PrimitiveStyleBuilder::new()
                                .fill_color(BinaryColor::On)
                                .build(),
                        )
                        .draw(display)?;
                    Text::new(text, point, text_style_off).draw(display)?;
                }
                _ => {
                    Text::new(text, point, text_style).draw(display)?;
                }
            };
        }
        Ok(())
    }
}
