//! State of the whole application in exactly the shape that is needed in the
//! final embedded app. Moved to separate crate so display can be tested with
//! this state.

#![no_std]

use core::cell::Cell;

pub use display::traits::{AlertRingState, AlertTimeState};
use display::{
    buf::{write_into, Buf},
    menu::{build_menu, MenuItemType, MenuItems, MENU_SIZE},
    navigable_menu::{Dir, ItemId, Menu},
    traits::{Diagnostics, Environment, GetAlert, GetNow, GetTimeStyle, TimeStyle, TimeText},
};
use flags::{
    uflag, ALERT_FAILED, CLOCK_FAILED, HUMIDITY_FAILED, HUMIDITY_INIT_OK, PRESSURE_FAILED,
    PRESSURE_INIT_OK,
};
use minimal_datetime::datetime::{DateTime, Span};

pub mod flags {
    #[allow(non_camel_case_types)]
    pub type uflag = u32;

    pub const CLOCK_FAILED: uflag = 1 << 0;
    /// Initialization of humidity OK.
    pub const HUMIDITY_INIT_OK: uflag = 1 << 1;
    /// Humidity initialization or read failed.
    pub const HUMIDITY_FAILED: uflag = 1 << 2;
    /// Pressure initialization OK.
    pub const PRESSURE_INIT_OK: uflag = 1 << 3;
    /// Pressure initializatin or read failed.
    pub const PRESSURE_FAILED: uflag = 1 << 4;
    /// Hardware alert failed.
    pub const ALERT_FAILED: uflag = 1 << 5;
}

/// State of the whole application. This state is read and written by different
/// tasks, concurrently. ALL the communication between the tasks goes though
/// this shared application state.
///
/// Generic over the time type, because the time representation belongs to the
/// clock driver and not to the state.
pub struct AppState<T: Copy + PartialEq> {
    /// Humidity percent.
    humidity_pct: Cell<f32>,

    /// Pressure in pascals.
    pressure_pa: Cell<f32>,

    /// Temperature in Celsius.
    temp_c: Cell<f32>,

    /// Time read from the RTC.
    time_from_rtc: Cell<T>,

    /// Time the user set in the settings. `None` until the user changes it.
    desired_time_set_in_settings: Cell<Option<T>>,

    /// Extra binary flags.
    flags: Cell<uflag>,

    /// Dirty means that something changed in the state and is a signal for the
    /// task that refreshes the display to refresh it.
    dirty: Cell<bool>,

    /// `alert_needs_rtc_update` says if the alert satte was changed (e.g. in the settings). If it was, the
    /// alert state will be applied to RTC.
    alert_needs_rtc_update: Cell<bool>,

    /// Look of the time on the main screen.
    time_style: Cell<TimeStyle>,

    /// The alerts are set in hardware. This variable, when set, should
    /// (eventually) reflect the state of the alert in the hardware (that is,
    /// should be set). Avoid situation when the alert in hardware is different
    /// than this value, because it will be very hard to figure why alert is
    /// firing.
    desired_alert_time_state: Cell<AlertTimeState>,

    /// Tells if the alert is ringing _now_.
    alert_ring_state: Cell<AlertRingState>,

    /// What the display shows.
    display_mode: Cell<DisplayMode>,

    /// Item of [AppState::settings_menu] that the user currently points at.
    settings_cursor: Cell<ItemId>,

    pub settings_menu: Menu<MenuItemType<'static>, MENU_SIZE>,

    /// Ids of the items of [AppState::settings_menu].
    pub menu_items: MenuItems,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickHandled {
    Yes,
    No,
}

/// Main mode of display. Like, show main date-time, or show settings menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayMode {
    /// Default view with the actual time.
    Time,
    /// Settings menu, navigable with the knob.
    SettingsMenu,
}

impl<T: Copy + PartialEq + Default> Default for AppState<T> {
    fn default() -> Self {
        let (settings_menu, menu_items) = build_menu();
        Self {
            settings_cursor: Cell::new(settings_menu.get_init_item_id()),
            settings_menu,
            menu_items,
            display_mode: Cell::new(DisplayMode::Time),
            time_style: Default::default(),
            humidity_pct: Default::default(),
            pressure_pa: Default::default(),
            temp_c: Default::default(),
            time_from_rtc: Default::default(),
            desired_time_set_in_settings: Cell::new(None),
            flags: Default::default(),
            dirty: Cell::new(false),
            alert_needs_rtc_update: Cell::new(false),
            desired_alert_time_state: Cell::new(AlertTimeState::Unset),
            alert_ring_state: Cell::new(AlertRingState::Silent),
        }
    }
}

