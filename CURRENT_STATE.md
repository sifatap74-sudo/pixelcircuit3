# PixelCircuit — Current Development State

> **Quick-update snapshot** for all Google Antigravity / AI Studio accounts. Keep synchronized with `TASK_HANDOFF.md` at the end of every development session.

- **Last Updated**: `2026-12-20` (Visual Improvement Only — Dark EDA Workbench Theme; **not yet compiled/tested in this unprivileged container**)
- **Crate Version**: `0.1.0` (`Cargo.toml`)
- **Last Verified Toolchain**: `rustc 1.100.1 (20ddd0171 2026-11-25)` / `cargo 1.100.1 (3acc79c0c 2026-11-05)` with `sdl2 2.26.5` & `SDL2_ttf 2.20.1` (`pkg-config`) — *last verified on Update 4; currently inaccessible to `appuser` in this container*
- **Version Control Status**: **No `.git` repository or GitHub `origin` remote is configured in `/app/applet`** (verified directly; unsynchronized local workspace).
- **Active / Claimed Work**: *None currently claimed (presentation-only visual overhaul applied to `src/ui/*` and `src/render/*`; needs `cargo test` / `cargo build` and live SDL2 visual verification on a Rust/SDL2 host).*

---

## 1. Verified Build & Test Baseline

> **Note (2026-12-20):** After the presentation-only visual edits in `src/ui/*` and `src/render/{workspace_view,sprites}.rs`, `cargo test --all-targets` and `cargo build --bin pixelcircuit` **could not be re-run** in this container because `/root/.cargo/bin` returned `Permission denied` and `/usr/include/SDL2` was absent for `appuser`. The numbers below reflect the **prior** verified Update 4 baseline:

- **Prior Test Suite (`cargo test --all-targets`, Update 4 baseline)**: **111 / 111 passing** (`0` failed, `0` ignored)
  - `src/main.rs`: 9 unit tests (UI / sketch editor / motor & potentiometer sprite mapping / potentiometer keyboard & mouse slider adjustment)
  - `tests/` (22 integration test suites, 102 integration tests):
    - `auto_ground_tests.rs` (3), `avr_atmega328p_tests.rs` (5), `breadboard_tests.rs` (4), `buck_lm2596_tests.rs` (4), `capacitor_esr_tests.rs` (7), `connectivity_tests.rs` (2), `dc_motor_tests.rs` (2), `dc_solver_tests.rs` (6), `fidelity_foundation_tests.rs` (5), `footprint_validation_tests.rs` (5), `geometry_tests.rs` (2), `linear_regulator_tests.rs` (5), `next_version_tests.rs` (5), `optics_motion_transformer_tests.rs` (3), `persistence_tests.rs` (6), `potentiometer_tests.rs` (3), `refinements_tests.rs` (3), `thermal_simulation_tests.rs` (7), `transistor_mosfet_tests.rs` (5), `uno_r3_cosim_tests.rs` (10), `upgrade_tests.rs` (8), `variants_tests.rs` (2)
- **Prior Binary Build (`cargo build --bin pixelcircuit`, Update 4 baseline)**: **0 compiler warnings** (not re-verified after 2026-12-20 visual edits).
- **Unverified Runtime Checks**:
  - **2026-12-20 Visual Overhaul Compilation & Live SDL2 Rendering**: Must be built and visually checked via `cargo test --all-targets && cargo build --bin pixelcircuit && cargo run --bin pixelcircuit` in an environment with Rust/Cargo, SDL2/SDL2_ttf dev libraries, and a display.
  - **External AVR Compilation (`arduino-cli` / `avr-gcc`)**: External `.ino`/`.cpp` invocation in `src/sim/mcu_toolchain.rs` remains **Unverified** unless `arduino-cli` / `avr-gcc` is installed on `PATH` (HEX/ELF loading and `AvrAsm` tests are verified).

---

## 2. Currently Working Features

