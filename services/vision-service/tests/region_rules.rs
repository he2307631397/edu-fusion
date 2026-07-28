use vision_service::config::ServiceConfig;
use vision_service::region_api::{RegionMethod, RegionRule};
use vision_service::region_rules::{resolve_region_rule, RegionRuleRegistry, RuleSource};

#[test]
fn service_config_parses_region_recognition_defaults_and_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("vision.toml");
    std::fs::write(
        &config_path,
        r#"
        [region_recognition]
        enabled = true
        max_sheets_per_request = 25
        max_regions_per_sheet = 80
        max_source_image_bytes_in_memory = 1048576
        max_batch_bytes_in_memory = 8388608
        max_concurrent_sheets = 2
        max_concurrent_regions_per_sheet = 3
        temp_dir = "/tmp/edufusion-test/regions"
        archive_prefix = "vision/region-archive/"
        rule_registry_path = "/etc/edufusion/region-rules.toml"
        allow_request_rules = true
        prefer_request_rules = true
    "#,
    )
    .unwrap();

    let config =
        ServiceConfig::from_args(["vision-service", "--config", config_path.to_str().unwrap()])
            .unwrap();

    assert!(config.region_recognition.enabled);
    assert_eq!(config.region_recognition.max_sheets_per_request, 25);
    assert_eq!(config.region_recognition.max_regions_per_sheet, 80);
    assert_eq!(
        config.region_recognition.max_source_image_bytes_in_memory,
        1_048_576
    );
    assert_eq!(
        config.region_recognition.max_batch_bytes_in_memory,
        8_388_608
    );
    assert_eq!(config.region_recognition.max_concurrent_sheets, 2);
    assert_eq!(
        config.region_recognition.max_concurrent_regions_per_sheet,
        3
    );
    assert_eq!(
        config.region_recognition.rule_registry_path.as_deref(),
        Some(std::path::Path::new("/etc/edufusion/region-rules.toml"))
    );
    assert_eq!(
        config.region_recognition.archive_prefix,
        "vision/region-archive/"
    );
    assert!(config.region_recognition.allow_request_rules);
    assert!(config.region_recognition.prefer_request_rules);
}

#[test]
fn service_config_rejects_zero_region_limits_when_enabled() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("vision.toml");
    std::fs::write(
        &config_path,
        r#"
        [region_recognition]
        enabled = true
        max_sheets_per_request = 0
    "#,
    )
    .unwrap();

    let error =
        ServiceConfig::from_args(["vision-service", "--config", config_path.to_str().unwrap()])
            .unwrap_err();

    assert!(error.to_string().contains("max_sheets_per_request"));
}

#[test]
fn registry_toml_rejects_unknown_fields() {
    let error = RegionRuleRegistry::from_toml_str(
        r#"
        [[templates]]
        template_id = "template-a-v1"
        unexpected = true
    "#,
    )
    .unwrap_err();

    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn request_rule_is_preferred_over_registry_rule() {
    let request_rule = RegionRule::ocr("printed_text");
    let registry = RegionRuleRegistry::from_toml_str(
        r#"
        [[templates]]
        template_id = "template-a-v1"
        [templates.rules.student_name]
        method = "ocr"
        ocr_profile = "registry_text"
    "#,
    )
    .unwrap();

    let resolved = resolve_region_rule(
        "template-a-v1",
        "student_name",
        Some(&request_rule),
        &registry,
        true,
        true,
    )
    .unwrap();

    assert_eq!(resolved.source, RuleSource::Request);
    assert_eq!(resolved.rule.method(), RegionMethod::Ocr);
    assert_eq!(resolved.rule.ocr_profile.as_deref(), Some("printed_text"));
}

#[test]
fn registry_rule_is_used_when_request_rule_is_absent() {
    let registry = RegionRuleRegistry::from_toml_str(
        r#"
        [[templates]]
        template_id = "template-a-v1"
        [templates.rules.choice_block]
        method = "omr"
        question_count = 2
        options = ["A", "B"]
        orientation = "vertical"
        multi_select = false
        question_order = "top_to_bottom"
        option_order = "left_to_right"
        threshold_policy = "auto"
    "#,
    )
    .unwrap();

    let resolved =
        resolve_region_rule("template-a-v1", "choice_block", None, &registry, true, true).unwrap();

    assert_eq!(resolved.source, RuleSource::Registry);
    assert_eq!(resolved.rule.method(), RegionMethod::Omr);
}

#[test]
fn registry_rule_is_preferred_when_policy_disables_request_preference() {
    let request_rule = RegionRule::ocr("request_text");
    let registry = RegionRuleRegistry::from_toml_str(
        r#"
        [[templates]]
        template_id = "template-a-v1"
        [templates.rules.student_name]
        method = "ocr"
        ocr_profile = "registry_text"
    "#,
    )
    .unwrap();

    let resolved = resolve_region_rule(
        "template-a-v1",
        "student_name",
        Some(&request_rule),
        &registry,
        true,
        false,
    )
    .unwrap();

    assert_eq!(resolved.source, RuleSource::Registry);
    assert_eq!(resolved.rule.ocr_profile.as_deref(), Some("registry_text"));
}

#[test]
fn request_rule_is_ignored_when_request_rules_are_disabled() {
    let request_rule = RegionRule::ocr("request_text");
    let registry = RegionRuleRegistry::empty();

    let error = resolve_region_rule(
        "template-a-v1",
        "student_name",
        Some(&request_rule),
        &registry,
        false,
        true,
    )
    .unwrap_err();

    assert_eq!(error.code(), "missing_rule");
}

#[test]
fn missing_rule_is_reported() {
    let registry = RegionRuleRegistry::empty();

    let error =
        resolve_region_rule("template-a-v1", "missing", None, &registry, true, true).unwrap_err();

    assert_eq!(error.code(), "missing_rule");
}
