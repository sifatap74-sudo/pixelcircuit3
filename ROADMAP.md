# PixelCircuit — Development Roadmap

> Audited directly against `src/` and all 19 test suites in `tests/` (95 total tests: 89 integration + 6 unit). Note: `README.md` is stale and does not reflect several completed milestones below.

---

## Completed Milestones (Verified in Source & Tests)

### Foundation: Workspace, Topology, Persistence & Diagnostics
- **Interactive Isometric Circuit Canvas & Breadboards** (`src/render/`, `src/core/breadboard.rs`, `tests/breadboard_tests.rs`, `tests/geometry_tests.rs`):
  - Pan/zoom isometric camera, 400-pt & 830-pt breadboards with 5-hole terminal strips, center trench isolation, and continuous/split power rails.
  - Multi-select, marquee box selection, drag-move, 90° rotation, lock/unlock, component `size_scale`, undo/redo (`CommandHistory`), copy/paste/duplicate.
- **Wire Routing & Netlist Compiler** (`src/core/topology.rs`, `src/core/netlist.rs`, `tests/connectivity_tests.rs`):
  - Multi-segment wire routing with 7 insulation colors, automatic breadboard hole lead insertion, auto-splitting wires at junctions, and degree-2 wire healing on delete.
- **Datasheet & Plain-Language Explanation System** (`src/core/datasheet.rs`, `src/core/explanations.rs`, `src/ui/explanation_window.rs`, `tests/fidelity_foundation_tests.rs`):
  - Structured part datasheets distinguishing `ModelFidelity`, `ThermalRatings` (`ThermalProvenance`), tolerances, assumptions, limitations, and failure modes.
  - Engineering-unit inspector parser (`4.7k`, `220uF`, `500mA`, etc.) and "Explain This Circuit" modal.
- **Versioned `.pxc` Persistence** (`src/core/persistence.rs`, `tests/persistence_tests.rs`):
  - Project save/load (`format: "pixelcircuit-project"`, `version: 1`) preserving breadboards, components, thermal/damage state, wires, junctions, `ambient_temp_c`, and Uno `mcu_programs`.

### Electrical, Thermal & Power Simulation Engine
- **Linear & Nonlinear DC MNA Solver** (`src/sim/linear.rs`, `src/sim/dc.rs`, `tests/dc_solver_tests.rs`, `tests/refinements_tests.rs`, `tests/upgrade_tests.rs`):
  - Gaussian elimination with partial pivoting, Newton-Raphson + `pnjlim` damping for Diodes, Schottky, Zeners, LEDs, NPN/PNP BJTs, and N-MOSFETs, plus CV/CC Lab Bench Power Supply foldback.
  - Built-in Voltmeter, Ammeter, Oscilloscope Probe, and draggable Floating Multimeter (`V DC`, `V AC`, `A`, and power-off `Ohm` measurement).
- **Automatic Multi-Island Ground Reference** (`src/core/netlist.rs`, `tests/auto_ground_tests.rs`):
  - Connected circuit island detection (`CircuitIsland`) with automatic per-island mathematical `0 V` reference selection (`GroundRef` priority -> PSU COM -> source negative -> deterministic fallback) without creating false physical shorts.
- **Reactive Transient & Cold-ESR Capacitors** (`src/sim/transient.rs`, `src/core/datasheet.rs`, `tests/capacitor_esr_tests.rs`):
  - Backward Euler Capacitor (`C` + temperature-dependent ESR calibrated to Panasonic `EEU-FR1E101`) and Inductor (`L` + winding resistance) models feeding live oscilloscope waveforms (`src/sim/probes.rs`).
- **Coupled Lumped Thermal RC & Component Damage** (`src/sim/transient.rs`, `src/core/datasheet.rs`, `tests/thermal_simulation_tests.rs`):
  - Exact zero-order-hold RC thermal ODE (`C_th * dT/dt = P - (T - T_amb)/R_th`), ambient power derating, resistor TCR, semiconductor $V_f$ tempco, cumulative damage/open-circuit burnout, and repair actions.
- **Linear & Switching Voltage Regulators**:
  - Linear regulators (`reg_7805`, `reg_lm317`, `reg_ams1117_33`) with dropout, $I_q$/$I_{adj}$, current limiting, thermal shutdown hysteresis, and output-capacitor ESR stability checks (`tests/linear_regulator_tests.rs`).
  - TI `LM2596T-ADJ` (`reg_lm2596_adj`) averaged CCM/DCM buck converter modeling 150 kHz switching, external inductor/diode/capacitor/feedback network detection, ON/OFF pin, current limit, thermal shutdown, efficiency, and estimated output ripple (`tests/buck_lm2596_tests.rs`).
