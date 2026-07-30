# Region OMR adaptive scoring design

Date: 2026-07-30

## Scope

Optimize `vision-service` region OMR recognition for cropped answer-sheet regions. The current failures are individual single-choice answers and admission-number digit bubbles while adjacent fields recognize normally. Multi-choice fields should receive the same robustness improvements where applicable.

This change is limited to `services/vision-service` and the `PixelOmrRecognizer` path. It does not change OCR, full-page `crates/omr-engine` recognition, request JSON schemas, or region crop extraction.

## Problem summary

The current recognizer samples one rectangular ROI per bubble and uses mean gray values with fixed thresholds:

- `GLOBAL_THRESHOLD_WHITE = 200`
- `MIN_LOCAL_GAP = 30`
- `MIN_GLOBAL_JUMP = 25`

Real failed fixtures show weak but usable fill signals. Several failed fields have a unique darkest bubble, but contrast is just below `MIN_LOCAL_GAP`, so the recognizer returns an empty value. Full-rectangle mean also dilutes partial or off-center marks with white background and printed outlines.

## Chosen approach

Use adaptive per-bubble scoring while keeping the public API unchanged.

For each bubble, collect a compact measurement profile:

1. Full ROI mean, preserving the existing metric.
2. Center ROI mean, using a smaller rectangle inside the bubble to reduce border and background dilution.
3. Dark-pixel ratio, computed from pixels darker than an adaptive cutoff derived from the local field background.
4. A derived `dark_score` where higher means more likely marked.

For each field, compare all options by relative evidence rather than only absolute mean. The darkest or strongest option can be recognized when the margin is meaningful, even if the old contrast threshold is slightly below 30. Low-margin selections receive lower confidence but are not silently returned as blank when evidence is present.

## Field behavior

### Single-choice and digit bubbles

Select the strongest candidate when:

- it is meaningfully darker than the local background, and
- it has either enough score margin over the second candidate or enough absolute dark evidence.

If evidence is weak or tied, return blank as before. This prevents turning genuinely empty rows into false answers.

### Multiple-choice

Treat each option independently against the field background. Return all options whose dark score clears the adaptive mark threshold. If all options are weak, return blank. Existing all-marked behavior remains supported but should use the improved score instead of only mean gray.

## Confidence

Replace contrast-only confidence with score-based confidence:

- higher when the selected bubble is clearly separated from background and other options,
- lower for weak fills near threshold,
- zero or near zero for blank fields.

The output shape remains unchanged: `fields`, `answers`, and aggregate `confidence` are still returned as before.

## Debuggability

Extend OMR debug output to include the additional per-bubble metrics: full mean, center mean, dark-pixel ratio, dark score, and chosen threshold or margin. This allows future fixture failures to be diagnosed without adding temporary scripts.

## Tests

Add regression coverage for real-style weak fills in `services/vision-service/src/recognizers.rs` tests:

1. Single-choice weak fill just below old contrast threshold should still select the unique strongest option.
2. Digit bubble weak fill should select the intended digit.
3. Blank single-choice field should remain blank.
4. Blank digit field should remain blank.
5. Multiple-choice weak fills should select multiple intended options while leaving weak blank options unselected.
6. Existing `pixel_omr` synthetic tests must continue to pass.

If practical, add fixture-backed tests using the cropped PNGs under `fixtures/需要进行优化识别的参考`; otherwise synthesize equivalent grayscale crops with the measured mean patterns from those fixtures.

## Non-goals

- No large-range ROI offset search in this phase.
- No schema changes for request rules.
- No changes to region crop extraction.
- No changes to OCR or full-page OMR.
- No production-specific hardcoded answers or fixture-specific special cases.

## Validation commands

- `rtk cargo test -p vision-service pixel_omr -- --nocapture`
- `rtk cargo test -p vision-service region_ -- --nocapture`
- If fixture-backed tests are added, run the exact new test names with `--nocapture` and verify the failed fields now recognize.

## Risks and mitigations

Risk: Lowering thresholds can increase false positives on blank fields.

Mitigation: Do not simply lower global constants. Use relative evidence, second-best margin, and explicit blank tests.

Risk: Center ROI can miss off-center marks.

Mitigation: Combine full mean, center mean, and dark-pixel ratio rather than replacing full mean.

Risk: Multi-choice behavior can over-select.

Mitigation: Use per-option background-relative score and keep blank/marginal tests.
