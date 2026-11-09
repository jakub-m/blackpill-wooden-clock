use core::fmt::Write;

/// Scratch space for formatted text. The caller owns it, so text formatted into it
/// can be borrowed for as long as the drawing needs it.
#[allow(non_snake_case)]
pub struct Buf {
    /// Holds `HH:MM:SS`, which is 8 bytes.
    pub STR_BUF: [u8; 8],
}

impl Buf {
    pub const fn new() -> Self {
        Self {
            STR_BUF: [b' '; 8],
        }
    }
}

struct FixedBuffer<'a> {
    bytes: &'a mut [u8],
    len: usize,
}

impl core::fmt::Write for FixedBuffer<'_> {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = self.len + text.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(core::fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

pub(crate) fn write_into(buffer: &mut [u8], value: impl core::fmt::Display) -> usize {
    let mut writer = FixedBuffer {
        bytes: buffer,
        len: 0,
    };
    write!(writer, "{}", value).expect("text fits the buffer");
    writer.len
}
