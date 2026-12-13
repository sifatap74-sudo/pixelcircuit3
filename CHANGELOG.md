# PixelCircuit — Changelog

> **Baseline Integrity Notice:** No `.git` history exists in `/app/applet`. Dates, version bumps, and historical commits have **not** been fabricated. Entries below reflect only milestones directly verified in the current `0.1.0` source tree (`src/`) and test suites (`tests/`).

---

## Format for Future Entries

Record every substantive change under `[Unreleased]` (or a new version heading when `Cargo.toml` is bumped) using this structure:

```markdown
## [Unreleased] — YYYY-MM-DD (<Author/Account or Subsystem>)

### Added / Changed / Fixed / Docs
- Concise summary of user-visible or architectural change (`affected/module.rs`, `tests/relevant_tests.rs`).

### Verification
- `cargo test --all-targets`: X/X passing; `cargo build --bin pixelcircuit`: pass/warnings.
```

---

## [Unreleased] — Realism, Component Library, Variants & UI Interaction Overhaul

### Added / Changed
- **Component Variants & Breadboard Expansion (`src/core/variants.rs`, `src/core/breadboard.rs`, `src/core/catalog.rs`, `tests/variants_tests.rs`, `tests/breadboard_tests.rs`)**:
  - Added datasheet-backed part variants across resistors, LEDs, capacitors, inductors, diodes, BJTs, MOSFETs, switches, motors, transformers, and optical/motion sensors with persisted `variant_idx` compatibility (`src/core/persistence.rs`).
  - Expanded breadboard catalog to 11 geometries (`170` to `3220` points).
- **Coupled Transformers, Optical Field & Motion Sensors (`src/sim/optics.rs`, `src/sim/dc.rs`, `src/sim/transient.rs`, `tests/optics_motion_transformer_tests.rs`)**:
  - Added galvanic-isolated step-down, 1:1 isolation, and step-up `Transformer` support with turns ratio `Np:Ns`, magnetizing inductance state `I_m`, DC collapse, winding resistance, and `VA` ratings.
  - Added 2D ray-occluded optical coupling from energized LEDs to `ldr_sensor` and distinct `motion_optical` (`FC-51`) vs `motion_pir` (`HC-SR501`) models.
- **Interactive UI Controls, Live Editing & Floating DMM (`src/ui/controls.rs`, `src/ui/inspector_panel.rs`, `src/ui/library_panel.rs`, `src/ui/multimeter_window.rs`, `src/render/workspace_view.rs`, `src/main.rs`)**:
  - Added inspector variant picker and live parameter sliders, floating terminal-first hover priority + tooltips, overlapping component selection menu, live momentary pushbutton press/release, mouse-wheel/arrow potentiometer adjustment, immediate live param/switch updates, and improved DMM overrange/unit formatting.
- **Procedural 3D-Shaded Hardware Sprites & Warning Cleanup (`src/render/sprites.rs`, `src/app/state.rs`, `src/app/commands.rs`, `src/render/text_cache.rs`, `src/ui/hit_map.rs`)**:
  - Redesigned catalog sprites using cylindrical/dome/toroidal procedural shading, package-accurate footprints, and live rotating potentiometer shaft; removed remaining `dead_code` warnings across the workspace.

### Verification
- `cargo test --all-targets`: **95/95 passing** (`89` integration tests across `19` files + `6` unit tests in `src/main.rs`); `cargo build --bin pixelcircuit`: clean build with `0` compiler warnings (`rustc 1.100.1`). Note: live graphical SDL2 window rendering was not interactively launched in this headless container.

---

## [Unreleased / Current Verified Baseline — v0.1.0]

### Project Documentation
- Established shared AI collaboration & architectural documentation in root: `AGENTS.md`, `ARCHITECTURE.md`, `ROADMAP.md`, `CURRENT_STATE.md`, and `CHANGELOG.md`.
- Integrated GitHub source-of-truth checkpointing, usage-limit handoff, and continuation-prompt workflow into `AGENTS.md`, and created `TASK_HANDOFF.md`.

