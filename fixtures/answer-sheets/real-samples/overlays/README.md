# Real answer-sheet overlays

These PNG overlays are deterministic development fixtures generated from the app-owned coordinates recorded in Task 8.

- `real-answer-sheet-template-confirmed-overlay.png`: draws the 186 confirmed machine-readable bubble ROIs from `../templates/real-answer-sheet-template.json`.
- `real-answer-sheet-regions-overlay.png`: draws the six application-provided annotated regions from `../templates/real-answer-sheet-regions.json`.

Generation command:

```bash
cargo run -p answer-sheet-engine --example generate_real_sample_overlays -- fixtures/answer-sheets/real-samples
```

These overlays are documentation and fixture-review artifacts only. Production OMR runtime continues to consume PNG/JPEG images plus application-owned template coordinates. OpenCV detection remains optional development tooling and is not used to define the confirmed template.
