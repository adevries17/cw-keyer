// Test suite for the cw-keyer core: the 14 required cases from the spec
// (21 assertions), ported from the C++ reference suite with the same Timeline
// harness, the same expected edge sequences, and the same one-tick tolerance.
//
// At 20 wpm: dit = 60 ms, dah = 180 ms, inter-element space = 60 ms.
//
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Keyer, KeyerConfig, KeyerMode};

#[derive(Clone, Copy)]
struct PaddleEvent {
    t: u32,
    dit: bool,
    dah: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Edge {
    t: u32,
    key_down: bool,
}

// Drive `k` across [0, end_t] at `tick` ms, returning the recorded key edges.
fn run_timeline(k: &mut Keyer, mut events: Vec<PaddleEvent>, end_t: u32, tick: u32) -> Vec<Edge> {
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

// True if two edge sequences have the same length and polarity, with each
// timestamp within `tol` ms of its expected value.
fn edges_match(expected: &[Edge], actual: &[Edge], tol: u32) -> bool {
    if expected.len() != actual.len() {
        return false;
    }
    for (e, a) in expected.iter().zip(actual.iter()) {
        if e.key_down != a.key_down {
            return false;
        }
        if e.t.abs_diff(a.t) > tol {
            return false;
        }
    }
    true
}

fn expect(name: &str, exp: &[Edge], act: &[Edge], tol: u32) {
    assert!(
        edges_match(exp, act, tol),
        "{name}\n    expected: {exp:?}\n    actual  : {act:?}"
    );
}

fn make(mode: KeyerMode, wpm: u16) -> Keyer {
    Keyer::new(KeyerConfig { wpm, mode })
}

fn ev(t: u32, dit: bool, dah: bool) -> PaddleEvent {
    PaddleEvent { t, dit, dah }
}

fn up(t: u32) -> Edge {
    Edge { t, key_down: false }
}

fn down(t: u32) -> Edge {
    Edge { t, key_down: true }
}

// Convenience: down at t, up at t+dur.
fn pulse(v: &mut Vec<Edge>, t: u32, dur: u32) {
    v.push(down(t));
    v.push(up(t + dur));
}

// ---- Case 1: dit hold (A) ------------------------------------------------
// Hold dit 500 ms -> five 60 ms dits separated by 60 ms; starts within a tick.
#[test]
fn case1_dit_hold() {
    let mut k = make(KeyerMode::IambicA, 20);
    let act = run_timeline(
        &mut k,
        vec![ev(0, true, false), ev(500, false, false)],
        700,
        1,
    );
    let mut exp = Vec::new();
    let mut t = 0;
    while t < 500 {
        pulse(&mut exp, t, 60); // 0,120,240,360,480
        t += 120;
    }
    expect("1  dit hold (A): 60/60 ms dits", &exp, &act, 1);
}

// ---- Case 2: dah hold (A) ------------------------------------------------
#[test]
fn case2_dah_hold() {
    let mut k = make(KeyerMode::IambicA, 20);
    let act = run_timeline(
        &mut k,
        vec![ev(0, false, true), ev(620, false, false)],
        800,
        1,
    );
    let mut exp = Vec::new();
    let mut t = 0;
    while t < 620 {
        pulse(&mut exp, t, 180); // 0,240,480
        t += 240;
    }
    expect("2  dah hold (A): 180/60 ms dahs", &exp, &act, 1);
}

// ---- Case 3: squeeze from idle (A and B) ---------------------------------
// Both pressed same update -> dit, then strict . - . - alternation while held.
#[test]
fn case3_squeeze_from_idle() {
    let exp = vec![
        down(0),
        up(60), // dit
        down(120),
        up(300), // dah
        down(360),
        up(420),   // dit
        down(480), // dah (still down at end)
    ];
    let mut a = make(KeyerMode::IambicA, 20);
    let acta = run_timeline(&mut a, vec![ev(0, true, true)], 500, 1);
    expect("3a squeeze from idle (A): . - . -", &exp, &acta, 1);

    let mut b = make(KeyerMode::IambicB, 20);
    let actb = run_timeline(&mut b, vec![ev(0, true, true)], 500, 1);
    expect("3b squeeze from idle (B): . - . -", &exp, &actb, 1);
}

// ---- Case 4: A vs B release test -----------------------------------------
#[test]
fn case4_a_vs_b_release() {
    // Squeeze established, release BOTH mid-dah (during dah at 120..300).
    let mid_dah = vec![ev(0, true, true), ev(200, false, false)];
    let exp_a = vec![down(0), up(60), down(120), up(300)];
    let mut exp_b = exp_a.clone();
    pulse(&mut exp_b, 360, 60); // B adds exactly one dit after the dah

    let mut a = make(KeyerMode::IambicA, 20);
    expect(
        "4a release mid-dah (A): dah completes, idle",
        &exp_a,
        &run_timeline(&mut a, mid_dah.clone(), 600, 1),
        1,
    );
    let mut b = make(KeyerMode::IambicB, 20);
    expect(
        "4b release mid-dah (B): dah completes, one dit",
        &exp_b,
        &run_timeline(&mut b, mid_dah, 600, 1),
        1,
    );

    // Mirror: release BOTH mid-dit (during dit at 360..420) -> B adds one dah.
    let mid_dit = vec![ev(0, true, true), ev(400, false, false)];
    let exp_a2 = vec![down(0), up(60), down(120), up(300), down(360), up(420)];
    let mut exp_b2 = exp_a2.clone();
    pulse(&mut exp_b2, 480, 180); // B adds exactly one dah after the dit

    let mut a2 = make(KeyerMode::IambicA, 20);
    expect(
        "4c release mid-dit (A): dit completes, idle",
        &exp_a2,
        &run_timeline(&mut a2, mid_dit.clone(), 700, 1),
        1,
    );
    let mut b2 = make(KeyerMode::IambicB, 20);
    expect(
        "4d release mid-dit (B): dit completes, one dah",
        &exp_b2,
        &run_timeline(&mut b2, mid_dit, 700, 1),
        1,
    );
}

// ---- Case 5: B latch on tap ----------------------------------------------
// While a dit plays, tap dah 5 ms and release -> dah follows (B); nothing (A).
#[test]
fn case5_b_latch_on_tap() {
    let evs = vec![
        ev(0, true, false),
        ev(20, true, true),
        ev(25, true, false),
        ev(30, false, false),
    ];

    let exp_b = vec![down(0), up(60), down(120), up(300)];
    let mut b = make(KeyerMode::IambicB, 20);
    expect(
        "5a B latch on tap: dah follows dit",
        &exp_b,
        &run_timeline(&mut b, evs.clone(), 400, 1),
        1,
    );

    let exp_a = vec![down(0), up(60)];
    let mut a = make(KeyerMode::IambicA, 20);
    expect(
        "5b A tap: nothing follows",
        &exp_a,
        &run_timeline(&mut a, evs, 400, 1),
        1,
    );
}

// ---- Case 6: B latch is single-depth -------------------------------------
// Tap dah twice during one dit -> exactly one dah follows.
#[test]
fn case6_b_latch_single_depth() {
    let evs = vec![
        ev(0, true, false),
        ev(10, true, true),
        ev(15, true, false),
        ev(30, false, false),
        ev(40, false, true),
        ev(45, false, false),
    ];
    let exp = vec![down(0), up(60), down(120), up(300)];
    let mut b = make(KeyerMode::IambicB, 20);
    expect(
        "6  B latch single-depth: one dah",
        &exp,
        &run_timeline(&mut b, evs, 400, 1),
        1,
    );
}

// ---- Case 7: B same-element no-latch --------------------------------------
// Tap dit during a dit -> no repeat (same paddle never latches).
#[test]
fn case7_b_same_element_no_latch() {
    let evs = vec![
        ev(0, true, false),
        ev(20, false, false),
        ev(30, true, false),
        ev(40, false, false),
    ];
    let exp = vec![down(0), up(60)];
    let mut b = make(KeyerMode::IambicB, 20);
    expect(
        "7  B same-element no-latch: one dit",
        &exp,
        &run_timeline(&mut b, evs, 300, 1),
        1,
    );
}

// ---- Case 8: latch during space (B) --------------------------------------
// Tap dah during the space after a dit, release before it ends -> dah sent.
#[test]
fn case8_b_latch_during_space() {
    let evs = vec![
        ev(0, true, false),
        ev(30, false, false),
        ev(80, false, true),
        ev(85, false, false),
    ];
    let exp = vec![down(0), up(60), down(120), up(300)];
    let mut b = make(KeyerMode::IambicB, 20);
    expect(
        "8  B latch during space: dah sent",
        &exp,
        &run_timeline(&mut b, evs, 400, 1),
        1,
    );
}

// ---- Case 9: bug manual dah ----------------------------------------------
// Press dah 2500 ms -> keyDown true for 2500 ms, no spacing.
#[test]
fn case9_bug_manual_dah() {
    let evs = vec![ev(0, false, true), ev(2500, false, false)];
    let exp = vec![down(0), up(2500)];
    let mut k = make(KeyerMode::Bug, 20);
    expect(
        "9  bug manual dah: 2500 ms continuous",
        &exp,
        &run_timeline(&mut k, evs, 3000, 1),
        1,
    );
}

// ---- Case 10: bug auto dit + manual dah ----------------------------------
#[test]
fn case10_bug_auto_dit_and_manual_dah() {
    // (a) dit hold behaves as case 1.
    let mut k = make(KeyerMode::Bug, 20);
    let acta = run_timeline(
        &mut k,
        vec![ev(0, true, false), ev(500, false, false)],
        700,
        1,
    );
    let mut expa = Vec::new();
    let mut t = 0;
    while t < 500 {
        pulse(&mut expa, t, 60);
        t += 120;
    }
    expect("10a bug auto dit == case 1", &expa, &acta, 1);

    // (b) dah pressed mid-dit -> dit completes, then continuous dah, no space.
    let evs = vec![
        ev(0, true, false),
        ev(30, true, true),
        ev(300, false, false),
    ];
    let expb = vec![down(0), up(300)]; // no up-edge at 60 -> no space
    let mut k2 = make(KeyerMode::Bug, 20);
    expect(
        "10b bug dah mid-dit: dit then continuous dah",
        &expb,
        &run_timeline(&mut k2, evs, 500, 1),
        1,
    );
}

// ---- Case 11: WPM change mid-stream --------------------------------------
// 20->25 wpm during a dit: current element+space finish old (60/60), next
// element at the new 48 ms dit.
#[test]
fn case11_wpm_change_mid_stream() {
    let mut k = make(KeyerMode::IambicA, 20);
    let mut act = Vec::new();
    let mut prev = false;
    let mut changed = false;
    for t in 0..=260u32 {
        if !changed && t == 30 {
            k.set_wpm(25); // mid dit 1
            changed = true;
        }
        k.update(true, false, t); // dit held
        if k.key_down() != prev {
            act.push(Edge {
                t,
                key_down: k.key_down(),
            });
            prev = k.key_down();
        }
    }
    let exp = vec![
        down(0),
        up(60), // dit1: old 60 ms
        down(120),
        up(168),   // dit2: new 48 ms
        down(216), // dit3 starts at old+... = 216
    ];
    expect("11 wpm change mid-stream: 60/60 then 48", &exp, &act, 1);
}

// ---- Case 12: update-rate independence -----------------------------------
// Case 3 squeeze at 1 ms vs 7 ms tick -> identical edges within one tick.
#[test]
fn case12_update_rate_independence() {
    let mut a = make(KeyerMode::IambicB, 20);
    let fine = run_timeline(&mut a, vec![ev(0, true, true)], 500, 1);
    let mut b = make(KeyerMode::IambicB, 20);
    let coarse = run_timeline(&mut b, vec![ev(0, true, true)], 500, 7);
    expect(
        "12 update-rate independence: 1 ms vs 7 ms",
        &fine,
        &coarse,
        7,
    );
}

// ---- Case 13: mode switch semantics --------------------------------------
#[test]
fn case13_mode_switch() {
    // (a) switch while idle takes effect immediately: A -> BUG, then a long dah
    //     is continuous (bug), not a 180 ms element (iambic).
    let mut k = make(KeyerMode::IambicA, 20);
    k.set_mode(KeyerMode::Bug);
    let expa = vec![down(0), up(1000)];
    expect(
        "13a switch while idle: takes effect",
        &expa,
        &run_timeline(
            &mut k,
            vec![ev(0, false, true), ev(1000, false, false)],
            1200,
            1,
        ),
        1,
    );

    // (b) switch mid-stream is deferred until idle. In A, squeeze then release;
    //     setMode(BUG) at t=200 must not disturb the in-flight dah (stays 180
    //     ms, A behavior). After the machine idles, the switch applies, so a
    //     later dah is a continuous bug key-down (200 ms), proving deferral.
    let mut m = make(KeyerMode::IambicA, 20);
    let mut act = Vec::new();
    let mut prev = false;
    let mut switched = false;
    for t in 0..=700u32 {
        if !switched && t == 200 {
            m.set_mode(KeyerMode::Bug);
            switched = true;
        }
        let (dit, dah);
        if t < 350 {
            dit = true;
            dah = true; // squeeze
        } else if t < 400 {
            dit = false;
            dah = false; // release -> idle
        } else if t < 600 {
            dit = false;
            dah = true; // later dah
        } else {
            dit = false;
            dah = false;
        }
        m.update(dit, dah, t);
        if m.key_down() != prev {
            act.push(Edge {
                t,
                key_down: m.key_down(),
            });
            prev = m.key_down();
        }
    }
    let expb = vec![
        down(0),
        up(60), // dit  (A)
        down(120),
        up(300), // dah  (A: 180 ms element)
        down(400),
        up(600), // dah  (BUG: 200 ms continuous)
    ];
    expect("13b switch mid-stream: deferred until idle", &expb, &act, 1);
}

// ---- Case 14: PARIS check ------------------------------------------------
// Script isolated paddle taps spelling PARIS; the keyed pulse widths must match
// the canonical element durations. P = .--. (60,180,180,60).
#[test]
fn case14_paris() {
    // 0 = dit (60 ms), 1 = dah (180 ms). PARIS:
    //   P .--.   A .-   R .-.   I ..   S ...
    let elems = [0, 1, 1, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0];
    let n = elems.len() as u32;

    let mut evs = Vec::new();
    let mut exp = Vec::new();
    for (i, &e) in elems.iter().enumerate() {
        let start = i as u32 * 500; // generous idle gaps
        let dah = e == 1;
        evs.push(ev(start, !dah, dah)); // tap the right paddle
        evs.push(ev(start + 20, false, false)); // release before decision point
        pulse(&mut exp, start, if dah { 180 } else { 60 });
    }
    let end_t = n * 500 + 300;
    let mut k = make(KeyerMode::IambicA, 20);
    expect(
        "14 PARIS: canonical element durations",
        &exp,
        &run_timeline(&mut k, evs, end_t, 1),
        1,
    );
}
