# PixelCircuit — Development Handoff

> Shared multi-account handoff file. Update after every meaningful development checkpoint and before switching Google AI Studio / Antigravity accounts.

## 1. Current objective
Completed **Update 3: Physical Dimensions & Breadboard Footprints** (metric package specs, motor shaft decoupling, variant-resolved breadboard footprints, snapping, 3D elevation-aware collision blocking, metric sprite rendering, and UI readouts). Ready for user verification or next requested task.

## 2. Completed work
- **Metric Geometry & Variant Dimensions (`src/core/geometry.rs`, `src/core/variants.rs`, `src/core/catalog.rs`)**:
  - Added `GRID_PITCH_MM = 2.54`, `ShaftDimensionsMm`, `PhysicalDimensionsMm` (incl. `lead_clearance_mm` and `shaft`), `GridBoundsF`, `rotate_local_f32`, and `ResolvedFootprint`.
  - Added datasheet-backed `dimensions_mm` to all 18 variant tables plus `fixed_dimensions_mm(def_id)` and `resolve_component_footprint(...)`.
  - Separated motor housing dimensions, shaft specs (`Ø0.8x4mm` .. `Ø5.0x17mm`), electrical terminals, and breadboard hole counts (`MTR-MICRO` -> 2 adjacent holes `2.54mm`; `MTR-130` -> `5.08mm` lugs / `20.4x15.4x25mm` housing).
  - Switched `bjt_npn`/`bjt_pnp`/`mosfet_n` to `THREE_PIN_INLINE`, separated `MOSFET_N_VARIANTS` scales (`1.0`/`1.5`/`2.0`), fixed `XFMR-5-1-5VA` scale (`0.75`), unified DO-41 diodes (`span 3`), split `R-5W` (`span 10`) vs `R-10W` (`span 20`), and locked motion module header pitch at `2.54mm`.
- **Placement Validation, Snapping & Checked Mutators (`src/core/topology.rs`, `src/core/netlist.rs`, `src/sim/optics.rs`, `src/main.rs`)**:
  - Added `PlacementIssue`, `validate_component_placement`, `snap_placement_origin`, and `try_move_component`/`try_rotate_component`/`try_set_component_variant`/`try_set_component_size_scale`.
  - Enforced breadboard trench/invalid-hole, occupied-hole, DIP/inline strip-shorting, and 3D `lead_clearance_mm`-aware body collision checks across drags, placements, rotations, and resizes.
- **Metric Sprite Scale, Canvas Feedback & UI (`src/render/sprites.rs`, `src/render/workspace_view.rs`, `src/ui/inspector_panel.rs`, `src/ui/library_panel.rs`)**:
  - Replaced uniform scaling (`set_component_scale`) with dynamic isometric metric canvases (`allocate_iso_canvas_for_bounds`) driven directly by `ResolvedFootprint` dimensions and pin coordinates.
  - Added continuous outline selection (`draw_iso_bounds_outline_f`), red invalid drag/ghost placement indicators, `Physical` inspector card, and library metric preview readouts.
- **Regression Suite (`tests/footprint_validation_tests.rs`)**: Added 5 integration tests validating every catalog/variant footprint, motor decoupling, family specs, snapping/collision/3D clearance, and `.pxc` persistence.

## 3. Current implementation state
- **Headless Simulation & Core (`src/lib.rs` -> `core`, `sim`)**: 57 catalog parts (`56` `BUILTIN_DEFS` + `BENCH_POWER_SUPPLY_DEF`), all compile and pass `97/97` integration tests across `21` test files in `tests/` (electrical simulation behavior unchanged).
- **Desktop Workbench (`src/main.rs`, `src/app/`, `src/render/`, `src/ui/`)**: Compiles cleanly with `0` warnings and passes `9/9` binary unit tests; pixel-level SDL2 window rendering and live mouse/keyboard events have not been visually inspected inside a graphical X11/Wayland display server in this headless container.