- **Brushed DC Motor Behavioral Model** (`src/core/catalog.rs`, `src/sim/dc.rs`, `tests/dc_motor_tests.rs`):
  - Armature resistance + speed-proportional back-EMF + thermal winding heating and animated shaft rotation.

- **Component Variant Library & Expanded Breadboards** (`src/core/variants.rs`, `src/core/breadboard.rs`, `tests/variants_tests.rs`, `tests/breadboard_tests.rs`):
  - Package/value variants for resistors, LEDs, capacitors, inductors, diodes, BJTs, MOSFETs, switches, motors, transformers, and motion/optical sensors syncing real datasheet ratings, footprints, and persisted `variant_idx`.
  - 11 breadboard geometries (`170` to `3220` tie-points) with trench isolation and split/continuous power rails.
- **Procedural 3D-Shaded Hardware Sprites & Interactive Workbench Controls** (`src/render/sprites.rs`, `src/ui/controls.rs`, `src/main.rs`):
  - Physical cylinder/dome/toroid shaders across the catalog, rotating live potentiometer wiper shaft, floating terminal-first hover & tooltips, overlapping component picker menu, inspector continuous sliders, live momentary pushbutton, and mouse-wheel/arrow potentiometer adjustment.
- **Coupled Transformers, Optical Ray Field & Motion Sensors** (`src/sim/optics.rs`, `src/sim/dc.rs`, `src/sim/transient.rs`, `tests/optics_motion_transformer_tests.rs`):
  - Galvanically isolated step-down, 1:1 isolation, and step-up `Transformer` model with winding resistance, magnetizing saturation (`I_m`), DC collapse, and VA overload protection.
  - 2D ray-occluded illuminance coupling from LEDs to `ldr_sensor` and differential physics for `motion_optical` (`FC-51`) vs `motion_pir` (`HC-SR501`).

- **Component Variant Library & Expanded Breadboards** (`src/core/variants.rs`, `src/core/breadboard.rs`, `tests/variants_tests.rs`, `tests/breadboard_tests.rs`):
  - Package/value variants for resistors, LEDs, capacitors, inductors, diodes, BJTs, MOSFETs, switches, motors, transformers, and motion/optical sensors syncing real datasheet ratings, footprints, and persisted `variant_idx`.
  - 11 breadboard geometries (`170` to `3220` tie-points) with trench isolation and split/continuous power rails.
- **Procedural 3D-Shaded Hardware Sprites & Interactive Workbench Controls** (`src/render/sprites.rs`, `src/ui/controls.rs`, `src/main.rs`):
  - Physical cylinder/dome/toroid shaders across the catalog, rotating live potentiometer wiper shaft, floating terminal-first hover & tooltips, overlapping component picker menu, inspector continuous sliders, live momentary pushbutton, and mouse-wheel/arrow potentiometer adjustment.
- **Coupled Transformers, Optical Ray Field & Motion Sensors** (`src/sim/optics.rs`, `src/sim/dc.rs`, `src/sim/transient.rs`, `tests/optics_motion_transformer_tests.rs`):
  - Galvanically isolated step-down, 1:1 isolation, and step-up `Transformer` model with winding resistance, magnetizing saturation (`I_m`), DC collapse, and VA overload protection.
  - 2D ray-occluded illuminance coupling from LEDs to `ldr_sensor` and differential physics for `motion_optical` (`FC-51`) vs `motion_pir` (`HC-SR501`).

### Real Arduino Uno R3 & ATmega328P Co-Simulation
- **ATmega328P Hardware Emulator** (`src/sim/avr/`, `tests/avr_atmega328p_tests.rs`):
  - 16 MHz AVR instruction execution engine (32 KB Flash, 2 KB SRAM, 1 KB EEPROM), Timer0/1/2 PWM, 10-bit ADC, USART0 RX/TX serial, INT0/1 & PCINT interrupts, Intel HEX & ELF32 loaders, built-in `AvrAsm`, and 4 runnable example sketches.
- **Electrical Uno R3 Power Architecture & Co-Simulation** (`src/sim/dc.rs`, `src/sim/avr/mod.rs`, `tests/uno_r3_cosim_tests.rs`):
  - Enforces real power paths (`usb_5v_source` via `Pin 29` `FDN340P` + 500 mA polyfuse, external `+5V` `Pin 19`, or `VIN` `Pin 22` -> `NCP1117ST50T3G` + `LP2985-33DBVR` `3.3V` + `U5A` auto-switchover at 6.6 V, requiring GND return and enforcing `2.7 V` BOD reset).
