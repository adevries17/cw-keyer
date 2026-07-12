// cw-keyer: Rust implementation of the CW iambic/bug keyer core + test suite.
// Tests are the Rust-equivalent of the 14 cases in test/test_keyer.cpp.

// ---------------------------------------------------------------------------
// Core types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyerMode {
    IambicA,
    IambicB,
    Bug,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Idle,
    Element,
    Space,
    ManualDah,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Element {
    Dit,
    Dah,
}

impl Element {
    fn opposite(self) -> Self {
        match self {
            Element::Dit => Element::Dah,
            Element::Dah => Element::Dit,
        }
    }
}

pub struct KeyerConfig {
    pub wpm: u16,
    pub mode: KeyerMode,
}

impl Default for KeyerConfig {
    fn default() -> Self {
        Self {
            wpm: 20,
            mode: KeyerMode::IambicA,
        }
    }
}

// ---------------------------------------------------------------------------
// Keyer core (mirrors src/keyer.cpp)
// ---------------------------------------------------------------------------

pub struct Keyer {
    wpm: u16,
    mode: KeyerMode,
    mode_pending: bool,
    pending_mode: KeyerMode,
    state: State,
    element: Element,
    phase_start: u32,
    phase_len: u32,
    active_dit_len: u32,
    latch: bool,
    key_down: bool,
}

impl Keyer {
    #[must_use]
    pub fn new(cfg: &KeyerConfig) -> Self {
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

    pub fn set_wpm(&mut self, wpm: u16) {
        self.wpm = wpm;
    }

    pub fn set_mode(&mut self, m: KeyerMode) {
        if self.state == State::Idle {
            self.mode = m;
            self.mode_pending = false;
        } else {
            self.pending_mode = m;
            self.mode_pending = true;
        }
    }

    pub fn reset(&mut self) {
        self.state = State::Idle;
        self.key_down = false;
        self.latch = false;
    }

    pub fn update(&mut self, dit_pressed: bool, dah_pressed: bool, now_ms: u32) {
        // Bug manual dah: keyed until dah released; dit is ignored.
        if self.state == State::ManualDah {
            if !dah_pressed {
                self.state = State::Idle;
                self.key_down = false;
            }
            return;
        }

        loop {
            // Iambic B: latch when opposite paddle pressed during element or space.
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

            // Bug: dah pressed during space takes over immediately.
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
                    let elem = if dit_pressed {
                        Element::Dit
                    } else {
                        Element::Dah
                    };
                    self.start_element(elem, now_ms);
                    continue;
                }
                return;
            }

            // ELEMENT or SPACE: has the current phase elapsed?
            if now_ms.wrapping_sub(self.phase_start) < self.phase_len {
                return;
            }
            self.phase_start += self.phase_len;

            if self.state == State::Element {
                // Bug: dit completes before a held dah takes over, no space.
                if self.mode == KeyerMode::Bug && self.element == Element::Dit && dah_pressed {
                    self.start_manual_dah();
                    return;
                }
                self.state = State::Space;
                self.key_down = false;
                self.phase_len = self.active_dit_len;
                continue;
            }

            // SPACE elapsed -> decision point.
            self.decision(dit_pressed, dah_pressed, self.phase_start);
            if self.state == State::Idle || self.state == State::ManualDah {
                return;
            }
            // A new element started; loop to (re)sample latch / catch up.
        }
    }

    #[must_use]
    pub fn key_down(&self) -> bool {
        self.key_down
    }

    // ---- private helpers (mirror keyer.cpp) ----

    fn dit_len(&self) -> u32 {
        let d = if self.wpm != 0 {
            1200u32 / u32::from(self.wpm)
        } else {
            1200
        };
        d.max(1)
    }

    fn start_element(&mut self, e: Element, now_ms: u32) {
        self.element = e;
        self.active_dit_len = self.dit_len();
        self.phase_start = now_ms;
        self.phase_len = match e {
            Element::Dit => self.active_dit_len,
            Element::Dah => 3 * self.active_dit_len,
        };
        self.key_down = true;
        self.latch = false; // fresh element: latch is per-element
        self.state = State::Element;
    }

    fn start_manual_dah(&mut self) {
        self.state = State::ManualDah;
        self.key_down = true;
    }

    fn decision(&mut self, dit_pressed: bool, dah_pressed: bool, now_ms: u32) {
        if self.mode == KeyerMode::Bug {
            if dah_pressed {
                self.start_manual_dah();
            } else if dit_pressed {
                self.start_element(Element::Dit, now_ms);
            } else {
                self.state = State::Idle;
                self.key_down = false;
            }
            return;
        }

        let opposite_pressed = match self.element {
            Element::Dit => dah_pressed,
            Element::Dah => dit_pressed,
        };
        let same_pressed = match self.element {
            Element::Dit => dit_pressed,
            Element::Dah => dah_pressed,
        };

        if opposite_pressed {
            self.start_element(self.element.opposite(), now_ms);
        } else if same_pressed {
            self.start_element(self.element, now_ms);
        } else if self.mode == KeyerMode::IambicB && self.latch {
            self.start_element(self.element.opposite(), now_ms);
        } else {
            self.state = State::Idle;
            self.key_down = false;
        }
    }
}

