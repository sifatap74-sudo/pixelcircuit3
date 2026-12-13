# PixelCircuit — Development Handoff

> Shared multi-account handoff file. Update after every meaningful development checkpoint and before switching Google AI Studio / Antigravity accounts.

## 1. Current objective
Completed the 14-phase **Realism, Component Library, Variants, Physics & Interaction Overhaul** (variants, 11 breadboard sizes, DMM upgrades, optics ray field, `motion_optical`/`motion_pir`, coupled step-up/down `Transformer`, inspector sliders, floating hover/overlap selection, live momentary/potentiometer controls, procedural 3D-shaded sprites, warning cleanup, and full test/doc verification). No active task currently claimed.

## 2. Completed work
- **Variants & Expanded Breadboards**: Added `src/core/variants.rs` + 11 breadboard geometries (`breadboard_170`..`breadboard_3220`) in `src/core/breadboard.rs` and `src/core/catalog.rs`, synced with `.pxc` persistence (`tests/variants_tests.rs`, `tests/breadboard_tests.rs`).
- **DMM, Optics, Motion Sensors & Coupled Transformer**: Added `src/sim/optics.rs` (2D ray-occluded illuminance coupling LEDs to `ldr_sensor`), `motion_optical` vs `motion_pir` physical differentiation, and galvanic-isolated step-up/step-down `Transformer` solver + `I_m` magnetizing state in `src/sim/dc.rs` and `src/sim/transient.rs` (`tests/optics_motion_transformer_tests.rs`).
- **Interactive UI & Live Workbench Controls**: Added `src/ui/controls.rs` continuous sliders, variant selector (`src/ui/inspector_panel.rs`), library scroll thumb (`src/ui/library_panel.rs`), DMM formatting (`src/ui/multimeter_window.rs`), terminal-priority hover + tooltips (`src/render/workspace_view.rs`), overlapping component popup menu, live momentary pushbutton, wheel/arrow potentiometer wiper adjustment, and immediate running parameter/switch updates (`src/main.rs`).
- **Procedural Hardware Sprite Redesign**: Added cylindrical, dome, and toroidal 3D procedural shaders and redesigned package visuals across all catalog components in `src/render/sprites.rs`, including live rotating potentiometer shafts.
- **Warning Cleanup & Documentation Sync**: Removed unused `dead_code` items (`ActiveCursor::SizeNWSE`, `MoveDragState::start_grid`, `AppState::snap_to_grid`, `CommandHistory::can_undo`/`can_redo`, `TextCache::entry_count`, `WidgetAction::SelectCatalogItem`) and updated `ARCHITECTURE.md`, `ROADMAP.md`, `CURRENT_STATE.md`, `CHANGELOG.md`, and `TASK_HANDOFF.md`.

## 3. Current implementation state
- **Headless Simulation & Core (`src/lib.rs` -> `core`, `sim`)**: 57 catalog parts (`56` `BUILTIN_DEFS` + `BENCH_POWER_SUPPLY_DEF`), datasheet variants, 2D optical field, coupled transformers, nonlinear MNA + Backward Euler reactive + thermal RC + ATmega328P Uno R3 co-simulation all compile and pass headless tests cleanly.
- **Desktop Workbench (`src/main.rs`, `src/app/`, `src/render/`, `src/ui/`)**: Compiles cleanly with zero warnings; pixel-level sprite rendering and interactive mouse/keyboard ergonomics have not been visually inspected inside a live X11/Wayland SDL2 window in this headless container.

