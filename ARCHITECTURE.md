# PixelCircuit — System Architecture

> Audited directly against `Cargo.toml`, `src/`, `assets/`, and `tests/`. Build output (`target/`) and generated artifacts are excluded.

---

## 1. High-Level Overview & Execution Model

**PixelCircuit** (`pixelcircuit` v0.1.0, Rust `edition = "2021"`) is a **single-package native desktop application** built in Rust with SDL2 and `SDL2_ttf`.

### Frontend / Backend Communication Clarification
- There is **no separate web frontend** (no HTML/JS/React client, `package.json`, Node.js dev server, HTTP API, or WebSocket/IPC daemon).
- Instead, the project separates responsibilities at the Cargo crate boundary:
  - **Simulation & Core Library (`src/lib.rs`)**: Exposes `pub mod core` and `pub mod sim` as a headless, SDL2-free library crate (`pixelcircuit`) tested directly by all integration tests in `tests/`.
  - **Desktop UI & Renderer (`src/main.rs`, `src/app/`, `src/render/`, `src/ui/`)**: Linked directly in the same binary (`pixelcircuit`).
- **How UI communicates with the simulation engine**:
  - Communication is **in-process via direct synchronous Rust calls** on each frame of the SDL2 main loop (`src/main.rs`).
  - `AppState` (`src/app/state.rs`) owns `TopologyStore`, `ComponentCatalog`, `CompiledNetlist`, `SolverWorkspace`, and `TransientEngine`.
  - When `topology.topology_version()` changes, the UI recompiles the netlist (`compile_netlist`) and runs DC operating-point/transient updates directly against `sim`.
  - **Immediate-mode UI + Retained State**: Every rendered widget registers bounds and a `WidgetAction` into a per-frame `HitMap` (`src/ui/hit_map.rs`), which `src/main.rs` resolves on SDL2 mouse/keyboard events.
  - **Single Async Boundary**: Compiling Arduino C/C++ sketches (`src/sim/mcu_toolchain.rs::compile_uno_sketch`) runs on a background OS thread (`std::thread::spawn`) and reports `CompileOutcome` back to `AppState` via a `std::sync::mpsc::Receiver` so the SDL2 UI loop never freezes.

---

## 2. Tech Stack & Dependencies

- **Language**: Rust (2021 edition; currently verified on `rustc 1.100.1` / `cargo 1.100.1`).
- **Crate Dependencies (`Cargo.toml`)**:
  - `sdl2 = { version = "0.37", features = ["ttf"] }` (sole Cargo dependency; standard library `std` used elsewhere—custom JSON parser/serializer, dense linear solver, ELF/HEX loaders, etc.).
- **System Libraries Required**:
  - `libsdl2-dev`, `libsdl2-ttf-dev`, `pkg-config`, C/C++ build toolchain (`build-essential`).
- **Optional External Runtime Toolchain**:
  - `arduino-cli` (`arduino:avr` core) or `avr-gcc` + `avr-objcopy` + `avr-libc` on `PATH` for compiling new Arduino C/C++ sketches inside the Uno editor (built-in examples and `.hex`/`.elf` binary loading work with zero external tools).
- **Bundled Static Assets (`assets/fonts/`)**:
  - `JetBrainsMono-Regular.ttf`, `JetBrainsMono-Bold.ttf`
  - `LiberationSans-Regular.ttf`, `LiberationSans-Bold.ttf`

---

## 3. Repository & Module Structure