impl AppState<DateTime> {
    pub fn shift_desired_time_set_in_settings(&self, span: Span) {
        if let Ok(shifted) = self.get_time() + span {
            self.set_desired_time_set_in_settings(Some(shifted));
        }
    }

    pub fn shift_alert_time(&self, span: Span) {
        let shift = |t: DateTime| t + span;
        let shifted = match self.get_desired_alert_time_state() {
            AlertTimeState::Unset => shift(self.get_time()).map(AlertTimeState::Disabled),
            AlertTimeState::Disabled(t) => shift(t).map(AlertTimeState::Disabled),
            AlertTimeState::Enabled(t) => shift(t).map(AlertTimeState::Enabled),
        };
        if let Ok(shifted) = shifted {
            self.set_desired_alert_time_state(shifted);
            self.set_alert_needs_rtc_update(true);
        }
    }

    pub fn start_test_alert(&self, cursor: ItemId) -> bool {
        if cursor != self.menu_items.system.test_alert {
            return false;
        }
        self.set_alert_ring_state(AlertRingState::Ringing);
        self.set_display_mode(DisplayMode::Time);
        true
    }

    pub fn start_alert_in_five_seconds(&self, cursor: ItemId) -> ClickHandled {
        if cursor != self.menu_items.system.alert_in_five_seconds {
            return ClickHandled::No;
        }
        if let Ok(time) = self.get_time() + Span::seconds(5) {
            self.set_desired_alert_time_state(AlertTimeState::Enabled(time));
            self.set_alert_needs_rtc_update(true);
        }
        self.set_display_mode(DisplayMode::Time);
        ClickHandled::Yes
    }

    /// Returns whether `choice` is one of the alert state choices. If it is, the
    /// state is applied and the cursor goes back to the state row.
    pub fn choose_alert_state(&self, choice: ItemId) -> bool {
        let alert_set = &self.menu_items.alert_set;
        let time = self
            .get_desired_alert_time_state()
            .time()
            .unwrap_or_else(|| self.get_time());
        let chosen = if choice == alert_set.choose_unset {
            AlertTimeState::Unset
        } else if choice == alert_set.choose_disabled {
            AlertTimeState::Disabled(time)
        } else if choice == alert_set.choose_enabled {
            AlertTimeState::Enabled(time)
        } else {
            return false;
        };
        self.set_desired_alert_time_state(chosen);
        self.set_alert_needs_rtc_update(true);
        self.set_settings_cursor(alert_set.state);
        true
    }
}