## 4. Modified files
- Core & Sim: `src/core/{variants,breadboard,catalog,electrical,datasheet,topology,persistence}.rs`, `src/sim/{mod,optics,dc,transient}.rs`
- App, Render & UI: `src/app/{state,commands}.rs`, `src/render/{sprites,text_cache,workspace_view}.rs`, `src/ui/{mod,controls,hit_map,inspector_panel,library_panel,multimeter_window}.rs`, `src/main.rs`
- Tests: `tests/{variants_tests,optics_motion_transformer_tests,persistence_tests,refinements_tests,upgrade_tests,breadboard_tests}.rs`
- Docs: `ARCHITECTURE.md`, `ROADMAP.md`, `CURRENT_STATE.md`, `CHANGELOG.md`, `TASK_HANDOFF.md`

## 5. Tests and verification
- **Executed in this session (`2026-12-12`) after final code edits (`rustc 1.100.1` / `cargo 1.100.1`)**:
  - `export PATH="/root/.cargo/bin:$PATH" && cargo test --all-targets`: **95 / 95 passed** (`0` failed, `0` ignored — `89` integration tests across `19` test suites in `tests/` + `6` unit tests in `src/main.rs`).
  - `export PATH="/root/.cargo/bin:$PATH" && cargo build --bin pixelcircuit`: **Passed with 0 compiler warnings**.
  - `ls -la .git`: `No such file or directory` (no Git repository initialized).
- **Unverified Runtime Checks**:
  - Live interactive SDL2 window visual rendering & input (no graphical X11/Wayland session in this headless container).
  - External `arduino-cli` / `avr-gcc` compilation (`src/sim/mcu_toolchain.rs`).

## 6. Exact stopping point
All 14 phases of the Realism, Component Library & Interaction overhaul are implemented, compiled with 0 warnings, tested (`95/95` passing), and documented across all five project status docs.

## 7. Remaining work
1. **GitHub Repository Setup (Requires User Action)**: Initialize/connect the shared GitHub repository (`git init`, `git remote add origin <URL>`, initial commit & push) so separate AI Studio imports can synchronize.
2. **Visual Desktop Verification**: Run `cargo run --bin pixelcircuit` locally on a machine with a display to visually verify the redesigned procedural sprites, overlap popup, sliders, and tooltips.
3. **Next Feature/Refactor Work** (see `ROADMAP.md`): Instantaneous time-domain AC waveform integration, `Thermistor`/`ServoActuator`/`mcu_8pin`, or `src/main.rs` controller modularization.

## 8. Next steps
1. Connect/verify GitHub remote if synchronizing across accounts, and check `git status` before starting new work.
2. Run a quick live GUI smoke test (`cargo run --bin pixelcircuit`) when on a graphical desktop.
3. Claim one small self-contained task from `ROADMAP.md` in Section 1 above before modifying code.

## 9. Known issues and warnings
- **No `.git` / GitHub Remote**: Separate AI Studio accounts cannot pull or see these files until pushed to a shared GitHub repository.
- **Outdated `README.md`**: `README.md` still reflects an older pre-thermal/pre-regulator/pre-Uno/pre-variants feature set.
- **Shared File Bottleneck**: `src/main.rs` (~3,751 lines) must only be edited by one account at a time.
- **Secrets Rule**: Never inspect or commit `.env`, `.env.*`, tokens, or credentials.

## 10. Git synchronization
- **Repository URL**: *Unconfigured (no `.git` repository or `origin` remote in `/app/applet`)*
- **Current branch**: *N/A (not a git repository)*
- **Latest local commit**: *None (not initialized)*
- **Latest remote commit**: *Not checked (no remote configured)*
- **Working-tree status**: Unsynchronized local files on disk (`.git` missing; `target/` must stay excluded).
- **Committed**: **No**
- **Pushed**: **No**
- **Uncommitted / unsynchronized work**: All codebase changes and documentation updates in `/app/applet` exist only in this local workspace.

## 11. Instructions for the next account
1. Read `AGENTS.md`, `TASK_HANDOFF.md`, `CURRENT_STATE.md`, `ROADMAP.md`, and `ARCHITECTURE.md` before modifying anything.
2. Check Git status, branch, latest local/remote commits, and pull safely if a GitHub remote has since been configured.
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
