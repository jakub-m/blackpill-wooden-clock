use minimal_datetime::datetime::{DateTime, Span};

use crate::{
    buf::{write_into, Buf},
    menu::{MenuItemType, MENU_SIZE},
    navigable_menu::{ItemId, Menu},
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
}

impl AppState {
    pub fn set_now(&mut self, clock: DateTime) {
        self.now = (clock + self.offset).expect("date with offset is out of range");
    }

}

/// Source of the current local wall-clock time.
pub trait GetNow {
    fn get_now(&self) -> DateTime;
}

impl GetNow for AppState {
    fn get_now(&self) -> DateTime {
        self.now
    }
}

/// Source of the text that shows the current time.
pub trait TimeText {
    /// Writes the current time into `buf.STR_BUF`. The caller reads it from there,
    /// because the text must outlive this call to be drawn.
    fn time_text(&self, buf: &mut Buf);
}

impl TimeText for AppState {
    fn time_text(&self, buf: &mut Buf) {
        let c = self.now.to_civil();
        write_into(
            &mut buf.STR_BUF,
            format_args!("{:02}:{:02}:{:02}", c.hour, c.minute, c.second),
        );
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
