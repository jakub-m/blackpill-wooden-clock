use core::cmp::Ordering;
use core::ops::{Add, Neg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfBounds;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub years: i16,
    pub months: i16,
    pub days: i32,
    pub hours: i32,
    pub minutes: i32,
    pub seconds: i32,
}

impl Span {
    pub const ZERO: Span = Span {
        years: 0,
        months: 0,
        days: 0,
        hours: 0,
        minutes: 0,
        seconds: 0,
    };

    pub const fn years(years: i16) -> Self {
        Span {
            years,
            ..Span::ZERO
        }
    }

    pub const fn months(months: i16) -> Self {
        Span {
            months,
            ..Span::ZERO
        }
    }

    pub const fn days(days: i32) -> Self {
        Span { days, ..Span::ZERO }
    }

    pub const fn hours(hours: i32) -> Self {
        Span {
            hours,
            ..Span::ZERO
        }
    }

    pub const fn minutes(minutes: i32) -> Self {
        Span {
            minutes,
            ..Span::ZERO
        }
    }

    pub const fn seconds(seconds: i32) -> Self {
        Span {
            seconds,
            ..Span::ZERO
        }
    }
}

impl Neg for Span {
    type Output = Span;

    fn neg(self) -> Span {
        Span {
            years: self.years.saturating_neg(),
            months: self.months.saturating_neg(),
            days: self.days.saturating_neg(),
            hours: self.hours.saturating_neg(),
            minutes: self.minutes.saturating_neg(),
            seconds: self.seconds.saturating_neg(),
        }
    }
}

impl Add<Span> for Span {
    type Output = Span;

