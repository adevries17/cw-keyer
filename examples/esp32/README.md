# ESP32 example (Phase 2 — stub)

This directory will hold the ESP32 integration sketch that consumes the
hardware-agnostic `Keyer` core in `../../src`. It is **not implemented yet**;
Phase 1 is the pure-logic library and native tests only.

Planned for Phase 2 (see the project spec):

- Pins: dit = 12, dah = 13, LED = 14, I2S = 32/33/25.
- I2S 700 Hz sidetone with phase continuity.
- EEPROM persistence of wpm/mode.
- Serial `m` (mode) and wpm commands.
- Paddle **debounce lives here**, outside the library — the core is fed clean
  paddle state.

The library itself pulls in no Arduino/ESP-IDF headers; only this example does.