### Core & UI Capabilities (Verified in Source & Tests)
- **Native SDL2 Electronics Laboratory (`src/main.rs`, `src/app/`, `src/render/`, `src/ui/`)**:
  - Dockable isometric workbench, 47-part searchable component library (`46` `BUILTIN_DEFS` + `BENCH_POWER_SUPPLY_DEF`), engineering-unit parameter editor, pinout & datasheet diagnostics, Bench PSU dock, floating multimeter (`V DC`/`V AC`/`A`/`Ohm`), live Oscilloscope, and plain-language circuit explainer (`src/core/explanations.rs`).
  - Interactive 400-pt & 830-pt breadboards (`src/core/breadboard.rs`, `tests/breadboard_tests.rs`), 7-color wire routing with junction auto-splitting & degree-2 healing (`tests/connectivity_tests.rs`), undo/redo (`src/app/commands.rs`), and `.pxc` JSON v1 save/load (`src/core/persistence.rs`, `tests/persistence_tests.rs`).

### Simulation Engine Milestones (Verified in `src/sim/` & `tests/`)
- **Linear & Nonlinear MNA Solver (`src/sim/linear.rs`, `src/sim/dc.rs`, `tests/dc_solver_tests.rs`, `tests/refinements_tests.rs`, `tests/upgrade_tests.rs`)**:
  - Dense Gaussian elimination with partial pivoting, Newton-Raphson + `pnjlim` diode/Zener/LED/BJT/MOSFET modeling, CV/CC bench supply foldback, and equivalent resistance measurement.
- **Datasheet Provenance & Fidelity Framework (`src/core/datasheet.rs`, `tests/fidelity_foundation_tests.rs`)**:
  - Structured operating/absolute limits, tolerances, `ModelFidelity`, `ThermalRatings`, and `SimSupportLevel` classification.
- **Automatic Per-Island Ground Reference (`src/core/netlist.rs`, `tests/auto_ground_tests.rs`)**:
  - Disconnected island analysis (`CircuitIsland`) with automatic mathematical 0 V datum selection per floating island and floating diagnostics.
- **Reactive Transient & Cold-ESR Capacitors (`src/sim/transient.rs`, `tests/capacitor_esr_tests.rs`)**:
  - Backward Euler Capacitor/Inductor companions and low-temperature ESR curve calibrated to Panasonic `EEU-FR1E101`.
- **Coupled Lumped Thermal RC & Component Burnout (`src/sim/transient.rs`, `tests/thermal_simulation_tests.rs`)**:
  - Exact ZOH thermal RC integration, ambient derating, resistor TCR, semiconductor $V_f$ tempco, and cumulative overload damage/repair.
- **Linear & Switching Voltage Regulators (`src/sim/dc.rs`, `src/sim/transient.rs`)**:
  - TI `LM7805CT`, TI `LM317T`, `AMS1117-3.3` linear regulator telemetry & stability checks (`tests/linear_regulator_tests.rs`).
  - TI `LM2596T-ADJ` averaged CCM/DCM buck converter modeling 150 kHz switching, external LC/Schottky/FB-divider stage detection, thermal shutdown, and current limiting (`tests/buck_lm2596_tests.rs`).
- **Brushed DC Motor Behavioral Model (`src/sim/dc.rs`, `tests/dc_motor_tests.rs`)**:
  - Armature resistance + speed-proportional back-EMF + thermal winding heating and shaft animation.
- **Arduino Uno R3 & ATmega328P Co-Simulation (`src/sim/avr/`, `src/sim/mcu_toolchain.rs`, `src/app/sketch_editor.rs`, `tests/avr_atmega328p_tests.rs`, `tests/uno_r3_cosim_tests.rs`)**:
  - Cycle-timed 16 MHz ATmega328P VM (Timers 0/1/2 PWM, 10-bit ADC, USART0, INT/PCINT, ELF32/Intel HEX loaders, 4 built-in examples), optional external `arduino-cli`/`avr-gcc` compilation hook, enforced Uno R3 electrical power tree (`usb_5v_source` + polyfuse, `+5V`, `VIN` LDOs, `2.7 V` BOD), and editable multi-line sketch editor.
