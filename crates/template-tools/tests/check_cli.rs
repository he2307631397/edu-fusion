use std::fs;
use std::process::Command;

fn real_template_path() -> String {
    format!(
        "{}/../../fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn unique_temp_path(name: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "edufusion-template-tools-{}-{name}.json",
        std::process::id()
    ));
    path
}

#[test]
fn check_command_accepts_real_template_fixture() {
    let output = Command::new(env!("CARGO_BIN_EXE_template-tools"))
        .args(["check", &real_template_path()])
        .output()
        .expect("run template-tools");

    assert!(
        output.status.success(),
        "status: {:?}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("template_check=ok"), "stdout: {stdout}");
    assert!(stdout.contains("errors=0"), "stdout: {stdout}");
}

#[test]
fn check_command_returns_one_for_lint_errors() {
    let path = unique_temp_path("duplicate-label");
    fs::write(
        &path,
        r#"{
          "template_id": "bad-template",
          "version": "1.0.0",
          "page": { "width": 80, "height": 80 },
          "defaults": { "bubble_width": 10.0, "bubble_height": 10.0, "empty_value": "" },
          "field_blocks": [{
            "block_id": "choice_block",
            "field_type": "single_choice",
            "field_labels": ["q1", "q1"],
            "bubble_values": ["A", "B"],
            "origin": { "x": 5.0, "y": 5.0 },
            "bubble_gap": { "x": 12.0, "y": 0.0 },
            "label_gap": { "x": 0.0, "y": 20.0 },
            "direction": "horizontal",
            "bubble_size": null
          }],
          "output_columns": ["q1"]
        }"#,
    )
    .expect("write bad template");

    let output = Command::new(env!("CARGO_BIN_EXE_template-tools"))
        .args(["check", path.to_str().expect("utf8 path")])
        .output()
        .expect("run template-tools");
    fs::remove_file(&path).expect("remove bad template");

    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("error duplicate_field_label /field_blocks/0/field_labels/1"),
        "stdout: {stdout}"
    );
}

#[test]
fn check_command_returns_two_for_usage_errors() {
    let output = Command::new(env!("CARGO_BIN_EXE_template-tools"))
        .output()
        .expect("run template-tools");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("usage: template-tools check <template.json>"),
        "stderr: {stderr}"
    );
}
