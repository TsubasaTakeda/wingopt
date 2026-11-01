//! `wingopt` バイナリの結合テスト:バージョン・変換の往復・LP の求解・検証モード・パラメータ。
//!
//! 入力には formats の golden ファイルを使い、出力は `CARGO_TARGET_TMPDIR` に書く。
//! 関連:`src/main.rs`、`crates/formats/tests/golden/v1/`。

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const GOLDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/formats/tests/golden/v2/small"
);
const GOLDEN_V1: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/formats/tests/golden/v1/small.wopt"
);

fn wingopt(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wingopt"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn tmp(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

fn golden(ext: &str) -> String {
    format!("{GOLDEN}{ext}")
}

#[test]
fn version_shows_schema_version() {
    let out = stdout(&wingopt(&["--version"]));
    let expected = format!("IR schema {}", wingopt_ir::SCHEMA_VERSION);
    assert!(out.contains(&expected), "{out}");
}

#[test]
fn convert_roundtrip_preserves_content() {
    let native = tmp("roundtrip.wopt");
    let text = tmp("roundtrip.wopt.json");
    let native_s = native.to_str().unwrap();
    let text_s = text.to_str().unwrap();
    stdout(&wingopt(&[
        "ir",
        "convert",
        &golden(".wopt.json"),
        native_s,
    ]));
    stdout(&wingopt(&["ir", "convert", native_s, text_s]));
    assert_eq!(
        std::fs::read(&native).unwrap(),
        std::fs::read(golden(".wopt")).unwrap()
    );
    assert_eq!(
        std::fs::read_to_string(&text).unwrap(),
        std::fs::read_to_string(golden(".wopt.json")).unwrap()
    );
}

#[test]
fn ir_info_lists_sections() {
    let out = stdout(&wingopt(&["ir", "info", &golden(".wopt")]));
    assert!(
        out.contains("kind=linear(4) required encoding=columnar compression=none")
            && out.contains("kind=names(6) optional"),
        "{out}"
    );
}

fn solve_json(extra: &[&str]) -> serde_json::Value {
    // golden の small は 0-1 変数を含むため、連続変数だけのモデルを LP エンジンに渡す
    let model = tmp("lp_only.wopt.json");
    std::fs::write(
        &model,
        r#"{"schema_version":1,"variables":[{"name":"x","kind":"continuous","lb":0.0,"ub":1.0}],
           "groups":[],"constraints":[],"objective":{"sense":"minimize","terms":[],"levels":[]}}"#,
    )
    .unwrap();
    let mut args = vec!["solve", model.to_str().unwrap()];
    args.extend_from_slice(extra);
    serde_json::from_str(&stdout(&wingopt(&args))).unwrap()
}

#[test]
fn solve_returns_optimal_solution_as_json() {
    // x ∈ [0, 1] だけのモデル(制約・目的なし)は、実行可能な点を返して最適で終わる
    let result = solve_json(&[]);
    assert_eq!(result["status"], "optimal");
    assert_eq!(result["termination"], "completed");
    assert_eq!(result["solution"]["values"].as_array().unwrap().len(), 1);
    assert_eq!(result["run_info"]["solver_id"], "wingopt.lp");
    assert_eq!(result["run_info"]["verify_mode"], "final");
    assert_eq!(result["run_info"]["verified_solutions"], 1);
    // 解を検証して違反なし(空の配列。未検証の null とは区別する)
    assert_eq!(result["violations"], serde_json::json!([]));
}

#[test]
fn solve_accepts_verify_modes_and_params() {
    for mode in ["off", "final", "all"] {
        let result = solve_json(&["--verify", mode, "--param", "lp.presolve=off"]);
        assert_eq!(result["run_info"]["verify_mode"], mode);
    }
}

#[test]
fn invalid_settings_fail_before_solving() {
    let model = golden(".wopt.json");
    for bad in [
        vec!["solve", &model, "--verify", "full"],
        vec!["solve", &model, "--param", "lp.nope=1"],
        vec!["solve", &model, "--param", "lp.presolve=maybe"],
        vec!["solve", &model, "--threads", "0"],
        vec!["solve", &model, "--engine", "other"],
    ] {
        assert!(!wingopt(&bad).status.success(), "{bad:?}");
    }
}

#[test]
fn unsupported_model_is_rejected_by_capability_check() {
    // golden の small は 0-1 変数を含み、LP エンジンは連続変数にしか対応しない
    let out = wingopt(&["solve", &golden(".wopt.json")]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("0-1 変数"));
}

#[test]
fn params_markdown_lists_registered_params() {
    let md = stdout(&wingopt(&["params", "--format", "md"]));
    assert!(md.contains("| `lp.presolve` | feature | `on` |"), "{md}");
    assert!(md.contains("| `lp.algorithm` | enum | `auto` |"), "{md}");
    let json: serde_json::Value =
        serde_json::from_str(&stdout(&wingopt(&["params", "--format", "json"]))).unwrap();
    let stability = |id: &str| {
        let param = json
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap();
        param["stability"].as_str().unwrap().to_owned()
    };
    assert_eq!(stability("lp.algorithm"), "experimental");
    assert_eq!(stability("lp.ipm.method"), "experimental");
    assert_eq!(stability("lp.simplex.pricing"), "experimental");
    for id in [
        "lp.ipm.starting_point",
        "lp.simplex.reduced_costs",
        "lp.simplex.method",
        "lp.scaling",
        "lp.presolve.redundant_rows",
        "lp.presolve.forcing_rows",
    ] {
        assert_eq!(stability(id), "experimental", "{id}");
    }
    assert_eq!(stability("lp.presolve"), "experimental");
    assert_eq!(stability("mip.node_selection"), "experimental");
}

#[test]
fn v1_file_is_converted_to_current_version() {
    let out = tmp("from_v1.wopt");
    let out_s = out.to_str().unwrap();
    stdout(&wingopt(&["ir", "convert", GOLDEN_V1, out_s]));
    assert_eq!(
        std::fs::read(&out).unwrap(),
        std::fs::read(golden(".wopt")).unwrap()
    );
    let info = stdout(&wingopt(&["ir", "info", GOLDEN_V1]));
    assert!(info.contains("container_version: 1"), "{info}");
}
