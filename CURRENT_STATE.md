# PixelCircuit — Current Development State

> **Quick-update snapshot** for all Google Antigravity / AI Studio accounts. Keep synchronized with `TASK_HANDOFF.md` at the end of every development session.

- **Last Updated**: `2026-12-12` (Fix 1: Potentiometer wiper `0–100%` unit consistency + Rust/SDL2 toolchain verified in container)
- **Crate Version**: `0.1.0` (`Cargo.toml`)
- **Last Verified Toolchain**: `rustc 1.100.1 (20ddd0171 2026-11-25)` / `cargo 1.100.1 (3acc79c0c 2026-11-05)` with `sdl2 2.26.5` & `SDL2_ttf 2.20.1` (`pkg-config`)
- **Version Control Status**: **No `.git` repository or GitHub remote configured** in `/app/applet` (see `TASK_HANDOFF.md`).
- **Active / Claimed Work**: *None currently claimed (stopped after Fix 1 awaiting user approval).*

---

## 1. Verified Build & Test Baseline

Verified directly in `/app/applet` after the final code edit (`cargo test --all-targets && cargo build --bin pixelcircuit`):

- **Test Suite (`cargo test --all-targets`)**: **101 / 101 passing** (`0` failed, `0` ignored)
  - `src/main.rs`: 9 unit tests (UI / sketch editor / motor & potentiometer sprite mapping / potentiometer keyboard & mouse slider adjustment)
  - `tests/` (20 integration test suites, 92 integration tests):
    - `auto_ground_tests.rs` (3), `avr_atmega328p_tests.rs` (5), `breadboard_tests.rs` (4), `buck_lm2596_tests.rs` (4), `capacitor_esr_tests.rs` (7), `connectivity_tests.rs` (2), `dc_motor_tests.rs` (2), `dc_solver_tests.rs` (6), `fidelity_foundation_tests.rs` (5), `geometry_tests.rs` (2), `linear_regulator_tests.rs` (5), `next_version_tests.rs` (5), `optics_motion_transformer_tests.rs` (3), `persistence_tests.rs` (6), `potentiometer_tests.rs` (3), `refinements_tests.rs` (3), `thermal_simulation_tests.rs` (7), `uno_r3_cosim_tests.rs` (10), `upgrade_tests.rs` (8), `variants_tests.rs` (2)
- **Binary Build (`cargo build --bin pixelcircuit`)**: **Compiles cleanly with 0 compiler warnings**.
- **Preview Dev Server (`package.json`, `server.mjs`)**: Verified `node --check server.mjs` (`npm run build` / `npm run lint`), dev server restarted on `0.0.0.0:3000`, and `GET /health` returned `200 OK` (`node v22.23.5`).
- **Unverified Runtime Checks**:
  - **Interactive SDL2 Window Rendering / Input**: Not interactively launched in a graphical X11/Wayland session in this headless container (**Unverified** live GUI visual pixel inspection beyond unit/integration tests).
  - **External AVR Compilation (`arduino-cli` / `avr-gcc`)**: External `.ino`/`.cpp` invocation in `src/sim/mcu_toolchain.rs` remains **Unverified** unless `arduino-cli` / `avr-gcc` is installed on `PATH` (HEX/ELF loading and `AvrAsm` tests are verified).

---

## 2. Currently Working Features

- **Native SDL2 Electronics Workbench**: Dockable Library (`57` catalog defs: `56` `BUILTIN_DEFS` + `BENCH_POWER_SUPPLY_DEF`), collapsible categories, variant selector, scrollable thumb, continuous parameter sliders (`src/ui/controls.rs`), Pinout/Datasheet diagnostics, Bottom Panel (`Measurements`, `Oscilloscope`, `Arduino / MCU`, `Console`), Bench PSU dock, Floating DMM (`V DC`/`V AC`/`A`/`Ohm` with overrange/auto-unit display), and "Explain This Circuit" modal.
- **Procedural 3D-Shaded Component Visuals**: Cylinders, hemispheres, toroids, package-accurate LEDs (T-1, T-1 3/4, 1W Star MCPCB), DO-35 glass/epoxy/TO-220 diodes, electrolytic/ceramic/film caps, axial/drum/toroid inductors, rotating potentiometer shaft, tactile/toggle/slide/DIP switches, and updated Uno R3 / IC / LDR / PIR sprites (`src/render/sprites.rs`).
- **Interactive Simulation & Navigation**: Floating terminal-first hover priority + hover tooltips, overlapping component selector popup, live momentary pushbutton hold/release, live potentiometer mouse-wheel & arrow-key wiper tuning, and instant re-solve on running parameter/switch edits.
- **Breadboards & Wiring**: 11 breadboard geometries (`170` to `3220` points), auto-insertion of component pins into holes, 7-color wire routing with junction auto-split and degree-2 healing, undo/redo, copy/paste, lock, size scaling.
- **Physics, Optics, Transformers & Thermal Engine**: MNA + Newton-Raphson + `pnjlim`; Backward Euler `C` (Panasonic cold ESR) and `L`; automatic per-island mathematical ground datum; coupled step-up/step-down/isolation `Transformer` with `I_m` magnetizing state & `VA` rating; 2D ray-occluded `optics.rs` LED->LDR field + `motion_optical`/`motion_pir` physics; lumped thermal RC ODE + burnout damage/repair; behavioral DC motor; `LM7805CT`/`LM317T`/`AMS1117-3.3`/`LM2596T-ADJ` regulators; cycle-timed 16 MHz ATmega328P Uno R3 co-simulation; `.pxc` JSON v1 save/load.

