// cw-keyer core implementation. See keyer.h and README.md.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#include "keyer.h"

Keyer::Keyer(const KeyerConfig& cfg)
    : _wpm(cfg.wpm),
      _mode(cfg.mode),
      _modePending(false),
      _pendingMode(cfg.mode),
      _state(State::IDLE),
      _element(Element::DIT),
      _phaseStart(0),
      _phaseLen(0),
      _activeDitLen(0),
      _latch(false),
      _keyDown(false) {}

uint32_t Keyer::ditLen() const {
  uint32_t d = _wpm ? (1200u / _wpm) : 1200u;
  return d ? d : 1u;              // never zero, so phases always make progress
}

void Keyer::setWpm(uint16_t wpm) {
  _wpm = wpm;                     // captured at the start of the next element
}

void Keyer::setMode(KeyerMode m) {
  if (_state == State::IDLE) {
    _mode = m;
    _modePending = false;
  } else {
    _pendingMode = m;
    _modePending = true;
  }
}

void Keyer::reset() {
  _state = State::IDLE;
  _keyDown = false;
  _latch = false;
}

bool Keyer::keyDown() const {
  return _keyDown;
}

void Keyer::startElement(Element e, uint32_t nowMs) {
  _element = e;
  _activeDitLen = ditLen();
  _phaseStart = nowMs;
  _phaseLen = (e == Element::DAH ? 3u : 1u) * _activeDitLen;
  _keyDown = true;
  _latch = false;                 // fresh element: latch is per-element
  _state = State::ELEMENT;
}

void Keyer::startManualDah() {
  _state = State::MANUAL_DAH;     // Bug mode: keyed for as long as dah is held
  _keyDown = true;
}

// Sample the paddles at the end of the inter-element space and decide what,
// if anything, to send next.
void Keyer::decision(bool ditPressed, bool dahPressed, uint32_t nowMs) {
  if (_mode == KeyerMode::BUG) {
    if (dahPressed)      startManualDah();          // manual dah takes over
    else if (ditPressed) startElement(Element::DIT, nowMs);
    else                 { _state = State::IDLE; _keyDown = false; }
    return;
  }

  const bool oppositeHeld = (_element == Element::DIT) ? dahPressed : ditPressed;
  const bool sameHeld     = (_element == Element::DIT) ? ditPressed : dahPressed;

  if (oppositeHeld) {
    startElement(opposite(_element), nowMs);
  } else if (sameHeld) {
    startElement(_element, nowMs);
  } else if (_mode == KeyerMode::IAMBIC_B && _latch) {
    startElement(opposite(_element), nowMs);        // spend the B latch
  } else {
    _state = State::IDLE;
    _keyDown = false;
  }
}

void Keyer::update(bool ditPressed, bool dahPressed, uint32_t nowMs) {
  // Bug manual dah: keyed until the dah paddle is released; dit is ignored.
  if (_state == State::MANUAL_DAH) {
    if (!dahPressed) {
      _state = State::IDLE;
      _keyDown = false;
    }
    return;
  }

  for (;;) {
    // Iambic B: a press of the paddle opposite the element in progress sets
    // the latch at any point during the element or its following space.
    if (_mode == KeyerMode::IAMBIC_B &&
        (_state == State::ELEMENT || _state == State::SPACE)) {
      const bool oppositePressed =
          (_element == Element::DIT) ? dahPressed : ditPressed;
      if (oppositePressed) _latch = true;
    }

    // Bug: dah pressed between elements (during the space) takes over at once.
    if (_mode == KeyerMode::BUG && _state == State::SPACE && dahPressed) {
      startManualDah();
      return;
    }

    if (_state == State::IDLE) {
      if (_modePending) { _mode = _pendingMode; _modePending = false; }
      if (_mode == KeyerMode::BUG && dahPressed) {
        startManualDah();
        return;
      }
      if (ditPressed || dahPressed) {
        startElement(ditPressed ? Element::DIT : Element::DAH, nowMs);  // dit wins ties
        continue;
      }
      return;
    }

    // ELEMENT or SPACE: has the current phase elapsed?
    if (nowMs - _phaseStart < _phaseLen) return;
    _phaseStart += _phaseLen;      // advance by exact duration (no drift)

    if (_state == State::ELEMENT) {
      // Bug: a dit completes before a held dah takes over, with no space.
      if (_mode == KeyerMode::BUG && _element == Element::DIT && dahPressed) {
        startManualDah();
        return;
      }
      _state = State::SPACE;
      _keyDown = false;
      _phaseLen = _activeDitLen;   // one dit of key-up follows every element
      continue;
    }

    // SPACE elapsed -> decision point. Anchor any new element to the exact
    // boundary (_phaseStart), not the detection time, so timing never drifts
    // with the update rate.
    decision(ditPressed, dahPressed, _phaseStart);
    if (_state == State::IDLE || _state == State::MANUAL_DAH) return;
    // otherwise a new element started; loop to (re)sample latch / catch up.
  }
}