```text
/
├── Cargo.toml                  # Single crate ("pixelcircuit" v0.1.0), depends on sdl2 0.37 (ttf)
├── assets/fonts/               # Embedded/runtime TTF fonts for SDL2_ttf
├── src/
│   ├── lib.rs                  # Library crate root: `pub mod core; pub mod sim;`
│   ├── main.rs                 # Binary entry point (~3,969 lines): SDL2 window, event loop, hit dispatch, live controls, drop/transform validation, sim step
│   ├── core/                   # Headless circuit domain model & netlist compiler
│   │   ├── mod.rs
│   │   ├── coord.rs            # GridPos, Rotation (0/90/180/270 deg)
│   │   ├── geometry.rs         # PinId, PhysicalFootprint, PhysicalDimensionsMm, ShaftDimensionsMm, GridBoundsF, ResolvedFootprint (`2.54 mm` pitch)
│   │   ├── datasheet.rs        # Part specs, tolerances, thermal ratings, REF_REGULATORS / REF_MCUS / REF_CAPACITORS
│   │   ├── electrical.rs       # Categories (incl. `AcTransformers`), PinDomain, ParamUnit, engineering formatting/parsing, SimSupportLevel
│   │   ├── variants.rs         # Manufacturer-accurate variants (`SemiconductorPackage`, BJT/MOSFET profiles, pin maps) + `resolve_component_footprint`
│   │   ├── catalog.rs          # 57 BUILTIN_DEFS + BENCH_POWER_SUPPLY_DEF (58 total catalog defs, incl. `mosfet_p`)
│   │   ├── breadboard.rs       # 11 breadboard geometries (170 to 3220 tie-points) with trench isolation and continuous/split rails
│   │   ├── topology.rs         # TopologyStore, resolved footprints, placement/strip/3D validation, snapping, checked mutators, wires, mcu_programs
│   │   ├── netlist.rs          # Union-Find connectivity, CircuitIsland detection, auto GND datum, diagnostics
│   │   ├── persistence.rs      # Versioned JSON `.pxc` project save/load (hand-written parser/serializer, v1)
│   │   └── explanations.rs     # Plain-language circuit diagnosis & component explanation generator
│   ├── sim/                    # Headless electrical, optical, thermal & AVR simulation engine
│   │   ├── mod.rs
│   │   ├── linear.rs           # Dense Gaussian elimination with partial pivoting (`A*x = z`), SimError
│   │   ├── workspace.rs        # Reusable `SolverWorkspace` matrix/vector buffers
│   │   ├── optics.rs           # 2D ray-occluded illuminance field coupling energized LEDs to `Photoresistor` / `OpticalMotion` sensors
│   │   ├── dc.rs               # Nonlinear MNA + Newton-Raphson (`pnjlim`), variant-driven BJT/Darlington/N&P-MOSFET (`TransistorTelemetry`), CV/CC bench PSU, regulators, coupled `Transformer`, sensors, Uno power tree, Ω-meter
│   │   ├── transient.rs        # Backward Euler C/L companions, MOSFET `C_iss` gate charging, transformer magnetizing state, coupled thermal RC ODE, burnout damage, Uno co-sim stepping
│   │   ├── probes.rs           # Oscilloscope ring buffer & AC RMS window (`ProbeTelemetry`)
│   │   ├── mcu_toolchain.rs    # Probes `arduino-cli` / `avr-gcc` and compiles `.ino`/`.cpp` -> ELF/HEX `FirmwareImage`
│   │   └── avr/                # Real ATmega328P AVR emulator & Arduino Uno R3 runtime
│   │       ├── mod.rs          # `UnoR3Runtime`, `UnoPowerSource`, `UnoElectricalSnapshot`, 2.7 V BOD & rail feedback
│   │       ├── cpu.rs          # ATmega328P CPU (32 GPRs, 32 KB Flash, 2 KB SRAM, 1 KB EEPROM, IRQ dispatch)
│   │       ├── peripherals.rs  # Memory-mapped I/O (DDR/PORT/PIN, Timer0/1/2 PWM, 10-bit ADC, USART0, INT0/1, PCINT)
│   │       ├── loader.rs       # Intel HEX & ELF32 (`EM_AVR=83`) parsers + `AvrAsm` mini-assembler for tests/examples
│   │       └── examples.rs     # 4 built-in Uno sketches + preassembled ATmega328P binaries
│   ├── app/                    # Desktop application state & editing commands
│   │   ├── mod.rs
│   │   ├── state.rs            # `AppState`, `ToolMode`, `BottomTab`, `FloatingMultimeterState`, `OverlapSelectionMenu`, `ValueSliderDragState`, `WidgetId`
│   │   ├── commands.rs         # Undo/Redo (`CommandHistory`) & clipboard (`Selectable`)
│   │   └── sketch_editor.rs    # Multi-line Uno sketch editor buffer, selection, cursor, undo/redo, clipboard ops
│   ├── render/                 # Isometric SDL2 hardware rendering
│   │   ├── mod.rs
│   │   ├── iso.rs              # `IsoCamera` world<->screen projection, zoom & pan
│   │   ├── sprites.rs          # Procedural 3D-shaded hardware sprites (`TO-92` D-shape, `TO-18`, `TO-126`, `TO-220`/`TO-247`, `SOT-23`, etc.) sized by `ResolvedFootprint`
│   │   ├── text_cache.rs       # `FontBank` & glyph/texture cache over `sdl2::ttf`
│   │   └── workspace_view.rs   # Breadboard, component, wire, continuous outline, ghost/drag conflict feedback, LED glow, motor rotation, thermal overlay
│   └── ui/                     # Native desktop panels & floating windows
│       ├── mod.rs
│       ├── theme.rs            # Colors & layout constants (`TITLE_BAR_HEIGHT`, `TOOLBAR_HEIGHT`, etc.)
│       ├── layout.rs           # `WorkspaceLayout` dockable/resizable split-pane bounds
│       ├── hit_map.rs          # Immediate-mode `HitMap` & `WidgetAction` dispatch table
│       ├── controls.rs         # Interactive continuous parameter sliders & mapping helpers
│       ├── toolbar.rs          # Custom borderless title bar, dropdown menus (`File`/`Edit`/`View`/`Simulation`), toolbar
│       ├── library_panel.rs    # Searchable collapsible component catalog + scrollable thumb, variant selector & metric dimensions
│       ├── inspector_panel.rs  # Variant switcher, Physical `mm`/hole/pitch readout, live sliders, `TransistorTelemetry` & Pinout tab, Datasheet & thermal diagnostics
│       ├── bottom_panel.rs     # `Measurements`, `Oscilloscope`, `Arduino / MCU` (multi-line editor + serial), `Console`
│       ├── bench_psu_dock.rs   # Built-in Lab Bench Power Supply CV/CC controls
│       ├── multimeter_window.rs# Draggable floating DMM (`V DC`, `V AC`, `A`, `Ohm`) with Red/Black probe placement & overrange/auto-unit formatting
│       ├── explanation_window.rs# Plain-language "Explain This Circuit" modal
│       └── status_bar.rs       # Bottom status strip (FPS/zoom/sim status/mouse coordinates/hints)
└── tests/                      # 22 headless integration test suites (102 integration tests + 9 main unit tests = 111 total)
```

