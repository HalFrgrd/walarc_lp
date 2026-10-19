# Walarc LP — RMK Firmware (Nordic nRF5340 / Holyiot 20046)

Rust-based split keyboard firmware for the **Walarc Low-Profile** 44-key (5×10) split keyboard using [RMK](https://github.com/rmk-rs/rmk), `embassy-nrf` (`nrf5340-app-s`), and `trouble-host`.

---

## Hardware Architecture

- **MCU**: Nordic nRF5340 Dual-Core Cortex-M33 (`nRF5340-QKAA` on Holyiot 20046 module)
  - **Application Core (`cpuapp_s`)**: Runs RMK (`central` on Left Half, `peripheral` on Right Half) on 1 MB Flash (`0x0000_0000..0x0010_0000`) and 448 KB App SRAM (`0x2000_0000..0x2007_0000`).
  - **Network Core (`cpunet`)**: Runs Zephyr's standard `hci_ipc` BLE Controller firmware, communicating with the Application Core over the 64 KB shared SRAM region (`0x2007_0000..0x2008_0000`) and hardware `IPC` peripheral (`src/ble_ipc.rs`).
- **Clocks & Power**:
  - **32 MHz HFXO**: Configured with internal load capacitors (`15.5 pF` / `31 pF` differential, matching `CONFIG_SOC_HFXO_CAP_INT_VALUE_X2=31`).
  - **32.768 kHz LFCLK**: Synthesized/RC oscillator (`LfxoSource::Rc`).
  - **Regulators**: Main DCDC (`VREGMAIN`), Radio DCDC (`VREGRADIO`), and High-Voltage DCDC (`VREGH` at 3.0 V) enabled.
  - **Peripheral Power Rail (`VPERIPH_EN`)**: Driven High at boot (`P0.17` on Left Half, `P0.06` on Right Half).
- **Battery Monitoring**:
  - `P0.28` (`AIN7`) via 1 MΩ / 1 MΩ (2:1) voltage divider (`BatteryProcessor::new(1000, 2000)`).
- **Persistent Storage**:
  - Last 64 KB of Application Core internal flash (`0x000F_0000..0x0010_0000`, 16 × 4 KB sectors).

---

## Direct Switch Pinout (22 Keys per Half)

### Left Half (`src/central.rs`)
| Row | Col 0 | Col 1 | Col 2 | Col 3 | Col 4 |
|-----|-------|-------|-------|-------|-------|
| **0** | `P1.14` (`1`) | `P1.13` (`2`) | `P1.11` (`3`) | `P0.30` (`4`) | `P0.31` (`5`) |
| **1** | `P1.03` (`Q`) | `P0.06` (`W`) | `P0.02` (`E`) | `P0.05` (`R`) | `P1.00` (`T`) |
| **2** | `P0.09` (`A`) | `P0.08` (`S`) | `P0.10` (`D`) | `P0.11` (`F`) | `P0.12` (`G`) |
| **3** | `P1.10` (`Z`) | `P0.16` (`X`) | `P0.13` (`C`) | `P0.14` (`V`) | `P0.15` (`B`) |
| **4** | — | — | — | `P0.29` (`MO(2)`) | `P0.27` (`SPC`) |

### Right Half (`src/peripheral.rs`)
| Row | Col 5 (0) | Col 6 (1) | Col 7 (2) | Col 8 (3) | Col 9 (4) |
|-----|-----------|-----------|-----------|-----------|-----------|
| **0** | `P1.10` (`6`) | `P0.26` (`7`) | `P0.25` (`8`) | `P0.24` (`9`) | `P1.08` (`0`) |
| **1** | `P0.23` (`Y`) | `P1.05` (`U`) | `P1.07` (`I`) | `P1.12` (`O`) | `P1.06` (`P`) |
| **2** | `P0.08` (`H`) | `P0.09` (`J`) | `P0.19` (`K`) | `P1.03` (`L`) | `P1.04` (`RET`) |
| **3** | `P0.13` (`N`) | `P0.16` (`M`) | `P0.17` (`,`) | `P0.11` (`.`) | `P0.10` (`/`) |
| **4** | `P0.14` (`BSPC`) | `P0.15` (`LM(1, LSHIFT)`) | — | — | — |

---

## Ported Keymap & ZMK Behaviors (`src/keymap.rs`)

1. **5 Layers**:
   - `0: DEFAULT` — Base QWERTY layer with `mt!(Z, LCTRL)` (`hm` balanced/permissive hold-tap, 280 ms timeout, 175 ms quick-tap, 150 ms prior-idle flow-tap), left thumb `mo!(2)` (`SECONDARY`), right thumb `lm!(1, LSHIFT)` (`shift_layer`).
   - `1: SHIFT` — Transparent overlay held alongside `LSHIFT` by right thumb `lm!(1, LSHIFT)`.
   - `2: SECONDARY` — Symbols, navigation arrows, `Ctrl+Z/X/C/V/A` shortcuts, and sticky/one-shot modifiers (`osm!(LGUI/LALT/LSHIFT/LCTRL)`).
   - `3: ADJUST` — Function keys (`F1..F12`), mouse cursor movement (`MouseUp/Down/Left/Right`), mouse buttons (`MouseBtn1/2/3`), mouse wheel scroll (`MouseWheelUp/Down/Left/Right`), `Home/PgDn/PgUp/End`, and media volume (`KbVolumeDown/Up`).
   - `4: SETTINGS` — 5 BLE profiles (`user!(0..4)`), clear bond (`user!(7)`), USB/BLE output toggle (`user!(8)`), `Reboot`, and `Bootloader`.
2. **One-Shot Modifiers + Mouse Clicks (`Ctrl + Click` without `Ctrl + Scroll`)**:
   - One-shot modifiers (`osm!`) use a 1000 ms timeout and `quick_release = true` (`skq` behavior).
   - Tapping `osm!(LCTRL)` (or any one-shot modifier on `SECONDARY`) followed by clicking `MouseBtn1..8` on `ADJUST` delivers `Ctrl + Click` and consumes the one-shot modifier, whereas scrolling with `MouseWheelUp/Down/Left/Right` does **not** apply or consume the one-shot modifier.
3. **`secdOrAdj` Mod-Morph Fork**:
   - Implemented via RMK `Fork`: when `LSHIFT | RSHIFT` is active (e.g. while holding right thumb `lm!(1, LSHIFT)`), pressing left thumb `mo!(2)` forks to `mo!(3)` (`ADJUST`) and suppresses the held `LSHIFT` modifier so `ADJUST` keys (`F1..F12`, navigation, mouse) are sent unshifted.
4. **10 Combos** (35 ms timeout, 200 ms prior-idle time):
   - `E + R` → `Esc`
   - `R + T` → `{`
   - `D + F` → `(` (Layer 0)
   - `F + G` → `[` (Layer 0)
   - `S + D` → `Del`
   - `H + J` → `]`
   - `Y + U` → `}`
   - `J + K` → `)` (Layer 0)
   - `Z + X` → `MO(SETTINGS)` (Layer 0)
   - `. + /` → `MO(SETTINGS)`

---

## Building & Flashing (MCUboot over USB)

The firmware is linked for Walarc's MCUboot `slot0` partition (`0x0001_0200`, after the `0x200`-byte MCUboot header at `0x0001_0000`) so you can keep using the existing **Walarc Bootloader** (`smpmgr` over `/dev/ttyACM0`) without needing SWD wires.

### 1. Enter the Nix DevShell
```bash
nix develop
```

### 2. Build & Flash via `cargo run` (or `smpmgr` directly)
Put the half you want to flash into MCUboot bootloader mode (press the physical Reset button `SW21` while plugged into USB so `Walarc Bootloader` enumerates on `/dev/ttyACM0`), then run:

```bash
# Flash Right Half (Peripheral):
cargo run --release --bin peripheral

# Flash Left Half (Central):
cargo run --release --bin central
```

`cargo run` automatically runs [`scripts/mcuboot.py`](file:///home/hal/projects/walarc_lp/firmware/rmk/scripts/mcuboot.py), which:
1. Extracts the raw binary via `llvm-objcopy -O binary`.
2. Prepends the 512-byte (`0x200`) MCUboot header (`magic = 0x96f3b83d`) and appends the SHA256 TLV trailer (`0x6907`) to produce `target/thumbv8m.main-none-eabihf/release/{central,peripheral}.signed.bin`.
3. Uploads the `.signed.bin` image via `smpmgr --timeout 5 --port /dev/ttyACM0 upgrade <image>.signed.bin`.

You can also run `smpmgr` manually on the generated `.signed.bin` files:
```bash
smpmgr --timeout 5 --port /dev/ttyACM0 upgrade target/thumbv8m.main-none-eabihf/release/peripheral.signed.bin
smpmgr --timeout 5 --port /dev/ttyACM0 upgrade target/thumbv8m.main-none-eabihf/release/central.signed.bin
```
