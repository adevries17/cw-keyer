// cw-keyer: hardware-agnostic CW iambic/bug keyer core.
//
// Pure logic only: no Arduino.h, no pins, no clock. The caller feeds clean
// (debounced) paddle state and a monotonic millisecond timestamp on every
// update(); the keyer exposes the key line via keyDown(). See README.md for
// the mode semantics this implements.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#ifndef CW_KEYER_KEYER_H
#define CW_KEYER_KEYER_H

#include <stdint.h>
#include <stdbool.h>

enum class KeyerMode : uint8_t { IAMBIC_A, IAMBIC_B, BUG };

struct KeyerConfig {
  uint16_t  wpm  = 20;              // dit = 1200 / wpm ms
  KeyerMode mode = KeyerMode::IAMBIC_A;
};

class Keyer {
public:
  explicit Keyer(const KeyerConfig& cfg);

  void setWpm(uint16_t wpm);        // takes effect at the next element
  void setMode(KeyerMode m);        // takes effect when idle (immediately if idle)
  void reset();                     // abort to idle, key up

  // Call as often as you like (>=1 kHz recommended). Timestamps are
  // caller-supplied, monotonic, in ms. The keyer never reads a clock.
  void update(bool ditPressed, bool dahPressed, uint32_t nowMs);

  bool keyDown() const;             // current TX/sidetone key state

private:
  enum class State   : uint8_t { IDLE, ELEMENT, SPACE, MANUAL_DAH };
  enum class Element : uint8_t { DIT, DAH };

  static Element opposite(Element e) {
    return e == Element::DIT ? Element::DAH : Element::DIT;
  }
  uint32_t ditLen() const;          // 1200 / _wpm ms, clamped to >= 1

  void startElement(Element e, uint32_t nowMs);
  void startManualDah();
  void decision(bool ditPressed, bool dahPressed, uint32_t nowMs);

  // Configuration.
  uint16_t  _wpm;
  KeyerMode _mode;
  bool      _modePending;           // a deferred setMode() is waiting for idle
  KeyerMode _pendingMode;

  // Running state.
  State     _state;
  Element   _element;               // element currently/last sent
  uint32_t  _phaseStart;            // timestamp the current phase began
  uint32_t  _phaseLen;              // length of the current phase (ms)
  uint32_t  _activeDitLen;          // dit length captured at this element's start
  bool      _latch;                 // Iambic B single-element opposite latch
  bool      _keyDown;
};

#endif  // CW_KEYER_KEYER_H
