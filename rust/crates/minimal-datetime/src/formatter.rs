use super::datetime::DateTime;
use ufmt::uDisplay;

/// ISO formatter for DateTime.
pub struct ISO(pub DateTime);

fn write_padded<W>(f: &mut ufmt::Formatter<'_, W>, v: u32, width: u32) -> Result<(), W::Error>
where
    W: ufmt::uWrite + ?Sized,
{
    let mut div = 10u32.pow(width - 1);
    while div > 0 {
        let digit = (v / div % 10) as u8;
        f.write_char((b'0' + digit) as char)?;
        div /= 10;
    }
    Ok(())
}

impl uDisplay for ISO {
    fn fmt<W>(&self, f: &mut ufmt::Formatter<'_, W>) -> Result<(), W::Error>
    where
        W: ufmt::uWrite + ?Sized,
    {
        let c = &self.0;
        write_padded(f, 2000 + u32::from(c.year), 4)?;
        f.write_char('-')?;
        write_padded(f, c.month as u32, 2)?;
        f.write_char('-')?;
        write_padded(f, c.day as u32, 2)?;
        f.write_char('T')?;
        write_padded(f, c.hour as u32, 2)?;
        f.write_char(':')?;
        write_padded(f, c.minute as u32, 2)?;
        f.write_char(':')?;
        write_padded(f, c.second as u32, 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Buf {
        data: [u8; 32],
        len: usize,
    }

    impl ufmt::uWrite for Buf {
        type Error = ();

        fn write_str(&mut self, s: &str) -> Result<(), ()> {
            let end = self.len + s.len();
            self.data
                .get_mut(self.len..end)
                .ok_or(())?
                .copy_from_slice(s.as_bytes());
            self.len = end;
            Ok(())
        }
    }

    #[test]
    fn iso() {
        let mut buf = Buf {
            data: [0; 32],
            len: 0,
        };
        ufmt::uwrite!(
            buf,
            "{}",
            ISO(DateTime {
                year: 0,
                month: 2,
                day: 29,
                weekday: 2,
                hour: 1,
                minute: 1,
                second: 1,
            })
        )
        .unwrap();
        assert_eq!(&buf.data[..buf.len], b"2000-02-29T01:01:01");
    }
}
