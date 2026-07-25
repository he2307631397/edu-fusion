use fusion_core::{FusionError, FusionResult};

/// Expands field labels with OMRChecker-style numeric ranges.
///
/// Examples:
/// - `q1..4` expands to `q1`, `q2`, `q3`, `q4`.
/// - explicit labels such as `student_id` are preserved.
pub fn expand_field_labels(labels: &[String]) -> FusionResult<Vec<String>> {
    let mut expanded = Vec::new();
    for label in labels {
        expanded.extend(expand_one_label(label)?);
    }
    Ok(expanded)
}

fn expand_one_label(label: &str) -> FusionResult<Vec<String>> {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return Err(FusionError::template_invalid(
            "field label must not be empty",
        ));
    }

    let Some((start, end)) = trimmed.split_once("..") else {
        return Ok(vec![trimmed.to_string()]);
    };

    let (start_prefix, start_number) = split_prefix_number(start)?;
    let (end_prefix, end_number) = split_optional_prefix_number(end)?;

    if !end_prefix.is_empty() && start_prefix != end_prefix {
        return Err(FusionError::template_invalid(format!(
            "field range prefixes must match: {start}..{end}"
        )));
    }
    if start_number > end_number {
        return Err(FusionError::template_invalid(format!(
            "field range start must be less than or equal to end: {trimmed}"
        )));
    }

    Ok((start_number..=end_number)
        .map(|number| format!("{start_prefix}{number}"))
        .collect())
}

fn split_prefix_number(value: &str) -> FusionResult<(&str, u32)> {
    let (prefix, number) = split_optional_prefix_number(value)?;
    if prefix.is_empty() {
        return Err(FusionError::template_invalid(format!(
            "field label prefix must not be empty: {value}"
        )));
    }
    Ok((prefix, number))
}

fn split_optional_prefix_number(value: &str) -> FusionResult<(&str, u32)> {
    let split_at = value
        .char_indices()
        .find(|(_, ch)| ch.is_ascii_digit())
        .map(|(index, _)| index)
        .ok_or_else(|| {
            FusionError::template_invalid(format!("field label has no number: {value}"))
        })?;
    let (prefix, number) = value.split_at(split_at);
    let number = number.parse::<u32>().map_err(|_| {
        FusionError::template_invalid(format!("invalid field label number: {value}"))
    })?;
    Ok((prefix, number))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_omrchecker_style_question_range() {
        let labels = vec!["q1..4".to_string()];
        assert_eq!(
            expand_field_labels(&labels).expect("range expands"),
            vec!["q1", "q2", "q3", "q4"]
        );
    }

    #[test]
    fn preserves_explicit_labels() {
        let labels = vec!["student_id".to_string(), "q1..2".to_string()];
        assert_eq!(
            expand_field_labels(&labels).expect("labels expand"),
            vec!["student_id", "q1", "q2"]
        );
    }

    #[test]
    fn rejects_descending_ranges() {
        let labels = vec!["q5..3".to_string()];
        let error = expand_field_labels(&labels).expect_err("descending range is invalid");
        assert!(error.message().contains("start must be less"));
    }
}
