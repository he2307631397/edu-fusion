# Real Answer-Sheet Template Fixtures

These fixtures model the production handoff boundary for Phase 1.7.

The application layer provides confirmed region annotations before recognition:

- 姓名/班级信息区域
- 准考证号区域
- 单选题区域
- 多选题区域
- 填空题区域
- 解答题区域

`real-answer-sheet-regions.json` records that region-level handoff for the rendered blank PNG coordinate space.

`real-answer-sheet-template.draft.json` and `real-answer-sheet-template.json` contain only runtime OMR bubble coordinates supported by `AnswerSheetTemplate` v1. Name/class, fill-in, and free-response areas are intentionally documented as regions but are not converted into runtime bubble fields.

OpenCV candidate detection is an optional development aid. The confirmed runtime fixture does not depend on OpenCV producing a complete grid.
