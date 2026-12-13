# PixelCircuit — AI Agent Operating Instructions

This document defines mandatory rules and collaboration protocols for **all AI coding agents** (including work across multiple separate Google Antigravity accounts) operating on the **PixelCircuit** repository.

---

## 1. Core Ground Rules

1. **Inspect Before Modifying Anything**
   - Always read the relevant source files (`src/...`) and integration tests (`tests/...`) before editing code, schemas, or documentation.
   - **Do not rely on `README.md` alone.** `README.md` is outdated and omits multiple implemented subsystems (including thermal modeling, linear/switching regulators, automatic ground referencing, and the Arduino Uno R3 / ATmega328P engine).
   - Verify symbol names, enums, catalog entries, and test coverage directly from disk. Mark anything you have not directly verified as **Unverified**.

2. **Prohibit Unnecessary Rewrites & Feature Removal**
   - Do **not** replace working subsystems with simplified stubs or mocked placeholders.
   - Preserve existing verified capabilities unless explicitly instructed to change them:
     - Nonlinear MNA + Newton-Raphson + `pnjlim` solver (`src/sim/dc.rs`, `src/sim/linear.rs`, `src/sim/workspace.rs`)
     - Automatic per-island mathematical reference selection (`src/core/netlist.rs`)
     - Backward Euler reactive C/L + Panasonic-calibrated cold ESR + coupled lumped thermal RC ODE (`src/sim/transient.rs`, `src/core/datasheet.rs`)
     - Datasheet-driven linear regulators (`reg_7805`, `reg_lm317`, `reg_ams1117_33`) and averaged TI `LM2596T-ADJ` buck converter (`reg_lm2596_adj`)
     - ATmega328P AVR emulator, Uno R3 power-tree enforcement (USB 5V / EXT 5V / VIN LDO / 2.7 V BOD / polyfuse), and multi-line sketch editor (`src/sim/avr/`, `src/app/sketch_editor.rs`)
     - Versioned `.pxc` project serialization (`src/core/persistence.rs`)
     - Native SDL2 + `SDL2_ttf` desktop UI (`src/main.rs`, `src/ui/`, `src/render/`, `src/app/`)
   - Prefer surgical edits over wide refactors when fixing bugs or adding targeted features.

3. **Require Tests After Relevant Code Changes**
   - Run the full suite before finishing any code or build-affecting task:
     ```bash
     cargo test --all-targets
     cargo build --bin pixelcircuit
     ```
     *(In environments where Rust is installed under `/root/.cargo/bin`, prepend `export PATH="/root/.cargo/bin:$PATH"`.)*
   - When adding or modifying electrical models, netlist rules, persistence fields, or AVR/UI logic, add or update corresponding tests in `tests/` (or `#[cfg(test)]` modules for UI/rendering helpers).
   - Never claim tests passed without running them after your final edit.

4. **Require Documentation Updates When Functionality Changes**
   - Whenever you add, fix, or change behavior, features, dependencies, persistence schema, or known issues:
     - Update **`CURRENT_STATE.md`** at the end of the session (status, test results, known limitations, next logical task).
     - Append an entry to **`CHANGELOG.md`** under `[Unreleased]` using its standard format (never invent dates, commits, or versions).
     - Update **`ROADMAP.md`** if a planned/in-progress item changes status.
     - Update **`ARCHITECTURE.md`** if modules, data flows, solver pipelines, catalog support tiers, or persistence format change.

5. **Explain Significant Architectural Decisions**
   - Document non-trivial design choices (e.g., solver topology stamps, numerical damping, datasheet selection, thermal parameter provenance, persistence compatibility, or UI state transitions) in:
     - Code comments / `datasheet.rs` assumptions where close to the math, **and**
     - `CURRENT_STATE.md` ("Recent Architectural Decisions" / handoff note) and `ARCHITECTURE.md` when system-wide.
   - Every architectural decision note should state: **Context**, **Decision**, **Datasheet/Engineering Basis**, **Alternatives/Tradeoffs**, and **Affected Files**.

6. **Protect Secrets, Config & Build Hygiene**
   - Never read, copy, print, or commit `.env`, `.env.*`, API keys, or credentials.
   - Never commit or document build artifacts (`target/`, `*.pdb`, `*.log`).
   - Do not modify `Cargo.toml` dependencies or `.pxc` format versions without explicitly verifying compatibility with existing tests (`tests/persistence_tests.rs`).

---

## 2. Shared Source of Truth & GitHub Workflow

GitHub is the shared source of truth across separate Google AI Studio imports and accounts. Separate imports do **not** synchronize automatically; work becomes visible to other accounts only after it is committed and pushed to GitHub and retrieved by the receiving account.

> **Current Workspace Notice:** As of this setup, **no `.git` repository or GitHub remote is configured** inside `/app/applet`. Until a GitHub remote is initialized and connected, treat this workspace as an unsynchronized local copy, never fabricate commit/push status, and flag synchronization status explicitly in `TASK_HANDOFF.md`.

### Mandatory Git Rules
1. Work on the designated shared repository; never force-push, reset to an older commit to resolve conflicts, or silently discard uncommitted work.
2. Check `git status`, current branch, latest local commit, and remote state before starting new work, and retrieve remote changes safely when authorized.
3. Never assume another account has not edited or pushed to the repository.
4. Before handing off: inspect all modified files, run relevant tests, update documentation and `TASK_HANDOFF.md`, commit completed work when appropriate, check if the remote moved, and push when authorized and possible.
5. If GitHub synchronization fails or `.git` is missing, explain the exact failure and record the real synchronization state—never pretend a change was pushed.
6. Never commit `.env`, `.env.*`, API keys, passwords, tokens, or secrets.

