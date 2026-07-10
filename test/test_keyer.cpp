// Native test suite for the cw-keyer core. Implements the 14 required cases
// from the spec, test-first, using the Timeline harness. Build & run via
// `make test`. No framework: plain asserts, PASS/FAIL lines, nonzero exit on
// any failure.
//
// At 20 wpm: dit = 60 ms, dah = 180 ms, inter-element space = 60 ms.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#include <cstdint>
#include <cstdio>
#include <vector>
#include "../src/keyer.h"
#include "timeline.h"

static int g_pass = 0, g_fail = 0;

static void check(bool ok, const char* name) {
  std::printf("[%s] %s\n", ok ? "PASS" : "FAIL", name);
  if (ok) ++g_pass; else ++g_fail;
}

// Pretty-print an edge list on failure, to make debugging painless.
static void dump(const char* label, const std::vector<Edge>& e) {
  std::printf("    %s:", label);
  for (const auto& x : e) std::printf(" %u%s", x.t, x.keyDown ? "^" : "v");
  std::printf("\n");
}

static void expect(const char* name, const std::vector<Edge>& exp,
                   const std::vector<Edge>& act, uint32_t tol) {
  const bool ok = edgesMatch(exp, act, tol);
  check(ok, name);
  if (!ok) { dump("expected", exp); dump("actual  ", act); }
}

static Keyer make(KeyerMode mode, uint16_t wpm = 20) {
  KeyerConfig c;
  c.mode = mode;
  c.wpm = wpm;
  return Keyer(c);
}

// Convenience: down at t, up at t+dur.
static void pulse(std::vector<Edge>& v, uint32_t t, uint32_t dur) {
  v.push_back({t, true});
  v.push_back({t + dur, false});
}

// ---- Case 1: dit hold (A) ------------------------------------------------
// Hold dit 500 ms -> five 60 ms dits separated by 60 ms; starts within a tick.
static void case1() {
  Keyer k = make(KeyerMode::IAMBIC_A);
  auto act = runTimeline(k, {{0, true, false}, {500, false, false}}, 700, 1);
  std::vector<Edge> exp;
  for (uint32_t t = 0; t < 500; t += 120) pulse(exp, t, 60);  // 0,120,240,360,480
  expect("1  dit hold (A): 60/60 ms dits", exp, act, 1);
}

// ---- Case 2: dah hold (A) ------------------------------------------------
static void case2() {
  Keyer k = make(KeyerMode::IAMBIC_A);
  auto act = runTimeline(k, {{0, false, true}, {620, false, false}}, 800, 1);
  std::vector<Edge> exp;
  for (uint32_t t = 0; t < 620; t += 240) pulse(exp, t, 180);  // 0,240,480
  expect("2  dah hold (A): 180/60 ms dahs", exp, act, 1);
}

// ---- Case 3: squeeze from idle (A and B) ---------------------------------
// Both pressed same update -> dit, then strict . - . - alternation while held.
static void case3() {
  std::vector<Edge> exp = {{0, true}, {60, false},     // dit
                           {120, true}, {300, false},  // dah
                           {360, true}, {420, false},  // dit
                           {480, true}};               // dah (still down at end)
  Keyer a = make(KeyerMode::IAMBIC_A);
  auto acta = runTimeline(a, {{0, true, true}}, 500, 1);
  expect("3a squeeze from idle (A): . - . -", exp, acta, 1);

  Keyer b = make(KeyerMode::IAMBIC_B);
  auto actb = runTimeline(b, {{0, true, true}}, 500, 1);
  expect("3b squeeze from idle (B): . - . -", exp, actb, 1);
}

// ---- Case 4: A vs B release test -----------------------------------------
static void case4() {
  // Squeeze established, release BOTH mid-dah (during dah at 120..300).
  const std::vector<PaddleEvent> midDah = {{0, true, true}, {200, false, false}};
  std::vector<Edge> expA = {{0, true}, {60, false}, {120, true}, {300, false}};
  std::vector<Edge> expB = expA;
  pulse(expB, 360, 60);  // B adds exactly one dit after the dah

  Keyer a = make(KeyerMode::IAMBIC_A);
  expect("4a release mid-dah (A): dah completes, idle",
         expA, runTimeline(a, midDah, 600, 1), 1);
  Keyer b = make(KeyerMode::IAMBIC_B);
  expect("4b release mid-dah (B): dah completes, one dit",
         expB, runTimeline(b, midDah, 600, 1), 1);

  // Mirror: release BOTH mid-dit (during dit at 360..420) -> B adds one dah.
  const std::vector<PaddleEvent> midDit = {{0, true, true}, {400, false, false}};
  std::vector<Edge> expA2 = {{0, true}, {60, false}, {120, true}, {300, false},
                             {360, true}, {420, false}};
  std::vector<Edge> expB2 = expA2;
  pulse(expB2, 480, 180);  // B adds exactly one dah after the dit

  Keyer a2 = make(KeyerMode::IAMBIC_A);
  expect("4c release mid-dit (A): dit completes, idle",
         expA2, runTimeline(a2, midDit, 700, 1), 1);
  Keyer b2 = make(KeyerMode::IAMBIC_B);
  expect("4d release mid-dit (B): dit completes, one dah",
         expB2, runTimeline(b2, midDit, 700, 1), 1);
}

