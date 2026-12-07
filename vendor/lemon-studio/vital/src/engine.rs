//! Raw FFI to the JUCE-free Vital synthesis core (`cpp/vital_wrapper.cpp`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::CString;
use std::os::raw::c_char;

#[repr(C)]
pub struct VitalOpaque {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn vital_create(rate: i32) -> *mut VitalOpaque;
    fn vital_destroy(engine: *mut VitalOpaque);
    fn vital_set_param(engine: *mut VitalOpaque, name: *const c_char, value: f32);
    fn vital_get_param(engine: *mut VitalOpaque, name: *const c_char) -> f32;
    fn vital_note_on(engine: *mut VitalOpaque, note: i32, velocity: f32);
    fn vital_note_off(engine: *mut VitalOpaque, note: i32);
    fn vital_render_planar(engine: *mut VitalOpaque, left: *mut f32, right: *mut f32, frames: i32);
    fn vital_wavetable_set(engine: *mut VitalOpaque, osc: i32, frames: *const f32, count: i32) -> i32;
    fn vital_wavetable_draw(
        engine: *mut VitalOpaque,
        osc: i32,
        stroke: *const f32,
        points: i32,
        harmonics: i32,
        smooth: f32,
    ) -> i32;
    fn vital_set_shape(engine: *mut VitalOpaque, osc: i32, shape: i32) -> i32;
    fn vital_connect_modulation(engine: *mut VitalOpaque, index: i32, source: *const c_char, destination: *const c_char) -> i32;
    fn vital_disconnect_modulation(engine: *mut VitalOpaque, index: i32) -> i32;
    fn vital_wavetable_import(
        engine: *mut VitalOpaque,
        osc: i32,
        mono: *const f32,
        samples: i32,
        rate: i32,
        mode: i32,
        frames: i32,
    ) -> i32;
}

/// The engine, owned by the audio thread.
pub struct Engine {
    raw: *mut VitalOpaque,
    rate: i32,
    /// `CString`s of the parameter names, made once (the audio thread must not allocate per block).
    names: RefCell<HashMap<&'static str, CString>>,
}

// The engine is only touched from the audio thread (and its editor messages go through the parameters).
unsafe impl Send for Engine {}

impl Engine {
    pub fn new(rate: f32) -> Self {
        let rate = rate.round().max(8000.0) as i32;
        let raw = unsafe { vital_create(rate) };
        Engine { raw, rate, names: RefCell::new(HashMap::new()) }
    }

    pub fn rate(&self) -> i32 {
        self.rate
    }

    pub fn is_valid(&self) -> bool {
        !self.raw.is_null()
    }

    pub fn set(&self, name: &'static str, value: f32) {
        if self.raw.is_null() {
            return;
        }
        let mut names = self.names.borrow_mut();
        let c = names.entry(name).or_insert_with(|| CString::new(name).unwrap_or_default());
        unsafe { vital_set_param(self.raw, c.as_ptr(), value) };
    }

    pub fn get(&self, name: &'static str) -> f32 {
        if self.raw.is_null() {
            return 0.0;
        }
        let mut names = self.names.borrow_mut();
        let c = names.entry(name).or_insert_with(|| CString::new(name).unwrap_or_default());
        unsafe { vital_get_param(self.raw, c.as_ptr()) }
    }

    pub fn note_on(&self, note: u8, velocity: f32) {
        if !self.raw.is_null() {
            unsafe { vital_note_on(self.raw, i32::from(note), velocity) };
        }
    }

    pub fn note_off(&self, note: u8) {
        if !self.raw.is_null() {
            unsafe { vital_note_off(self.raw, i32::from(note)) };
        }
    }

    pub fn render(&self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len());
        if self.raw.is_null() || frames == 0 {
            return;
        }
        unsafe {
            vital_render_planar(self.raw, left.as_mut_ptr(), right.as_mut_ptr(), frames as i32);
        }
    }

    /// Install a wavetable (`count` frames of 2048 samples).
    pub fn wavetable_set(&self, osc: usize, samples: &[f32]) -> bool {
        if self.raw.is_null() || samples.len() % 2048 != 0 {
            return false;
        }
        let count = (samples.len() / 2048) as i32;
        unsafe { vital_wavetable_set(self.raw, osc as i32, samples.as_ptr(), count) != 0 }
    }

    /// Replace an oscillator's wavetable with one hand-drawn stroke; points are (x, y) pairs.
    pub fn wavetable_draw(&self, osc: usize, stroke: &[f32], harmonics: i32, smooth: f32) -> bool {
        if self.raw.is_null() || stroke.len() < 4 || stroke.len() % 2 != 0 {
            return false;
        }
        unsafe {
            vital_wavetable_draw(
                self.raw,
                osc as i32,
                stroke.as_ptr(),
                (stroke.len() / 2) as i32,
                harmonics,
                smooth,
            ) != 0
        }
    }

    /// Install one of the builtin single-cycle shapes (0 sin, 1 saturated, 2 triangle, 3 square, 4 pulse, 5 saw).
    pub fn set_shape(&self, osc: usize, shape: i32) -> bool {
        if self.raw.is_null() { return false; }
        unsafe { vital_set_shape(self.raw, osc as i32, shape) != 0 }
    }

    /// Connect modulation `index` from a Vital source to a destination (names from `params::MOD_*`).
    pub fn connect_modulation(&self, index: usize, source: &str, destination: &str) -> bool {
        if self.raw.is_null() {
            return false;
        }
        let (Ok(s), Ok(d)) = (CString::new(source), CString::new(destination)) else {
            return false;
        };
        unsafe { vital_connect_modulation(self.raw, index as i32, s.as_ptr(), d.as_ptr()) != 0 }
    }

    pub fn disconnect_modulation(&self, index: usize) -> bool {
        if self.raw.is_null() {
            return false;
        }
        unsafe { vital_disconnect_modulation(self.raw, index as i32) != 0 }
    }

    /// Replace an oscillator's wavetable from mono audio (mode 0 = single cycle, 1 = pitch splice).
    pub fn wavetable_import(&self, osc: usize, mono: &[f32], rate: i32, mode: i32, frames: i32) -> bool {
        if self.raw.is_null() || mono.is_empty() {
            return false;
        }
        unsafe {
            vital_wavetable_import(
                self.raw,
                osc as i32,
                mono.as_ptr(),
                mono.len() as i32,
                rate,
                mode,
                frames,
            ) != 0
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            unsafe { vital_destroy(self.raw) };
            self.raw = std::ptr::null_mut();
        }
    }
}
