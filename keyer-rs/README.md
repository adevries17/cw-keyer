# cw-keyer

The **hardware-agnostic** CW keyer core: Iambic A, Iambic B, and Bug
modes as pure logic. `#![no_std]`, zero dependencies, no allocation, and no
panics in the core path — so it stays embedded-ready (e.g. future ESP32 / RP2040
use).

This is an idiomatic Rust port of
the C++ implementation in this repo (see the repo root), with
**identical behavior**, including the phase-boundary anchoring that makes timing
independent of the `update()` call rate. The same 21 assertions from the C++
suite are ported as Cargo tests.

The library emits the **key line** only (a single `bool`). Sidetone shaping,
PTT, I2S, debounce, and persistence all belong to the caller. Timestamps are
supplied by the caller on every `update()`; the keyer never reads a clock, so
its behavior depends only on paddle state and timestamps — never on call rate.

## Usage

```rust
use cw_keyer::{Keyer, KeyerConfig, KeyerMode};

let mut k = Keyer::new(KeyerConfig { wpm: 20, mode: KeyerMode::IambicA });

// Call as often as you like (>= 1 kHz recommended) with the current paddle
// state and a monotonic millisecond timestamp. Detect edges by comparing
// key_down() across calls.
let mut prev = false;
for now_ms in 0.. {
    let (dit, dah) = read_paddles();     // caller supplies clean, debounced state
    k.update(dit, dah, now_ms);
    if k.key_down() != prev {
        prev = k.key_down();
        // drive the key line / sidetone here
    }
#   break;
}
# fn read_paddles() -> (bool, bool) { (false, false) }
```

## API

```rust
pub enum KeyerMode { IambicA, IambicB, Bug }

pub struct KeyerConfig {
    pub wpm: u16,        // dit = 1200 / wpm ms
    pub mode: KeyerMode,
}
// KeyerConfig::default() == { wpm: 20, mode: IambicA }

impl Keyer {
    pub fn new(cfg: KeyerConfig) -> Self;
    pub fn set_wpm(&mut self, wpm: u16);   // takes effect at the next element
    pub fn set_mode(&mut self, m: KeyerMode); // takes effect when idle (immediately if idle)
    pub fn reset(&mut self);               // abort to idle, key up

    pub fn update(&mut self, dit: bool, dah: bool, now_ms: u32);
    pub fn key_down(&self) -> bool;        // current key state; poll for edges
}
```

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

## Build & test

```sh
cargo test              # 14 test functions / 21 assertions, all green
cargo clippy -- -D warnings
cargo fmt --check
```

The suite covers all 14 required behaviors from the spec (dit/dah timing,
squeeze, the A-vs-B release test, the B latch, Bug mode, WPM change mid-stream,
update-rate independence at 1 ms vs 7 ms, mode-switch timing, and a PARIS
check).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