// ---- Case 5: B latch on tap ----------------------------------------------
// While a dit plays, tap dah 5 ms and release -> dah follows (B); nothing (A).
static void case5() {
  const std::vector<PaddleEvent> evs = {
      {0, true, false}, {20, true, true}, {25, true, false}, {30, false, false}};

  std::vector<Edge> expB = {{0, true}, {60, false}, {120, true}, {300, false}};
  Keyer b = make(KeyerMode::IAMBIC_B);
  expect("5a B latch on tap: dah follows dit", expB, runTimeline(b, evs, 400, 1), 1);

  std::vector<Edge> expA = {{0, true}, {60, false}};
  Keyer a = make(KeyerMode::IAMBIC_A);
  expect("5b A tap: nothing follows", expA, runTimeline(a, evs, 400, 1), 1);
}

// ---- Case 6: B latch is single-depth -------------------------------------
// Tap dah twice during one dit -> exactly one dah follows.
static void case6() {
  const std::vector<PaddleEvent> evs = {
      {0, true, false}, {10, true, true}, {15, true, false},
      {30, false, false}, {40, false, true}, {45, false, false}};
  std::vector<Edge> exp = {{0, true}, {60, false}, {120, true}, {300, false}};
  Keyer b = make(KeyerMode::IAMBIC_B);
  expect("6  B latch single-depth: one dah", exp, runTimeline(b, evs, 400, 1), 1);
}

// ---- Case 7: B same-element no-latch --------------------------------------
// Tap dit during a dit -> no repeat (same paddle never latches).
static void case7() {
  const std::vector<PaddleEvent> evs = {
      {0, true, false}, {20, false, false}, {30, true, false}, {40, false, false}};
  std::vector<Edge> exp = {{0, true}, {60, false}};
  Keyer b = make(KeyerMode::IAMBIC_B);
  expect("7  B same-element no-latch: one dit", exp, runTimeline(b, evs, 300, 1), 1);
}

// ---- Case 8: latch during space (B) --------------------------------------
// Tap dah during the space after a dit, release before it ends -> dah sent.
static void case8() {
  const std::vector<PaddleEvent> evs = {
      {0, true, false}, {30, false, false}, {80, false, true}, {85, false, false}};
  std::vector<Edge> exp = {{0, true}, {60, false}, {120, true}, {300, false}};
  Keyer b = make(KeyerMode::IAMBIC_B);
  expect("8  B latch during space: dah sent", exp, runTimeline(b, evs, 400, 1), 1);
}

// ---- Case 9: bug manual dah ----------------------------------------------
// Press dah 2500 ms -> keyDown true for 2500 ms, no spacing.
static void case9() {
  const std::vector<PaddleEvent> evs = {{0, false, true}, {2500, false, false}};
  std::vector<Edge> exp = {{0, true}, {2500, false}};
  Keyer k = make(KeyerMode::BUG);
  expect("9  bug manual dah: 2500 ms continuous", exp, runTimeline(k, evs, 3000, 1), 1);
}

// ---- Case 10: bug auto dit + manual dah ----------------------------------
static void case10() {
  // (a) dit hold behaves as case 1.
  Keyer k = make(KeyerMode::BUG);
  auto acta = runTimeline(k, {{0, true, false}, {500, false, false}}, 700, 1);
  std::vector<Edge> expa;
  for (uint32_t t = 0; t < 500; t += 120) pulse(expa, t, 60);
  expect("10a bug auto dit == case 1", expa, acta, 1);

  // (b) dah pressed mid-dit -> dit completes, then continuous dah, no space.
  const std::vector<PaddleEvent> evs = {
      {0, true, false}, {30, true, true}, {300, false, false}};
  std::vector<Edge> expb = {{0, true}, {300, false}};  // no up-edge at 60 -> no space
  Keyer k2 = make(KeyerMode::BUG);
  expect("10b bug dah mid-dit: dit then continuous dah",
         expb, runTimeline(k2, evs, 500, 1), 1);
}

