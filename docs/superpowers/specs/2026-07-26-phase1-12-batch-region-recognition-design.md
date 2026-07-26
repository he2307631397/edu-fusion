# Phase 1.12 Batch Region Recognition Design

## Purpose

Phase 1.11 made `services/vision-service` deployable with strict TOML configuration, env-only Tencent COS credentials, COS object reads, OCR model configuration, and Docker deployment. Phase 1.12 should expose a business-facing batch region recognition flow for answer sheets stored in COS.

The service should let an application submit a batch of answer sheets with application-owned region coordinates and optional batch-level recognition rules. `vision-service` downloads or streams each source image from COS, crops requested regions, archives the cropped images for later manual correction, recognizes OCR and OMR regions, and returns structured per-sheet and per-region results.

This phase deliberately chooses a hybrid rule model: request-provided rules are preferred for accuracy and fast business iteration, while a service-side rule registry remains available as a fallback and as a future place to promote stable rules.

## Current-state audit

Files and docs inspected before this design:

- `crates/fusion-api/src/answer_sheet.rs`: current stable v1 DTOs cover single answer-sheet recognition and use strict `serde(deny_unknown_fields)` DTOs.
- `crates/fusion-api/src/service.rs`: current API service composes local file recognition for the existing endpoint.
- `services/vision-service/src/server/reqsp.rs`: service-local HTTP request wrappers convert transport JSON into `fusion-api` DTOs.
- `services/vision-service/src/server/handlers.rs`: current handlers expose health and `/v1/answer-sheets:recognize` wiring.
- `services/vision-service/src/cos.rs`: current service-local COS adapter supports env-only credentials and object reads, but not uploads.
- `docs/20-modules/answer-sheet-engine/README.md`: the existing answer-sheet template model owns template DTOs and template JSON loading.
- `docs/superpowers/specs/2026-07-25-phase1-8-template-schema-tooling-design.md`: the existing template schema intentionally avoided OCR region and business workflow expansion.

## Goals

1. Add a new batch region recognition contract for `vision-service`.
2. Support multiple answer sheets in one request.
3. Keep one top-level `template_id` per request because one batch uses one answer-sheet template.
4. Allow every sheet to carry its own business identifier.
5. Allow every sheet to provide its own region coordinates.
6. Allow the request to include batch-level OCR and OMR recognition rules keyed by `region_type`.
7. Prefer request-provided rules and fall back to a service-side region rule registry.
8. Download or stream COS source images with memory and temporary-file thresholds, not a mandatory full-image temp-file flow.
9. Crop every requested region and upload the crop archive to COS for later manual correction.
10. Return structured batch, sheet, and region statuses with recognition values, confidence, warnings, errors, rule source, and archive references.
11. Keep existing `/v1/answer-sheets:recognize` behavior working.

## Non-goals

Phase 1.12 must not implement or introduce:

1. Fully automatic OMR bubble detection from only a large region with no rules.
2. A visual template annotation UI.
3. A manual correction database or correction workflow state machine.
4. Authentication, authorization, tenant policy, or business user models.
5. Scoring, answer keys, grading, school, class, or student database models.
6. Multipart HTTP upload.
7. Public remote URL ingestion.
8. Async job queues.
9. OCR model downloads during startup, health checks, status checks, or request handling.
10. Calls to `franken_ocr::dist::pull` from EduFusion runtime paths.
11. Mutation of `FOCR_*` environment variables.
12. Tencent COS secrets in TOML, request JSON, response JSON, logs, sample files, or committed fixtures.
13. Breaking changes to the existing answer-sheet recognition endpoint.

## Recommended approach

Use a new service route and a new strict request/response contract that is separate from the existing template-style answer-sheet endpoint.

Rejected alternatives:

| Approach | Decision | Reason |
| --- | --- | --- |
| Force the new flow into `/v1/answer-sheets:recognize` | Rejected | The existing endpoint is single-image and template-ref oriented. Batch region recognition has different request shape, storage behavior, and archive requirements. |
| Require callers to send exact OMR bubble coordinates | Rejected | The business side cannot reliably provide bubbles and should not own OMR internals. |
| Rely only on a service-side rule registry | Rejected | It slows business iteration and prevents applications from passing rule details they already know for a batch. |
| Use request-provided rules first with registry fallback | Recommended | It improves recognition accuracy, keeps the business request self-contained, and still supports promotion of stable rules into service config. |

## Public HTTP route

Add a new route:

```text
POST /v1/answer-sheet-regions:recognize
```

The route belongs to `vision-service` because this phase requires COS read/write behavior, crop archiving, resource limits, and service-local deployment configuration. Stable DTOs may be added to `fusion-api` if the implementation plan proves they are useful for SDK/API sharing, but service-local wrappers should still own transport-specific request parsing.

