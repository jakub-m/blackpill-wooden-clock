use core::{fmt::Binary, marker::PhantomData};

use embedded_graphics::{
    mono_font::MonoFont,
    pixelcolor::BinaryColor,
    prelude::{Dimensions, DrawTarget, DrawTargetExt, Point},
    primitives::Rectangle,
    Drawable, Pixel,
};

pub struct VerticalList<'a, D>
where
    D: Drawable<Color = BinaryColor, Output = ()>,
{
    /// Items to be drawn.
    pub items: &'a [&'a D],
    /// The selected (current, active) item.
    pub selected: usize,
    pub font: &'static MonoFont<'static>,
}

/// Draw a vertical list of other drawables. One of the drawables is marked as
/// the "current" one (currently selected).
impl<'a, D> Drawable for VerticalList<'a, D>
where
    D: Drawable<Color = BinaryColor, Output = ()>,
{
    type Color = BinaryColor;
    type Output = ();

    fn draw<T>(&self, draw_target: &mut T) -> Result<Self::Output, T::Error>
    where
        T: DrawTarget<Color = Self::Color>,
    {
        let i_selected = self.selected.min(self.items.len() - 1);
        let height = draw_target.bounding_box().size.height;

        let base_pos = Point::new(0, (height + self.font.character_size.height) as i32 / 2);
        let offset = Point::new(0, self.font.character_size.height as i32);
        // Draw forward
        {
            let mut pos = base_pos;
            let mut iter = self.items[i_selected..].iter();
            if let Some(item) = iter.next() {
                let mut translated_draw_target = draw_target.translated(pos);
                let mut t = Inverted(&mut translated_draw_target);
                item.draw(&mut t)?;
                pos += offset;
            }
            for item in iter {
                let mut translated_draw_target = draw_target.translated(pos);
                item.draw(&mut translated_draw_target)?;
                pos += offset;
            }
        }
        // Draw backward
        {
            let mut pos = base_pos;
            let iter = self.items[0..i_selected].iter().rev();
            for item in iter {
                pos -= offset;
                let mut translated_draw_target = draw_target.translated(pos);
                item.draw(&mut translated_draw_target)?;
            }
        }
        Ok(())
    }
}

struct Inverted<'a, T>(&'a mut T);

impl<'a, T> DrawTarget for Inverted<'a, T>
where
    T: DrawTarget<Color = BinaryColor>,
{
    type Color = BinaryColor;
    type Error = T::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let inverted_pixels = pixels.into_iter().map(|Pixel(pos, color)| {
            let inverted_color = match color {
                BinaryColor::On => BinaryColor::Off,
                BinaryColor::Off => BinaryColor::On,
            };
            Pixel(pos, inverted_color)
        });

        self.0.draw_iter(inverted_pixels)
    }
}

impl<T: DrawTarget> Dimensions for Inverted<'_, T> {
    fn bounding_box(&self) -> Rectangle {
        self.0.bounding_box()
    }
}
