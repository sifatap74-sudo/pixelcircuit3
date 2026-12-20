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

## [Unreleased] — 2026-12-20 (Visual Improvement Only — Dark EDA Workbench Theme)

### Changed
- **Deep-Navy EDA Theme & Reusable Presentation Helpers (`src/ui/theme.rs`, `src/ui/controls.rs`)**:
  - Updated palette tokens to a deep-navy EDA workbench theme (`BG_CANVAS #0D111B`, `BG_PANEL #111827`, `BG_PANEL_HEADER #0D1422`, `BG_SURFACE #161F31`, `BG_INPUT #0B101A`, `BORDER_SUBTLE #263244`, `ACCENT_CYAN #00C8E8`, `ACCENT_BLUE #398BFF`, `ACCENT_GREEN #00C98D`, `ACCENT_RED #FF5058`, `TEXT_PRIMARY #DCE5F2`, `TEXT_SECONDARY #8796AA`, `TEXT_MUTED #5B6B82`).
  - Added presentation-only helpers `draw_soft_shadow`, `draw_group_well`, `draw_section_rule`, and `draw_accent_button` plus subtle top/bottom control bevels.
  - Refined slider visuals (`4px` recessed track, brighter active fill, highlight-striped thumb) and added `render_horizontal_slider_accent` while keeping `render_horizontal_slider` signature unchanged.
- **Toolbar, Title Bar, Status Bar & Library (`src/ui/toolbar.rs`, `src/ui/status_bar.rs`, `src/ui/library_panel.rs`)**:
  - Grouped workspace tool buttons and wire-color swatches inside subtle recessed wells; added cyan active tool underline, framed wire swatches, green-accented Run button, emerald/amber project-dirty dot, and layered dropdown shadow.
  - Added a subtle halo around the status-bar indicator dot.
  - Polished the component library with a header part-count badge, category bottom rules and pill counts, cyan active/selected row left strips, and framed icon previews while preserving exact `library_list_rect` / `library_content_height` / scrollbar geometry invariants.
- **Workspace Canvas & Breadboard Contrast (`src/render/workspace_view.rs`, `src/render/sprites.rs`)**:
  - Tuned breadboard molded ABS shading and rail stripe colors for sharper contrast against the deep-navy isometric canvas without altering any hole or footprint coordinates.
  - Added subtle breadboard designator badge pills, top-left wire specular highlights, layered LED ambient glow pools, soft outer halos on isometric selection outlines, layered shadows on stress/pin tooltips, and glass-like top-left HUD / bottom-right hint pills.
- **Bench PSU, Inspector, Bottom Panel & Floating Overlays (`src/ui/bench_psu_dock.rs`, `src/ui/inspector_panel.rs`, `src/ui/bottom_panel.rs`, `src/ui/multimeter_window.rs`, `src/ui/explanation_window.rs`)**:
  - Restyled the floating Bench PSU card with a 3-column recessed LCD well (`OUT V` | `OUT I` | `POWER`), tinted `CV`/`CC LIMIT` badge, green-accented `ON`/`OFF` toggle, cyan voltage slider, and green/amber current-limit slider while preserving all `HitMap` actions and live solver values.
  - Added left cyan stripe on Inspector identity card, accented `Explain` and `Del` buttons, underlined `Parameters` | `Pinout` tabs, and recessed damage gauge track.
  - Converted Bottom Panel tabs to underlined style, added recessed value wells on `Measurements` cards, deep-navy oscilloscope screen with phosphor-style double-pass trace glow, and dark sketch editor backdrop with line-number gutter.
  - Added layered drop shadows and top cyan accent rules to floating Multimeter and Explanation windows.
- **Zero Functional Changes**: `src/core/`, `src/sim/`, `src/app/`, `src/main.rs`, and `tests/` were not modified.

### Verification
- **Static delimiter check**: All 12 modified `.rs` files passed balanced `{}`, `()`, and `[]` verification via Python scan.
- **Cargo build/test NOT executed**: In this container environment, `rustc`/`cargo` and `SDL2` dev headers are inaccessible to `appuser` (`Permission denied` on `/root/.cargo/bin`, missing `/usr/include/SDL2`). Do not treat this pass as compiled/tested until `cargo test --all-targets && cargo build --bin pixelcircuit` is run in a Rust/SDL2-capable environment.

---

## [Unreleased] — 2026-12-14 (Update 4: Complete Transistor & MOSFET Family Correction)

