# Real answer-sheet expected recognition

These JSON files are stable recognition baselines for the committed 200 DPI filled PNG fixtures in `../rendered/`.

- `answer-sheet-filled-1.expected.json` matches `../rendered/answer-sheet-filled-1-page1-200dpi.png`.
- `answer-sheet-filled-2.expected.json` matches `../rendered/answer-sheet-filled-2-page1-200dpi.png`.

They are compared by `cargo test -p exam-runtime --test real_answer_sheet_fixture` using the shared stable projection from `exam_runtime::answer_sheet::stable_answer_sheet_recognition_json`.

Regenerate them only for intentional OMR behavior or confirmed-template changes:

```bash
cargo run -p exam-runtime --example write_answer_sheet_expected -- \
  fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png \
  fixtures/answer-sheets/real-samples/expected/answer-sheet-filled-1.expected.json

cargo run -p exam-runtime --example write_answer_sheet_expected -- \
  fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-2-page1-200dpi.png \
  fixtures/answer-sheets/real-samples/expected/answer-sheet-filled-2.expected.json
```

Do not parse and reserialize these files in tests for equality checks because JSON number rendering can change floating-point spellings. Compare the stable pretty JSON string output to the fixture text.
