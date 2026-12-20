//! Most of this RTC low-level handling was vibe-coded.

use embassy_stm32::i2c::{I2c, Master};
use embassy_stm32::mode::Blocking;
use minimal_datetime::datetime::DateTime;
use {defmt_rtt as _, panic_probe as _};

const DS3231_ADDR: u8 = 0x68;

// DS3231 stores time as BCD: high nibble = tens, low nibble = units.
fn bcd_to_dec(b: u8) -> u8 {
    (b >> 4) * 10 + (b & 0x0F)
}
fn dec_to_bcd(d: u8) -> u8 {
    ((d / 10) << 4) | (d % 10)
}

// Write starting at reg 0x00 (seconds); hour reg with bit6=0 selects 24h mode.
pub fn ds3231_set_time(
    i2c: &mut I2c<'static, Blocking, Master>,
    t: &DateTime,
) -> Result<(), embassy_stm32::i2c::Error> {
    let buf = [
        0x00,
        dec_to_bcd(t.second) & 0x7F,
        dec_to_bcd(t.minute) & 0x7F,
        dec_to_bcd(t.hour) & 0x3F,
        t.weekday & 0x07,
        dec_to_bcd(t.day) & 0x3F,
        dec_to_bcd(t.month) & 0x1F,
        dec_to_bcd(t.year),
    ];
    i2c.blocking_write(DS3231_ADDR, &buf)
}

pub fn ds3231_read_time(
    i2c: &mut I2c<'static, Blocking, Master>,
) -> Result<DateTime, embassy_stm32::i2c::Error> {
    let mut buf = [0u8; 7];
    i2c.blocking_write_read(DS3231_ADDR, &[0x00], &mut buf)?;
    Ok(DateTime {
        second: bcd_to_dec(buf[0] & 0x7F),
        minute: bcd_to_dec(buf[1] & 0x7F),
        // Mask off 12/24 mode bit; we always configure 24h above.
        hour: bcd_to_dec(buf[2] & 0x3F),
        weekday: buf[3] & 0x07,
        day: bcd_to_dec(buf[4] & 0x3F),
        // Strip the century bit before decoding the month.
        month: bcd_to_dec(buf[5] & 0x1F),
        year: bcd_to_dec(buf[6]),
    })
}

// Alarm 1 (reg 0x07..0x0A) supports seconds precision; Alarm 2 is minute-only.
// Mask bits A1M1..A1M4 (bit 7 of each alarm reg) pick which fields must match:
// setting A1M4=1 ignores day/date so the alarm fires on hh:mm:ss match alone.
pub fn ds3231_set_alarm1_hms(
    i2c: &mut I2c<'static, Blocking, Master>,
    hour: u8,
    minute: u8,
    second: u8,
) -> Result<(), embassy_stm32::i2c::Error> {
    let buf = [
        0x07,
        dec_to_bcd(second) & 0x7F,
        dec_to_bcd(minute) & 0x7F,
        dec_to_bcd(hour) & 0x3F,
        0x80, // A1M4=1: don't match day/date
    ];
    i2c.blocking_write(DS3231_ADDR, &buf)
}

// Control reg 0x0E: INTCN=1 routes alarm to INT/SQW pin, A1IE=1 enables Alarm 1.
// Status reg 0x0F: clear A1F (write 0) so a stale flag doesn't fire immediately.
pub fn ds3231_enable_alarm1(
    i2c: &mut I2c<'static, Blocking, Master>,
) -> Result<(), embassy_stm32::i2c::Error> {
    i2c.blocking_write(DS3231_ADDR, &[0x0E, 0b0000_0101])?;
    i2c.blocking_write(DS3231_ADDR, &[0x0F, 0x00])
}

pub fn ds3231_disable_alarm1(
    i2c: &mut I2c<'static, Blocking, Master>,
) -> Result<(), embassy_stm32::i2c::Error> {
    i2c.blocking_write(DS3231_ADDR, &[0x0E, 0b0000_0100])?;
    i2c.blocking_write(DS3231_ADDR, &[0x0F, 0x00])
}

/// Clears the A1F flag. The DS3231 sets A1F by itself when the time matches Alarm 1. While A1F is
/// set and the Alarm 1 interrupt is enabled (A1IE), the chip holds INT/SQW low, so the flag has to
/// be cleared to release the pin and to be able to detect the next alarm.
pub fn ds3231_clear_alarm1_flag(
    i2c: &mut I2c<'static, Blocking, Master>,
) -> Result<(), embassy_stm32::i2c::Error> {
    i2c.blocking_write(DS3231_ADDR, &[0x0F, 0x00])
}
