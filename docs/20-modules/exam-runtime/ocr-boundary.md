# OCR Boundary for EduFusion Runtime

EduFusion Phase 1 answer-sheet recognition does not implement OCR in the OMR path. Fixed-layout answer bubbles are recognized by the OMR pipeline documented in `../../30-phases/phase1-answer-sheet-recognition/design.md` and implemented through `omr-engine`.

Future OCR features should enter EduFusion through a narrow adapter boundary:

```text
exam-runtime
  -> OcrRuntimePort
      -> franken_ocr adapter
          -> concrete OCR model backend
```

Rules:

1. EduFusion should call OCR through an adapter interface instead of embedding model-specific logic into answer-sheet recognition.
2. If more OCR models are needed, the preferred contribution path is to extend the open-source `franken_ocr` ecosystem and consume it from EduFusion.
3. OCR output should be treated as evidence for upper-layer applications, not as a school-specific business workflow.
4. OCR must remain optional for Phase 1 OMR. Marker alignment, ROI sampling, and threshold classification must work without OCR.

Initial future OCR use cases:

- student name region extraction
- admission number fallback when digit bubbles are unavailable
- subjective-answer crop transcription
- scanned exam document parsing