---

## 4. Core Data & Simulation Pipeline

### Step 1: Topology & Netlist Compilation (`src/core/topology.rs`, `src/core/netlist.rs`)
1. `TopologyStore` stores breadboards, components (each with `ComponentInstanceId`, `def_id`, `origin`, `rotation`, `size_scale`, `params`, `temp_c`, `damage`, `damaged`), wire segments, wire junctions, `ambient_temp_c`, and per-Uno `PersistedMcuProgram` (`sketch_source`, `firmware_hex`, `run_mode`).
2. `compile_netlist`:
   - Maps component terminals (`TerminalRef`) and breadboard holes (`BreadboardHoleRef`) into Union-Find equivalence classes (`ElectricalNet`, `NetId`).
   - Automatically inserts component pins positioned over breadboard holes into the matching tie-point strip or power rail.
   - Identifies **connected circuit islands** (`CircuitIsland`) using component edges (treating `BreadboardPlaceholder` / `GroundRef` / `OscilloscopeProbe` / `Voltmeter` appropriately and isolating transformer primary/secondary or disconnected subcircuits into independent islands).
   - **Automatic Ground Reference (per island)**: For each island, selects a mathematical `0 V` datum (`is_auto_ref = true`, `ground_net`) in priority order: explicit `GroundRef` -> `BenchPowerSupply` `(-)` terminal -> `DcVoltageSource` / `Battery` `(-)` -> deterministic node fallback. This is strictly a mathematical solver datum and creates **no** physical wire between islands.
   - Emits `NetDiagnostic` warnings (`FloatingTerminal`, `FloatingCircuitIsland`, `ShortCircuitRisk`, `UnsupportedModelForStage`, etc.).