### Added / Changed / Fixed
- **Variant-Specific BJT & MOSFET Families, Pinouts & P-Channel Support (`src/core/variants.rs`, `src/core/catalog.rs`, `src/core/topology.rs`, `src/core/electrical.rs`, `src/core/explanations.rs`)**:
  - Added `SemiconductorPackage` (`To92`, `To18`, `To126`, `To220`, `To247`, `Sot23`), `BjtVariantProfile`, `MosfetVariantProfile`, and package-specific pin maps (`PIN_BJT_EBC`, `PIN_BJT_CBE`, `PIN_BJT_ECB`, `PIN_BJT_BCE`, `PIN_BJT_SOT23`, `PIN_MOS_GDS`, `PIN_MOS_SGD`, `PIN_MOS_DGS`, `PIN_MOS_SDG`, `PIN_MOS_SOT23`).
  - Populated datasheet-verified `BJT_NPN_VARIANTS` (`PN2222A`, `BD139`, `TIP31C`, `BC547B`, `BC548B`, `2N3904`, `2N2222A (TO-18)`, `TIP120` Darlington, `MMBT2222A` SOT-23), `BJT_PNP_VARIANTS` (`2N3906`, `BD140`, `TIP32C`, `BC557B`, `BC558B`, `2N2907A (TO-18)`, `TIP125` Darlington), `MOSFET_N_VARIANTS` (`IRLZ44N`, `2N7000`, `IRFP260N`, `BS170`, `IRFZ44N`, `2N7002` SOT-23), and new `mosfet_p` (`MOSFET_P_VARIANTS`: `BS250`, `IRF9540N`).
  - Synced variant parameters (`beta`, `v_th`, `rds_on`) and `effective_thermal_ratings_for_variant` (`R_theta_JA`, `T_j(max)`) while preserving `.pxc` compatibility and existing `0..=2` variant indices.
- **Physics-Accurate BJT, Darlington & MOSFET Solver (`src/sim/dc.rs`, `src/sim/transient.rs`)**:
  - Replaced fixed-gain BJT behavior with $I_C$- & $T_j$-dependent $h_{FE}$, Early voltage $V_{AF}$, temperature-shifted $V_{BE}$, true dual-junction Darlington models (`TIP120`/`TIP125`) with internal `8.12 kOhm` B-E bleeder resistors, and $V_{EB}/V_{CB}/V_{CE}/I_C$ fault limits.
  - Implemented polarity-accurate N-ch and P-ch MOSFET equations (`pol = +/-1`), calibrated $R_{DS(on)}(T) @ V_{GS(test)}$, subthreshold/triode/saturation regions, directional body diodes (`S->D` for N-ch, `D->S` for P-ch), transient $C_{iss}$ gate charging (`mos_gate_prev_v`), and $|V_{GS}| > V_{GS(\max)}$ gate-oxide breakdown damage.
  - Added `TransistorTelemetry` on `DcSolution` reporting part number, package, operating region, bias voltages, terminal currents, effective $h_{FE}$ / $R_{DS(on)}$, thermal limits, and breakdown fault tags.
- **Distinct Semiconductor Package Sprites & Inspector Telemetry (`src/render/sprites.rs`, `src/render/workspace_view.rs`, `src/ui/inspector_panel.rs`)**:
  - Rendered true extruded D-profile `TO-92` (`draw_rot_d_package`), `TO-18` metal can with emitter tab, `TO-126` slab with rear thermal backplate, `TO-220`/`TO-247` with mounting tab/bore and category stripes (Darlington amber, Logic-level cyan, Standard silver, P-FET violet), and `SOT-23` SMD gull-wing pads with Pin-1 dot.
  - Updated Inspector identity card, live `TransistorTelemetry` card + red `FAULT:` banner, and Pinout orientation cue (`Pkg: <pkg> (<part>)`).
- **Tests (`tests/transistor_mosfet_tests.rs`)**:
  - Added 5 integration tests covering BJT $h_{FE}(I_C, T)$/VBE/Early/PNP behavior, `TIP120`/`TIP125` Darlington dual-$V_{BE}$ & bleeder physics, N/P-ch MOSFET thresholds/$R_{DS(on)}(T)$/high-side/body diodes, gate-oxide & B-E reverse breakdown + `C_iss` transient gate RC delay, and package pinouts/breadboard hole swapping/`.pxc` persistence.

### Verification
- `cargo test --all-targets`: **111/111 passing** (`9` unit tests in `src/main.rs` + `102` integration tests across `22` suites in `tests/`); `cargo build --bin pixelcircuit`: **0 compiler warnings**.

---

## [Unreleased] — 2026-12-13 (Update 3: Physical Dimensions & Breadboard Footprints)