- **Native SDL2 Electronics Workbench**: Dockable Library (`58` catalog defs: `57` `BUILTIN_DEFS` + `BENCH_POWER_SUPPLY_DEF`), collapsible categories, variant selector, scrollable thumb, continuous parameter sliders (`src/ui/controls.rs`), Physical `mm`/hole/pitch & Pinout diagnostics, live `TransistorTelemetry` operating region/bias/fault cards, Bottom Panel (`Measurements`, `Oscilloscope`, `Arduino / MCU`, `Console`), Bench PSU dock, Floating DMM (`V DC`/`V AC`/`A`/`Ohm` with overrange/auto-unit display), and "Explain This Circuit" modal.
- **Datasheet-Accurate BJT & MOSFET Families (`src/core/variants.rs`, `src/sim/{dc,transient}.rs`, `src/render/sprites.rs`)**:
  - `bjt_npn` (`9` variants: `PN2222A`, `BD139`, `TIP31C`, `BC547B`, `BC548B`, `2N3904`, `2N2222A (TO-18)`, `TIP120` Darlington, `MMBT2222A` SOT-23) and `bjt_pnp` (`7` variants: `2N3906`, `BD140`, `TIP32C`, `BC557B`, `BC558B`, `2N2907A (TO-18)`, `TIP125` Darlington). Models $I_C$- & $T_j$-dependent $h_{FE}$, Early $V_{AF}$, temperature-shifted $V_{BE}$, true 2-junction Darlington with `8.12 kOhm` bleeder, and $V_{EB}/V_{CB}/V_{CE}/I_C$ breakdown/overload fault detection.
  - `mosfet_n` (`6` variants: `IRLZ44N`, `2N7000`, `IRFP260N`, `BS170`, `IRFZ44N`, `2N7002` SOT-23) and `mosfet_p` (`2` variants: `BS250`, `IRF9540N`). Models true N-ch/P-ch polarity (`pol = +/-1`), calibrated $R_{DS(on)}(T) @ V_{GS(test)}$, subthreshold/triode/saturation transition, directional body diode (`S->D` / `D->S`), transient $C_{iss}$ gate charging, and $|V_{GS}| > V_{GS(\max)}$ oxide breakdown damage.
  - Package-specific pinouts (`PIN_BJT_EBC`, `PIN_BJT_CBE`, `PIN_BJT_ECB`, `PIN_BJT_BCE`, `PIN_BJT_SOT23`, `PIN_MOS_GDS`, `PIN_MOS_SGD`, `PIN_MOS_DGS`, `PIN_MOS_SDG`, `PIN_MOS_SOT23`) and distinct 3D sprites for `To92` (extruded D-profile), `To18` (metal can + emitter tab), `To126` (slab + thermal backplate), `To220`/`To247` (tab + bore + family color stripes), and `Sot23` (SMD pads + pin-1 dot).
- **Metric Physical Dimensions & Breadboard Validation (`src/core/{geometry,variants,topology}.rs`, `src/render/{sprites,workspace_view}.rs`)**:
  - `PhysicalDimensionsMm` + `ShaftDimensionsMm` + `ResolvedFootprint` decouple physical housing envelopes (`2.54 mm = 1.0 grid`), terminal hole positions, breadboard occupancy (`hole_count()`), and motor shafts across all variant tables and fixed-package parts.
  - Placement snapping (`snap_placement_origin`), breadboard invalid-hole/occupied-hole/strip-isolation checks, 3D elevation-aware body overlap blocking (`lead_clearance_mm`), ghost placement feedback, and live red drag conflict outlines across canvas moves, rotations, and resizes.
  - Sprite rendering (`src/render/sprites.rs`) uses per-part dynamic isometric canvases (`allocate_iso_canvas_for_bounds`) driven directly by metric `ResolvedFootprint` dimensions rather than uniform distortion scaling.
- **Interactive Simulation & Navigation**: Floating terminal-first hover priority + hover tooltips, overlapping component selector popup, live momentary pushbutton hold/release, live potentiometer mouse-wheel & arrow-key wiper tuning, and instant re-solve on running parameter/switch edits.
- **Breadboards & Wiring**: 11 breadboard geometries (`170` to `3220` points), auto-insertion of component pins into holes, 7-color wire routing with junction auto-splitting and degree-2 healing, undo/redo, copy/paste, lock, size scaling.
- **Physics, Optics, Transformers & Thermal Engine**: MNA + Newton-Raphson + `pnjlim`; Backward Euler `C` (Panasonic cold ESR) and `L`; automatic per-island mathematical ground datum; coupled step-up/step-down/isolation `Transformer` with `I_m` magnetizing state & `VA` rating; 2D ray-occluded `optics.rs` LED->LDR field + `motion_optical`/`motion_pir` physics; lumped thermal RC ODE + burnout damage/repair; behavioral DC motor; `LM7805CT`/`LM317T`/`AMS1117-3.3`/`LM2596T-ADJ` regulators; cycle-timed 16 MHz ATmega328P Uno R3 co-simulation; `.pxc` JSON v1 save/load.

---

## 3. Recent Architectural Decisions