// ---- Case 11: WPM change mid-stream --------------------------------------
// 20->25 wpm during a dit: current element+space finish old (60/60), next
// element at the new 48 ms dit.
static void case11() {
  Keyer k = make(KeyerMode::IAMBIC_A, 20);
  std::vector<Edge> act;
  bool prev = false, changed = false;
  for (uint32_t t = 0; t <= 260; ++t) {
    if (!changed && t == 30) { k.setWpm(25); changed = true; }  // mid dit 1
    k.update(true, false, t);  // dit held
    if (k.keyDown() != prev) { act.push_back({t, k.keyDown()}); prev = k.keyDown(); }
  }
  std::vector<Edge> exp = {{0, true}, {60, false},    // dit1: old 60 ms
                           {120, true}, {168, false}, // dit2: new 48 ms
                           {216, true}};              // dit3 starts at old+... = 216
  expect("11 wpm change mid-stream: 60/60 then 48", exp, act, 1);
}

// ---- Case 12: update-rate independence -----------------------------------
// Case 3 squeeze at 1 ms vs 7 ms tick -> identical edges within one tick.
static void case12() {
  Keyer a = make(KeyerMode::IAMBIC_B);
  auto fine = runTimeline(a, {{0, true, true}}, 500, 1);
  Keyer b = make(KeyerMode::IAMBIC_B);
  auto coarse = runTimeline(b, {{0, true, true}}, 500, 7);
  expect("12 update-rate independence: 1 ms vs 7 ms", fine, coarse, 7);
}

// ---- Case 13: mode switch semantics --------------------------------------
static void case13() {
  // (a) switch while idle takes effect immediately: A -> BUG, then a long dah
  //     is continuous (bug), not a 180 ms element (iambic).
  Keyer k = make(KeyerMode::IAMBIC_A);
  k.setMode(KeyerMode::BUG);
  std::vector<Edge> expa = {{0, true}, {1000, false}};
  expect("13a switch while idle: takes effect",
         expa, runTimeline(k, {{0, false, true}, {1000, false, false}}, 1200, 1), 1);

  // (b) switch mid-stream is deferred until idle. In A, squeeze then release;
  //     setMode(BUG) at t=200 must not disturb the in-flight dah (stays 180 ms,
  //     A behavior). After the machine idles, the switch applies, so a later
  //     dah is a continuous bug key-down (200 ms), proving the deferral & apply.
  Keyer m = make(KeyerMode::IAMBIC_A);
  std::vector<Edge> act;
  bool prev = false, switched = false;
  for (uint32_t t = 0; t <= 700; ++t) {
    if (!switched && t == 200) { m.setMode(KeyerMode::BUG); switched = true; }
    bool dit, dah;
    if (t < 350)      { dit = true;  dah = true;  }   // squeeze
    else if (t < 400) { dit = false; dah = false; }   // release -> idle
    else if (t < 600) { dit = false; dah = true;  }   // later dah
    else              { dit = false; dah = false; }
    m.update(dit, dah, t);
    if (m.keyDown() != prev) { act.push_back({t, m.keyDown()}); prev = m.keyDown(); }
  }
  std::vector<Edge> expb = {{0, true}, {60, false},    // dit  (A)
                            {120, true}, {300, false}, // dah  (A: 180 ms element)
                            {400, true}, {600, false}};// dah  (BUG: 200 ms continuous)
  expect("13b switch mid-stream: deferred until idle", expb, act, 1);
}

// ---- Case 14: PARIS check ------------------------------------------------
// Script isolated paddle taps spelling PARIS; the keyed pulse widths must match
// the canonical element durations. P = .--. (60,180,180,60).
static void case14() {
  // 0 = dit (60 ms), 1 = dah (180 ms). PARIS:
  //   P .--.   A .-   R .-.   I ..   S ...
  const int elems[] = {0, 1, 1, 0,  0, 1,  0, 1, 0,  0, 0,  0, 0, 0};
  const int n = sizeof(elems) / sizeof(elems[0]);

  std::vector<PaddleEvent> evs;
  std::vector<Edge> exp;
  for (int i = 0; i < n; ++i) {
    const uint32_t start = static_cast<uint32_t>(i) * 500;  // generous idle gaps
    const bool dah = elems[i] == 1;
    evs.push_back({start, !dah, dah});           // tap the right paddle
    evs.push_back({start + 20, false, false});   // release before decision point
    pulse(exp, start, dah ? 180 : 60);
  }
  const uint32_t endT = static_cast<uint32_t>(n) * 500 + 300;
  Keyer k = make(KeyerMode::IAMBIC_A);
  expect("14 PARIS: canonical element durations", exp, runTimeline(k, evs, endT, 1), 1);
}

int main() {
  case1();  case2();  case3();  case4();  case5();  case6();  case7();
  case8();  case9();  case10(); case11(); case12(); case13(); case14();
  std::printf("\n%d passed, %d failed\n", g_pass, g_fail);
  return g_fail ? 1 : 0;
}