---

## 3. Recent Architectural Decisions

- **Context**: Needed real-world component package diversity, optical/motion coupling, step-up/down transformer isolation, and responsive UI tuning without breaking existing `.pxc` v1 files or headless library tests.
- **Decisions**:
  1. Added `src/core/variants.rs` keyed off optional persisted `variant_idx` (`default 0` compatibility) rather than exploding `BUILTIN_DEFS` with hundreds of redundant top-level catalog items.
  2. Added `src/sim/optics.rs` as a headless field step feeding `Photoresistor` and `OpticalMotion` separately from `PirMotion`, keeping thermal/pyroelectric and IR optical behaviors physically distinct.
  3. Kept procedural 3D primitives (`draw_horizontal_cylinder`, `draw_shaded_dome`, `draw_toroid`) inside `src/render/sprites.rs` keyed by `(def_id, variant_idx, scale, rotation, live_state)` with zero external bitmap dependencies.
  4. Added a zero-dependency Node.js preview endpoint (`package.json`, `server.mjs` listening on port `3000`) so the AI Studio Build dev server starts cleanly without touching the native Rust/SDL2 codebase.
- **Affected Files**: `src/core/{variants,breadboard,catalog,electrical,datasheet,topology,persistence}.rs`, `src/sim/{optics,dc,transient}.rs`, `src/ui/{controls,inspector_panel,library_panel,multimeter_window,hit_map}.rs`, `src/render/{sprites,workspace_view}.rs`, `src/app/state.rs`, `src/main.rs`, `package.json`, `server.mjs`.

---

## 4. Known Limitations & Outstanding Issues

1. **Outdated `README.md`**: Existing `README.md` still reflects an older pre-thermal/pre-regulator/pre-Uno/pre-variants feature set.
2. **Container Preview Scope**: `package.json` + `server.mjs` satisfy AI Studio's port-3000 preview server with an informational launcher page; PixelCircuit's interactive SDL2 simulator still runs only as a native Rust desktop binary (`cargo run --bin pixelcircuit`).
3. **Preview-Only / Simplified Items**:
   - `mcu_8pin` is `SimSupportLevel::Unsupported` (`PreviewOnly`); `Thermistor` and `ServoActuator` exist in `TransducerKind` without catalog definitions yet.
   - `AcVoltageSource` RMS/steady-state behavior and behavioral `OpAmp`/`Timer555`/`DigitalGate`/`DcMotor`/`LM2596` trade dynamic sub-cycle switching effects for real-time speed; AVR `SPI`/`TWI` registers are unimplemented.
4. **File Size Debt**: `src/main.rs` is ~3,751 lines (handling SDL2 events, canvas routing, and overlays).

---

## 5. Next Logical Development Task

- Initialize/connect GitHub remote when ready, visually inspect the updated procedural sprites & live UI interactions in a graphical SDL2 desktop window, and wait for user approval before beginning the next component library fix from the audit report.

---

## 6. Session Update Template (Copy/Edit After Each Session)

```markdown
- **Last Updated**: YYYY-MM-DD (Account / Session note)
- **Active / Claimed Work**: [None | Module/Files claimed]
- **Changes Verified**: `cargo test --all-targets` (X/X passed), `cargo build --bin pixelcircuit`
- **Significant Decisions**: Context -> Choice -> Affected files
- **New Limitations / Next Task**: ...
```