### Step 2: MNA Formulation & Nonlinear Solve (`src/sim/dc.rs`, `src/sim/linear.rs`)
- Builds an $N \times N$ dense Modified Nodal Analysis system ($N = \text{non-reference nets} + \text{voltage-source/inductor branch currents}$) inside `SolverWorkspace`.
- Adds minimal shunt conductance (`G_MIN_SHUNT`) for numerical conditioning against singular nodes.
- **Newton-Raphson Loop**: Handles Shockley diodes, Zener reverse breakdown, Schottky diodes, LEDs (with temperature-shifted $V_f$ via `vf_tempco_v_per_c`), variant-parameterized NPN/PNP BJTs & Darlingtons ($I_C$/$T_j$-dependent $h_{FE}$, Early $V_{AF}$, `8.12 kOhm` bleeder), and N/P-channel MOSFETs ($R_{DS(on)}(T)@V_{GS(test)}$, body diodes, transient $C_{iss}$ gate stamp, oxide/junction breakdown telemetry), using `pnjlim` exponential step damping.
- **Outer Bench PSU Loop**: Re-solves with constant-current foldback when bench supply current exceeds `i_limit`.
- **Linear & Switching Regulators**:
  - `VoltageRegulator` (`reg_7805`, `reg_lm317`, `reg_ams1117_33`): models dropout headroom, quiescent/adjust pin current, foldback/current limit, thermal shutdown with hysteresis, and output-capacitor ESR stability region (`RegulatorTelemetry`).
  - `SwitchingRegulator` (`reg_lm2596_adj`): detects external buck stage topology (`L_ind`, freewheeling diode, `C_out`, feedback divider resistors) and solves an **averaged CCM/DCM behavioral buck model** (`150 kHz`, switch saturation, current limit, thermal shutdown, efficiency, and estimated $\Delta V_{pp}$ ripple).
- **Coupled Galvanic-Isolated Transformers & Optics/Motion Sensors**:
  - `Transformer` (`src/sim/dc.rs`, `src/sim/transient.rs`): supports step-down, 1:1 isolation, and step-up turns ratios (`Np:Ns`), primary magnetizing inductance `L_m` + core saturation/DC collapse (`I_m` state in `TransientEngine`), per-side winding resistance, and `VA` apparent-power thermal/overload rating.
  - **Optical Field & Sensor Models (`src/sim/optics.rs`)**: computes 2D ray-occluded illuminance (lux) from energized LEDs (`cd` intensity + viewing beam angle + inverse-square attenuation) onto `Photoresistor` (`ldr_sensor`, log-lux gamma resistance response) and `OpticalMotion` (`motion_optical`, FC-51 reflective IR sensor vs `motion_pir`, HC-SR501 passive IR pyroelectric sensor with distinct warm-up/power/trigger physics).
- **Equivalent Resistance Mode (`measure_equivalent_resistance`)**: Power-off ohmmeter measurement used by the floating Multimeter in `Ohm` mode.

### Step 3: Transient, Thermal & AVR Co-Simulation (`src/sim/transient.rs`, `src/sim/avr/`)
Each `TransientEngine::step(netlist, topology, dt_sec)` advances in time:
1. **Temperature-Dependent Parameters**:
   - Resistors apply linear TCR (`effective_resistance_at_temp`).
   - Capacitors adjust ESR below 20 °C using an exponential curve calibrated to Panasonic `EEU-FR1E101` datasheet limits (`effective_capacitor_esr_at_temp`).
2. **Backward Euler Reactive Companions**:
   - Capacitors stamped as conductance + history current source in series with ESR.
   - Inductors stamped with branch equation + winding resistance (`r_winding`).
