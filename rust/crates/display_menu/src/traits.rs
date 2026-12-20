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

/// Source of the ambient measurements shown next to the time.
pub trait Environment {
    fn temp_c(&self) -> f32;
    fn pressure_pa(&self) -> f32;
    fn humidity_pct(&self) -> f32;
}

/// Source of the diagnostic flags shown on the system screen. Object safe, so the
/// drawable of the menu item does not need to be generic over the state.
pub trait Diagnostics {
    /// Calls `visit` once per flag, with the name of the flag and its value.
    fn for_each_flag(&self, visit: &mut dyn FnMut(&str, bool));

    /// True if any of the "failed" flags is set.
    fn any_failed(&self) -> bool;
}

/// Look of the time on the main screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeStyle {
    #[default]
    Hollow,
    Full,
}

impl TimeStyle {
    pub fn name(self) -> &'static str {
        match self {
            TimeStyle::Hollow => "hollow",
            TimeStyle::Full => "full",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            TimeStyle::Hollow => TimeStyle::Full,
            TimeStyle::Full => TimeStyle::Hollow,
        }
    }
}

/// Source of the look of the time.
pub trait GetTimeStyle {
    fn get_time_style(&self) -> TimeStyle;
}

/// Tells if the alert was set and if is enabled. Does NOT say if the alert is ringing or is snoozed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AlertTimeState {
    /// The alert is `Unset` when it is just not set. There is no value associated with the alert.
    Unset,
    /// The value us `Disabled` when it is set to some hour but not enabled (it will not ring).
    Disabled(DateTime),
    /// The alert is `Enabled` when it is set to some time and enabled (that is, it will ring).
    Enabled(DateTime),
}

impl AlertTimeState {
    pub fn name(self) -> &'static str {
        match self {
            AlertTimeState::Unset => "unset",
            AlertTimeState::Disabled(_) => "disabled",
            AlertTimeState::Enabled(_) => "enabled",
        }
    }

    pub fn time(self) -> Option<DateTime> {
        match self {
            AlertTimeState::Unset => None,
            AlertTimeState::Disabled(t) | AlertTimeState::Enabled(t) => Some(t),
        }
    }
}

/// Tells if the alert is ringing or not. This, in turn, triggers the blinking or music.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AlertRingState {
    Silent,
    Ringing,
}

pub trait GetAlert {
    fn get_desired_alert_time_state(&self) -> AlertTimeState;
    fn get_alert_ring_state(&self) -> AlertRingState;
}