impl<T: Copy + PartialEq> AppState<T> {
    pub fn get_desired_time_set_in_settings(&self) -> Option<T> {
        self.desired_time_set_in_settings.get()
    }
    pub fn set_desired_time_set_in_settings(&self, v: Option<T>) {
        if self.desired_time_set_in_settings.get() != v {
            self.desired_time_set_in_settings.set(v);
            self.set_dirty();
        }
    }
    pub fn set_time_style(&self, v: TimeStyle) {
        if self.time_style.get() != v {
            self.time_style.set(v);
            self.set_dirty();
        }
    }
    pub fn get_display_mode(&self) -> DisplayMode {
        self.display_mode.get()
    }
    pub fn set_display_mode(&self, v: DisplayMode) {
        if self.display_mode.get() != v {
            self.display_mode.set(v);
            self.set_dirty();
        }
    }
    pub fn get_settings_cursor(&self) -> ItemId {
        self.settings_cursor.get()
    }
    /// Moves the cursor in the settings menu. Returns whether it moved.
    pub fn navigate_settings(&self, dir: Dir) -> bool {
        let mut cursor = self.settings_cursor.get();
        let moved = self.settings_menu.navigate_mut(&mut cursor, dir);
        if moved {
            self.settings_cursor.set(cursor);
            self.set_dirty();
        }
        moved
    }
    pub fn set_settings_cursor(&self, cursor: ItemId) {
        self.settings_cursor.set(cursor);
        self.set_dirty();
    }
    pub fn set_dirty(&self) {
        self.dirty.set(true)
    }
    /// Set dirty flag to false and return the value before the reset.
    pub fn reset_dirty(&self) -> bool {
        let prev_dirty = self.dirty.get();
        self.dirty.set(false);
        prev_dirty
    }
    pub fn set_temp_c(&self, v: f32) {
        let c = self.temp_c.get();
        if c != v {
            self.temp_c.set(v);
            self.set_dirty()
        }
    }
    pub fn get_temp_c(&self) -> f32 {
        self.temp_c.get()
    }
    pub fn set_time_from_rtc(&self, v: &T) {
        if self.time_from_rtc.get() != *v {
            self.time_from_rtc.set(*v);
            self.set_dirty();
        }
    }
    pub fn get_time_from_rtc(&self) -> T {
        self.time_from_rtc.get()
    }
    pub fn get_time(&self) -> T {
        self.desired_time_set_in_settings
            .get()
            .unwrap_or_else(|| self.time_from_rtc.get())
    }
    pub fn set_humidity(&self, v: f32) {
        let c = self.humidity_pct.get();
        if c != v {
            self.humidity_pct.set(v);
            self.set_dirty();
        }
    }
    pub fn get_humidity(&self) -> f32 {
        self.humidity_pct.get()
    }
    pub fn set_pressure(&self, v: f32) {
        let c = self.pressure_pa.get();
        if c != v {
            self.pressure_pa.set(v);
            self.set_dirty();
        }
    }
    pub fn get_pressure(&self) -> f32 {
        self.pressure_pa.get()
    }
    pub fn set_flag(&self, v: uflag) {
        let c = self.flags.get();
        let updated = c | v;
        if updated != c {
            self.flags.set(updated);
            self.set_dirty();
        }
    }
    pub fn clear_flag(&self, v: uflag) {
        let c = self.flags.get();
        let updated = c & !v;
        if updated != c {
            self.flags.set(updated);
            self.set_dirty();
        }
    }
    pub fn check_flag(&self, v: uflag) -> bool {
        let flags = self.flags.get();
        flags & v > 0
    }
    pub fn get_alert_needs_rtc_update(&self) -> bool {
        self.alert_needs_rtc_update.get()
    }
    pub fn set_alert_needs_rtc_update(&self, v: bool) {
        self.alert_needs_rtc_update.set(v);
    }
    pub fn get_desired_alert_time_state(&self) -> AlertTimeState {
        self.desired_alert_time_state.get()
    }
    pub fn set_desired_alert_time_state(&self, v: AlertTimeState) {
        if self.desired_alert_time_state.get() != v {
            self.desired_alert_time_state.set(v);
            self.set_dirty();
        }
    }
    pub fn get_alert_ring_state(&self) -> AlertRingState {
        self.alert_ring_state.get()
    }
    pub fn set_alert_ring_state(&self, v: AlertRingState) {
        if self.alert_ring_state.get() != v {
            self.alert_ring_state.set(v);
            self.set_dirty();
        }
    }
}

impl GetNow for AppState<DateTime> {
    fn get_now(&self) -> DateTime {
        self.get_time()
    }
}

impl TimeText for AppState<DateTime> {
    fn format_time_text_to(&self, buf: &mut Buf) {
        let c = self.get_time();
        write_into(
            &mut buf.STR_BUF,
            format_args!("{:02}:{:02}", c.hour, c.minute),
        );
    }
}

impl<T: Copy + PartialEq> Environment for AppState<T> {
    fn temp_c(&self) -> f32 {
        self.get_temp_c()
    }

    fn pressure_pa(&self) -> f32 {
        self.get_pressure()
    }

    fn humidity_pct(&self) -> f32 {
        self.get_humidity()
    }
}

impl<T: Copy + PartialEq> Diagnostics for AppState<T> {
    fn for_each_flag(&self, visit: &mut dyn FnMut(&str, bool)) {
        const FLAG_NAMES: [(uflag, &str); 6] = [
            (CLOCK_FAILED, "clock failed"),
            (HUMIDITY_INIT_OK, "env sensor init ok"),
            (HUMIDITY_FAILED, "humidity failed"),
            (PRESSURE_INIT_OK, "pressure init ok"),
            (PRESSURE_FAILED, "pressure failed"),
            (ALERT_FAILED, "alert failed"),
        ];
        for (flag, name) in FLAG_NAMES {
            visit(name, self.check_flag(flag));
        }
    }

    fn any_failed(&self) -> bool {
        [CLOCK_FAILED, HUMIDITY_FAILED, PRESSURE_FAILED, ALERT_FAILED]
            .into_iter()
            .any(|flag| self.check_flag(flag))
    }
}

impl<T: Copy + PartialEq> GetAlert for AppState<T> {
    fn get_desired_alert_time_state(&self) -> AlertTimeState {
        AppState::get_desired_alert_time_state(self)
    }
    fn get_alert_ring_state(&self) -> AlertRingState {
        AppState::get_alert_ring_state(self)
    }
}

impl<T: Copy + PartialEq> GetTimeStyle for AppState<T> {
    fn get_time_style(&self) -> TimeStyle {
        self.time_style.get()
    }
}
