use core::fmt::Write;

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
