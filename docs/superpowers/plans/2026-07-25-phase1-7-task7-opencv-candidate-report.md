# Phase 1.7 Task 7 OpenCV Candidate Report Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add optional, development-only OpenCV candidate extraction that reads a rendered answer-sheet PNG plus layout hints and emits deterministic candidate report JSON.

**Architecture:** Keep `omr-engine` dependency-safe. Do not depend on `answer-sheet-engine` from `omr-engine`, because `answer-sheet-engine` already depends on `omr-engine`. `omr-engine` owns only image candidate extraction and report serialization. Draft template conversion belongs in a future upper-layer or dev-tool crate.

**Tech Stack:** Rust, optional `opencv` feature, `serde`/`serde_json`, `fusion-core` geometry primitives.

---

### Task 1: Add candidate filtering and report extraction

**Files:**
- Modify: `crates/omr-engine/src/template_detect.rs`

- [ ] **Step 1: Write tests for pure candidate filtering helpers**

Add tests that verify a region inside a group's search region and bubble size bounds is accepted, while an out-of-region or out-of-size region is rejected. These tests do not need native OpenCV at runtime beyond compiling the feature-gated module.

- [ ] **Step 2: Implement pure helpers**

Add helpers:
- `region_is_candidate_for_group(region: Region, group: &DetectionGroupHint) -> bool`
- `rect_to_region(rect: opencv::core::Rect) -> FusionResult<Region>`
- `sort_candidates(candidates: &mut [DetectedBubbleCandidate])`

- [ ] **Step 3: Implement `detect_template_candidates`**

Load grayscale image with OpenCV, check dimensions against hints, threshold, morphologically clean, find contours, convert bounding rects to `Region`, filter by layout groups, sort accepted candidates, and return `TemplateDetectionReport`.

- [ ] **Step 4: Add deterministic count validation**

For every hint group, count accepted candidates and return `FusionError::template_invalid` if the count differs from `expected_rows * expected_columns`. This keeps fixtures deterministic.

- [ ] **Step 5: Verify**

Run:
```bash
rtk cargo test -p omr-engine
rtk cargo test -p omr-engine --features opencv template_detect::tests
```
If the OpenCV command is blocked by missing `libclang.dylib`, record the environment blocker and rely on default tests plus code review.

---

### Task 2: Add candidate detection example CLI

**Files:**
- Modify: `crates/omr-engine/Cargo.toml`
- Create: `crates/omr-engine/examples/detect_answer_sheet_template.rs`

- [ ] **Step 1: Add example metadata**

Add:
```toml
[[example]]
name = "detect_answer_sheet_template"
required-features = ["opencv"]
```

- [ ] **Step 2: Implement CLI**

Usage:
```text
cargo run -p omr-engine --features opencv --example detect_answer_sheet_template -- <image.png> <hints.json> <report.json>
```

The CLI loads hints, runs `detect_template_candidates`, serializes pretty JSON to the output path, and prints a concise summary.

- [ ] **Step 3: Verify**

Run:
```bash
rtk cargo check -p omr-engine --features opencv --example detect_answer_sheet_template
```
If blocked by missing `libclang.dylib`, record the blocker.

---

### Task 3: Commit and review

**Files:**
- Modify: `crates/omr-engine/src/template_detect.rs`
- Modify: `crates/omr-engine/Cargo.toml`
- Create: `crates/omr-engine/examples/detect_answer_sheet_template.rs`
- Create: `docs/superpowers/plans/2026-07-25-phase1-7-task7-opencv-candidate-report.md`

- [ ] **Step 1: Run default validation**

Run:
```bash
rtk cargo fmt --check
rtk cargo test -p omr-engine
rtk git status --short
```

- [ ] **Step 2: Commit**

Run:
```bash
git add crates/omr-engine/src/template_detect.rs crates/omr-engine/Cargo.toml crates/omr-engine/examples/detect_answer_sheet_template.rs docs/superpowers/plans/2026-07-25-phase1-7-task7-opencv-candidate-report.md
git commit -m "feat: detect answer sheet template candidates"
```

- [ ] **Step 3: Request review**

Request spec compliance review and code quality review. The critical review criteria are: no dependency cycle, OpenCV stays optional, default runtime path unchanged, deterministic JSON report interface, and clear environment blocker notes.