## 4. Modified files
- Core & Sim: `src/core/geometry.rs`, `src/core/catalog.rs`, `src/core/variants.rs`, `src/core/topology.rs`, `src/core/netlist.rs`, `src/sim/optics.rs`
- Render, UI & Main: `src/render/sprites.rs`, `src/render/workspace_view.rs`, `src/ui/inspector_panel.rs`, `src/ui/library_panel.rs`, `src/main.rs`
- Tests & Docs: `tests/footprint_validation_tests.rs`, `CURRENT_STATE.md`, `CHANGELOG.md`, `ROADMAP.md`, `ARCHITECTURE.md`, `TASK_HANDOFF.md`

## 5. Tests and verification
- **Executed in current session (`rustc 1.100.1` / `cargo 1.100.1`, `sdl2 2.26.5`, `SDL2_ttf 2.20.1`)**:
  - `cargo test --test footprint_validation_tests`: **5 / 5 passed**.
  - `cargo test --lib --bins`: **9 / 9 passed**.
  - `cargo test --all-targets`: **106 / 106 passed** (`0` failed, `0` ignored — `97` integration tests across `21` test suites in `tests/` + `9` unit tests in `src/main.rs`).
  - `cargo build --bin pixelcircuit`: **Passed with 0 compiler warnings**.
- **Unverified Runtime Checks**:
  - Live interactive SDL2 window visual rendering & input (no graphical X11/Wayland session in this headless container).
  - External `arduino-cli` / `avr-gcc` compilation (`src/sim/mcu_toolchain.rs`).

## 6. Exact stopping point
Update 3 (Physical Dimensions & Breadboard Footprints) is complete, compiled with `0` warnings, and verified with `106/106` tests passing. Ready for user visual inspection or next update.

## 7. Remaining work
1. **GitHub Repository Setup (Requires User Action)**: Initialize/connect the shared GitHub repository (`git init`, `git remote add origin <URL>`, initial commit & push) so separate AI Studio imports can synchronize.
2. **Visual Desktop Verification**: Run `cargo run --bin pixelcircuit` locally on a machine with a display to visually verify the metric component sprites, red collision outlines, and physical dimension readouts.
3. **Next Feature/Refactor Work** (see `ROADMAP.md`): Instantaneous time-domain AC waveform integration, `Thermistor`/`ServoActuator`/`mcu_8pin`, or `src/main.rs` controller modularization.

## 8. Next steps
1. Connect/verify GitHub remote if synchronizing across accounts, and check `git status` before starting new work.
2. Run a quick live GUI smoke test (`cargo run --bin pixelcircuit`) when on a graphical desktop.
3. Claim one small self-contained task from `ROADMAP.md` before modifying code.

## 9. Known issues and warnings
- **No GitHub `origin` Remote**: Local `.git` is initialized on `main`, but separate AI Studio accounts cannot pull or see these files until a GitHub `origin` remote is added and pushed.
- **Outdated `README.md`**: `README.md` still reflects an older pre-thermal/pre-regulator/pre-Uno/pre-variants feature set.
- **Shared File Bottleneck**: `src/main.rs` (~3,969 lines) must only be edited by one account at a time.
- **Secrets Rule**: Never inspect or commit `.env`, `.env.*`, tokens, or credentials.

## 10. Git synchronization
- **Repository URL**: *Unconfigured (local `.git` initialized; no `origin` remote added yet)*
- **Current branch**: `main`
- **Latest local commit**: Initial baseline commit on `main` (local workspace snapshot incl. Update 3)
- **Latest remote commit**: *Not checked (no remote configured)*
- **Working-tree status**: Tracked locally on `main` (`target/`, `node_modules/`, `.aistudio/`, `.env*`, `metadata.json` excluded via `.gitignore`).
- **Committed**: **Yes (local `main`)**
- **Pushed**: **No (no `origin` remote configured)**
- **Uncommitted / unsynchronized work**: Repository history exists locally in `/app/applet/.git` and has not yet been pushed to GitHub.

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