- **Integrated Multi-Line Uno Sketch Editor & External Toolchain Bridge** (`src/app/sketch_editor.rs`, `src/sim/mcu_toolchain.rs`, `src/ui/bottom_panel.rs`):
  - Multi-line cursor/selection/clipboard/undo C/C++ sketch editor, HEX path loader, serial monitor, and non-blocking `arduino-cli` / `avr-gcc` compilation hook.

---

## 2. In Progress / Partial Coverage (Implemented as Simplified or Incomplete)

These items exist partially in the codebase today (`SimSupportLevel::Simplified` / `Unsupported` or pending UI/ecosystem polish):

| Area | Current State in Code | Remaining Gap |
|---|---|---|
| **8-Pin Microcontroller (`mcu_8pin`)** | Catalog footprint + DIP-8 pinout (`ModelFidelity::PreviewOnly`, `SimSupportLevel::Unsupported`). | Wire into AVR core (e.g., ATtiny85 subset or configurable AVR profile) instead of preview-only no-op. |
| **Transducer Enum Variants (`Thermistor`, `ServoActuator`)** | Declared in `TransducerKind` (`src/core/electrical.rs`), defaulting to `SimSupportLevel::Unsupported`. | No catalog parts, datasheet specs, sprites, or solver/thermal coupling yet. |
| **Simplified Behavioral Analog/Digital ICs** | `OpAmp`, `Timer555`, `DigitalGate`, `Transformer` (magnetizing inductance + saturation), `AcVoltageSource` work in DC/transient (`dc.rs`, `transient.rs`). | Upgrade `OpAmp` (slew rate / GBW), `Timer555` (RC threshold comparator flip-flop hysteresis & discharge pin), `DigitalGate` (CMOS transition thresholds & propagation delay), and full instantaneous time-varying `AcVoltageSource` sinusoidal transient stamping. |
| **Uno R3 AVR Peripherals & Cycle-Accurate PWM** | Registers defined for SPI/TWI (`peripherals.rs`), PWM currently cycle-averaged over UI `dt` steps (`last_duty`). | Implement SPI & TWI (`I2C`) hardware shift/bus transactions; optional sub-step PWM transient waveform accuracy for oscilloscope probing. |
| **TI LM2596 Switching Waveforms** | Averaged CCM/DCM buck converter (`buck_lm2596_tests.rs`). | Optional cycle-by-cycle switch-node transient mode for high-frequency ripple inspection on oscilloscope. |
| **Repository Documentation (`README.md`)** | Describes only pre-thermal/pre-regulator/pre-Uno feature set. | Sync `README.md` with current verified simulator features (only when requested or permitted). |

---

## 3. Planned / Proposed Future Improvements

*(Not yet implemented; proposed next phases preserving existing architecture.)*

1. **Complete Transducers & Generic 8-Pin MCU**:
   - Add NTC/PTC **Thermistor** (coupled to ambient/component thermal RC state) and **Servo Actuator** (1–2 ms PWM pulse-width decoding from Uno pins).
   - Enable `mcu_8pin` simulation backed by the existing AVR engine.
2. **Time-Domain AC Waveform Integration**:
   - Stamp instantaneous sinusoidal `AcVoltageSource` waveforms through `Transformer` in `TransientEngine` so AC rectifier + regulator circuits display live 50/60 Hz waveforms on the Oscilloscope.
   - Upgrade `Timer555` astable/monostable dynamic threshold latch and `OpAmp` dynamic bandwidth/clipping.
3. **Architecture & Maintainability Refactor**:
   - Split `src/main.rs` (~3,751 lines) into focused UI controller modules (keyboard shortcuts, mouse drag/wire handlers, menu actions, project file dialogs) while keeping `pixelcircuit` library tests intact.
4. **Quality & Sample Content**:
   - Ship curated starter `.pxc` example circuits (LED blinker with Uno R3, LM7805 linear PSU, LM2596 buck converter, BJT amplifier) with schema round-trip tests.
   - Add headless UI/render smoke tests (`sketch_editor` / layout / hit-map coverage) and check system AVR toolchain (`avr-gcc` / `arduino-cli`) behavior in CI.
5. **Optional Platform Expansion (Unverified / Exploratory)**:
   - Optional Web/WASM frontend bridge or built-in C-subset/AVR assembler UI mode so custom Uno code can compile even when external `avr-gcc` / `arduino-cli` is absent.