// ---------------------------------------------------------------------------
// Test harness (mirrors test/timeline.h)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// A paddle event in a timeline.
    #[derive(Clone, PartialEq, Eq)]
    struct PaddleEvent {
        t: u32,
        dit: bool,
        dah: bool,
    }

    /// An edge (change) on the key line.
    #[derive(Clone, Copy, PartialEq, Eq)]
    struct Edge {
        t: u32,
        key_down: bool,
    }

    /// Drive `k` across [0, end_t] at `tick` ms, applying events and recording
    /// key-line edges. Equivalent to runTimeline() from timeline.h.
    fn run_timeline(mut k: Keyer, events: Vec<PaddleEvent>, end_t: u32, tick: u32) -> Vec<Edge> {
        let mut events = events;
        events.sort_by_key(|e| e.t);

        let mut edges = Vec::new();
        let mut prev = k.key_down();
        let mut ei = 0usize;
        let mut dit = false;
        let mut dah = false;

        let mut t = 0u32;
        loop {
            while ei < events.len() && events[ei].t <= t {
                dit = events[ei].dit;
                dah = events[ei].dah;
                ei += 1;
            }
            k.update(dit, dah, t);
            let kd = k.key_down();
            if kd != prev {
                edges.push(Edge { t, key_down: kd });
                prev = kd;
            }
            if t >= end_t {
                break;
            }
            t += tick;
        }
        edges
    }

    /// True if two edge sequences have the same length, polarity, and each
    /// timestamp within `tol` ms of its expected value.
    fn edges_match(expected: &[Edge], actual: &[Edge], tol: u32) -> bool {
        if expected.len() != actual.len() {
            return false;
        }
        expected
            .iter()
            .zip(actual.iter())
            .all(|(e, a)| e.key_down == a.key_down && (e.t as i32 - a.t as i32).abs() as u32 <= tol)
    }

    // ---- helpers ----

    /// Create a Keyer with the given mode at 20 wpm.
    fn make_keyer(mode: KeyerMode) -> Keyer {
        Keyer::new(&KeyerConfig { mode, wpm: 20 })
    }

    /// Add a pulse (down at `t`, up at `t + dur`) to an expected edge list.
    fn pulse(v: &mut Vec<Edge>, t: u32, dur: u32) {
        v.push(Edge { t, key_down: true });
        v.push(Edge {
            t: t + dur,
            key_down: false,
        });
    }

    // ---- test infrastructure ----

    static mut G_PASS: usize = 0;
    static mut G_FAIL: usize = 0;

    fn check(ok: bool, name: &str) {
        unsafe {
            if ok {
                G_PASS += 1;
            } else {
                G_FAIL += 1;
            }
        }
        if ok {
            println!("[PASS] {}", name);
        } else {
            println!("[FAIL] {}", name);
        }
    }

    fn expect(name: &str, exp: &[Edge], act: &[Edge], tol: u32) {
        let ok = edges_match(exp, act, tol);
        check(ok, name);
        if !ok {
            print!("    expected: [");
            for e in exp {
                print!(" {}{}", e.t, if e.key_down { "^" } else { "v" });
            }
            println!("]");
            print!("    actual  : [");
            for e in act {
                print!(" {}{}", e.t, if e.key_down { "^" } else { "v" });
            }
            println!("]");
        }
    }

    // =========================================================================
    // Test cases (1–14) equivalent to test/test_keyer.cpp
    // =========================================================================

    // ---- Case 1: dit hold (A) ----
    // Hold dit 500 ms -> five 60 ms dits separated by 60 ms; starts within a tick.
    #[test]
    fn case1_dit_hold() {
        let k = make_keyer(KeyerMode::IambicA);
        let act = run_timeline(
            k,
            vec![
                PaddleEvent {
                    t: 0,
                    dit: true,
                    dah: false,
                },
                PaddleEvent {
                    t: 500,
                    dit: false,
                    dah: false,
                },
            ],
            700,
            1,
        );
        let mut exp = Vec::new();
        let mut t = 0u32;
        while t < 500 {
            pulse(&mut exp, t, 60); // 0, 120, 240, 360, 480
            t += 120;
        }
        expect("1  dit hold (A): 60/60 ms dits", &exp, &act, 1);
    }

    // ---- Case 2: dah hold (A) ----
    #[test]
    fn case2_dah_hold() {
        let k = make_keyer(KeyerMode::IambicA);
        let act = run_timeline(
            k,
            vec![
                PaddleEvent {
                    t: 0,
                    dit: false,
                    dah: true,
                },
                PaddleEvent {
                    t: 620,
                    dit: false,
                    dah: false,
                },
            ],
            800,
            1,
        );
        let mut exp = Vec::new();
        let mut t = 0u32;
        while t < 620 {
            pulse(&mut exp, t, 180); // 0, 240, 480
            t += 240;
        }
        expect("2  dah hold (A): 180/60 ms dahs", &exp, &act, 1);
    }

    // ---- Case 3: squeeze from idle (A and B) ----
    // Both pressed same update -> dit, then strict . - . - alternation while held.
    #[test]
    fn case3_squeeze_from_idle() {
        let exp: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 60,
                key_down: false,
            }, // dit
            Edge {
                t: 120,
                key_down: true,
            },
            Edge {
                t: 300,
                key_down: false,
            }, // dah
            Edge {
                t: 360,
                key_down: true,
            },
            Edge {
                t: 420,
                key_down: false,
            }, // dit
            Edge {
                t: 480,
                key_down: true,
            }, // dah (still down at end)
        ];

        let ka = make_keyer(KeyerMode::IambicA);
        let acta = run_timeline(
            ka,
            vec![PaddleEvent {
                t: 0,
                dit: true,
                dah: true,
            }],
            500,
            1,
        );
        expect("3a squeeze from idle (A): . - . -", &exp, &acta, 1);

        let kb = make_keyer(KeyerMode::IambicB);
        let actb = run_timeline(
            kb,
            vec![PaddleEvent {
                t: 0,
                dit: true,
                dah: true,
            }],
            500,
            1,
        );
        expect("3b squeeze from idle (B): . - . -", &exp, &actb, 1);
    }

    // ---- Case 4: A vs B release test ----
    #[test]
    fn case4_release_mid_element() {
        // Squeeze established, release BOTH mid-dah (during dah at 120..300).
        let mid_dah = vec![
            PaddleEvent {
                t: 0,
                dit: true,
                dah: true,
            },
            PaddleEvent {
                t: 200,
                dit: false,
                dah: false,
            },
        ];
        let exp_a: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 60,
                key_down: false,
            },
            Edge {
                t: 120,
                key_down: true,
            },
            Edge {
                t: 300,
                key_down: false,
            },
        ];
        let mut exp_b = exp_a.clone();
        pulse(&mut exp_b, 360, 60); // B adds exactly one dit after the dah

        let ka = make_keyer(KeyerMode::IambicA);
        expect(
            "4a release mid-dah (A): dah completes, idle",
            &exp_a,
            &run_timeline(ka, mid_dah.clone(), 600, 1),
            1,
        );

        let kb = make_keyer(KeyerMode::IambicB);
        expect(
            "4b release mid-dah (B): dah completes, one dit",
            &exp_b,
            &run_timeline(kb, mid_dah.clone(), 600, 1),
            1,
        );

        // Mirror: release BOTH mid-dit (during dit at 360..420) -> B adds one dah.
        let mid_dit = vec![
            PaddleEvent {
                t: 0,
                dit: true,
                dah: true,
            },
            PaddleEvent {
                t: 400,
                dit: false,
                dah: false,
            },
        ];
        let exp_a2: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 60,
                key_down: false,
            },
            Edge {
                t: 120,
                key_down: true,
            },
            Edge {
                t: 300,
                key_down: false,
            },
            Edge {
                t: 360,
                key_down: true,
            },
            Edge {
                t: 420,
                key_down: false,
            },
        ];
        let mut exp_b2 = exp_a2.clone();
        pulse(&mut exp_b2, 480, 180); // B adds exactly one dah after the dit

        let ka2 = make_keyer(KeyerMode::IambicA);
        expect(
            "4c release mid-dit (A): dit completes, idle",
            &exp_a2,
            &run_timeline(ka2, mid_dit.clone(), 700, 1),
            1,
        );

        let kb2 = make_keyer(KeyerMode::IambicB);
        expect(
            "4d release mid-dit (B): dit completes, one dah",
            &exp_b2,
            &run_timeline(kb2, mid_dit, 700, 1),
            1,
        );
    }

    // ---- Case 5: B latch on tap ----
    // While a dit plays, tap dah 5 ms and release -> dah follows (B); nothing (A).
    #[test]
    fn case5_b_latch_on_tap() {
        let evs = vec![
            PaddleEvent {
                t: 0,
                dit: true,
                dah: false,
            },
            PaddleEvent {
                t: 20,
                dit: false,
                dah: true,
            },
            PaddleEvent {
                t: 25,
                dit: false,
                dah: false,
            },
            PaddleEvent {
                t: 30,
                dit: false,
                dah: false,
            },
        ];

        let exp_b: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 60,
                key_down: false,
            },
            Edge {
                t: 120,
                key_down: true,
            },
            Edge {
                t: 300,
                key_down: false,
            },
        ];
        let kb = make_keyer(KeyerMode::IambicB);
        expect(
            "5a B latch on tap: dah follows dit",
            &exp_b,
            &run_timeline(kb, evs.clone(), 400, 1),
            1,
        );

        let exp_a: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 60,
                key_down: false,
            },
        ];
        let ka = make_keyer(KeyerMode::IambicA);
        expect(
            "5b A tap: nothing follows",
            &exp_a,
            &run_timeline(ka, evs, 400, 1),
            1,
        );
    }

    // ---- Case 6: B latch is single-depth ----
    // Tap dah twice during one dit -> exactly one dah follows.
    #[test]
    fn case6_b_latch_single_depth() {
        let evs = vec![
            PaddleEvent {
                t: 0,
                dit: true,
                dah: false,
            },
            PaddleEvent {
                t: 10,
                dit: false,
                dah: true,
            },
            PaddleEvent {
                t: 15,
                dit: false,
                dah: false,
            },
            PaddleEvent {
                t: 30,
                dit: false,
                dah: false,
            },
            PaddleEvent {
                t: 40,
                dit: false,
                dah: true,
            },
            PaddleEvent {
                t: 45,
                dit: false,
                dah: false,
            },
        ];
        let exp: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 60,
                key_down: false,
            },
            Edge {
                t: 120,
                key_down: true,
            },
            Edge {
                t: 300,
                key_down: false,
            },
        ];
        let kb = make_keyer(KeyerMode::IambicB);
        expect(
            "6  B latch single-depth: one dah",
            &exp,
            &run_timeline(kb, evs, 400, 1),
            1,
        );
    }

    // ---- Case 7: B same-element no-latch ----
    // Tap dit during a dit -> no repeat (same paddle never latches).
    #[test]
    fn case7_b_same_element_no_latch() {
        let evs = vec![
            PaddleEvent {
                t: 0,
                dit: true,
                dah: false,
            },
            PaddleEvent {
                t: 20,
                dit: false,
                dah: false,
            },
            PaddleEvent {
                t: 30,
                dit: true,
                dah: false,
            },
            PaddleEvent {
                t: 40,
                dit: false,
                dah: false,
            },
        ];
        let exp: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 60,
                key_down: false,
            },
        ];
        let kb = make_keyer(KeyerMode::IambicB);
        expect(
            "7  B same-element no-latch: one dit",
            &exp,
            &run_timeline(kb, evs, 300, 1),
            1,
        );
    }

    // ---- Case 8: latch during space (B) ----
    // Tap dah during the space after a dit, release before it ends -> dah sent.
    #[test]
    fn case8_latch_during_space() {
        let evs = vec![
            PaddleEvent {
                t: 0,
                dit: true,
                dah: false,
            },
            PaddleEvent {
                t: 30,
                dit: false,
                dah: false,
            },
            PaddleEvent {
                t: 80,
                dit: false,
                dah: true,
            },
            PaddleEvent {
                t: 85,
                dit: false,
                dah: false,
            },
        ];
        let exp: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 60,
                key_down: false,
            },
            Edge {
                t: 120,
                key_down: true,
            },
            Edge {
                t: 300,
                key_down: false,
            },
        ];
        let kb = make_keyer(KeyerMode::IambicB);
        expect(
            "8  B latch during space: dah sent",
            &exp,
            &run_timeline(kb, evs, 400, 1),
            1,
        );
    }

    // ---- Case 9: bug manual dah ----
    // Press dah 2500 ms -> keyDown true for 2500 ms, no spacing.
    #[test]
    fn case9_bug_manual_dah() {
        let evs = vec![
            PaddleEvent {
                t: 0,
                dit: false,
                dah: true,
            },
            PaddleEvent {
                t: 2500,
                dit: false,
                dah: false,
            },
        ];
        let exp: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 2500,
                key_down: false,
            },
        ];
        let k = make_keyer(KeyerMode::Bug);
        expect(
            "9  bug manual dah: 2500 ms continuous",
            &exp,
            &run_timeline(k, evs, 3000, 1),
            1,
        );
    }

    // ---- Case 10: bug auto dit + manual dah ----
    #[test]
    fn case10_bug_auto_dit_manual_dah() {
        // (a) dit hold behaves as case 1.
        let k = make_keyer(KeyerMode::Bug);
        let act_a = run_timeline(
            k,
            vec![
                PaddleEvent {
                    t: 0,
                    dit: true,
                    dah: false,
                },
                PaddleEvent {
                    t: 500,
                    dit: false,
                    dah: false,
                },
            ],
            700,
            1,
        );
        let mut exp_a = Vec::new();
        let mut t = 0u32;
        while t < 500 {
            pulse(&mut exp_a, t, 60);
            t += 120;
        }
        expect("10a bug auto dit == case 1", &exp_a, &act_a, 1);

        // (b) dah pressed mid-dit -> dit completes, then continuous dah, no space.
        let evs = vec![
            PaddleEvent {
                t: 0,
                dit: true,
                dah: false,
            },
            PaddleEvent {
                t: 30,
                dit: false,
                dah: true,
            },
            PaddleEvent {
                t: 300,
                dit: false,
                dah: false,
            },
        ];
        let exp_b: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 300,
                key_down: false,
            }, // no up-edge at 60 -> no space
        ];
        let k2 = make_keyer(KeyerMode::Bug);
        expect(
            "10b bug dah mid-dit: dit then continuous dah",
            &exp_b,
            &run_timeline(k2, evs, 500, 1),
            1,
        );
    }

    // ---- Case 11: WPM change mid-stream ----
    // 20->25 wpm during a dit: current element+space finish old (60/60), next
    // element at the new 48 ms dit.
    #[test]
    fn case11_wpm_change_mid_stream() {
        let mut k = make_keyer(KeyerMode::IambicA);
        let mut edges = Vec::new();
        let mut prev = false;
        let mut changed = false;
        for t in 0..=260u32 {
            if !changed && t == 30 {
                k.set_wpm(25);
                changed = true;
            }
            k.update(true, false, t); // dit held
            let kd = k.key_down();
            if kd != prev {
                edges.push(Edge { t, key_down: kd });
                prev = kd;
            }
        }
        let exp: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 60,
                key_down: false,
            }, // dit1: old 60 ms
            Edge {
                t: 120,
                key_down: true,
            },
            Edge {
                t: 168,
                key_down: false,
            }, // dit2: new 48 ms
            Edge {
                t: 216,
                key_down: true,
            }, // dit3 starts
        ];
        expect("11 wpm change mid-stream: 60/60 then 48", &exp, &edges, 1);
    }

    // ---- Case 12: update-rate independence ----
    // Case 3 squeeze at 1 ms vs 7 ms tick -> identical edges within one tick.
    #[test]
    fn case12_update_rate_independence() {
        let ka = make_keyer(KeyerMode::IambicB);
        let fine = run_timeline(
            ka,
            vec![PaddleEvent {
                t: 0,
                dit: true,
                dah: true,
            }],
            500,
            1,
        );
        let kb = make_keyer(KeyerMode::IambicB);
        let coarse = run_timeline(
            kb,
            vec![PaddleEvent {
                t: 0,
                dit: true,
                dah: true,
            }],
            500,
            7,
        );
        expect(
            "12 update-rate independence: 1 ms vs 7 ms",
            &fine,
            &coarse,
            7,
        );
    }

    // ---- Case 13: mode switch semantics ----
    #[test]
    fn case13_mode_switch() {
        // (a) switch while idle takes effect immediately: A -> BUG, then a long dah
        //     is continuous (bug), not a 180 ms element (iambic).
        let mut k = make_keyer(KeyerMode::IambicA);
        k.set_mode(KeyerMode::Bug);
        let exp_a: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 1000,
                key_down: false,
            },
        ];
        expect(
            "13a switch while idle: takes effect",
            &exp_a,
            &run_timeline(
                k,
                vec![
                    PaddleEvent {
                        t: 0,
                        dit: false,
                        dah: true,
                    },
                    PaddleEvent {
                        t: 1000,
                        dit: false,
                        dah: false,
                    },
                ],
                1200,
                1,
            ),
            1,
        );

        // (b) switch mid-stream is deferred until idle. In A, squeeze then release;
        //     setMode(BUG) at t=200 must not disturb the in-flight dah (stays 180 ms,
        //     A behavior). After the machine idles, the switch applies, so a later
        //     dah is a continuous bug key-down (200 ms), proving the deferral & apply.
        let mut k = make_keyer(KeyerMode::IambicA);
        let mut edges = Vec::new();
        let mut prev = false;
        let mut switched = false;
        for t in 0..=700u32 {
            if !switched && t == 200 {
                k.set_mode(KeyerMode::Bug);
                switched = true;
            }
            let (d, dh);
            if t < 350 {
                d = true;
                dh = true;
            } else if t < 400 {
                d = false;
                dh = false;
            } else if t < 600 {
                d = false;
                dh = true;
            } else {
                d = false;
                dh = false;
            }
            k.update(d, dh, t);
            let kd = k.key_down();
            if kd != prev {
                edges.push(Edge { t, key_down: kd });
                prev = kd;
            }
        }
        let exp_b: Vec<Edge> = vec![
            Edge {
                t: 0,
                key_down: true,
            },
            Edge {
                t: 60,
                key_down: false,
            }, // dit  (A)
            Edge {
                t: 120,
                key_down: true,
            },
            Edge {
                t: 300,
                key_down: false,
            }, // dah  (A: 180 ms element)
            Edge {
                t: 400,
                key_down: true,
            },
            Edge {
                t: 600,
                key_down: false,
            }, // dah  (BUG: 200 ms continuous)
        ];
        expect(
            "13b switch mid-stream: deferred until idle",
            &exp_b,
            &edges,
            1,
        );
    }

    // ---- Case 14: PARIS check ----
    // Script isolated paddle taps spelling PARIS; the keyed pulse widths must match
    // the canonical element durations. P = .--. (60,180,180,60).
    #[test]
    fn case14_paris() {
        // 0 = dit (60 ms), 1 = dah (180 ms). PARIS:
        //   P .--.   A .-   R .-.   I ..   S ...
        let elems: &[u8] = &[0, 1, 1, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0];
        let n = elems.len();

        let mut evs = Vec::new();
        let mut exp = Vec::new();
        for i in 0..n {
            let start = (i as u32) * 500; // generous idle gaps
            let dah = elems[i] == 1;
            evs.push(PaddleEvent {
                t: start,
                dit: !dah,
                dah,
            });
            evs.push(PaddleEvent {
                t: start + 20,
                dit: false,
                dah: false,
            });
            pulse(&mut exp, start, if dah { 180 } else { 60 });
        }
        let end_t = (n as u32) * 500 + 300;
        let k = make_keyer(KeyerMode::IambicA);
        expect(
            "14 PARIS: canonical element durations",
            &exp,
            &run_timeline(k, evs, end_t, 1),
            1,
        );
    }
}
