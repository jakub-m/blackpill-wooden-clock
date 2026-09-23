//! Most of this RTC low-level handling was vibe-coded.

use core::ops;

use cortex_m::peripheral::SCB;
use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::bind_interrupts;
use embassy_stm32::exti::{ExtiInput, InterruptHandler};
use embassy_stm32::gpio::{Level, Output, Pull, Speed};
use embassy_stm32::i2c::{Config as I2cConfig, I2c, Master};
use embassy_stm32::mode::Blocking;
use embassy_stm32::pac;
use embassy_stm32::time::Hertz;
use ufmt::uDisplay;
use {defmt_rtt as _, panic_probe as _};

const DS3231_ADDR: u8 = 0x68;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    /// Offset from 2000
    pub year: u8, // 0..99 (offset from 2000)
    pub month: u8,   // 1..12
    pub day: u8,     // 1..31
    pub weekday: u8, // 1..7, user-defined start
    pub hour: u8,    // 0..23
    pub minute: u8,  // 0..59
    pub second: u8,  // 0..59
}

impl Default for DateTime {
    fn default() -> Self {
        DateTime {
            year: 0,
            month: 1,
            day: 1,
            weekday: 1,
            hour: 0,
            minute: 0,
            second: 0,
        }
    }
}

impl Format for DateTime {
    fn format(&self, fmt: Formatter) {
        // Full path because the `defmt::*` glob import makes `write!` ambiguous with core's.
        defmt::write!(
            fmt,
            "20{=u8:02}-{=u8:02}-{=u8:02} {=u8:02}:{=u8:02}:{=u8:02}",
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute,
            self.second
        )
    }
}

impl uDisplay for DateTime {
    fn fmt<W>(&self, f: &mut ufmt::Formatter<'_, W>) -> Result<(), W::Error>
    where
        W: ufmt::uWrite + ?Sized,
    {
        write_2_digits(f, self.hour)?;
        f.write_char(':')?;
        write_2_digits(f, self.minute)?;
        f.write_char(':')?;
        write_2_digits(f, self.second)
    }
}

// ufmt has no width/padding specifiers like `{:02}`, so pad by hand.
fn write_2_digits<W>(f: &mut ufmt::Formatter<'_, W>, v: u8) -> Result<(), W::Error>
where
    W: ufmt::uWrite + ?Sized,
{
    f.write_char((b'0' + v / 10 % 10) as char)?;
    f.write_char((b'0' + v % 10) as char)
}

impl DateTime {
    pub fn add_seconds(self, seconds: i32) -> Self {
        const DAY_S: i32 = 24 * 60 * 60;
        let tot_s: i32 = self.second as i32 + 60 * self.minute as i32 + 60 * 60 * self.hour as i32;
        let tot_s = tot_s.saturating_add(seconds).rem_euclid(DAY_S);

        DateTime {
            hour: (tot_s / 3600) as u8,
            minute: (tot_s / 60 % 60) as u8,
            second: (tot_s % 60) as u8,
            ..self
        }
    }
}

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

//#[embassy_executor::main]
//async fn main(_spawner: Spawner) {
//    let p = embassy_stm32::init(Default::default());
//    info!("DS3231 RTC example starting");
//
//    let mut i2c_config = I2cConfig::default();
//    i2c_config.frequency = Hertz(100_000);
//    let mut i2c = I2c::new_blocking(p.I2C1, p.PB6, p.PB7, i2c_config);
//
//    let initial = DateTime {
//        year: 26,
//        month: 5,
//        day: 23,
//        weekday: 6,
//        hour: 12,
//        minute: 0,
//        second: 0,
//    };
//
//    match ds3231_set_time(&mut i2c, &initial) {
//        Ok(()) => info!("Time set"),
//        Err(e) => error!("Failed to set time: {:?}", e),
//    }
//
//    // Alarm at start + 3s. Wrap seconds modulo 60; carry into minute/hour kept
//    // simple here because the initial time is fixed and well away from rollover.
//    let alarm_second = (initial.second + 3) % 60;
//    let alarm_minute = initial.minute + (initial.second + 3) / 60;
//    let alarm_hour = initial.hour + alarm_minute / 60;
//    let alarm_minute = alarm_minute % 60;
//    let alarm_hour = alarm_hour % 24;
//    match ds3231_set_alarm1_hms(&mut i2c, alarm_hour, alarm_minute, alarm_second) {
//        Ok(()) => info!(
//            "Alarm set to {=u8:02}:{=u8:02}:{=u8:02}",
//            alarm_hour, alarm_minute, alarm_second
//        ),
//        Err(e) => error!("Failed to set alarm: {:?}", e),
//    }
//    if let Err(e) = ds3231_enable_alarm1(&mut i2c) {
//        error!("Failed to enable alarm: {:?}", e);
//    }
//
//    // Blue Pill onboard LED on PC13 is active-low: drive LOW to light it.
//    let mut led = Output::new(p.PC13, Level::High, Speed::Low);
//
//    // DS3231 INT/SQW is open-drain — pull-up keeps the line high until the
//    // alarm asserts it low. Use EXTI so the falling edge can wake STOP mode.
//    let mut int_pin = ExtiInput::new(p.PB0, p.EXTI0, Pull::Up, Irqs);
//
//    // Configure STOP mode entry:
//    // - RCC: enable PWR clock so PWR_CR is writable.
//    // - PWR_CR: PDDS=0 (STOP, not Standby), LPDS=0 (main regulator on, faster
//    //   wake-up at the cost of more current — sufficient for this demo).
//    // - SCB SCR.SLEEPDEEP=1: deep sleep selects STOP/Standby instead of plain
//    //   Sleep when the core executes WFE/WFI.
//    // The embassy executor calls WFE while no task is ready, so the await on
//    // EXTI below is what actually parks the core in STOP.
//    pac::RCC.apb1enr().modify(|w| w.set_pwren(true));
//    pac::PWR.cr().modify(|w| {
//        w.set_pdds(pac::pwr::vals::Pdds::STOP_MODE);
//        w.set_lpds(false);
//    });
//    unsafe { (*SCB::PTR).scr.modify(|v| v | (1 << 2)) };
//
//    info!("Entering STOP mode, waiting for PB0 low...");
//    // wait_for_low returns immediately if PB0 is already low, so we don't
//    // miss the wake-up if the alarm fired before we armed EXTI.
//    int_pin.wait_for_low().await;
//    info!("Woken by PB0 low — lighting LED");
//    led.set_low();
//
//    loop {
//        cortex_m::asm::wfe();
//    }
//}
