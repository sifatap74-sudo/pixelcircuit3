# PixelCircuit — Development Handoff

> Shared multi-account handoff file. Update after every meaningful development checkpoint and before switching Google AI Studio / Antigravity accounts.

## 1. Current objective
Completed **Update 4: Complete Transistor & MOSFET Family Correction** (datasheet-backed BJT/Darlington & N/P-channel MOSFET variants, package-specific pinouts & 3D sprites, $I_C$/$T_j$/Early/body-diode/$C_{iss}$/breakdown physics, `TransistorTelemetry` & Inspector diagnostics, and integration test suite). Ready for user verification or next requested task.

## 2. Completed work
- **Catalog, Variants & Pinouts (`src/core/{variants,catalog,topology,electrical,explanations}.rs`)**:
  - Added `SemiconductorPackage` (`To92`, `To18`, `To126`, `To220`, `To247`, `Sot23`), `BjtVariantProfile`, `MosfetVariantProfile`, and package-specific pin maps (`PIN_BJT_*`, `PIN_MOS_*`).
  - Expanded `BJT_NPN_VARIANTS` (`0..=8`: `PN2222A`, `BD139`, `TIP31C`, `BC547B`, `BC548B`, `2N3904`, `2N2222A (TO-18)`, `TIP120` Darlington, `MMBT2222A` SOT-23), `BJT_PNP_VARIANTS` (`0..=6`: `2N3906`, `BD140`, `TIP32C`, `BC557B`, `BC558B`, `2N2907A (TO-18)`, `TIP125` Darlington), `MOSFET_N_VARIANTS` (`0..=5`: `IRLZ44N`, `2N7000`, `IRFP260N`, `BS170`, `IRFZ44N`, `2N7002` SOT-23), and added `mosfet_p` (`MOSFET_P_VARIANTS` `0..=1`: `BS250`, `IRF9540N`).
  - Preserved existing indices `0..=2` and `.pxc` compatibility; synced `beta`, `v_th`, `rds_on`, and `effective_thermal_ratings_for_variant`.
- **DC & Transient Solver (`src/sim/dc.rs`, `src/sim/transient.rs`)**:
  - Implemented $I_C$- & $T_j$-dependent $h_{FE}$, Early $V_{AF}$, temperature-shifted $V_{BE}$, dual-junction Darlington (`TIP120`/`TIP125` + `8.12 kOhm` bleeder), N/P-ch MOSFET polarity (`pol = +/-1`), calibrated $R_{DS(on)}(T)@V_{GS(test)}$, directional body diodes (`S->D`/`D->S`), transient $C_{iss}$ gate charging (`mos_gate_prev_v`), `TransistorTelemetry`, and gate-oxide / junction breakdown fault damage.
- **Sprites & Inspector (`src/render/{sprites,workspace_view}.rs`, `src/ui/inspector_panel.rs`)**:
  - Added true extruded D-profile `TO-92`, metal-can `TO-18` with emitter tab, `TO-126` slab with rear plate, `TO-220`/`TO-247` tab/bore + striped family markings, and `SOT-23` SMD pads.
  - Added resolved `part_number`, `TransistorTelemetry` card + red `FAULT:` banner, and `Pkg: <pkg> (<part>)` pinout hint in Inspector.
- **Regression Suite (`tests/transistor_mosfet_tests.rs`)**: Added 5 integration tests validating BJT $h_{FE}(I_C,T)$/VBE/Early/PNP, `TIP120`/`TIP125` Darlingtons, N/P-MOSFET switching/$R_{DS(on)}(T)$/body diodes, oxide/junction breakdowns + `C_iss` RC delay, and package pinouts/breadboard hole swapping/`.pxc` persistence.

## 3. Current implementation state
- **Headless Simulation & Core (`src/lib.rs` -> `core`, `sim`)**: 58 catalog parts (`57` `BUILTIN_DEFS` + `BENCH_POWER_SUPPLY_DEF`), all compile and pass `102/102` integration tests across `22` test files in `tests/`.
- **Desktop Workbench (`src/main.rs`, `src/app/`, `src/render/`, `src/ui/`)**: Compiles cleanly with `0` warnings and passes `9/9` binary unit tests; pixel-level SDL2 window rendering and live mouse/keyboard events have not been visually inspected inside a graphical X11/Wayland display server in this headless container.

## 4. Modified files
- Core & Sim: `src/core/{variants,catalog,topology,electrical,explanations}.rs`, `src/sim/{dc,transient}.rs`
- Render & UI: `src/render/{sprites,workspace_view}.rs`, `src/ui/inspector_panel.rs`
- Tests & Docs: `tests/transistor_mosfet_tests.rs`, `CURRENT_STATE.md`, `CHANGELOG.md`, `ROADMAP.md`, `ARCHITECTURE.md`, `TASK_HANDOFF.md`

