# PixelCircuit — Current Development State

> **Quick-update snapshot** for all Google Antigravity / AI Studio accounts. Keep synchronized with `TASK_HANDOFF.md` at the end of every development session.

- **Last Updated**: `2026-12-13` (Update 3: Physical Dimensions, Metric Footprints, Breadboard Alignment & Placement Validation)
- **Crate Version**: `0.1.0` (`Cargo.toml`)
- **Last Verified Toolchain**: `rustc 1.100.1 (20ddd0171 2026-11-25)` / `cargo 1.100.1 (3acc79c0c 2026-11-05)` with `sdl2 2.26.5` & `SDL2_ttf 2.20.1` (`pkg-config`)
- **Version Control Status**: **Local `.git` initialized on branch `main`; no GitHub `origin` remote configured yet** in `/app/applet` (see `TASK_HANDOFF.md`).
- **Active / Claimed Work**: *None currently claimed (Update 3 complete; awaiting next user instruction).*

---

## 1. Verified Build & Test Baseline

Verified directly in `/app/applet` (`cargo test --all-targets && cargo build --bin pixelcircuit`):

- **Test Suite (`cargo test --all-targets`)**: **106 / 106 passing** (`0` failed, `0` ignored)
  - `src/main.rs`: 9 unit tests (UI / sketch editor / motor & potentiometer sprite mapping / potentiometer keyboard & mouse slider adjustment)
  - `tests/` (21 integration test suites, 97 integration tests):
    - `auto_ground_tests.rs` (3), `avr_atmega328p_tests.rs` (5), `breadboard_tests.rs` (4), `buck_lm2596_tests.rs` (4), `capacitor_esr_tests.rs` (7), `connectivity_tests.rs` (2), `dc_motor_tests.rs` (2), `dc_solver_tests.rs` (6), `fidelity_foundation_tests.rs` (5), `footprint_validation_tests.rs` (5), `geometry_tests.rs` (2), `linear_regulator_tests.rs` (5), `next_version_tests.rs` (5), `optics_motion_transformer_tests.rs` (3), `persistence_tests.rs` (6), `potentiometer_tests.rs` (3), `refinements_tests.rs` (3), `thermal_simulation_tests.rs` (7), `uno_r3_cosim_tests.rs` (10), `upgrade_tests.rs` (8), `variants_tests.rs` (2)
- **Binary Build (`cargo build --bin pixelcircuit`)**: **Compiles cleanly with 0 compiler warnings**.
- **Unverified Runtime Checks**:
  - **Interactive SDL2 Window Rendering / Input**: Not interactively launched in a graphical X11/Wayland session in this headless container (**Unverified** live GUI visual pixel inspection beyond unit/integration tests).
  - **External AVR Compilation (`arduino-cli` / `avr-gcc`)**: External `.ino`/`.cpp` invocation in `src/sim/mcu_toolchain.rs` remains **Unverified** unless `arduino-cli` / `avr-gcc` is installed on `PATH` (HEX/ELF loading and `AvrAsm` tests are verified).

---

## 2. Currently Working Features

- **Native SDL2 Electronics Workbench**: Dockable Library (`57` catalog defs: `56` `BUILTIN_DEFS` + `BENCH_POWER_SUPPLY_DEF`), collapsible categories, variant selector, scrollable thumb, continuous parameter sliders (`src/ui/controls.rs`), Physical `mm`/hole/pitch & Pinout diagnostics, Bottom Panel (`Measurements`, `Oscilloscope`, `Arduino / MCU`, `Console`), Bench PSU dock, Floating DMM (`V DC`/`V AC`/`A`/`Ohm` with overrange/auto-unit display), and "Explain This Circuit" modal.
- **Metric Physical Dimensions & Breadboard Validation (`src/core/{geometry,variants,topology}.rs`, `src/render/{sprites,workspace_view}.rs`)**:
  - `PhysicalDimensionsMm` + `ShaftDimensionsMm` + `ResolvedFootprint` decouple physical housing envelopes (`2.54 mm = 1.0 grid`), terminal hole positions, breadboard occupancy (`hole_count()`), and motor shafts across all 18 variant tables and fixed-package parts.
  - `MOSFET_N_VARIANTS` scales distinct (`1.0`, `1.5`, `2.0`), `XFMR-5-1-5VA` fixed (`0.75`), `MTR-MICRO` uses 2 adjacent breadboard holes (`2.54mm`) while larger motors separate case/shaft dimensions from lug pitch, `bjt_npn`/`bjt_pnp`/`mosfet_n` use inline 3-pin footprints, DO-41 diodes unify on `7.62mm`, and motion sensor headers stay fixed at `2.54mm` while PCBs vary.
  - Placement snapping (`snap_placement_origin`), breadboard invalid-hole/occupied-hole/strip-isolation checks, 3D elevation-aware body overlap blocking (`lead_clearance_mm`), ghost placement feedback, and live red drag conflict outlines across canvas moves, rotations, and resizes.
  - Sprite rendering (`src/render/sprites.rs`) uses per-part dynamic isometric canvases (`allocate_iso_canvas_for_bounds`) driven directly by metric `ResolvedFootprint` dimensions rather than uniform distortion scaling.