- **Context**: Previously, `bjt_npn`, `bjt_pnp`, and `mosfet_n` shared generic Ebers-Moll/quadratic models with fixed $\beta$, fixed `E-B-C` / `G-D-S` pinouts, no `mosfet_p` family, undifferentiated TO-220/TO-92 sprites, no Darlington dual-$V_{BE}$/bleeder behavior, and no gate-oxide or reverse-emitter breakdown limits.
- **Decision**: Added `SemiconductorPackage`, `BjtVariantProfile`, `MosfetVariantProfile`, and variant-specific `pin_map` tables in `src/core/variants.rs`; added `mosfet_p` to `src/core/catalog.rs`; upgraded `src/sim/dc.rs` and `src/sim/transient.rs` with $I_C$/$T_j$-dependent $h_{FE}$, Early $V_{AF}$, 2-junction Darlington + `8.12 kOhm` shunt, N/P-ch MOSFET polarity + calibrated $R_{DS(on)}(T)$ + body diodes + transient $C_{iss}$ gate stamp + `TransistorTelemetry` breakdown reporting; and added package-distinct sprites (`src/render/sprites.rs`) and live bias/fault/pinout telemetry (`src/ui/inspector_panel.rs`).
- **Datasheet / Engineering Basis / Tradeoffs**: Electrical ratings, pinouts, $V_{GS(th)}$, $R_{DS(on)}@V_{GS(test)}$, $C_{iss}$, $R_{\theta JA}$, and $T_{j(\max)}$ align with ON Semi/Infineon/STMicroelectronics datasheets (`BC547B`, `2N2222A`, `2N3904/6`, `BD139/140`, `TIP31C/32C`, `TIP120/125`, `IRLZ44N`, `IRFZ44N`, `2N7000`, `BS170`, `IRFP260N`, `BS250`, `IRF9540N`, `MMBT2222A`, `2N7002`). Preserved existing variant indices (`0..=2` on `bjt_npn`, `bjt_pnp`, `mosfet_n`) and `.pxc` compatibility. Tradeoffs: `TO-18` and `SOT-23` map onto `3x2` `2.54mm` breakout footprints for breadboard insertion, thermal RC uses free-air $R_{\theta JA}$ (no selectable external heatsink UI yet), and MOSFET gate dynamics model lumped $C_{iss}$ without separate $C_{rss}$ Miller plateau / $C_{oss}$ capacitances.
- **Affected Files**: `src/core/{variants,catalog,topology,electrical,explanations}.rs`, `src/sim/{dc,transient}.rs`, `src/render/{sprites,workspace_view}.rs`, `src/ui/inspector_panel.rs`, `tests/transistor_mosfet_tests.rs`.

---

## 4. Known Limitations & Outstanding Issues

1. **Outdated `README.md`**: Existing `README.md` still reflects an older pre-thermal/pre-regulator/pre-Uno/pre-variants feature set.
2. **Container Preview Scope**: `package.json` + `server.mjs` satisfy AI Studio's port-3000 preview server with an informational launcher page; PixelCircuit's interactive SDL2 simulator still runs only as a native Rust desktop binary (`cargo run --bin pixelcircuit`).
3. **Preview-Only / Simplified Items**:
   - `mcu_8pin` is `SimSupportLevel::Unsupported` (`PreviewOnly`); `Thermistor` and `ServoActuator` exist in `TransducerKind` without catalog definitions yet.
   - `AcVoltageSource` RMS/steady-state behavior and behavioral `OpAmp`/`Timer555`/`DigitalGate`/`DcMotor`/`LM2596` trade dynamic sub-cycle switching effects for real-time speed; AVR `SPI`/`TWI` registers are unimplemented.
   - BJT/MOSFET thermal models assume free-air $R_{\theta JA}$ without a user-attachable heatsink UI, MOSFET switching models $C_{iss}$ without separate $C_{rss}/C_{oss}$ Miller capacitance, and `TO-18`/`SOT-23` adapt onto `3x2` `2.54mm` breadboard-compatible breakout grids.
4. **Remaining Footprint Nuances**:
   - Non-2.54mm lead pitches snap terminals to `2.54mm` multiples (`2.29->2.54mm`, `3.5->5.08mm`, `5.44->5.08mm`, `7.5->7.62mm`) for breadboard grid insertion; arbitrary sub-grid lead bending or off-grid PCB CAD pads are not modeled.
   - Rotations remain `90°`-orthogonal (`Rotation::ALL`); 3D collision uses axis-aligned XY bounding boxes (`GridBoundsF`) plus `Z` clearance (`lead_clearance_mm` .. `+ body_height_mm`), not swept diagonal polygons or shaft-exclusion zones.
   - `breadboard_830`/`1660`/`2390`/`3220` split power rails and multi-bank boards assume whole-breadboard `2.54mm` grid spacing; `POT-16MM`/`POT-2W-WW` solder lugs snap inline onto `2.54mm` breadboard grid rows.
5. **File Size Debt**: `src/main.rs` is ~3,969 lines (handling SDL2 events, canvas routing, and overlays).

---

## 5. Next Logical Development Task

- Initialize/connect GitHub remote (`git init` + `origin`) when ready, visually inspect the new `To92` D-shape, `To18` metal can, `To126`, `To220`/`To247` striped packages, `Sot23`, and Inspector transistor telemetry cards in a graphical SDL2 window, and await next user update instructions.

---

## 6. Session Update Template (Copy/Edit After Each Session)

```markdown
- **Last Updated**: YYYY-MM-DD (Account / Session note)
- **Active / Claimed Work**: [None | Module/Files claimed]
- **Changes Verified**: `cargo test --all-targets` (X/X passed), `cargo build --bin pixelcircuit`
- **Significant Decisions**: Context -> Choice -> Affected files
- **New Limitations / Next Task**: ...
```
