# PixelCircuit — Current Development State

> **Quick-update snapshot** for all Google Antigravity accounts. Update this file at the end of every development session.

- **Last Updated**: `2026-12-11`
- **Crate Version**: `0.1.0` (`Cargo.toml`)
- **Verified Toolchain**: `rustc 1.100.1 (20ddd0171 2026-11-25)` / `cargo 1.100.1 (3acc79c0c 2026-11-05)`
- **Version Control Status**: **No `.git` repository initialized** in `/app/applet` (shared local filesystem tree).
- **Active / Claimed Work**: *None currently claimed — free to pick up Next Logical Development Task below.*

---

## 1. Verified Build & Test Baseline

Verified cleanly after the most recent code edits (Uno R3 power accuracy + editable multi-line sketch editor):

- **Test Suite (`cargo test --all-targets`)**: **85 / 85 passing** (`0` failed, `0` ignored)
  - `src/main.rs`: 4 unit tests (UI / sketch editor helpers)
  - `tests/` (17 integration test files, 81 tests):
    - `auto_ground_tests.rs`, `avr_atmega328p_tests.rs`, `breadboard_tests.rs`, `buck_lm2596_tests.rs`, `capacitor_esr_tests.rs`, `connectivity_tests.rs`, `dc_motor_tests.rs`, `dc_solver_tests.rs`, `fidelity_foundation_tests.rs`, `geometry_tests.rs`, `linear_regulator_tests.rs`, `next_version_tests.rs`, `persistence_tests.rs`, `refinements_tests.rs`, `thermal_simulation_tests.rs`, `uno_r3_cosim_tests.rs`, `upgrade_tests.rs`
- **Binary Build (`cargo build --bin pixelcircuit`)**: **Compiles cleanly** with 5 pre-existing `dead_code` warnings (exact warning list not re-enumerated this session).
- **Unverified Runtime Checks**:
  - **Interactive SDL2 Window Rendering / Input**: Not interactively run in a graphical X11/Wayland session in this headless container (**Unverified** live GUI interaction beyond unit tests).
  - **External AVR Compilation (`arduino-cli` / `avr-gcc`)**: Neither `arduino-cli` nor `avr-gcc` is installed on `PATH` in this container, so end-to-end external `.ino`/`.cpp` invocation in `src/sim/mcu_toolchain.rs` is **Unverified** here (HEX/ELF loading and `AvrAsm` machine-code tests are verified).

---

## 2. Currently Working Features

- **Native SDL2 Electronics Workbench**: Dockable Library (`47` component definitions total: `46` `BUILTIN_DEFS` + `BENCH_POWER_SUPPLY_DEF`), Inspector (Parameters with engineering notation, Pinout, Datasheet & Thermal diagnostics), Bottom Panel (`Measurements`, `Oscilloscope`, `Arduino / MCU`, `Console`), Bench PSU dock, Floating DMM, "Explain This Circuit" window.
- **Breadboards & Wiring**: 400-pt / 830-pt breadboards, auto-insertion of component pins into holes, 7-color wire routing with junction auto-split and degree-2 healing, undo/redo, copy/paste, lock, size scaling.
- **DC, Nonlinear & Transient Simulation**: MNA + Newton-Raphson + `pnjlim`; Backward Euler `C` (with cold ESR curve) and `L`; automatic per-island mathematical ground datum; coupled lumped thermal RC ODE + burnout damage/repair; behavioral DC motor.
- **Regulators**: TI `LM7805CT`, TI `LM317T`, `AMS1117-3.3` linear regulators; TI `LM2596T-ADJ` averaged CCM/DCM switching buck converter.
- **Arduino Uno R3**: Cycle-timed 16 MHz ATmega328P emulator, built-in Blink/PWM/ADC/UART examples, `.hex`/`.elf` binary loading, strict board power tree (`usb_5v_source` / `+5V` / `VIN` LDO / `2.7 V` BOD / polyfuse), and multi-line sketch editor.
- **Persistence**: Versioned `.pxc` JSON v1 project save/load including `mcu_programs` and thermal/damage state.

---

## 3. Known Limitations & Outstanding Issues

1. **Outdated `README.md`**: Existing `README.md` still describes several now-implemented features (regulators, buck converter, thermal engine, Uno R3) as absent or preview-only.
2. **Stated Container Preview Mismatch**: This workspace has no Node.js/web frontend (`package.json`) or port-3000 web dev server; any web preview runner expecting HTTP on port 3000 fails because PixelCircuit is a native Rust/SDL2 desktop binary.
3. **Preview-Only / Stubbed Parts**:
   - `mcu_8pin` is `SimSupportLevel::Unsupported` (`PreviewOnly` footprint).
   - `TransducerKind::Thermistor` and `TransducerKind::ServoActuator` exist in `src/core/electrical.rs` without catalog entries or models.
4. **Simplified Behavioral Components (`SimSupportLevel::Simplified`)**:
   - `AcVoltageSource` and `Transformer` do not yet drive full time-varying AC waveforms in `TransientEngine` (`AcVoltageSource` stamps 0 V in DC).
   - `OpAmp`, `Timer555`, `DigitalGate`, `DcMotor`, and `SwitchingRegulator` (`LM2596` averaged CCM/DCM) intentionally trade high-frequency / second-order effects for real-time stability; AVR `SPI` and `TWI` (`I2C`) registers are unimplemented.
5. **External Dependency for Custom C++ Uno Sketches**: Compiling user-edited C/C++ sketches requires local `arduino-cli` or `avr-gcc` + `avr-objcopy` + `avr-libc` installed on the user's machine.
6. **Code Organization Debt**: `src/main.rs` is ~3,249 lines and handles event routing, dialog input, and simulation orchestration in one file; 5 `dead_code` warnings remain.

---

## 4. Next Logical Development Task

**Recommended Next Task**: Choose one of two self-contained tracks:
- **Track A (Simulation Completeness)**: Implement **Time-Domain AC + Transformer coupling** in `src/sim/transient.rs` / `src/sim/dc.rs` (plus tests in `tests/`), enabling live AC -> rectifier -> capacitor -> LM7805/LM2596 oscilloscope waveforms; **or** implement **`Thermistor` + `ServoActuator` / `mcu_8pin`** using the existing thermal and AVR subsystems.
- **Track B (Maintainability & Hygiene)**: Refactor `src/main.rs` UI action/event handlers into `src/app/` submodules and clean up the 5 `dead_code` compiler warnings while keeping all 85 tests green.

---

## 5. Session Update Template (Copy/Edit After Each Session)

```markdown
- **Last Updated**: YYYY-MM-DD (Account / Session note)
- **Active / Claimed Work**: [None | Module/Files claimed]
- **Changes Verified**: `cargo test --all-targets` (X/X passed), `cargo build --bin pixelcircuit`
- **Significant Decisions**: Context -> Choice -> Affected files
- **New Limitations / Next Task**: ...
```
