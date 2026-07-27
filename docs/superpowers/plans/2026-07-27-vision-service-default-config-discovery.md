# Vision Service Default Config Discovery Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the vision-service binary automatically load the local `vision-service.toml` when no explicit config path is provided.

**Architecture:** Keep `ServiceConfig::from_args_and_env` deterministic for tests and library callers. Add a small startup-facing constructor that accepts an optional discovered default config path, and have `main.rs` use repository/service-relative default candidates.

**Tech Stack:** Rust, existing `toml` config loader, existing `config_file.rs` integration tests.

---

### Task 1: Add default config path discovery for startup

**Files:**
- Modify: `services/vision-service/src/config.rs`
- Modify: `services/vision-service/src/main.rs`
- Test: `services/vision-service/tests/config_file.rs`

- [ ] **Step 1: Write failing tests**

Add tests that prove a default config file is used only when no CLI/env config was provided, and CLI/env still win.

- [ ] **Step 2: Verify RED**

Run:

```bash
rtk cargo test -p vision-service --test config_file default_config
```

Expected: fail because the new constructor/discovery behavior does not exist.

- [ ] **Step 3: Implement minimal code**

Add an injectable helper in `ServiceConfig` that takes `default_config_path: Option<PathBuf>`. Use it from a new `from_process_args` method. Keep existing `from_args_and_env` unchanged for deterministic tests.

- [ ] **Step 4: Wire startup**

Change `main.rs` to call `ServiceConfig::from_process_args(std::env::args())`.

- [ ] **Step 5: Verify GREEN**

Run:

```bash
rtk cargo fmt --check
rtk cargo test -p vision-service --test config_file default_config
rtk cargo test -p vision-service --test config_file
rtk cargo check -p vision-service --features franken-ocr
```

Expected: all pass.

- [ ] **Step 6: Commit**

```bash
git add services/vision-service/src/config.rs services/vision-service/src/main.rs services/vision-service/tests/config_file.rs docs/superpowers/plans/2026-07-27-vision-service-default-config-discovery.md
git commit -m "feat: load default vision service config"
```

