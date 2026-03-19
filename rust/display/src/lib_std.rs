#[cfg(test)]
mod tests {
    extern crate std;
    use crate::{Sprite, XY};
    use core::fmt::Display;
    use std::*;

    const PIXELS_A_8x8: &'static [u8] = &[1, 2, 3, 4, 5, 6, 7, 8];

    impl Display for Sprite {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            for iy in 0..self.size.y {
                for ix in 0..self.size.x {
                    write!(f, "x")?;
                }
                writeln!(f, "x")?;
            }
            Ok(())
        }
    }

    #[test]
    fn test_sprite_display() {
        let s = Sprite {
            size: XY::new(8, 8),
            pixels: &PIXELS_A_8x8,
        };

        println!("{s}");
        assert!(false);
    }
}
