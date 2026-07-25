# Phase 1.7 Task 9 Template Overlay Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add development overlay artifacts that visualize the real answer-sheet template boundary without depending on OpenCV detecting the complete real sheet grid.

**Architecture:** `omr-engine` keeps an optional OpenCV-only detection overlay writer for candidate reports. The committed real fixture overlays are generated from app-confirmed region/template JSON, because Phase 1.7 Task 8 established that confirmed coordinates, not detector output, are the runtime contract.

**Tech Stack:** Rust/OpenCV feature-gated tests for candidate overlay writer, Python 3 + local OpenCV for deterministic fixture artifact generation, existing JSON template fixtures.

---

## Scope Rules

- Do not make OpenCV part of default runtime.
- Do not add `answer-sheet-engine` as an `omr-engine` dependency.
- Do not require candidate detection to pass for the real fixture overlay.
- Committed overlays must be non-empty PNG artifacts under `fixtures/answer-sheets/real-samples/overlays/`.

## Tasks

### Task 9A: Add OpenCV Candidate Overlay Writer

**Files:**
- Modify: `crates/omr-engine/src/template_detect.rs`
- Modify: `crates/omr-engine/examples/detect_answer_sheet_template.rs`

- [ ] Add a failing `#[cfg(feature = "opencv")]` test that creates a synthetic PNG, calls `write_detection_overlay`, and asserts the overlay PNG is written.
- [ ] Run `rtk cargo test -p omr-engine --features opencv writes_detection_overlay_png` and confirm it fails because `write_detection_overlay` does not exist.
- [ ] Implement `write_detection_overlay` in `template_detect.rs`, drawing candidate rectangles on a color copy of the source image.
- [ ] Update `detect_answer_sheet_template` to accept an optional fourth output path for an overlay.
- [ ] Run `rtk cargo test -p omr-engine --features opencv writes_detection_overlay_png` and `rtk cargo check -p omr-engine --features opencv --example detect_answer_sheet_template`.

### Task 9B: Generate Confirmed Fixture Overlays

**Files:**
- Create: `fixtures/answer-sheets/real-samples/overlays/real-answer-sheet-template-confirmed-overlay.png`
- Create: `fixtures/answer-sheets/real-samples/overlays/real-answer-sheet-regions-overlay.png`

- [ ] Generate `real-answer-sheet-template-confirmed-overlay.png` by drawing all expanded bubble rectangles from `real-answer-sheet-template.json` onto `answer-sheet-template-page1-200dpi.png`.
- [ ] Generate `real-answer-sheet-regions-overlay.png` by drawing all app-provided region rectangles from `real-answer-sheet-regions.json` onto the same source image.
- [ ] Validate both PNGs exist and are larger than zero bytes.

### Task 9C: Verify and Commit

- [ ] Run `rtk cargo fmt --check`.
- [ ] Run `rtk cargo test -p omr-engine --features opencv writes_detection_overlay_png` with the local OpenCV/libclang environment if required.
- [ ] Run `rtk cargo test -p omr-engine --no-default-features`.
- [ ] Commit with `feat: write answer sheet template overlays`.

## Self-Review

- The plan no longer assumes real candidate detection succeeds.
- The confirmed overlay uses the confirmed Task 8 template and region fixtures.
- The `omr-engine` dependency boundary remains unchanged.
