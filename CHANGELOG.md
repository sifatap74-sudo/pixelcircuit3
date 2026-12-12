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

## [Unreleased / Current Verified Baseline — v0.1.0]

### Project Documentation
- Established shared AI collaboration & architectural documentation in root: `AGENTS.md`, `ARCHITECTURE.md`, `ROADMAP.md`, `CURRENT_STATE.md`, and `CHANGELOG.md`.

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
