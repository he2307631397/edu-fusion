# Vision Service Dev Dotenv Loading Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make local development startup automatically load `services/vision-service/.env` while keeping production/release builds from reading disk secrets.

**Architecture:** Add a small env-loading helper in `services/vision-service/src/config.rs`. In debug builds, `main` calls it before reading `ServiceConfig` or validating startup secrets. The helper discovers `.env` from cwd/current executable ancestors, loads key-value pairs only when the process env does not already contain that key, and never logs or returns values.

**Tech Stack:** Rust stdlib, `dotenvy` for safe process env loading, existing config discovery patterns.

---

### Task 1: Add dev dotenv parser tests

**Files:**
- Modify: `services/vision-service/src/config.rs`

- [ ] Add unit tests under the existing `#[cfg(test)] mod tests`:
  - Finds `services/vision-service/.env` from a `target/debug` root.
  - Parses unquoted and quoted values.
  - Does not override variables already present in the supplied env map.
  - Ignores comments and blank lines.

- [ ] Run: `rtk cargo test -p vision-service config::tests::dev_dotenv`
- [ ] Expected: fail because helper functions do not exist.

### Task 2: Implement debug-only dotenv loading helper

**Files:**
- Modify: `services/vision-service/src/config.rs`
- Modify: `services/vision-service/src/main.rs`

- [ ] Add `load_development_dotenv()` compiled for debug builds.
- [ ] Add no-op `load_development_dotenv()` compiled for non-debug builds.
- [ ] Implement path discovery from cwd and current executable ancestors:
  - `services/vision-service/.env`
  - `.env` when cwd is already the service directory
- [ ] Parse simple dotenv lines and set only missing env vars using `std::env::set_var`.
- [ ] Call helper at the beginning of `main`, before `ServiceConfig::from_process_args`.

### Task 3: Verify and commit

**Files:**
- Modify: `services/vision-service/src/config.rs`
- Modify: `services/vision-service/src/main.rs`
- Create: `docs/superpowers/plans/2026-07-27-vision-service-dev-dotenv-loading.md`

- [ ] Run: `rtk cargo fmt --check && rtk cargo test -p vision-service && rtk cargo check -p vision-service --features franken-ocr`
- [ ] Run a smoke startup from `target/debug` with COS secret env unset. Expected result should not be `cos.enabled must be true`; with `.env` loaded it should proceed to the next configured startup gate without printing secrets.
- [ ] Commit only source/tests/plan files, never `services/vision-service/.env` or local config.