The existing route remains unchanged:

```text
POST /v1/answer-sheets:recognize
```

## Request contract

The request is batch-oriented. One request has one template and many sheets.

```json
{
  "request_id": "req-001",
  "template_id": "template-a-v1",
  "recognition_rules": {
    "student_name": {
      "method": "ocr",
      "ocr_profile": "printed_text"
    },
    "choice_block_1_20": {
      "method": "omr",
      "layout": {
        "question_count": 20,
        "options": ["A", "B", "C", "D"],
        "orientation": "vertical",
        "multi_select": false,
        "question_order": "top_to_bottom",
        "option_order": "left_to_right"
      }
    }
  },
  "sheets": [
    {
      "sheet_id": "exam-paper-001",
      "business_id": "biz-2026-001",
      "oss_key": "answer-sheets/001.png",
      "regions": [
        {
          "region_id": "student_name",
          "region_type": "student_name",
          "method": "ocr",
          "region": { "x": 100, "y": 80, "width": 300, "height": 80 }
        },
        {
          "region_id": "choices_1_20",
          "region_type": "choice_block_1_20",
          "method": "omr",
          "region": { "x": 100, "y": 300, "width": 1200, "height": 600 }
        }
      ]
    }
  ]
}
```

Rules:

1. `request_id` is required and must be non-empty.
2. `template_id` is required and applies to every sheet in the batch.
3. `recognition_rules` is optional but recommended. It is keyed by `region_type`.
4. `sheets` must be non-empty and is bounded by service config.
5. `sheet_id` is required and must be unique within the request.
6. `business_id` is optional. It is echoed unchanged for application correlation.
7. `oss_key` is required and is resolved through the configured COS input prefix.
8. `regions` must be non-empty and is bounded by service config.
9. `region_id` must be unique within one sheet.
10. `region_type` is controlled by request rules or registry rules.
11. `method` must be `ocr` or `omr`.
12. `region` uses original-image pixel coordinates. `x` and `y` are the top-left corner. `width` and `height` must be positive.
13. Unknown JSON fields should be rejected.

## Recognition rules

Rules are batch-level because every sheet in the request uses the same template.

### Rule source precedence

For each region:

1. Use `recognition_rules[region_type]` from the request when present and valid.
2. Otherwise use service registry rule matching `template_id + region_type`.
3. If neither exists, the region result is `failed` with `missing_rule`.

The response must expose `rule_source` as one of:

- `request`
- `registry`
- `missing`

The service may also include a rule hash or rule version in debug/evidence fields. It must not log raw sensitive request content beyond normal structured diagnostics.

### OCR rule shape

OCR rules describe text recognition behavior, not model paths or secrets.

```json
{
  "method": "ocr",
  "ocr_profile": "printed_text",
  "language_hint": "zh-Hans",
  "normalize_whitespace": true
}
```

Allowed fields:

- `method`: must be `ocr`.
- `ocr_profile`: logical profile such as `printed_text`, `handwritten_text`, `student_id`, or `subjective_text`.
- `language_hint`: optional recognition hint.
- `normalize_whitespace`: optional text post-processing flag.

OCR rules must not contain filesystem paths, model directories, COS credentials, or environment variable names.

### OMR rule shape

OMR rules describe how to expand a caller-provided large region into bubble groups.

```json
{
  "method": "omr",
  "layout": {
    "question_count": 20,
    "options": ["A", "B", "C", "D"],
    "orientation": "vertical",
    "multi_select": false,
    "question_order": "top_to_bottom",
    "option_order": "left_to_right",
    "bubble_shape": "circle",
    "threshold_policy": "auto"
  }
}
```

Allowed fields:

- `method`: must be `omr`.
- `question_count`: positive integer.
- `options`: non-empty list of unique labels.
- `orientation`: `horizontal` or `vertical`.
- `multi_select`: boolean.
- `question_order`: `top_to_bottom` or `left_to_right`.
- `option_order`: `left_to_right` or `top_to_bottom`.
- `bubble_shape`: optional `circle`, `square`, or `unknown`.
- `threshold_policy`: optional `auto` or `fixed`.
- `fixed_threshold`: required only when `threshold_policy` is `fixed`.

The first implementation should keep OMR layout expansion deterministic and rule-driven. If a rule cannot confidently map the large region into bubbles, the region should return `needs_review` or `failed` with a stable warning/error code rather than silently guessing.

## Service-side rule registry

The registry is a local strict config file loaded by `vision-service` at startup or request processor construction. It is a fallback, not the only rule source.

Conceptual config shape:

