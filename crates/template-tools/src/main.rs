use answer_sheet_engine::template::AnswerSheetTemplate;
use answer_sheet_engine::template_lint::{
    lint_template, TemplateLintCode, TemplateLintDiagnostic, TemplateLintSeverity,
};
use std::env;
use std::fs;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

fn run(args: Vec<String>) -> Result<ExitCode, String> {
    if args.len() != 2 || args[0] != "check" {
        return Err("usage: template-tools check <template.json>".to_string());
    }

    let path = &args[1];
    let json = fs::read_to_string(path)
        .map_err(|error| format!("template file {path} could not be read: {error}"))?;
    let template: AnswerSheetTemplate = serde_json::from_str(&json)
        .map_err(|error| format!("template JSON could not be parsed: {error}"))?;

    let diagnostics = lint_template(&template);
    for diagnostic in &diagnostics {
        println!("{}", format_diagnostic(diagnostic));
    }

    let errors = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == TemplateLintSeverity::Error)
        .count();
    let warnings = diagnostics.len() - errors;

    if errors == 0 {
        println!("template_check=ok path={path} errors=0 warnings={warnings}");
        Ok(ExitCode::SUCCESS)
    } else {
        println!("template_check=failed path={path} errors={errors} warnings={warnings}");
        Ok(ExitCode::from(1))
    }
}

fn format_diagnostic(diagnostic: &TemplateLintDiagnostic) -> String {
    format!(
        "{} {} {} {}",
        severity_name(&diagnostic.severity),
        code_name(&diagnostic.code),
        diagnostic.path,
        diagnostic.message
    )
}

fn severity_name(severity: &TemplateLintSeverity) -> &'static str {
    match severity {
        TemplateLintSeverity::Error => "error",
        TemplateLintSeverity::Warning => "warning",
    }
}

fn code_name(code: &TemplateLintCode) -> &'static str {
    match code {
        TemplateLintCode::EmptyTemplateId => "empty_template_id",
        TemplateLintCode::EmptyVersion => "empty_version",
        TemplateLintCode::InvalidPageSize => "invalid_page_size",
        TemplateLintCode::InvalidDefaultBubbleSize => "invalid_default_bubble_size",
        TemplateLintCode::EmptyFieldBlockId => "empty_field_block_id",
        TemplateLintCode::DuplicateFieldBlockId => "duplicate_field_block_id",
        TemplateLintCode::EmptyFieldLabels => "empty_field_labels",
        TemplateLintCode::EmptyFieldLabel => "empty_field_label",
        TemplateLintCode::DuplicateFieldLabel => "duplicate_field_label",
        TemplateLintCode::EmptyBubbleValues => "empty_bubble_values",
        TemplateLintCode::EmptyBubbleValue => "empty_bubble_value",
        TemplateLintCode::DuplicateBubbleValue => "duplicate_bubble_value",
        TemplateLintCode::InvalidGap => "invalid_gap",
        TemplateLintCode::InvalidBubbleSize => "invalid_bubble_size",
        TemplateLintCode::InvalidBubbleRegion => "invalid_bubble_region",
        TemplateLintCode::BubbleRegionOutOfBounds => "bubble_region_out_of_bounds",
        TemplateLintCode::InvalidRange => "invalid_range",
        TemplateLintCode::InconsistentChoiceDefinition => "inconsistent_choice_definition",
        TemplateLintCode::UnusedOutputColumn => "unused_output_column",
        TemplateLintCode::MissingOutputColumn => "missing_output_column",
        TemplateLintCode::DigitFieldNonDigitValue => "digit_field_non_digit_value",
    }
}
