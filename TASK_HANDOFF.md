# PixelCircuit — Development Handoff

> Shared multi-account handoff file. Update after every meaningful development checkpoint and before switching Google AI Studio / Antigravity accounts.

## 1. Current objective
Completed **Visual Improvement Only — Dark EDA Workbench Theme** across `src/ui/*` and `src/render/{workspace_view,sprites}.rs` with **zero functional changes** (`src/core/`, `src/sim/`, `src/app/`, `src/main.rs`, and `tests/` untouched).

## 2. Completed work
- **Theme & Controls (`src/ui/theme.rs`, `src/ui/controls.rs`)**: Deep-navy EDA color palette, `draw_soft_shadow`, `draw_group_well`, `draw_section_rule`, `draw_accent_button`, refined control bevels, `4px` recessed slider track, and `render_horizontal_slider_accent`.
- **Chrome & Library (`src/ui/toolbar.rs`, `src/ui/status_bar.rs`, `src/ui/library_panel.rs`)**: Recessed toolbar tool/swatch wells, active tool cyan underline, green Run button, project-dirty status dot, soft dropdown shadow, status indicator halo, library count pill, category rules & pill counts, left cyan active row strips, and framed icon previews (preserving scroll geometry invariants).
- **Workspace & Breadboard (`src/render/workspace_view.rs`, `src/render/sprites.rs`)**: Cooler/crisper breadboard ABS palette & rail stripes (zero footprint/hole changes), breadboard designator badge pills, wire specular highlight pass, layered LED ambient glow pools, outer halo on selection outlines, layered tooltip shadows, and glass-like HUD/hint pills.
- **Instruments, Inspector & Bottom Panel (`src/ui/bench_psu_dock.rs`, `src/ui/inspector_panel.rs`, `src/ui/bottom_panel.rs`, `src/ui/multimeter_window.rs`, `src/ui/explanation_window.rs`)**: 3-column Bench PSU LCD well (`OUT V` | `OUT I` | `POWER`) with cyan/green sliders, Inspector identity stripe + accented `Explain`/`Del` + underlined `Parameters`/`Pinout` tabs, underlined Bottom Panel tabs + recessed `Measurements` wells + glowing Oscilloscope trace + dark Arduino sketch editor gutter, and shadowed/accented floating Multimeter & Explanation windows.

## 3. Current implementation state
- **Functional Code (`src/core/`, `src/sim/`, `src/app/`, `src/main.rs`, `tests/`)**: **Untouched** since Update 4 (`111/111` tests passing on prior baseline).
- **Visual Presentation (`src/ui/*`, `src/render/*`)**: Updated to dark EDA theme matching the reference screenshot direction. **Not yet compiled or visually launched** inside this container due to inaccessible Rust/SDL2 toolchain.

## 4. Modified files
- UI: `src/ui/{theme,controls,toolbar,status_bar,library_panel,bench_psu_dock,inspector_panel,bottom_panel,multimeter_window,explanation_window}.rs`
- Render: `src/render/{workspace_view,sprites}.rs`
- Docs: `CHANGELOG.md`, `CURRENT_STATE.md`, `TASK_HANDOFF.md`

## 5. Tests and verification
- **Executed in current session**:
  - Static delimiter balance check (Python lexer scan) across all 12 modified `.rs` files: **12/12 OK** (balanced `{}`, `()`, `[]`).
- **NOT executed (container blocker)**:
  - `cargo test --all-targets` and `cargo build --bin pixelcircuit` **could not be executed** as `appuser` (`uid=1000`): `/root/.cargo/bin` returns `Permission denied`, `rustc`/`pkg-config` are missing on `PATH`, and `/usr/include/SDL2` is absent.
  - Prior Update 4 verified baseline (before these visual edits): `111/111` tests passing, `0` warnings.
- **Unverified Runtime Checks**: Live compilation, unit/integration tests, and interactive SDL2 window pixel inspection on a Rust/SDL2-capable host.

## 6. Exact stopping point
All planned presentation-only visual edits are written and statically delimiter-checked, and root handoff docs are updated. Waiting to be compiled, tested, and visually verified in a Rust + SDL2 environment.

## 7. Remaining work
1. **Build & Test Verification (Required)**: Run `cargo test --all-targets && cargo build --bin pixelcircuit` in an environment with Rust, Cargo, `libsdl2-dev`, and `libsdl2-ttf-dev`.
2. **Visual Desktop Verification**: Run `cargo run --bin pixelcircuit` on a graphical desktop to inspect layout spacing, contrast, font legibility, Bench PSU card height (`152px`), and breadboard colors.
3. **GitHub Repository Setup**: Initialize `.git` and connect a shared GitHub remote so separate AI Studio imports can synchronize.

## 8. Next steps
1. Run `cargo test --all-targets` and `cargo build --bin pixelcircuit` on a Rust/SDL2 host and fix any compiler warnings if present.
2. Visually inspect the updated workbench in SDL2.
3. Initialize/connect GitHub remote if synchronizing across accounts.

## 9. Known issues and warnings
- **Toolchain Blocker in Container**: `appuser` cannot access `/root/.cargo/bin` and lacks `/usr/include/SDL2`; edits were statically audited manually rather than compiled.
- **No `.git` Repository or GitHub `origin` Remote**: No `.git` directory exists in `/app/applet` (verified via `git status`).
- **Outdated `README.md`**: `README.md` still reflects an older feature set.
- **Shared File Bottleneck**: `src/main.rs` (~3,969 lines) was untouched in this pass.

## 10. Git synchronization
- **Repository URL**: *Unconfigured (no `.git` directory or `origin` remote in `/app/applet`)*
- **Current branch**: *N/A (no `.git` initialized)*
- **Latest local commit**: *None*
- **Latest remote commit**: *None*
- **Working-tree status**: Unsynchronized local workspace containing Update 4 + 2026-12-20 visual overhaul changes.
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
