# fusion-sdk

`fusion-sdk` provides lightweight client-side helpers for constructing EduFusion API DTOs.

## Phase 1.9 scope

- Expose the canonical answer-sheet recognition path constant.
- Build `RecognizeAnswerSheetApiRequest` values with safe defaults.
- Avoid HTTP, async runtime, storage, OCR, OMR, and image-processing dependencies.

## Example

```rust
use fusion_sdk::answer_sheet::RecognizeAnswerSheetBuilder;

let request = RecognizeAnswerSheetBuilder::new(
    "req-001",
    "template.json",
    "sheet.png",
)
.review_confidence_threshold(0.85)
.build();
```

The request can be passed to the Phase 1.9 in-process `fusion-api` service or serialized by a future transport adapter.