3. **Arduino Uno R3 Co-Simulation**:
   - Enforces the actual Uno R3 power architecture before enabling the CPU (`UnoPowerSource`): requires closed GND return and valid supply via `usb_5v_source` (`Pin 29`, `FDN340P` + `500 mA` polyfuse), external `+5V` (`Pin 19`), or `VIN` (`Pin 22` -> `NCP1117ST50T3G` 5V LDO + `LP2985-33DBVR` 3.3V LDO, with comparator `U5A` auto-switchover at `VIN >= 6.6 V`). Enforces `2.7 V` BOD reset, overvoltage/reverse-polarity fault lockout, and runs a zero-cycle pre-solve bootstrap so initial GPIO outputs reflect setup immediately.
   - During valid operation, advances `Atmega328pCpu` at 16 MHz (`dt_sec * 16_000_000` cycles), tracks per-step PWM duty ratios on `OC0A/B`, `OC1A/B`, `OC2A/B`, refreshes `PINB/C/D` latches, samples 10-bit ADC channels (`A0..A5`), shifts `USART0` TX/RX serial bytes, and stamps GPIO Thevenin drivers (`~28 Ω` push-pull, `~35 kΩ` pull-up, `1 GΩ` Hi-Z) back into MNA.
4. **Lumped Thermal RC & Cumulative Damage**:
   - Computes per-component power dissipation and integrates `C_th * dT/dt = P - (T - T_amb) / R_th` via exact zero-order-hold exponential integration (`step_lumped_thermal_c`).
   - Evaluates ambient-derated ratings (`derated_max_power_watts`) and accumulates `damage` (open-circuit/failed state when `damaged = true`).
5. **Telemetry Capture**: Updates `ProbeTelemetry` oscilloscope waveforms and AC RMS readings (`src/sim/probes.rs`).

---

## 5. Catalog Fidelity & Support Matrix

Verified across `src/core/electrical.rs` (`SimSupportLevel`) and `src/core/catalog.rs` (57 `BUILTIN_DEFS` + `BENCH_POWER_SUPPLY_DEF` = 58 parts):

| `SimSupportLevel` | `ModelFidelity` Tiers Used | Catalog Parts |
|---|---|---|
| **Full** (`Supported (Validated)`) | `DatasheetBacked`, `BehavioralApproximation`, `Ideal` | `ground`, `battery_9v`, `dc_source`, `bench_power_supply`, `usb_5v_source`, `ac_source`, `reg_7805`, `reg_lm317`, `reg_ams1117_33`, `resistor`, `potentiometer`, `diode`, `diode_schottky`, `zener_diode`, `led_red`/`green`/`yellow`/`blue`, `bjt_npn`, `bjt_pnp`, `mosfet_n`, `mosfet_p`, `spst_switch`, `spdt_switch`, `pushbutton`, `dip_switch_4`, `voltmeter`, `ammeter`, `multimeter`, `oscilloscope_probe`, `arduino_uno_r3` |
| **Simplified** (`Simplified Model`) | `DatasheetBacked`, `BehavioralApproximation` | `capacitor`, `cap_electrolytic`, `cap_elec_low_esr`, `inductor`, `reg_lm2596_adj` (averaged CCM/DCM buck), `transformer`, `opamp`, `ic_555`, `gate_nand`, `gate_and`, `gate_not`, `ldr_sensor`, `motion_optical`, `motion_pir`, `dc_motor` |
| **Unsupported** (`Preview Only`) | `Ideal`, `PreviewOnly` | 11 breadboard geometries (`breadboard_170`..`breadboard_3220`), `mcu_8pin` (footprint/pinout only; not electrically stamped) |

---

## 6. Persistence Format (`src/core/persistence.rs`)

- **Format**: Custom hand-written UTF-8 JSON (`"format": "pixelcircuit-project"`, `"version": 1`).
- **Persisted State**: `ambient_temp_c`, `breadboards`, `components` (including `params`, `size_scale`, `temp_c`, `damage`, `damaged`), `wires`, `junctions`, and `mcu_programs` (`component_id`, `sketch_source`, `firmware_hex`, `run_mode`).
- Transient capacitor charges, inductor currents, oscilloscope trace history, and live AVR RAM/registers are not serialized; circuits start clean from persisted topology + firmware Flash/sketch state on reload.
