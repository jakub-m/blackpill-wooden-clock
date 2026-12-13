use minimal_datetime::datetime::{DateTime, Span};

use display::{
    buf::{write_into, Buf},
    menu::{MenuItemType, MENU_SIZE},
    navigable_menu::{ItemId, Menu},
    traits::{Environment, GetNow, TimeText},
};

/// [AppState] holds all the state of the application. There should be no other
/// state than the [AppState].
///
/// The buffers are needed to render current time and date and return a borrowed value.
/// Those borrowed values are further needed to be passed to [embedded_graphics::text::Text].
#[derive(Debug)]
pub struct AppState {
    /// Local wall-clock time, clock plus [AppState::offset].
    pub now: DateTime,
    /// Edited by the settings menu. Kept apart from the clock, because the clock
    /// is read again on every frame and would undo the edit.
    pub offset: Span,
    pub display_mode: DisplayMode,
    pub settings_menu: Menu<MenuItemType<'static>, MENU_SIZE>,
    /// Item of [AppState::settings_menu] that the user currently points at.
    pub settings_cursor: ItemId,

    pub humidity_pct: f32,
    pub pressure_pa: f32,
    pub temp_c: f32,
}

impl AppState {
    pub fn set_now(&mut self, clock: DateTime) {
        self.now = (clock + self.offset).expect("date with offset is out of range");
    }
}

impl GetNow for AppState {
    fn get_now(&self) -> DateTime {
        self.now
    }
}

impl TimeText for AppState {
    fn format_time_text_to(&self, buf: &mut Buf) {
        let c = self.now.to_civil();
        write_into(
            &mut buf.STR_BUF,
            format_args!("{:02}:{:02}:{:02}", c.hour, c.minute, c.second),
        );
    }
}

impl Environment for AppState {
    fn temp_c(&self) -> f32 {
        self.temp_c
    }

    fn pressure_pa(&self) -> f32 {
        self.pressure_pa
    }

    fn humidity_pct(&self) -> f32 {
        self.humidity_pct
    }
}

/// Main mode of display. Like, show main date-time, or show settings menu.
#[derive(Debug, PartialEq, Eq)]
pub enum DisplayMode {
    /// Default view with the actual time.
    Time,
    /// Settings menu, navigable with the knob.
    SettingsMenu,
}
