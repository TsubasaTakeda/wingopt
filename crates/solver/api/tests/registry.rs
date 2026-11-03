//! パラメータレジストリ・Capability 照合・Observer のテスト。
//!
//! 関連:`src/registry.rs`、`src/capability.rs`、`src/observer.rs`。

use std::borrow::Cow;
use std::collections::BTreeMap;

use wingopt_ir::{ConstraintKind, Event, EventKind, Model, VarKind};
use wingopt_solver_api::{
    Capabilities, ConfigError, Observer, ParamKind, ParamRegistry, ParamSpec, ParamValue,
    RecordingObserver, SolveOptions, Stability,
};

static SPECS: [ParamSpec; 3] = [
    ParamSpec {
        id: "t.flag",
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "フラグ",
        doc: "",
        since: "0.0.0",
        stability: Stability::Planned,
    },
    ParamSpec {
        id: "t.ratio",
        kind: ParamKind::Float { min: 0.0, max: 1.0 },
        default: ParamValue::Float(0.5),
        summary: "比率",
        doc: "",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: "t.mode",
        kind: ParamKind::Enum {
            choices: &["fast", "safe"],
        },
        default: ParamValue::Enum(Cow::Borrowed("safe")),
        summary: "モード",
        doc: "",
        since: "0.0.0",
        stability: Stability::Stable,
    },
];

fn registry() -> ParamRegistry {
    ParamRegistry::new(&SPECS).unwrap()
}

fn raw(pairs: &[(&str, ParamValue)]) -> BTreeMap<String, ParamValue> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect()
}

#[test]
fn defaults_fill_unspecified_params() {
    let values = registry().validate(&BTreeMap::new()).unwrap();
    assert_eq!(values.feature("t.flag"), Some(true));
    assert_eq!(values.get("t.ratio"), Some(&ParamValue::Float(0.5)));
}

#[test]
fn int_is_accepted_for_float_param() {
    let values = registry()
        .validate(&raw(&[("t.ratio", ParamValue::Int(1))]))
        .unwrap();
    assert_eq!(values.get("t.ratio"), Some(&ParamValue::Float(1.0)));
}

#[test]
fn unknown_type_and_range_errors() {
    let r = registry();
    let unknown = r.validate(&raw(&[("t.nope", ParamValue::Int(1))]));
    assert_eq!(unknown, Err(ConfigError::UnknownParam("t.nope".into())));

    let wrong_type = r.validate(&raw(&[("t.flag", ParamValue::Int(1))]));
    assert!(matches!(wrong_type, Err(ConfigError::TypeMismatch { .. })));

    let out = r.validate(&raw(&[("t.ratio", ParamValue::Float(1.5))]));
    assert!(matches!(out, Err(ConfigError::OutOfRange { .. })));

    let nan = r.validate(&raw(&[("t.ratio", ParamValue::Float(f64::NAN))]));
    assert!(matches!(nan, Err(ConfigError::OutOfRange { .. })));

    let choice = r.validate(&raw(&[("t.mode", ParamValue::Enum("turbo".into()))]));
    assert!(matches!(choice, Err(ConfigError::OutOfRange { .. })));
}

#[test]
fn duplicate_declaration_is_rejected() {
    let twice = [&SPECS[0], &SPECS[0]];
    assert_eq!(
        ParamRegistry::new(twice).unwrap_err(),
        ConfigError::DuplicateParam("t.flag")
    );
}

#[test]
fn zero_threads_is_rejected() {
    let options = SolveOptions {
        threads: 0,
        ..SolveOptions::default()
    };
    assert!(options.validate().is_err());
}

#[test]
fn capability_check_rejects_unsupported_variable_kind() {
    let lp_only = Capabilities {
        continuous: true,
        linear_constraints: true,
        ..Capabilities::default()
    };
    let mut model = Model::default();
    assert!(lp_only.check(&model).is_ok());
    model.vars.push(VarKind::Integer, 0.0, 3.0).unwrap();
    assert_eq!(lp_only.check(&model).unwrap_err().feature, "整数変数");
    let mut model = Model::default();
    let x = model.vars.push(VarKind::Integer, 0.0, 3.0).unwrap();
    let g = model.groups.push("g").unwrap();
    model.global.all_different.push(g, [x]).unwrap();
    let cp = Capabilities {
        integer: true,
        constraints: &[ConstraintKind::AllDifferent],
        ..Capabilities::default()
    };
    assert!(cp.check(&model).is_ok());
    let mip = Capabilities {
        integer: true,
        linear_constraints: true,
        ..Capabilities::default()
    };
    assert_eq!(mip.check(&model).unwrap_err().feature, "all_different");
}

#[test]
fn recording_observer_keeps_events_in_order() {
    let mut observer = RecordingObserver::default();
    for (i, name) in ["presolve", "simplex"].into_iter().enumerate() {
        observer.on_event(&Event {
            elapsed_secs: 0.0,
            work: i as u64,
            nodes: None,
            kind: EventKind::Phase { name: name.into() },
        });
    }
    assert_eq!(observer.events.len(), 2);
    assert_eq!(observer.events[1].work, 1);
}