    fn add(self, other: Span) -> Span {
        Span {
            years: self.years.saturating_add(other.years),
            months: self.months.saturating_add(other.months),
            days: self.days.saturating_add(other.days),
            hours: self.hours.saturating_add(other.hours),
            minutes: self.minutes.saturating_add(other.minutes),
            seconds: self.seconds.saturating_add(other.seconds),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateTime {
    /// Offset from 2000, 0..99.
    pub year: u8,
    /// 1..12
    pub month: u8,
    /// 1..31
    pub day: u8,
    /// 1..7, ISO: 1 = Monday .. 7 = Sunday
    pub weekday: u8,
    /// 0..23
    pub hour: u8,
    /// 0..59
    pub minute: u8,
    /// 0..59
    pub second: u8,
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

impl PartialOrd for DateTime {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DateTime {
    fn cmp(&self, other: &Self) -> Ordering {
        self.sort_key().cmp(&other.sort_key())
    }
}

impl DateTime {
    pub fn is_valid(&self) -> bool {
        self.fields_are_valid() && (1..=7).contains(&self.weekday)
    }

    fn sort_key(&self) -> (u8, u8, u8, u8, u8, u8) {
        (
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute,
            self.second,
        )
    }

    fn fields_are_valid(&self) -> bool {
        self.year <= 99
            && (1..=12).contains(&self.month)
            && self.day >= 1
            && i64::from(self.day) <= days_in_month(2000 + i64::from(self.year), self.month)
            && self.hour < 24
            && self.minute < 60
            && self.second < 60
    }

    fn from_days_and_seconds(days: i64, time_of_day: i64) -> Result<Self, OutOfBounds> {
        let (year, month, day) = civil_from_days(days);
        if !(2000..=2099).contains(&year) {
            return Err(OutOfBounds);
        }
        Ok(DateTime {
            year: (year - 2000) as u8,
            month: month as u8,
            day: day as u8,
            weekday: ((days + 3).rem_euclid(7) + 1) as u8,
            hour: (time_of_day / 3_600) as u8,
            minute: (time_of_day % 3_600 / 60) as u8,
            second: (time_of_day % 60) as u8,
        })
    }
}

impl Add<Span> for DateTime {
    type Output = Result<DateTime, OutOfBounds>;

    fn add(self, span: Span) -> Self::Output {
        if !self.fields_are_valid() {
            return Err(OutOfBounds);
        }

        let months_total = (2000 + i64::from(self.year)) * 12
            + i64::from(self.month - 1)
            + i64::from(span.years) * 12
            + i64::from(span.months);
        let year = months_total.div_euclid(12);
        let month = months_total.rem_euclid(12) as u8 + 1;
        let day = i64::from(self.day).min(days_in_month(year, month));

        let days = days_from_civil(year, i64::from(month), day) + i64::from(span.days);
        let seconds = i64::from(self.hour) * 3_600
            + i64::from(self.minute) * 60
            + i64::from(self.second)
            + i64::from(span.hours) * 3_600
            + i64::from(span.minutes) * 60
            + i64::from(span.seconds);

        Self::from_days_and_seconds(
            days + seconds.div_euclid(86_400),
            seconds.rem_euclid(86_400),
        )
    }
}

fn days_in_month(year: i64, month: u8) -> i64 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn is_leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let doy = (153 * if month > 2 { month - 3 } else { month + 9 } + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(feature = "defmt")]
impl defmt::Format for DateTime {
    fn format(&self, fmt: defmt::Formatter) {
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

impl ufmt::uDisplay for DateTime {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> DateTime {
        DateTime {
            year: (year - 2000) as u8,
            month,
            day,
            weekday: 1,
            hour,
            minute,
            second,
        }
    }

    fn ymdhms(t: DateTime) -> (u16, u8, u8, u8, u8, u8) {
        (
            2000 + u16::from(t.year),
            t.month,
            t.day,
            t.hour,
            t.minute,
            t.second,
        )
    }

    fn add(t: DateTime, span: Span) -> (u16, u8, u8, u8, u8, u8) {
        ymdhms((t + span).unwrap())
    }

    #[test]
    fn month_end_clamping() {
        let jan31 = dt(2023, 1, 31, 10, 0, 0);
        assert_eq!(add(jan31, Span::months(1)), (2023, 2, 28, 10, 0, 0));
        assert_eq!(add(jan31, Span::months(2)), (2023, 3, 31, 10, 0, 0));
        assert_eq!(add(jan31, Span::months(3)), (2023, 4, 30, 10, 0, 0));
        assert_eq!(add(jan31, Span::months(-2)), (2022, 11, 30, 10, 0, 0));
        assert_eq!(add(jan31, Span::months(13)), (2024, 2, 29, 10, 0, 0));
    }

    #[test]
    fn leap_years() {
        let feb29_2024 = dt(2024, 2, 29, 0, 0, 0);
        assert_eq!(add(feb29_2024, Span::years(1)), (2025, 2, 28, 0, 0, 0));
        assert_eq!(add(feb29_2024, Span::years(4)), (2028, 2, 29, 0, 0, 0));
        assert_eq!(add(feb29_2024, Span::years(-4)), (2020, 2, 29, 0, 0, 0));
        assert_eq!(add(feb29_2024, Span::days(1)), (2024, 3, 1, 0, 0, 0));
        let feb28_2028 = dt(2028, 2, 28, 0, 0, 0);
        assert_eq!(add(feb28_2028, Span::days(1)), (2028, 2, 29, 0, 0, 0));
        assert_eq!(add(feb28_2028, Span::days(2)), (2028, 3, 1, 0, 0, 0));
        let feb28_2023 = dt(2023, 2, 28, 0, 0, 0);
        assert_eq!(add(feb28_2023, Span::days(1)), (2023, 3, 1, 0, 0, 0));
        assert_eq!(
            add(dt(2023, 3, 1, 0, 0, 0), Span::days(-1)),
            (2023, 2, 28, 0, 0, 0)
        );
        assert_eq!(
            add(dt(2024, 3, 1, 0, 0, 0), Span::days(-1)),
            (2024, 2, 29, 0, 0, 0)
        );
        assert_eq!(
            add(dt(2100 - 1, 2, 28, 0, 0, 0), Span::days(1)),
            (2099, 3, 1, 0, 0, 0)
        );
    }

    #[test]
    fn carry_across_month_and_year() {
        let end = dt(2023, 12, 31, 23, 59, 59);
        assert_eq!(add(end, Span::seconds(1)), (2024, 1, 1, 0, 0, 0));
        assert_eq!(add(end, Span::minutes(1)), (2024, 1, 1, 0, 0, 59));
        assert_eq!(add(end, Span::hours(1)), (2024, 1, 1, 0, 59, 59));
        assert_eq!(add(end, Span::days(1)), (2024, 1, 1, 23, 59, 59));
        let start = dt(2024, 1, 1, 0, 0, 0);
        assert_eq!(add(start, Span::seconds(-1)), (2023, 12, 31, 23, 59, 59));
        assert_eq!(add(start, Span::minutes(-1)), (2023, 12, 31, 23, 59, 0));
        assert_eq!(add(start, Span::hours(-1)), (2023, 12, 31, 23, 0, 0));
        assert_eq!(add(start, Span::days(-1)), (2023, 12, 31, 0, 0, 0));
        assert_eq!(add(start, Span::months(-1)), (2023, 12, 1, 0, 0, 0));
        let month_end = dt(2023, 4, 30, 23, 0, 0);
        assert_eq!(add(month_end, Span::hours(1)), (2023, 5, 1, 0, 0, 0));
        assert_eq!(add(month_end, Span::days(366)), (2024, 4, 30, 23, 0, 0));
    }

    #[test]
    fn mixed_and_large_spans() {
        let t = dt(2023, 1, 31, 12, 0, 0);
        let span = Span {
            years: 1,
            months: 1,
            days: 1,
            hours: 13,
            minutes: 1,
            seconds: 1,
        };
        assert_eq!(add(t, span), (2024, 3, 2, 1, 1, 1));
        assert_eq!(
            add(t, Span::seconds(86_400 * 2 + 5)),
            (2023, 2, 2, 12, 0, 5)
        );
        assert_eq!(add(t, Span::ZERO), ymdhms(t));
    }

    #[test]
    fn out_of_range_years() {
        assert_eq!(
            dt(2099, 12, 31, 23, 59, 59) + Span::seconds(1),
            Err(OutOfBounds)
        );
        assert_eq!(dt(2099, 6, 1, 0, 0, 0) + Span::years(1), Err(OutOfBounds));
        assert_eq!(
            dt(2000, 1, 1, 0, 0, 0) + Span::seconds(-1),
            Err(OutOfBounds)
        );
        assert_eq!(dt(2000, 1, 1, 0, 0, 0) + Span::months(-1), Err(OutOfBounds));
        assert_eq!(
            dt(2000, 1, 1, 0, 0, 0) + Span::years(i16::MIN),
            Err(OutOfBounds)
        );
        assert_eq!(
            dt(2000, 1, 1, 0, 0, 0) + Span::days(i32::MAX),
            Err(OutOfBounds)
        );
        assert!((dt(2099, 12, 31, 23, 59, 58) + Span::seconds(1)).is_ok());
        assert!((dt(2000, 1, 1, 0, 0, 0) + Span::years(99)).is_ok());
    }

    #[test]
    fn invalid_start_is_error() {
        let mut t = dt(2023, 1, 1, 0, 0, 0);
        t.month = 13;
        assert_eq!(t + Span::ZERO, Err(OutOfBounds));
    }

    #[test]
    fn weekday_is_iso() {
        let t = (dt(2024, 2, 29, 0, 0, 0) + Span::ZERO).unwrap();
        assert_eq!(t.weekday, 4);
        let t = (dt(2000, 1, 1, 0, 0, 0) + Span::ZERO).unwrap();
        assert_eq!(t.weekday, 6);
        let t = (dt(2024, 3, 3, 0, 0, 0) + Span::ZERO).unwrap();
        assert_eq!(t.weekday, 7);
        let t = (dt(2024, 3, 4, 0, 0, 0) + Span::ZERO).unwrap();
        assert_eq!(t.weekday, 1);
        let t = (dt(2024, 2, 29, 0, 0, 0) + Span::days(3)).unwrap();
        assert_eq!(t.weekday, 7);
    }

    #[test]
    fn validity() {
        let ok = DateTime {
            weekday: 3,
            ..dt(2024, 2, 29, 23, 59, 59)
        };
        assert!(ok.is_valid());
        assert!(DateTime::default().is_valid());
        assert!(!DateTime { month: 0, ..ok }.is_valid());
        assert!(!DateTime { month: 13, ..ok }.is_valid());
        assert!(!DateTime { day: 0, ..ok }.is_valid());
        assert!(!DateTime { day: 30, ..ok }.is_valid());
        assert!(!DateTime {
            year: 23,
            day: 29,
            ..ok
        }
        .is_valid());
        assert!(!DateTime { year: 100, ..ok }.is_valid());
        assert!(!DateTime { hour: 24, ..ok }.is_valid());
        assert!(!DateTime { minute: 60, ..ok }.is_valid());
        assert!(!DateTime { second: 60, ..ok }.is_valid());
        assert!(!DateTime { weekday: 0, ..ok }.is_valid());
        assert!(!DateTime { weekday: 8, ..ok }.is_valid());
        assert!(!DateTime { month: 0xFF, ..ok }.is_valid());
    }

    #[test]
    fn ordering_ignores_weekday() {
        let a = DateTime {
            weekday: 5,
            ..dt(2024, 1, 1, 0, 0, 0)
        };
        let b = DateTime {
            weekday: 1,
            ..dt(2024, 1, 1, 0, 0, 0)
        };
        assert_eq!(a.cmp(&b), Ordering::Equal);
        assert!(dt(2023, 12, 31, 23, 59, 59) < dt(2024, 1, 1, 0, 0, 0));
        assert!(dt(2024, 2, 1, 0, 0, 0) > dt(2024, 1, 31, 23, 59, 59));
        assert!(dt(2024, 1, 1, 0, 1, 0) > dt(2024, 1, 1, 0, 0, 59));
    }

    #[test]
    fn span_arithmetic() {
        assert_eq!(Span::default(), Span::ZERO);
        let sum = Span::years(1)
            + Span::months(2)
            + Span::days(3)
            + Span::hours(4)
            + Span::minutes(5)
            + Span::seconds(6);
        assert_eq!(
            sum,
            Span {
                years: 1,
                months: 2,
                days: 3,
                hours: 4,
                minutes: 5,
                seconds: 6
            }
        );
        assert_eq!(Span::days(2) + Span::days(-5), Span::days(-3));
        assert_eq!(-sum + sum, Span::ZERO);
        assert_eq!(-Span::ZERO, Span::ZERO);
        assert_eq!(-Span::days(i32::MIN), Span::days(i32::MAX));
        assert_eq!(Span::days(i32::MAX) + Span::days(1), Span::days(i32::MAX));
        assert_eq!(-Span::hours(7), Span::hours(-7));
        assert_eq!(Span::hours(7).neg(), Span::hours(-7));
    }
}