### Added / Changed / Fixed
- **Metric Dimensions, Motor Shafts & Resolved Footprints (`src/core/geometry.rs`, `src/core/variants.rs`, `src/core/catalog.rs`)**:
  - Added `GRID_PITCH_MM = 2.54`, `ShaftDimensionsMm`, `PhysicalDimensionsMm` (with `lead_clearance_mm` and `shaft`), `GridBoundsF`, `rotate_local_f32`, and `ResolvedFootprint`.
  - Populated manufacturer-backed millimeter package dimensions across all 18 variant tables and fixed-package parts (`fixed_dimensions_mm`), separating body bounds, electrical terminal hole counts, breadboard spans, and motor shaft dimensions (`MTR-MICRO` `2`-hole `2.54mm` vs `MTR-130` `5.08mm` vs `MTR-775` `15.24mm`).
  - Switched `bjt_npn`, `bjt_pnp`, and `mosfet_n` from 3x3 `THREE_PIN_TRIANGLE` to `THREE_PIN_INLINE` (`(0,0),(1,0),(2,0)`), resolved `MOSFET_N_VARIANTS` scale collision (`1.0`/`1.5`/`2.0` + `5.08mm` pitch for `TO-247`), fixed `XFMR-5-1-5VA` scale (`0.75`), unified DO-41 diodes on `7.62mm` (3-hole span), separated `R-5W` (`span 10`) vs `R-10W` (`span 20`), and locked `motion_optical` / `motion_pir` 3-pin header pitch at `2.54mm` while scaling PCB body envelopes.
- **Breadboard Snapping, Collision & Transform Guardrails (`src/core/topology.rs`, `src/core/netlist.rs`, `src/sim/optics.rs`, `src/main.rs`)**:
  - Added `PlacementIssue`, `validate_component_placement`, `snap_placement_origin`, and checked mutators (`try_move_component`, `try_rotate_component`, `try_set_component_variant`, `try_set_component_size_scale`) blocking invalid breadboard trench/plastic holes, occupied holes, shorted inline/DIP 5-hole strips, and 3D solid body collisions while permitting elevated radial leads (`lead_clearance_mm`) over low-profile axial parts.
  - Updated netlist extraction, optical body bounds/ray occlusion, workspace drop revert, and slider/rotate guards to use resolved footprints without altering electrical simulation physics.
- **Metric Sprite Projection, Selection Outlines & UI Readouts (`src/render/sprites.rs`, `src/render/workspace_view.rs`, `src/ui/inspector_panel.rs`, `src/ui/library_panel.rs`)**:
  - Replaced uniform sprite distortion scaling (`set_component_scale`) with dynamic isometric metric canvases (`allocate_iso_canvas_for_bounds`) so body length, diameter/width, height, pins, and motor shafts match `ResolvedFootprint`.
  - Added continuous selection outlines, live red invalid drag/ghost placement indicators, `Physical` inspector `mm`/pitch/hole readouts, and resolved library package dimensions.
- **Tests (`tests/footprint_validation_tests.rs`)**:
  - Added 5 integration tests covering catalog/variant footprint uniqueness, motor terminal/body/shaft decoupling, family datasheet spans, DIP/inline/occupied/3D-elevation collision validation, snapping, transform blocking, and `.pxc` persistence without altering electrical DC output.

### Verification
- `cargo test --all-targets` (`106/106` passed: `9` unit tests in `src/main.rs` + `97` integration tests across `21` suites in `tests/`), `cargo build --bin pixelcircuit` (`0` warnings).

---

## [Unreleased] — 2026-12-12 (Fix 1: Potentiometer Wiper Percentage Bug)

### Fixed
- Unified potentiometer `"wiper"` handling on `0.0..=100.0` (`ParamUnit::Percent`, default `50.0%`) across workspace mouse wheel (`src/main.rs`), keyboard Left/Right arrows (`src/main.rs`), and live sprite variant indexing (`src/render/sprites.rs`) so all input, UI, rendering, persistence, and MNA simulation layers agree.
- Removed snapshot-duplicate definitions (`OverlapSelectionMenu` in `src/app/state.rs`; `refresh_workspace_hover`, `render_overlap_menu`, and duplicate `WindowEvent::FocusLost` arm in `src/main.rs`; duplicate `Potentiometer`/`Photoresistor` match arms and duplicate `draw_horizontal_cylinder`/`draw_shaded_dome`/`draw_toroid` methods in `src/render/sprites.rs`) so the crate builds cleanly.
- Added potentiometer regression tests in `tests/potentiometer_tests.rs`, `src/render/sprites.rs`, and `src/main.rs`.

### Verification
- `cargo test --test potentiometer_tests` (`3/3` passed), `cargo test --bin pixelcircuit` (`9/9` passed), `cargo test --all-targets` (`101/101` passed across `src/main.rs` and `20` integration suites in `tests/`), and `cargo build --bin pixelcircuit` (`0` warnings).

---

## [Unreleased] — 2026-12-12 (AI Studio Preview Dev Server)

### Added
- Added zero-dependency Node.js preview server (`package.json`, `server.mjs`) bound to `0.0.0.0:3000` with `/health` and project/setup overview so AI Studio's preview server boots cleanly without modifying the native Rust/SDL2 application.

### Verification
- `npm run lint` (`node --check server.mjs`), `npm run build`, dev server restart on port `3000`, and `GET http://127.0.0.1:3000/health` (`200 OK`) passed. Rust `cargo` was unavailable in this Node-only container (no `.rs` files were modified).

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
