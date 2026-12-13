use core::ops::Add;

/// Minimal, limited date-time struct without time zone. Just epoch seconds and
/// simple display. Limited epoch seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct DateTime(i32);

/// Limited time difference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span(i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfBounds;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Civil {
    pub year: i16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Span {
    pub const fn from_seconds(seconds: i32) -> Self {
        Span(seconds)
    }

    pub const fn seconds(self) -> i32 {
        self.0
    }
}

impl DateTime {
    pub fn from_seconds(seconds: i64) -> Result<Self, OutOfBounds> {
        i32::try_from(seconds)
            .map(DateTime)
            .map_err(|_| OutOfBounds)
    }

    pub const fn seconds(self) -> i32 {
        self.0
    }

    pub fn from_civil(civil: Civil) -> Result<Self, OutOfBounds> {
        let year = i64::from(civil.year) - i64::from(civil.month <= 2);
        let era = year.div_euclid(400);
        let yoe = year.rem_euclid(400);
        let month = i64::from(civil.month);
        let doy = (153 * if month > 2 { month - 3 } else { month + 9 } + 2) / 5
            + i64::from(civil.day)
            - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;
        Self::from_seconds(
            days * 86_400
                + i64::from(civil.hour) * 3_600
                + i64::from(civil.minute) * 60
                + i64::from(civil.second),
        )
    }

    pub fn to_civil(self) -> Civil {
        let secs = self.0 as i64;
        let days = secs.div_euclid(86_400);
        let rem = secs.rem_euclid(86_400);

        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };

        Civil {
            year: year as i16,
            month: month as u8,
            day: day as u8,
            hour: (rem / 3_600) as u8,
            minute: (rem % 3_600 / 60) as u8,
            second: (rem % 60) as u8,
        }
    }
}

impl Add<Span> for DateTime {
    type Output = Result<DateTime, OutOfBounds>;

    fn add(self, span: Span) -> Self::Output {
        self.0.checked_add(span.0).map(DateTime).ok_or(OutOfBounds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch() {
        let c = DateTime::from_seconds(0).unwrap().to_civil();
        assert_eq!(
            (c.year, c.month, c.day, c.hour, c.minute, c.second),
            (1970, 1, 1, 0, 0, 0)
        );
    }

    #[test]
    fn negative_and_leap() {
        let c = DateTime::from_seconds(-1).unwrap().to_civil();
        assert_eq!(
            (c.year, c.month, c.day, c.hour, c.minute, c.second),
            (1969, 12, 31, 23, 59, 59)
        );
        let c = DateTime::from_seconds(951_782_400).unwrap().to_civil();
        assert_eq!((c.year, c.month, c.day), (2000, 2, 29));
    }

    #[test]
    fn civil_round_trip() {
        for seconds in [0, -1, 951_782_400 + 3_661, 1_700_000_000] {
            let t = DateTime::from_seconds(seconds).unwrap();
            assert_eq!(DateTime::from_civil(t.to_civil()), Ok(t));
        }
    }

    #[test]
    fn bounds() {
        assert_eq!(
            DateTime::from_seconds(i64::from(i32::MAX) + 1),
            Err(OutOfBounds)
        );
        let max = DateTime::from_seconds(i32::MAX as i64).unwrap();
        assert_eq!(max + Span::from_seconds(1), Err(OutOfBounds));
        assert_eq!(max + Span::from_seconds(-1), Ok(DateTime(i32::MAX - 1)));
    }
}
