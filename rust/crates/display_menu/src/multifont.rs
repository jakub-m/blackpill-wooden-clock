//! MultiMonoFont combines different MonoFonts with different widths.
//! MonoFont uses glyphs from `glyph_mapping`, to find which font handles which character.
//! Then, it displays the text.

use embedded_graphics::{
    geometry::Size,
    image::ImageRaw,
    mono_font::{mapping::StrGlyphMapping, DecorationDimensions, MonoFont},
};
