//! Hardware-agnostic CW iambic/bug keyer core.
//!
//! Pure logic only: no clock, no pins, no allocation. The caller feeds clean
//! (debounced) paddle state and a monotonic millisecond timestamp on every
//! [`Keyer::update`]; the keyer exposes the key line via [`Keyer::key_down`].
//! See the crate README for the mode semantics this implements.
//!
//! This is an idiomatic Rust port of <https://github.com/ki9ng/cw-keyer> and
//! reproduces its behavior exactly, including the phase-boundary anchoring that
//! makes timing independent of the `update` call rate.
//!
//! The crate is `#![no_std]`, has zero dependencies, performs no allocation,
//! and panics nowhere in the core path — so it stays embedded-ready.
//!
//! ```
//! use cw_keyer::{Keyer, KeyerConfig, KeyerMode};
//!
//! let mut k = Keyer::new(KeyerConfig { wpm: 20, mode: KeyerMode::IambicA });
//! // Hold the dit paddle; poll key_down() across updates to detect edges.
//! k.update(true, false, 0);
//! assert!(k.key_down());
//! ```
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

#![cfg_attr(not(test), no_std)]

/// Keying mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyerMode {
    /// Iambic A: no memory; only the paddle state at the decision point matters.
    IambicA,
    /// Iambic B: Iambic A plus a single-element opposite latch.
    IambicB,
    /// Bug: automatic dits, but the dah paddle keys down for as long as held.
    Bug,
}

/// Keyer configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyerConfig {
    /// Words per minute. `dit = 1200 / wpm` ms.
    pub wpm: u16,
    /// Keying mode.
    pub mode: KeyerMode,
}

