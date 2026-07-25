# Answer Sheet Template Handoff Contract

External applications own template authoring and coordinate generation. EduFusion owns deterministic validation, expansion, and recognition.

## Caller responsibilities

1. Generate an `AnswerSheetTemplate` JSON file that matches `answer-sheet-template.schema.json`.
2. Provide coordinates in normalized image pixel space.
3. Keep `template_id` and `version` stable for audit and regression.
4. Run schema validation and `template-tools check` before recognition.
5. Send production recognition as `template.json + PNG/JPEG image`.

## Runtime responsibilities

1. Parse and validate template JSON.
2. Expand field blocks into bubble regions deterministically.
3. Reject invalid geometry before OMR sampling.
4. Return structured recognition output without mutating the template.

Development-only PDF rendering and overlay tooling are not part of the production handoff.
