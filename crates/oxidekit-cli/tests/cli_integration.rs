use std::io::Write;
use std::process::{Command, Stdio};

fn cli_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_oxidekit"))
}

#[test]
fn cli_json_validate_and_format_stdin() {
    let mut child = cli_bin()
        .args(["json", "format"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn oxidekit");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"id":90071992547409931234567890,"ok":true}"#)
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("90071992547409931234567890"));
}

#[test]
fn cli_invalid_json_returns_exit_2() {
    let mut child = cli_bin()
        .args(["json", "validate"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.as_mut().unwrap().write_all(b"{bad").unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn cli_hash_and_base64_and_data_inspect() {
    let mut h = cli_bin()
        .args(["hash", "--algorithm", "sha256"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    h.stdin.as_mut().unwrap().write_all(b"hello").unwrap();
    let hout = h.wait_with_output().unwrap();
    assert!(hout.status.success());
    assert_eq!(
        String::from_utf8_lossy(&hout.stdout).trim(),
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );

    let data_out = cli_bin()
        .args([
            "data",
            "inspect",
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/sample.jsonl"),
            "--rows",
            "2",
        ])
        .output()
        .unwrap();
    assert!(data_out.status.success());
    let txt = String::from_utf8_lossy(&data_out.stdout);
    assert!(txt.contains("JSONL / NDJSON"));
    assert!(txt.contains("Lines: 5"));
}

#[test]
fn cli_pipeline_runs_sample_workflow() {
    let payload = "eyJpdGVtcyI6W3siaWQiOjEsIm5hbWUiOiJBZGEifSx7ImlkIjoyLCJuYW1lIjoiR3JhY2UifV19";
    let mut child = cli_bin()
        .args([
            "pipeline",
            "run",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../fixtures/pipeline_decode_filter.toml"
            ),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(payload.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("id,name"));
    assert!(stdout.contains("Grace"));
}