impl Default for KeyerConfig {
    fn default() -> Self {
        KeyerConfig {
            wpm: 20,
            mode: KeyerMode::IambicA,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    Element,
    Space,
    ManualDah,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Element {
    Dit,
    Dah,
}

impl Element {
    fn opposite(self) -> Element {
        match self {
            Element::Dit => Element::Dah,
            Element::Dah => Element::Dit,
        }
    }
}

/// A CW keyer state machine.
///
/// Drive it by calling [`update`](Keyer::update) as often as you like (>= 1 kHz
/// recommended) with the current paddle state and a monotonic millisecond
/// timestamp, then read the key line with [`key_down`](Keyer::key_down).
pub struct Keyer {
    // Configuration.
    wpm: u16,
    mode: KeyerMode,
    mode_pending: bool,
    pending_mode: KeyerMode,

    // Running state.
    state: State,
    element: Element,    // element currently/last sent
    phase_start: u32,    // timestamp the current phase began
    phase_len: u32,      // length of the current phase (ms)
    active_dit_len: u32, // dit length captured at this element's start
    latch: bool,         // Iambic B single-element opposite latch
    key_down: bool,
}

impl Keyer {
    /// Create a keyer from a configuration.
    pub fn new(cfg: KeyerConfig) -> Self {
        Keyer {
            wpm: cfg.wpm,
            mode: cfg.mode,
            mode_pending: false,
            pending_mode: cfg.mode,
            state: State::Idle,
            element: Element::Dit,
            phase_start: 0,
            phase_len: 0,
            active_dit_len: 0,
            latch: false,
            key_down: false,
        }
    }

    /// `1200 / wpm` ms, clamped to `>= 1` so phases always make progress.
    fn dit_len(&self) -> u32 {
        let d = if self.wpm != 0 {
            1200u32 / self.wpm as u32
        } else {
            1200u32
        };
        if d != 0 {
            d
        } else {
            1
        }
    }

    /// Set the speed. Takes effect at the start of the next element.
    pub fn set_wpm(&mut self, wpm: u16) {
        self.wpm = wpm;
    }

    /// Set the mode. Takes effect when idle (immediately if already idle),
    /// otherwise deferred until the machine next idles.
    pub fn set_mode(&mut self, m: KeyerMode) {
        if self.state == State::Idle {
            self.mode = m;
            self.mode_pending = false;
        } else {
            self.pending_mode = m;
            self.mode_pending = true;
        }
    }

    /// Abort to idle, key up.
    pub fn reset(&mut self) {
        self.state = State::Idle;
        self.key_down = false;
        self.latch = false;
    }

    /// The current TX/sidetone key state. Poll across updates to detect edges.
    pub fn key_down(&self) -> bool {
        self.key_down
    }

    fn start_element(&mut self, e: Element, now_ms: u32) {
        self.element = e;
        self.active_dit_len = self.dit_len();
        self.phase_start = now_ms;
        self.phase_len = if e == Element::Dah { 3 } else { 1 } * self.active_dit_len;
        self.key_down = true;
        self.latch = false; // fresh element: latch is per-element
        self.state = State::Element;
    }

    fn start_manual_dah(&mut self) {
        self.state = State::ManualDah; // Bug mode: keyed for as long as dah is held
        self.key_down = true;
    }

    /// Sample the paddles at the end of the inter-element space and decide what,
    /// if anything, to send next.
    fn decision(&mut self, dit_pressed: bool, dah_pressed: bool, now_ms: u32) {
        if self.mode == KeyerMode::Bug {
            if dah_pressed {
                self.start_manual_dah(); // manual dah takes over
            } else if dit_pressed {
                self.start_element(Element::Dit, now_ms);
            } else {
                self.state = State::Idle;
                self.key_down = false;
            }
            return;
        }

        let opposite_held = match self.element {
            Element::Dit => dah_pressed,
            Element::Dah => dit_pressed,
        };
        let same_held = match self.element {
            Element::Dit => dit_pressed,
            Element::Dah => dah_pressed,
        };

        if opposite_held {
            self.start_element(self.element.opposite(), now_ms);
        } else if same_held {
            self.start_element(self.element, now_ms);
        } else if self.mode == KeyerMode::IambicB && self.latch {
            self.start_element(self.element.opposite(), now_ms); // spend the B latch
        } else {
            self.state = State::Idle;
            self.key_down = false;
        }
    }

    /// Advance the keyer. `dit_pressed`/`dah_pressed` are the current (clean)
    /// paddle states; `now_ms` is a monotonic millisecond timestamp.
    ///
    /// Behavior depends only on paddle state and timestamps, never on how often
    /// this is called.
    pub fn update(&mut self, dit_pressed: bool, dah_pressed: bool, now_ms: u32) {
        // Bug manual dah: keyed until the dah paddle is released; dit ignored.
        if self.state == State::ManualDah {
            if !dah_pressed {
                self.state = State::Idle;
                self.key_down = false;
            }
            return;
        }

        loop {
            // Iambic B: a press of the paddle opposite the element in progress
            // sets the latch at any point during the element or its space.
            if self.mode == KeyerMode::IambicB
                && (self.state == State::Element || self.state == State::Space)
            {
                let opposite_pressed = match self.element {
                    Element::Dit => dah_pressed,
                    Element::Dah => dit_pressed,
                };
                if opposite_pressed {
                    self.latch = true;
                }
            }

            // Bug: dah pressed between elements (during the space) takes over.
            if self.mode == KeyerMode::Bug && self.state == State::Space && dah_pressed {
                self.start_manual_dah();
                return;
            }

            if self.state == State::Idle {
                if self.mode_pending {
                    self.mode = self.pending_mode;
                    self.mode_pending = false;
                }
                if self.mode == KeyerMode::Bug && dah_pressed {
                    self.start_manual_dah();
                    return;
                }
                if dit_pressed || dah_pressed {
                    // dit wins ties
                    let e = if dit_pressed {
                        Element::Dit
                    } else {
                        Element::Dah
                    };
                    self.start_element(e, now_ms);
                    continue;
                }
                return;
            }

            // ELEMENT or SPACE: has the current phase elapsed?
            if now_ms.wrapping_sub(self.phase_start) < self.phase_len {
                return;
            }
            // Advance by exact duration (no drift).
            self.phase_start = self.phase_start.wrapping_add(self.phase_len);

            if self.state == State::Element {
                // Bug: a dit completes before a held dah takes over, no space.
                if self.mode == KeyerMode::Bug && self.element == Element::Dit && dah_pressed {
                    self.start_manual_dah();
                    return;
                }
                self.state = State::Space;
                self.key_down = false;
                self.phase_len = self.active_dit_len; // one dit of key-up follows
                continue;
            }

            // SPACE elapsed -> decision point. Anchor any new element to the
            // exact boundary (phase_start), not the detection time, so timing
            // never drifts with the update rate.
            let boundary = self.phase_start;
            self.decision(dit_pressed, dah_pressed, boundary);
            if self.state == State::Idle || self.state == State::ManualDah {
                return;
            }
            // Otherwise a new element started; loop to re-sample latch / catch up.
        }
    }
}

#[cfg(test)]
mod tests;
