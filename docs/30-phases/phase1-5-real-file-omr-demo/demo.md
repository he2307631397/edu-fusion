# Phase 1.5 Real-File OMR Demo

Phase 1.5 adds a real-file loop on top of the Phase 1 OMR foundation:

```text
template.json + sheet.png/jpeg -> recognition JSON
```

## Runnable command

From the repository root:

```bash
cargo run -p exam-runtime --example recognize_answer_sheet -- \
  --template fixtures/answer-sheets/templates/simple-choice.json \
  --image fixtures/answer-sheets/images/simple-choice.png
```

Expected output includes:

```json
{
  "status": "recognized",
  "template_id": "simple-choice-v1",
  "answers": [
    {
      "field_label": "q1",
      "selected": ["A"],
      "status": "recognized"
    }
  ]
}
```

The real output also includes confidence, evidence, image artifact references, and warning fields.

## Scope

This demo validates file-based OMR recognition only. It does not implement scoring, answer keys, teacher review workflows, student/class/exam database models, CSV batch processing, directory recursion, file moving side effects, OCR, VLM, LLM, or an HTTP/gRPC service process.

## Pipeline

```text
answer_sheet_engine::template_io::load_template_json_file
  -> omr_engine::image_io::decode_gray_image_file
  -> omr_engine::normalize::resize_nearest_gray
  -> exam_runtime::answer_sheet::recognize_answer_sheet
  -> JSON result
```

## Fixtures

- Template: `fixtures/answer-sheets/templates/simple-choice.json`
- Image: `fixtures/answer-sheets/images/simple-choice.png`

The template has one single-choice field `q1` with values `A` and `B`. The image marks bubble `A` with a dark square and leaves bubble `B` light.
