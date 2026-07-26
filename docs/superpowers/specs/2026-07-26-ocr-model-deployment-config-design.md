# OCR Model Deployment Configuration Design

## Purpose

EduFusion now has a non-default `franken-ocr` backend that can run real OCR when an operator-provisioned `.focrq` model is available. The current integration already preserves the important runtime boundary: EduFusion production code never downloads models, and the `franken-ocr` dependency remains feature-gated.

This design adds the deployment layer needed for local runtime bundles, Linux/macOS/Windows installations, and Docker/server deployments. The first implementation should provide one unified model-directory configuration and readiness check. Model downloading may be supported only through an explicit maintenance command, never as an implicit side effect of service startup or request handling.

## Goals

1. Provide a cross-platform model directory resolution policy for OCR models.
2. Support runtime bundles such as `edu-fusion-runtime/models/ocr` without putting large model files in Git.
3. Preserve offline, operator-owned model management for production.
4. Add a clear operator status/check flow that reports whether the configured OCR model is ready, missing, or invalid.
5. Allow an explicit maintenance CLI to pull models for development or deployment scripts.
6. Keep default builds light and keep all real OCR code behind the existing non-default `franken-ocr` feature.

## Non-goals

1. Do not commit `.focrq` model files to the EduFusion repository.
2. Do not download OCR models during HTTP/API request handling.
3. Do not silently download models during normal service startup.
4. Do not mutate upstream `franken_ocr`, `frankentorch`, `frankensqlite`, or `asupersync` repositories.
5. Do not remove the existing explicit model path and registry APIs.
6. Do not make `franken-ocr` a default feature.

## Deployment shapes

EduFusion should support three deployment shapes under one policy.

### Runtime bundle

A packaged local or server bundle may use this structure:

```text
edu-fusion-runtime/
├── bin/
│   └── edufusion-server
├── config/
│   └── edufusion.toml
└── models/
    └── ocr/
        ├── manifest.json
        └── unlimited-ocr.v0.7.0.int8.focrq
```

The bundle model directory should be resolvable relative to the executable or explicit configuration, not relative to the source checkout.

### Platform installation

Formal platform defaults should be documented and supported as fallback roots:

| Platform | Default OCR model directory |
| --- | --- |
| Linux | `/var/lib/edufusion/models/ocr` |
| macOS | `~/Library/Application Support/EduFusion/models/ocr` |
| Windows | `%ProgramData%\\EduFusion\\models\\ocr` |

These paths are fallbacks. Operators can override them for managed deployments.

### Docker/server deployment

Docker and orchestrated deployments should mount a model volume and point EduFusion at it explicitly:

```bash
EDUFUSION_OCR_MODEL_DIR=/models/ocr
```

The container image should not need to contain the large `.focrq` file unless the operator intentionally builds an offline image with bundled artifacts.

## Configuration model

Add a feature-gated deployment configuration type, conceptually:

```rust
pub struct FrankenModelDeploymentConfig {
    pub explicit_roots: Vec<PathBuf>,
    pub bundle_root: Option<PathBuf>,
    pub use_platform_defaults: bool,
    pub use_upstream_cache_fallback: bool,
    pub manifest_path: Option<PathBuf>,
    pub require_sha256: bool,
}
```

The exact names may change during implementation, but the semantics should remain stable.

### Root resolution priority

OCR model roots should be resolved in this order:

1. Explicit roots from library/API configuration.
2. `EDUFUSION_OCR_MODEL_DIR`, split by the platform path separator.
3. Bundle-relative root, normally `<bundle_root>/models/ocr`.
4. Platform default root.
5. Upstream `franken_ocr` cache fallback, only when enabled.

This order gives production deployments precise control, keeps local bundles easy to manage, and preserves current development compatibility with `focr pull` cache locations.

## Manifest and verification

The model directory may contain an EduFusion-owned `manifest.json` with model metadata:

```json
{
  "models": [
    {
      "model": "unlimited-ocr",
      "license_notice": "operator-approved model artifact",
      "quants": {
        "int8": {
          "focrq": {
            "filename": "unlimited-ocr.v0.7.0.int8.focrq",
            "size": 4157448783,
            "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
          }
        }
      }
    }
  ]
}
```

Production deployments should enable SHA-256 verification. Development can keep unchecked presence mode for local experiments, but the status output must make the verification level visible.

## Status and startup behavior

Normal status and startup checks must be read-only.

Expected statuses:

- `ready`: model found and verification policy satisfied.
- `missing`: no model file found in resolved roots.
- `invalid`: a file exists but size or SHA-256 verification fails.

A service or API process should fail closed when real OCR is required but the selected model is missing or invalid. It should not download as a side effect. Error output should include searched roots and the next operator action.

## Explicit maintenance CLI

EduFusion may add a maintenance CLI surface that can download models, but only when explicitly invoked:

```bash
edufusion model status ocr
edufusion model pull ocr --model unlimited-ocr --quant int8 --output /models/ocr
edufusion model verify ocr --model unlimited-ocr --quant int8
```

Rules for `model pull`:

1. It is never called from request handling.
2. It is never called implicitly by `model status` unless a future flag such as `--pull-if-missing` is explicitly passed.
3. It should use upstream `franken_ocr::dist::pull` or the `focr` distribution path only inside this maintenance command boundary.
4. It should install into an operator-selected directory or a documented deployment root.
5. It should verify the downloaded artifact before reporting success.

The first implementation may defer `model pull` if necessary, but the design reserves the boundary so later automation does not leak into production runtime code.

## Testing strategy

1. Unit tests for root resolution priority using temporary directories and scoped environment variables.
2. Unit tests for platform default path construction using injectable platform/home/program-data values where practical.
3. Registry tests proving manifest SHA-256 validation still fails closed.
4. Example or CLI tests proving missing-model status lists resolved roots and does not download.
5. Feature-boundary checks proving default `ocr-runtime` builds do not pull `franken_ocr`.
6. Ignored real OCR smoke test remains operator-gated by a real `.focrq` path.

## Documentation updates

Update the OCR runtime module documentation with:

1. Runtime bundle directory example.
2. Linux/macOS/Windows default directories.
3. Docker volume example.
4. Status/check commands.
5. Explicit statement that production startup checks never auto-download models.
6. Explicit maintenance command examples for model pulling, if implemented.

## Success criteria

1. Operators have one documented place to put OCR models for each deployment shape.
2. EduFusion can report model readiness without network access.
3. Real OCR remains non-default and feature-gated.
4. Production startup and request handling never initiate model downloads.
5. A future explicit maintenance CLI can download and verify models without weakening the runtime boundary.
