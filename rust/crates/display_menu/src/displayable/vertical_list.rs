use embedded_graphics::{
    prelude::{Dimensions, DrawTarget, DrawTargetExt, PixelColor, Point},
    Drawable,
};

pub trait ToDrawableListItem {
    type Target: Drawable + Dimensions;
    fn to_drawable(&self) -> DrawableListItem<Self::Target>;
}

pub enum DrawableListItem<T> {
    /// An item which position is the reference for other positions. Most often
    /// this item will be the item that is at the center of the view. At most
    /// one item can be the reference. If more, the first one is used.
    Reference(T),
    /// A regular item.
    Item(T),
    /// An item that is skipped from display. Virtually element of size 0x0.
    Skip,
}

pub struct VerticalList<'a, I>
where
    I: ToDrawableListItem,
{
    /// Items to be drawn. Each is turned into a drawable at draw time.
    pub items: &'a [I],
}

/// Draw a vertical list of other drawables. One of the drawables is marked as
/// the "current" one (currently selected).
impl<'a, I, C, D> Drawable for VerticalList<'a, I>
where
    I: ToDrawableListItem<Target = D>,
    D: Drawable<Color = C> + Dimensions,
    C: PixelColor,
{
    type Color = C;
    type Output = ();

    fn draw<T>(&self, draw_target: &mut T) -> Result<Self::Output, T::Error>
    where
        T: DrawTarget<Color = Self::Color>,
    {
        let offset_y: i32 = {
            let mut cumm_h: u32 = 0;
            let mut ref_h: u32 = 0;

            for item in self.items {
                match item.to_drawable() {
                    DrawableListItem::Reference(item) => {
                        ref_h = item.bounding_box().size.height;
                        cumm_h += item.bounding_box().size.height;
                        break;
                    }
                    DrawableListItem::Item(item) => {
                        cumm_h += item.bounding_box().size.height;
                    }
                    DrawableListItem::Skip => {
                        // just skip.
                    }
                }
            }

            (-1 * cumm_h as i32)
                + (ref_h as i32)
                + (draw_target.bounding_box().size.height as i32 / 2)
        };

        let mut pos = Point::new(0, offset_y as i32);

        for item in self.items {
            let mut translated = draw_target.translated(pos);
            let item = match item.to_drawable() {
                DrawableListItem::Reference(t) => t,
                DrawableListItem::Item(t) => t,
                DrawableListItem::Skip => continue,
            };
            item.draw(&mut translated)?;
            pos += Point::new(0, item.bounding_box().size.height as i32);
        }

        Ok(())
    }
}

//////