---

## 3. Small, Independent Tasks & Quality Standards

Break large features into small, independently verifiable checkpoints (architecture -> core logic -> integration -> edge-case tests -> polish -> documentation).

1. **Standard Execution Loop**: Understand objective -> inspect relevant code & tests -> make the smallest meaningful edit -> test -> fix newly introduced issues -> review -> update docs -> update `TASK_HANDOFF.md` -> save/commit checkpoint.
2. **Quality Guardrails**: Preserve existing functionality, avoid unnecessary dependencies or duplicate implementations, consider performance on lower-end hardware, avoid broken intermediate states, never claim unfinished work is complete, and never claim tests passed unless actually executed after the final edit.

---

## 4. Multi-Account Conflict Prevention & Module Seams

This repository is shared across **multiple separate Google Antigravity / AI Studio accounts**.

1. **Check & Claim Before Starting**
   - Read `TASK_HANDOFF.md` and `CURRENT_STATE.md` before touching any file.
   - Only one account should own a given active task at a time. Communicate active scope and touched files in `TASK_HANDOFF.md`.
   - If another account already completed the task, verify it in code/tests and move to the next unfinished task. If histories diverge or conflicts occur, investigate carefully without deleting valid work.

2. **Work Along Natural Module Seams**
   Assign concurrent tasks to **disjoint module domains** whenever possible:
   - **Domain A — Core Topology, Catalog & Persistence**: `src/core/*` (`catalog.rs`, `datasheet.rs`, `electrical.rs`, `netlist.rs`, `persistence.rs`, `explanations.rs`)
   - **Domain B — Analog/Mixed-Signal MNA & Transient Engine**: `src/sim/{linear,workspace,dc,transient,probes}.rs`
   - **Domain C — AVR / MCU Emulation & Toolchain**: `src/sim/avr/*`, `src/sim/mcu_toolchain.rs`
   - **Domain D — App State, Commands & Rendering**: `src/app/*`, `src/render/*`, `src/ui/*`
   - **Shared Integration Bottleneck (`src/main.rs`)**: `src/main.rs` (~3,249 lines) wires UI hit-maps, SDL2 events, keyboard shortcuts, and simulation stepping together. **Only one agent/session should modify `src/main.rs`, `src/app/state.rs`, `src/core/catalog.rs`, or `src/sim/dc.rs` at a time.**

3. **Respect Public Crate Boundaries**
   - `src/lib.rs` exposes only `pub mod core;` and `pub mod sim;`. Keep headless electrical, AVR, and persistence logic inside `core` and `sim` so integration tests (`tests/*.rs`) continue to run without requiring an SDL2 window or display server.
   - Keep SDL2 rendering and event handling in `src/app/`, `src/render/`, `src/ui/`, and `src/main.rs`.

---

## 5. Shared Handoff (`TASK_HANDOFF.md`), Usage-Limit & Continuation Protocol

All essential progress must be recoverable from **GitHub + existing docs + `TASK_HANDOFF.md` + a continuation prompt**, never from an AI account's private chat memory.

### Automatic Usage-Limit & Checkpoint Behavior
- Save checkpoints, run checks, update `TASK_HANDOFF.md`, and commit/push after every meaningful completed task.
- Before starting a large task, ensure the previous checkpoint is saved and split the work if needed.
- If approaching a usage limit (never claim to know exact remaining quota unless exposed by the platform):
  1. Stop accepting large new tasks; finish the smallest safe unit in progress.
  2. Save completed work, run relevant tests, and update `TASK_HANDOFF.md`.
  3. Synchronize with GitHub if safe and possible.
  4. Output a complete, copy-ready **Continuation Prompt** using the template in `TASK_HANDOFF.md` (never just "continue from where I stopped").

### Rules for the Receiving Account
Before writing any code when taking over from a continuation prompt:
1. Read the continuation prompt, `AGENTS.md`, `TASK_HANDOFF.md`, `CURRENT_STATE.md`, and relevant sections of `ROADMAP.md` and `ARCHITECTURE.md`.
2. Inspect actual project files, `git status`, branch, latest local/remote commits, and pull/sync safely.
3. Verify the handoff against actual code and tests—never trust a handoff claim blindly, never repeat completed work, and investigate discrepancies before editing.

---

## 6. Documentation Responsibilities

Keep each root file faithful to its distinct role (do not duplicate files or delete valid entries):
- `AGENTS.md`: Permanent development rules and multi-account collaboration workflow.
- `TASK_HANDOFF.md`: Active multi-account handoff record, exact stopping point, Git sync state, and continuation prompt template.
- `CURRENT_STATE.md`: Compact technical baseline, verified test/build status, known limitations, and next logical task.
- `ROADMAP.md`: Audited completed, in-progress, and planned features.
- `CHANGELOG.md`: Verifiable change history (never fabricated).
- `ARCHITECTURE.md`: Verified system design, module map, and solver pipeline.
- `README.md`: Project overview and local build/run instructions.

### Session Handoff Checklist
Before ending any session:
- [ ] `cargo test --all-targets` and `cargo build --bin pixelcircuit` executed and recorded truthfully (or exact blocker stated).
- [ ] `TASK_HANDOFF.md` and `CURRENT_STATE.md` updated with changed files, test results, exact stopping point, Git state, and next steps.
- [ ] `CHANGELOG.md` (and `ROADMAP.md` / `ARCHITECTURE.md` if applicable) updated truthfully.
- [ ] Continuation prompt generated if handing off or approaching usage limits.

