//! State of the whole application in exactly the shape that is needed in the
//! final embedded app. Moved to separate crate so display can be tested with
//! this state.

#![no_std]

use core::cell::Cell;

#[allow(non_camel_case_types)]
pub type uflag = u32;
pub const FLAG_CLOCK_READ_FAILED: uflag = 1 << 0;
pub const FLAG_HUMIDITY_READ_FAILED: uflag = 1 << 1;
pub const FLAG_PRESSURE_READ_FAILED: uflag = 1 << 2;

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

    /// Current time.
    time: Cell<T>,

    /// Extra binary flags.
    flags: Cell<uflag>,

    /// Dirty means that something changed in the state and is a signal for the
    /// task that refreshes the display to refresh it.
    dirty: Cell<bool>,

    /// State of the alarm clock.
    alarm_state: Cell<AlarmState>,
}

#[derive(Clone, Copy)]
pub enum AlarmState {
    Disarmed,
    Armed,
    Fired,
}

impl<T: Copy + PartialEq + Default> Default for AppState<T> {
    fn default() -> Self {
        Self {
            humidity_pct: Default::default(),
            pressure_pa: Default::default(),
            temp_c: Default::default(),
            time: Default::default(),
            flags: Default::default(),
            dirty: Cell::new(false),
            alarm_state: Cell::new(AlarmState::Disarmed),
        }
    }
}

impl<T: Copy + PartialEq> AppState<T> {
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
    pub fn set_time(&self, v: &T) {
        let c = self.time.get();
        if c != *v {
            self.time.set(*v);
            self.set_dirty();
        }
    }
    pub fn get_time(&self) -> T {
        self.time.get()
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
    pub fn check_flag(&self, v: uflag) -> bool {
        let flags = self.flags.get();
        flags & v > 0
    }
    pub fn set_alarm_state(&self, v: AlarmState) {
        self.set_dirty();
        self.alarm_state.set(v);
    }
    pub fn get_alarm_state(&self) -> AlarmState {
        self.alarm_state.get()
    }
}
