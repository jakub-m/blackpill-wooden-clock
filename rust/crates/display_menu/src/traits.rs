use crate::buf::Buf;
use minimal_datetime::datetime::DateTime;

/// Source of the current local wall-clock time.
pub trait GetNow {
    fn get_now(&self) -> DateTime;
}

/// Source of the text that shows the current time.
pub trait TimeText {
    /// Writes the current time into `buf.STR_BUF`. The caller reads it from there,
    /// because the text must outlive this call to be drawn.
    fn format_time_text_to(&self, buf: &mut Buf);
}
