# Phase 1 Answer Sheet Scaffold Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Create a minimal, compile-ready Rust workspace foundation for EduFusion Phase 1 answer-sheet recognition.

**Architecture:** The scaffold separates platform types, exam orchestration, OMR recognition, answer-sheet templates, API models, and SDK entrypoints into focused crates. The first commit defines boundaries and smoke tests only, leaving actual OMR algorithms for the next phase after the user adds reference project documents.

**Tech Stack:** Rust 2021 edition, Cargo workspace, standard library only for the initial scaffold.

---

## File Structure

- Create `Cargo.toml`: workspace members and shared package metadata.
- Create `crates/fusion-core`: shared errors, confidence, region, and evidence types.
- Create `crates/omr-engine`: OMR engine facade and request/result types.
- Create `crates/answer-sheet-engine`: answer-sheet template and recognition aggregation types.
- Create `crates/exam-runtime`: orchestration crate depending on OMR and answer-sheet crates.
- Create `crates/fusion-api`: API boundary models.
- Create `crates/fusion-sdk`: SDK entrypoint crate.
- Create `docs/00-overview/module-boundaries.md`: explains current scaffold boundaries and next-step extension points.

### Task 1: Workspace Manifest

**Files:**
- Create: `Cargo.toml`

- [ ] **Step 1: Write workspace manifest**

```toml
[workspace]
resolver = "2"
members = [
    "crates/fusion-core",
    "crates/omr-engine",
    "crates/answer-sheet-engine",
    "crates/exam-runtime",
    "crates/fusion-api",
    "crates/fusion-sdk",
]

[workspace.package]
edition = "2021"
license = "Apache-2.0"
repository = "https://github.com/1jehuang/edu-fusion"
readme = "README.md"

[workspace.lints.rust]
unsafe_code = "forbid"
```

- [ ] **Step 2: Verify manifest parses after crates exist**

Run: `rtk cargo metadata --no-deps`
Expected: command succeeds after Task 2 creates member crates.

### Task 2: Core Crate

**Files:**
- Create: `crates/fusion-core/Cargo.toml`
- Create: `crates/fusion-core/src/lib.rs`

- [ ] **Step 1: Write failing smoke test inside `fusion-core`**

```rust
#[test]
fn confidence_accepts_values_between_zero_and_one() {
    let confidence = Confidence::new(0.95).expect("valid confidence");
    assert_eq!(confidence.value(), 0.95);
}
```

Run: `rtk cargo test -p fusion-core confidence_accepts_values_between_zero_and_one`
Expected: fails before `Confidence` exists.

- [ ] **Step 2: Implement minimal shared types**

Define `Confidence`, `Region`, `Evidence`, `FusionError`, and `FusionResult` in `src/lib.rs`.

- [ ] **Step 3: Run core tests**

Run: `rtk cargo test -p fusion-core`
Expected: all core tests pass.

### Task 3: Phase 1 Crates

**Files:**
- Create: `crates/omr-engine/Cargo.toml`
- Create: `crates/omr-engine/src/lib.rs`
- Create: `crates/answer-sheet-engine/Cargo.toml`
- Create: `crates/answer-sheet-engine/src/lib.rs`
- Create: `crates/exam-runtime/Cargo.toml`
- Create: `crates/exam-runtime/src/lib.rs`

- [ ] **Step 1: Write smoke tests for public boundaries**

Each crate exposes a minimal type that can be constructed and reports its crate purpose.

- [ ] **Step 2: Implement minimal public APIs**

Add placeholder-free types such as `OmrEngine`, `AnswerSheetTemplate`, and `ExamRuntime` without algorithm implementation.

- [ ] **Step 3: Run phase 1 tests**

Run: `rtk cargo test -p omr-engine -p answer-sheet-engine -p exam-runtime`
Expected: all tests pass.

### Task 4: API, SDK, and Docs

**Files:**
- Create: `crates/fusion-api/Cargo.toml`
- Create: `crates/fusion-api/src/lib.rs`
- Create: `crates/fusion-sdk/Cargo.toml`
- Create: `crates/fusion-sdk/src/lib.rs`
- Create: `docs/00-overview/module-boundaries.md`

- [ ] **Step 1: Add minimal API and SDK boundary crates**

Expose `ApiVersion` and `EduFusionClient` as compile-ready entrypoints.

- [ ] **Step 2: Document scaffold boundaries**

Write `docs/00-overview/module-boundaries.md` explaining each crate and why OMR implementation is intentionally deferred.

- [ ] **Step 3: Verify full workspace**

Run: `rtk cargo fmt --check && rtk cargo test --workspace && rtk cargo metadata --no-deps`
Expected: all commands pass.

- [ ] **Step 4: Commit scaffold**

Run: `git add Cargo.toml crates docs && git commit -m "chore: scaffold phase 1 rust workspace"`
Expected: commit created on `dev`.
