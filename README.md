# cw-keyer

A standalone, **hardware-agnostic** CW keyer core: Iambic A, Iambic B, and Bug
modes as pure logic. No `Arduino.h`, no pins, no I2S, no `millis()`/`delay()`,
no EEPROM — just `<stdint.h>`/`<stdbool.h>`. A header plus one translation unit,
no dynamic allocation. It compiles and is fully tested with bare `g++`.

The library emits the **key line** only (a single `bool`). Sidetone shaping,
PTT, I2S, debounce, and persistence all belong to the caller. Timestamps are
supplied by the caller on every `update()`; the keyer never reads a clock, so
its behavior depends only on paddle state and timestamps — never on call rate.

## Build & test

```sh
make test        # builds src/keyer.cpp + the native suite and runs it
```

The suite covers all 14 required behaviors from the spec (dit/dah timing,
squeeze, the A-vs-B release test, the B latch, Bug mode, WPM change mid-stream,
update-rate independence, mode-switch timing, and a PARIS check).

## API

```cpp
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

  // Call as often as you like (>=1 kHz recommended). nowMs is monotonic ms.
  void update(bool ditPressed, bool dahPressed, uint32_t nowMs);

  bool keyDown() const;             // current key state; poll for edges
};
```

Detect edges by comparing `keyDown()` across `update()` calls.

## Timing

At `wpm`: `dit = 1200 / wpm` ms, `dah = 3 dits`, inter-element space = `1 dit`.
Letter and word spacing are the operator's responsibility — the keyer idles
after the inter-element space if nothing continues. No weighting in v1.

## Mode semantics

**Common (A and B).** From idle, a pressed paddle starts its element
immediately (dit wins a true tie). Every element is followed by exactly one
inter-element space (1 dit key-up). The **decision point is the end of that
space**, where the paddles are sampled:

- Opposite of the last element held → send the opposite.
- Only the same paddle held → repeat the same element.
- Both held (squeeze) → alternate (send the opposite of the last element).
- Neither held → **A:** idle. **B:** consult the latch (below).

**Iambic A.** No memory: only the paddle state at the decision point matters. A
tap of the opposite paddle that is released before the decision point produces
nothing. A squeeze released mid-element completes the element in progress, then
idles — no extra element.

**Iambic B.** Everything in A, plus a single-element opposite latch. At any time
during an element *or* its following space, a press of the paddle opposite the
element in progress sets the latch (even if released immediately). Same-paddle
presses never latch; the latch holds at most one element. At the decision point,
if neither paddle is held but the latch is set, the latched (opposite) element
is sent and the latch cleared. Held paddles take precedence. Classic
consequence: a squeeze released mid-element yields exactly one more opposite
element, then idle.

**Bug.**
- *Dit paddle:* automatic dits with 1-dit spacing while held (same as A).
- *Dah paddle:* keyed down for exactly as long as the paddle is held —
  continuous tone, no element timing, no inter-element space. Key up on release.
- A dah pressed while the dit stream is between elements takes over immediately;
  pressed mid-dit, the dit completes first, then the continuous dah begins (no
  space inserted). The dit paddle is ignored while the manual dah is down.

## Layout

```
src/keyer.h  src/keyer.cpp   the library (no deps)
test/                        Timeline harness + native tests
examples/esp32/              Phase 2 sketch (stub)
Makefile                     `make test`
```

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