- **Interactive Simulation & Navigation**: Floating terminal-first hover priority + hover tooltips, overlapping component selector popup, live momentary pushbutton hold/release, live potentiometer mouse-wheel & arrow-key wiper tuning, and instant re-solve on running parameter/switch edits.
- **Breadboards & Wiring**: 11 breadboard geometries (`170` to `3220` points), auto-insertion of component pins into holes, 7-color wire routing with junction auto-splitting and degree-2 healing, undo/redo, copy/paste, lock, size scaling.
- **Physics, Optics, Transformers & Thermal Engine**: MNA + Newton-Raphson + `pnjlim`; Backward Euler `C` (Panasonic cold ESR) and `L`; automatic per-island mathematical ground datum; coupled step-up/step-down/isolation `Transformer` with `I_m` magnetizing state & `VA` rating; 2D ray-occluded `optics.rs` LED->LDR field + `motion_optical`/`motion_pir` physics; lumped thermal RC ODE + burnout damage/repair; behavioral DC motor; `LM7805CT`/`LM317T`/`AMS1117-3.3`/`LM2596T-ADJ` regulators; cycle-timed 16 MHz ATmega328P Uno R3 co-simulation; `.pxc` JSON v1 save/load.

---

## 3. Recent Architectural Decisions

- **Context**: Component physical sizes, terminal pitches, breadboard hole footprints, motor shafts, and rendered sprites previously relied on uniform `size_scale` multiplication (`world_*_scaled`, `set_component_scale`), causing small/large variants to share identical dimensions, BJTs/MOSFETs to use triangular 3x3 pads, small motors to occupy 3 holes, oversized sprites to clip, and impossible placements (shorted strips, occupied holes, solid body intersections) to go unchecked.
- **Decision**: Introduced `PhysicalDimensionsMm`, `ShaftDimensionsMm`, `GridBoundsF`, and `ResolvedFootprint` in `src/core/geometry.rs`, resolved per-variant and fixed parts in `src/core/variants.rs::resolve_component_footprint`, enforced breadboard/strip/3D-elevation checks + snapping via `validate_component_placement` and `try_*` mutators in `src/core/topology.rs`, and replaced uniform sprite scaling in `src/render/sprites.rs` with metric isometric bounds projection (`2.54 mm = 1.0 grid`).
- **Engineering Basis / Tradeoffs**: `2.54 mm` (`0.1"`) grid quanta align directly with breadboard tie-point spacing; non-exact metric lead pitches (e.g., `2.29mm` TO-126, `5.0mm` radial caps, `7.5mm` film caps, `5.44mm` TO-247) snap to the nearest `2.54mm` hole step (`2.54`/`5.08`/`7.62mm`) while preserving true millimeter body dimensions in `dimensions_mm`. Preserved all existing `def_id`s, variant indices, `.pxc` compatibility, and electrical/thermal solver equations untouched.
- **Affected Files**: `src/core/{geometry,catalog,variants,topology,netlist}.rs`, `src/sim/optics.rs`, `src/render/{sprites,workspace_view}.rs`, `src/ui/{inspector_panel,library_panel}.rs`, `src/main.rs`, `tests/footprint_validation_tests.rs`.

---

## 4. Known Limitations & Outstanding Issues

1. **Outdated `README.md`**: Existing `README.md` still reflects an older pre-thermal/pre-regulator/pre-Uno/pre-variants feature set.
2. **Container Preview Scope**: `package.json` + `server.mjs` satisfy AI Studio's port-3000 preview server with an informational launcher page; PixelCircuit's interactive SDL2 simulator still runs only as a native Rust desktop binary (`cargo run --bin pixelcircuit`).
3. **Preview-Only / Simplified Items**:
   - `mcu_8pin` is `SimSupportLevel::Unsupported` (`PreviewOnly`); `Thermistor` and `ServoActuator` exist in `TransducerKind` without catalog definitions yet.
   - `AcVoltageSource` RMS/steady-state behavior and behavioral `OpAmp`/`Timer555`/`DigitalGate`/`DcMotor`/`LM2596` trade dynamic sub-cycle switching effects for real-time speed; AVR `SPI`/`TWI` registers are unimplemented.
4. **Remaining Footprint Nuances**:
   - Non-2.54mm lead pitches snap terminals to `2.54mm` multiples (`2.29->2.54mm`, `3.5->5.08mm`, `5.44->5.08mm`, `7.5->7.62mm`) for breadboard grid insertion; arbitrary sub-grid lead bending or off-grid PCB CAD pads are not modeled.
   - Rotations remain `90°`-orthogonal (`Rotation::ALL`); 3D collision uses axis-aligned XY bounding boxes (`GridBoundsF`) plus `Z` clearance (`lead_clearance_mm` .. `+ body_height_mm`), not swept diagonal polygons or shaft-exclusion zones.
   - `breadboard_830`/`1660`/`2390`/`3220` split power rails and multi-bank boards assume whole-breadboard `2.54mm` grid spacing; `POT-16MM`/`POT-2W-WW` solder lugs snap inline onto `2.54mm` breadboard grid rows.
5. **File Size Debt**: `src/main.rs` is ~3,969 lines (handling SDL2 events, canvas routing, and overlays).

---

## 5. Next Logical Development Task

- Initialize/connect GitHub remote when ready, visually inspect the metric component sprites, red collision outlines, and inspector physical cards in a graphical SDL2 window, and await next user update instructions.

---

## 6. Session Update Template (Copy/Edit After Each Session)

```markdown
- **Last Updated**: YYYY-MM-DD (Account / Session note)
- **Active / Claimed Work**: [None | Module/Files claimed]
- **Changes Verified**: `cargo test --all-targets` (X/X passed), `cargo build --bin pixelcircuit`
- **Significant Decisions**: Context -> Choice -> Affected files
- **New Limitations / Next Task**: ...
```
