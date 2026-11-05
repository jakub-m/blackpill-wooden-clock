use jiff::{civil::DateTime, Span};

use crate::{
    buf::write_into,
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
    /// Buffer to render current time.
    pub time_buffer: [u8; 8],
}

impl AppState {
    pub fn set_now(&mut self, clock: DateTime) {
        self.now = clock
            .checked_add(self.offset)
            .expect("date with offset is out of range");
        write_into(&mut self.time_buffer, self.now.strftime("%H:%M:%S"));
    }

    pub fn time_text(&self) -> &str {
        core::str::from_utf8(&self.time_buffer).expect("time buffer is ASCII")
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
