# Vision Service OCR Status and Default Enablement Design

## Goal

Expose non-sensitive OCR startup/model readiness information through the existing readiness endpoint and make answer-sheet region recognition OCR support enabled by default.

## Approved approach

Extend `GET /readyz` instead of adding a new endpoint. This keeps liveness/readiness semantics simple for deployment systems while giving operators enough information to confirm that OCR warmup succeeded. The response must not include COS credentials, bucket/domain values, local model paths, or cache directories.

## Readiness response

`/readyz` will continue to return:

- `200` with `status = "ready"` when the service is ready.
- `503` with `status = "warming"` when a router is explicitly built in warming state.

The JSON body will gain an optional `ocr` object:

```json
{
  "status": "ready",
  "service": "vision-service",
  "ocr": {
    "enabled": true,
    "backend": "franken",
    "warmup": "succeeded",
    "model_loaded": true
  }
}
```

For non-Franken or disabled/test routers, the object can report safe generic values such as `enabled: false`, `backend: "none"`, `warmup: "not_applicable"`, and `model_loaded: false`. For a warming state, `warmup` is `"warming"` and `model_loaded` is `false` unless the caller explicitly supplies different safe status data.

## Default OCR support

`RegionRecognitionConfig::default().enabled` will become `true`. This means the binary default enables `/v1/answer-sheet-regions:recognize` with OCR support and the existing startup validation applies. Production-like startup remains fail-closed when required COS credentials or local OCR model configuration are missing.

## Data flow

During router construction, the configured Franken OCR backend performs startup warmup before the router is returned. If warmup succeeds, the same backend instance is stored in the region OCR recognizer, so `model_loaded` can be truthfully reported as `true` without exposing path details. If warmup is disabled, the status reports `warmup: "disabled"` and `model_loaded: false` because the first real OCR request may still pay the lazy model load cost.

## Error handling and privacy

Startup failures still abort router construction rather than serving a degraded upstream fallback. `/readyz` only reports coarse status enums and booleans. It must not serialize model paths, COS bucket names, COS domains, environment variable values, or local filesystem directories.

## Testing

Add HTTP tests for `/readyz` JSON fields in ready and warming states. Add config tests confirming region recognition is enabled by default and that OCR warmup/timeouts retain their previous defaults. Existing Franken OCR warmup and timeout tests remain the behavioral gate for actual model loading and bounded calls.
