// Timeline test harness for the cw-keyer core.
//
// A Timeline is a list of paddle events {t_ms, dit, dah}. runTimeline() drives
// Keyer::update() at a fixed tick from t=0..endT, applying each event when the
// tick reaches its timestamp, and records every key-line edge (t, keyDown).
// Expected edge sequences are compared with a tolerance of one tick, since
// edges can only be observed at call times.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#ifndef CW_KEYER_TEST_TIMELINE_H
#define CW_KEYER_TEST_TIMELINE_H

#include <cstdint>
#include <vector>
#include <algorithm>
#include "../src/keyer.h"

struct PaddleEvent { uint32_t t; bool dit; bool dah; };
struct Edge        { uint32_t t; bool keyDown; };

// Drive `k` across [0, endT] at `tick` ms, returning the recorded key edges.
inline std::vector<Edge> runTimeline(Keyer& k,
                                     std::vector<PaddleEvent> events,
                                     uint32_t endT, uint32_t tick) {
  std::sort(events.begin(), events.end(),
            [](const PaddleEvent& a, const PaddleEvent& b) { return a.t < b.t; });

  std::vector<Edge> edges;
  bool prev = k.keyDown();
  size_t ei = 0;
  bool dit = false, dah = false;

  for (uint32_t t = 0;; t += tick) {
    while (ei < events.size() && events[ei].t <= t) {
      dit = events[ei].dit;
      dah = events[ei].dah;
      ++ei;
    }
    k.update(dit, dah, t);
    const bool kd = k.keyDown();
    if (kd != prev) {
      edges.push_back({t, kd});
      prev = kd;
    }
    if (t >= endT) break;
  }
  return edges;
}

// True if two edge sequences have the same length and polarity, with each
// timestamp within `tol` ms of its expected value.
inline bool edgesMatch(const std::vector<Edge>& expected,
                       const std::vector<Edge>& actual, uint32_t tol) {
  if (expected.size() != actual.size()) return false;
  for (size_t i = 0; i < expected.size(); ++i) {
    if (expected[i].keyDown != actual[i].keyDown) return false;
    const uint32_t a = expected[i].t, b = actual[i].t;
    const uint32_t d = a > b ? a - b : b - a;
    if (d > tol) return false;
  }
  return true;
}

#endif  // CW_KEYER_TEST_TIMELINE_H
