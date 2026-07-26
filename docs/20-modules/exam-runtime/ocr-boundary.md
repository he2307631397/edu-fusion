# OCR Boundary for EduFusion Runtime

EduFusion Phase 2 includes a lightweight OCR runtime crate and an explicit `exam-runtime` composition path. Fixed-layout answer bubbles remain recognized by the OMR pipeline documented in `../../30-phases/phase1-answer-sheet-recognition/design.md` and implemented through `omr-engine`.

The current OCR boundary is:

```text
exam-runtime
  -> ocr-runtime::OcrBackend
      -> NoopOcrBackend | StaticFixtureOcrBackend | future non-default franken-ocr adapter
```

Rules:

1. OMR stays independent. `omr-engine` must not depend on `ocr-runtime` or answer-sheet OCR composition.
2. OCR is optional and explicit. Callers opt into `exam-runtime` answer-sheet OCR composition when they need text-region evidence.
3. The default OCR runtime remains lightweight and deterministic. It contains DTOs, validation, `NoopOcrBackend`, and `StaticFixtureOcrBackend` only.
4. Real OCR engines, OpenCV/Tesseract/PDF/model/server/database dependencies, and the reserved `franken-ocr` adapter are non-default future work.
5. OCR output is evidence for upper layers: text, confidence, backend ID, source region, source image, status, and warnings. Business workflow decisions stay outside the OCR runtime.

Initial OCR use cases:

- student name region extraction
- admission number fallback when digit bubbles are unavailable
- subjective-answer crop transcription
- scanned exam document parsing

See also:

- `../ocr-runtime/README.md`
- `../../30-phases/phase2-ocr-runtime/design.md`