```toml
[region_rules]
path = "/etc/edufusion/region-rules.toml"
allow_request_rules = true
prefer_request_rules = true
```

Conceptual rule registry shape:

```toml
[[templates]]
template_id = "template-a-v1"

[templates.rules.student_name]
method = "ocr"
ocr_profile = "printed_text"

[templates.rules.choice_block_1_20]
method = "omr"
question_count = 20
options = ["A", "B", "C", "D"]
orientation = "vertical"
multi_select = false
question_order = "top_to_bottom"
option_order = "left_to_right"
threshold_policy = "auto"
```

Rules:

1. Unknown registry fields fail loading.
2. Duplicate `template_id + region_type` rules fail loading.
3. Invalid rule definitions fail loading or fail request validation before image processing.
4. The registry must not contain COS credentials or OCR model paths.
5. Request rules may be disabled by config for locked-down deployments, but the default for Phase 1.12 is to allow them.

## Source image acquisition and resource strategy

The service should not require every source answer sheet to be downloaded to a local temporary file before processing. The design is resource-first:

1. Use COS `get_object` into memory when the object is within `max_source_image_bytes_in_memory` and the active batch stays within `max_batch_bytes_in_memory`.
2. Spill to a temporary file when an object exceeds the in-memory threshold or when batch memory pressure would exceed the configured limit.
3. Decode each source image once per sheet.
4. Reuse the decoded image for all regions of that sheet.
5. Delete non-archive temporary files at the end of each sheet or request.
6. Bound concurrent sheet processing with `max_concurrent_sheets`.

Recommended service config additions:

```toml
[region_recognition]
enabled = true
max_sheets_per_request = 50
max_regions_per_sheet = 100
max_source_image_bytes_in_memory = 10485760
max_batch_bytes_in_memory = 67108864
max_concurrent_sheets = 4
temp_dir = "/tmp/edufusion/vision-service/regions"
archive_prefix = "vision/region-archive/"
```

The implementation may start with in-memory object reads plus explicit size checks if COS metadata is available, then add spill-to-file when needed by tests and runtime limits. The contract must preserve the resource strategy even if the first code slice implements a smaller internal mechanism.

## Crop archive behavior

Every requested region should be cropped and archived for manual correction unless the source image cannot be acquired or decoded.

Archive object key should be deterministic and safe:

```text
{archive_prefix}/{template_id}/{request_id}/{sheet_id}/{region_id}.png
```

Rules:

1. Crops are encoded as PNG for stable manual review.
2. Archive upload uses the service COS adapter. Phase 1.12 must extend the adapter with `put_object` or equivalent upload capability.
3. Archive keys must be normalized to reject leading slashes and `..` path segments.
4. Existing objects should be overwritten or versioned according to config. Default should be overwrite-safe by including `request_id` in the path.
5. Crop archive failures should mark the region `needs_review` or `failed` depending on whether recognition can still proceed. The response must include the archive error.
6. The archive reference is returned as an object key or service-local object reference, not a signed URL in this phase.

## Processing flow

```text
HTTP request
  -> strict JSON parse
  -> batch request validation
  -> load request rules and registry fallback rules once
  -> process sheets with bounded concurrency
       -> acquire source image from COS using memory/spill policy
       -> decode source once
       -> validate each region against image bounds
       -> crop region
       -> upload crop archive
       -> resolve rule for region_type
       -> dispatch OCR or OMR recognizer
       -> collect region result
  -> aggregate sheet statuses
  -> aggregate batch status
  -> return JSON envelope
```

A structural request error, such as malformed JSON or duplicate `sheet_id`, should fail the entire request before image processing. A per-sheet COS or decode error should fail that sheet but should not prevent other sheets from being processed. A per-region rule or recognition error should fail that region but should not prevent sibling regions from being processed.

## Response contract

Top-level response:

```json
{
  "api_version": "v1",
  "request_id": "req-001",
  "status": "partial_success",
  "result": {
    "template_id": "template-a-v1",
    "sheets": [
      {
        "sheet_id": "exam-paper-001",
        "business_id": "biz-2026-001",
        "oss_key": "answer-sheets/001.png",
        "status": "recognized",
        "image_size": { "width": 2480, "height": 3508 },
        "regions": [
          {
            "region_id": "student_name",
            "region_type": "student_name",
            "method": "ocr",
            "status": "recognized",
            "rule_source": "request",
            "archive_ref": "vision/region-archive/template-a-v1/req-001/exam-paper-001/student_name.png",
            "value": "张三",
            "selected": [],
            "confidence": 0.94,
            "warnings": [],
            "error": null,
            "evidence": []
          }
        ],
        "warnings": []
      }
    ],
    "warnings": []
  },
  "error": null
}
```