## 5. Tests and verification
- **Executed in current session (`rustc 1.100.1` / `cargo 1.100.1`, `sdl2 2.26.5`, `SDL2_ttf 2.20.1`)**:
  - `cargo test --all-targets`: **111 / 111 passed** (`0` failed, `0` ignored — `102` integration tests across `22` test suites in `tests/` + `9` unit tests in `src/main.rs`).
  - `cargo build --bin pixelcircuit`: **Passed with 0 compiler warnings**.
- **Unverified Runtime Checks**:
  - Live interactive SDL2 window visual rendering & input (no graphical X11/Wayland session in this headless container).
  - External `arduino-cli` / `avr-gcc` compilation (`src/sim/mcu_toolchain.rs`).

## 6. Exact stopping point
Update 4 (Complete Transistor & MOSFET Family Correction) is complete, compiled with `0` warnings, and verified with `111/111` tests passing. Ready for user visual inspection or next update.

## 7. Remaining work
1. **GitHub Repository Setup (Requires User Action)**: Initialize `.git` and connect a shared GitHub remote (`git init`, `git remote add origin <URL>`, initial commit & push) so separate AI Studio imports can synchronize.
2. **Visual Desktop Verification**: Run `cargo run --bin pixelcircuit` locally on a machine with a display to visually verify the distinct BJT/MOSFET packages (`TO-92`, `TO-18`, `TO-126`, `TO-220`, `TO-247`, `SOT-23`) and Inspector transistor telemetry cards.
3. **Next Feature/Refactor Work** (see `ROADMAP.md`): Instantaneous time-domain AC waveform integration, `Thermistor`/`ServoActuator`/`mcu_8pin`, or `src/main.rs` controller modularization.

## 8. Next steps
1. Initialize/connect GitHub remote if synchronizing across accounts, and check `git status` before starting new work.
2. Run a quick live GUI smoke test (`cargo run --bin pixelcircuit`) when on a graphical desktop.
3. Claim one small self-contained task from `ROADMAP.md` before modifying code.

## 9. Known issues and warnings
- **No `.git` Repository or GitHub `origin` Remote**: No `.git` directory exists in `/app/applet` (verified via `git status`), so all changes currently exist only in this local workspace until initialized and pushed to GitHub.
- **Outdated `README.md`**: `README.md` still reflects an older pre-thermal/pre-regulator/pre-Uno/pre-variants feature set.
- **Shared File Bottleneck**: `src/main.rs` (~3,969 lines) must only be edited by one account at a time.
- **Secrets Rule**: Never inspect or commit `.env`, `.env.*`, tokens, or credentials.

## 10. Git synchronization
- **Repository URL**: *Unconfigured (no `.git` directory or `origin` remote in `/app/applet`)*
- **Current branch**: *N/A (no `.git` initialized)*
- **Latest local commit**: *None*
- **Latest remote commit**: *None*
- **Working-tree status**: Unsynchronized local workspace containing Update 4 changes.
- **Committed**: **No (no `.git` repository present)**
- **Pushed**: **No**
- **Uncommitted / unsynchronized work**: All files in `/app/applet` are local-only.

## 11. Instructions for the next account
1. Read `AGENTS.md`, `TASK_HANDOFF.md`, `CURRENT_STATE.md`, `ROADMAP.md`, and `ARCHITECTURE.md` before modifying anything.
2. Check Git status, branch, latest local/remote commits, and pull safely if a `.git` repository / GitHub remote has since been configured.
3. Re-verify `cargo test --all-targets` and `cargo build --bin pixelcircuit` before claiming new work.

---

## Continuation Prompt Template (Copy & Fill When Handing Off)

```markdown
# PIXELCIRCUIT — CONTINUATION PROMPT

You are taking over development from another AI account.

### Repository
<Exact GitHub repository URL, or note if not yet connected>

### Current objective
<Active development task>

### Completed work
<Verified implemented changes and docs updated>

### Current state
<How relevant modules currently behave>

### Files involved
<Exact file paths relevant to the next task>

### Tests performed
<Exact commands executed and actual results; state clearly if a check could not run>

### Exact stopping point
<Precisely what is finished and what remains in progress>

### Remaining work
<Unfinished items and blockers>

### Next actions
1. <Small concrete step>
2. <Small concrete step>

### Git state
- Branch: <branch>
- Latest commit: <hash + subject>
- Working-tree status: <clean / modified files>
- Commit status: <committed / uncommitted>
- Push status: <pushed to origin/<branch> / NOT pushed + reason>

### Important warnings
<Bugs, toolchain requirements, module bottlenecks, architectural decisions>

### Instructions to the receiving account

Before doing anything:

1. Read `AGENTS.md`.
2. Read `TASK_HANDOFF.md`.
3. Read relevant sections of `ROADMAP.md`.
4. Read relevant sections of `ARCHITECTURE.md`.
5. Inspect the actual project files.
6. Inspect Git status and the latest commit.
7. Retrieve remote changes if safe.
8. Verify the previous account's handoff against the actual code.

Then continue from the exact stopping point.

Do not repeat completed work.

Do not blindly trust the continuation prompt if the repository shows a different state.

Preserve all existing changes.
```
