# Answer Sheet Engine

`answer-sheet-engine` owns answer-sheet template DTOs, field-block expansion, answer aggregation, template JSON loading, and Phase 1.8 template linting.

## Public template contract

- [AnswerSheetTemplate JSON Schema](answer-sheet-template.schema.json)
- [Template handoff contract](template-handoff.md)

The production runtime handoff remains `template.json + PNG/JPEG image`. Template coordinates are owned by the caller and expressed in normalized image pixel space.