Status values:

- Batch status: `succeeded`, `partial_success`, or `failed`.
- Sheet status: `recognized`, `partial_success`, or `failed`.
- Region status: `recognized`, `needs_review`, `failed`, or `skipped`.

Region values:

- OCR regions use `value` for recognized text and leave `selected` empty.
- OMR regions use `selected` for selected options and may leave `value` empty or use a normalized string for convenience.
- Confidence is a normalized `0.0..1.0` value when available.
- Evidence may include bubble-level OMR evidence, OCR text box evidence, threshold metrics, or warning codes.

## Error handling

Stable error and warning codes should be introduced for common cases:

- `duplicate_sheet_id`
- `duplicate_region_id`
- `too_many_sheets`
- `too_many_regions`
- `invalid_region_geometry`
- `region_out_of_bounds`
- `cos_input_not_found`
- `cos_read_failed`
- `image_decode_failed`
- `crop_failed`
- `archive_upload_failed`
- `missing_rule`
- `method_rule_mismatch`
- `invalid_ocr_rule`
- `invalid_omr_rule`
- `ocr_failed`
- `omr_failed`
- `low_confidence`

Malformed JSON should return a transport-level HTTP error in the same style as existing handlers. Valid JSON with per-sheet or per-region failures should return a normal JSON envelope with `partial_success` or `failed` status.

## Module boundaries

Preferred placement:

```text
services/vision-service/src/
├── cos.rs                         # extend with upload behavior
├── config.rs                      # add region recognition resource/rule config
├── region_rules.rs                # service-local rule registry and validation
├── region_recognition.rs          # batch orchestration, crop/archive, dispatch
└── server/
    ├── handlers.rs                # new route handler
    ├── mod.rs                     # route registration
    └── reqsp.rs                   # strict HTTP request/response wrappers if service-local
```

Reusable basics may be placed under `crates/` only when they are not service deployment concerns. The first implementation should avoid moving COS, temp-file policy, or archive upload into public crates.

`omr-engine` must not depend on `ocr-runtime`, `answer-sheet-engine`, `fusion-api`, `fusion-sdk`, or `vision-service`. Any OMR region adapter should depend on `omr-engine` from service or runtime composition code, not the other way around.

## Testing strategy

Use TDD and deterministic fixtures.

Minimum tests:

1. Strict request JSON rejects unknown fields.
2. Duplicate `sheet_id` fails before image processing.
3. Duplicate `region_id` within one sheet fails before image processing.
4. Too many sheets and too many regions fail with stable codes.
5. Request rule is preferred over registry rule and response reports `rule_source = request`.
6. Registry rule is used when request rule is absent and response reports `rule_source = registry`.
7. Missing rule produces a region-level `missing_rule` failure.
8. Method/rule mismatch produces `method_rule_mismatch`.
9. Region out of image bounds produces `region_out_of_bounds`.
10. One decoded source image is shared across multiple regions in a sheet.
11. COS adapter upload normalizes archive keys and rejects `..` segments.
12. Crop archive returns a deterministic archive key.
13. Per-region failure does not fail sibling regions.
14. Per-sheet COS failure does not fail sibling sheets.
15. Batch status becomes `partial_success` when only some sheets or regions fail.
16. OCR region dispatch works with deterministic or fixture OCR backend in default-light tests.
17. OMR rule expansion works with a deterministic fixture and returns selected options.
18. Existing `/v1/answer-sheets:recognize` tests still pass.
19. Default builds remain light and do not enable `franken-ocr` by default.
20. Feature-gated OCR tests still pass when `--features franken-ocr` is enabled.
21. Grep/static checks prove no `franken_ocr::dist::pull` runtime call and no `FOCR_*` mutation.
22. Grep/static checks prove COS secrets are not accepted in request DTOs or sample config files.

## Documentation outputs

Create or update:

- `docs/superpowers/specs/2026-07-26-phase1-12-batch-region-recognition-design.md`
- `docs/README.md`
- Later implementation may add `docs/40-services/vision-service/README.md` updates and example request/response fixtures.

## Success criteria

Phase 1.12 design is complete when:

1. This spec is committed and linked from `docs/README.md`.
2. The design explicitly supports batch answer sheets.
3. The design includes per-sheet business IDs.
4. The design uses one top-level `template_id` per batch.
5. The design supports request-provided rules and service registry fallback.
6. The design does not require mandatory full-image downloads to temp files.
7. The design includes crop archive upload requirements.
8. The design preserves existing endpoint behavior and default-light OCR feature boundaries.

Implementation must not begin until this spec is reviewed and an implementation plan is written.
