# PixelCircuit — Development Handoff

> Shared multi-account handoff file. Update after every meaningful development checkpoint and before switching Google AI Studio / Antigravity accounts.

## 1. Current objective
Completed **Fix 1: Potentiometer Wiper Percentage Bug** (`0–100%` unified internal & UI/render representation) and installed Rust + SDL2 in the container. Waiting for user approval before starting the next isolated audit fix.

## 2. Completed work
- **Fix 1 — Potentiometer Wiper Percentage Consistency (`src/main.rs`, `src/render/sprites.rs`, `tests/potentiometer_tests.rs`)**:
  - Updated workspace mouse wheel (`adjust_pot_wiper_wheel`: `±2%/notch`, fallback `50.0%`, clamped `0.0..=100.0`) and Left/Right arrow keys (`adjust_pot_wiper_key`: `±5%` normal / `±1%` with `Shift`, fallback `50.0%`, clamped `0.0..=100.0`) in `src/main.rs`.
  - Updated `component_sprite_variant_live` for `ElectricalModelKind::Potentiometer` in `src/render/sprites.rs` to convert `wiper` (`0.0..=100.0`, fallback `50.0`) via `(wiper.clamp(0.0, 100.0) / 100.0 * 16.0).round()` into sprite shaft frame `0..=16`.
  - Cleaned up pre-existing snapshot duplicate definitions in `src/app/state.rs`, `src/main.rs`, and `src/render/sprites.rs` that prevented compilation.
  - Added regression tests covering `0%`, `25%`, `50%`, `75%`, `100%`, wheel/keyboard/slider adjustment, divider voltage & ohmmeter resistance division, and `.pxc` save/load persistence.
- **Rust & SDL2 Toolchain Setup**: Installed `rustc 1.100.1`, `cargo 1.100.1`, `pkg-config`, `libsdl2-dev` (`2.26.5`), and `libsdl2-ttf-dev` (`2.20.1`).
- **AI Studio Preview Dev Server & Audit Report Deliverable**: `package.json`, `server.mjs`, and `PixelCircuit_Component_Audit_Report.docx` active on port `3000`.

## 3. Current implementation state
- **Headless Simulation & Core (`src/lib.rs` -> `core`, `sim`)**: 57 catalog parts (`56` `BUILTIN_DEFS` + `BENCH_POWER_SUPPLY_DEF`), all compile and pass `92/92` integration tests across `20` test files in `tests/`.
- **Desktop Workbench (`src/main.rs`, `src/app/`, `src/render/`, `src/ui/`)**: Compiles cleanly with `0` warnings and passes `9/9` binary unit tests; pixel-level SDL2 window rendering and live mouse/keyboard events have not been visually inspected inside a graphical X11/Wayland display server in this headless container.
- **AI Studio Preview Server (`package.json`, `server.mjs`)**: Runs on port `3000` (`node v22.23.5`).

## 4. Modified files
- Rust Code & Tests: `src/main.rs`, `src/render/sprites.rs`, `src/app/state.rs`, `tests/potentiometer_tests.rs`
- Docs: `CURRENT_STATE.md`, `CHANGELOG.md`, `TASK_HANDOFF.md`

## 5. Tests and verification
- **Executed in current session (`rustc 1.100.1` / `cargo 1.100.1`, `sdl2 2.26.5`, `SDL2_ttf 2.20.1`)**:
  - `cargo test --test potentiometer_tests`: **3 / 3 passed**.
  - `cargo test --bin pixelcircuit`: **9 / 9 passed**.
  - `cargo test --all-targets`: **101 / 101 passed** (`0` failed, `0` ignored — `92` integration tests across `20` test suites in `tests/` + `9` unit tests in `src/main.rs`).
  - `cargo build --bin pixelcircuit`: **Passed with 0 compiler warnings**.
- **Unverified Runtime Checks**:
  - Live interactive SDL2 window visual rendering & input (no graphical X11/Wayland session in this headless container).
  - External `arduino-cli` / `avr-gcc` compilation (`src/sim/mcu_toolchain.rs`).

## 6. Exact stopping point
Fix 1 (Potentiometer Wiper Percentage Bug) is complete, compiled with `0` warnings, and verified with `101/101` tests passing. Stopped and awaiting user approval before starting another fix.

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
