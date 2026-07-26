# Phase 1.9 API Integration Shell

Phase 1.9 defines the production-integration shell for EduFusion answer-sheet recognition.

The detailed design is maintained at [Phase 1.9 API Integration Shell Design](../../superpowers/specs/2026-07-25-phase1-9-api-integration-shell-design.md).

The implementation plan is maintained at [Phase 1.9 API Integration Shell Implementation Plan](../../superpowers/plans/2026-07-25-phase1-9-api-integration-shell.md).

## Scope

- Versioned public API DTOs.
- Strict serde contracts.
- Stable public error codes.
- In-process local-file service shell.
- SDK request builder.
- Compatibility tests and a local example.

## Non-goals

- HTTP or gRPC hosting.
- Authentication.
- Database persistence.
- Object storage.
- Batch queues.
- Scoring or grading workflows.
- Teacher review UI.
- Production PDF ingestion.
- Real OCR model dependencies.
