//! CP エンジンのパラメータの宣言([`PARAMS`])。パラメータの唯一の情報源。
//!
//! 工夫の段は `auto`(エンジンが選ぶ)を既定にし、ベースと発展形を切り替えて比べられるようにする。値は
//! [`CpConfig::from_params`] で解釈する。追加の手順は skill: add-parameter。解説ページは `docs/book/src/techniques/cp/`。

use std::borrow::Cow;

use wingopt_solver_api::{ParamKind, ParamSpec, ParamValue, ParamValues, Stability};

/// 分ける変数の選び方。
pub(crate) const VARIABLE_SELECTION: &str = "cp.variable_selection";
/// 再出発するか。
pub(crate) const RESTARTS: &str = "cp.restarts";
/// `no_overlap` の伝播の強さ。
pub(crate) const NO_OVERLAP: &str = "cp.no_overlap";
/// 分けた変数で最初に試す値の選び方。
pub(crate) const VALUE_SELECTION: &str = "cp.value_selection";
/// `all_different` の伝播の強さ。
pub(crate) const ALL_DIFFERENT: &str = "cp.all_different";
/// `no_overlap` の区間の順序で先に分けるか。
pub(crate) const PRECEDENCE_BRANCHING: &str = "cp.precedence_branching";

/// CP エンジンのパラメータ。
pub static PARAMS: [ParamSpec; 6] = [
    ParamSpec {
        id: VALUE_SELECTION,
        kind: ParamKind::Enum {
            choices: &["auto", "lower", "middle"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "分けた変数で最初に試す値(auto は lower)",
        doc: "lower は下限(ベース)、middle は取りうる値のうち上下限の真ん中に最も近い値(値ごとの印を持たない広い変数は\n          下限)。左の枝で x = 値、右の枝で x ≠ 値 とする。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: ALL_DIFFERENT,
        kind: ParamKind::Enum {
            choices: &["auto", "forward_checking", "hall_intervals"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "all_different の伝播の強さ(auto は forward_checking)",
        doc: "forward_checking は値の決まった変数の値を他の変数から外すだけ(1 回 O(n × 決まった変数の数))。\n          hall_intervals(ベース)はそれに加え、取りうる値が区間 [a, b] に収まる変数がちょうど b − a + 1 個ある区間の値を\n          他の変数から外す(1 回 O(n² log n))。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: VARIABLE_SELECTION,
        kind: ParamKind::Enum {
            choices: &["auto", "input_order", "first_fail", "dom_wdeg"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "探索で分ける変数の選び方(auto は dom_wdeg)",
        doc: "input_order は値が決まっていない変数のうち番号が最小のもの(ベース)、first_fail は取りうる値が最も少ないもの、\
          dom_wdeg は取りうる値の数を、その変数を見張る伝播子の失敗の数の和で割った値が最小のもの(発展形)。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: RESTARTS,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "失敗の数が Luby 列 × 100 に達したら根に戻って探し直す",
        doc: "off なら 1 本の深さ優先の探索(ベース)。on なら Luby 列 1, 1, 2, 1, 1, 2, 4, … × 100 回の失敗ごとに根へ戻る。\
          暫定解と dom_wdeg の重みは残すので、戻るたびに違う変数から探す。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: NO_OVERLAP,
        kind: ParamKind::Enum {
            choices: &["auto", "pairwise", "edge_finding"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "no_overlap の伝播の強さ(auto は edge_finding)",
        doc: "pairwise は区間を 2 つずつ比べ、置けない順序から開始を詰める(ベース、O(n²))。edge_finding はそれに加え、\n          区間の集まり Ω と区間 i が Ω の最も遅い終了までに収まらなければ i を Ω の後(前)に置く規則で詰める(O(n²))。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: PRECEDENCE_BRANCHING,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "no_overlap の常に存在する区間の組ごとに順序の 0-1 変数を足し、開始時刻より先に順序で分ける",
        doc: "off なら開始時刻の値で分ける(ベース)。on なら区間の組ごとに「どちらが先か」の変数をエンジンの中で足し\n          (選言型のモデルの順序の変数にあたる)、探索はそれを先に決める。全ての順序が決まれば開始は下限に置ける。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
];

/// 分ける変数の選び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VariableSelection {
    /// 番号が最小。
    InputOrder,
    /// 取りうる値が最少。
    FirstFail,
    /// 取りうる値の数 ÷ 失敗の重み が最小。
    DomWdeg,
}

/// `no_overlap` の伝播の強さ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoOverlapRule {
    /// 2 つずつの順序。
    Pairwise,
    /// 2 つずつの順序と edge finding。
    EdgeFinding,
}

/// 分けた変数で最初に試す値。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ValueSelection {
    /// 下限。
    Lower,
    /// 上下限の真ん中に最も近い値。
    Middle,
}

/// `all_different` の伝播の強さ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AllDifferentRule {
    /// 決まった値を外すだけ。
    ForwardChecking,
    /// 決まった値と Hall 区間。
    HallIntervals,
}

/// 解釈済みの設定。
#[derive(Debug, Clone, Copy)]
pub(crate) struct CpConfig {
    pub(crate) variable_selection: VariableSelection,
    pub(crate) restarts: bool,
    pub(crate) no_overlap: NoOverlapRule,
    pub(crate) all_different: AllDifferentRule,
    pub(crate) value_selection: ValueSelection,
    pub(crate) precedence_branching: bool,
}

impl CpConfig {
    /// 検証済みのパラメータから設定を作り、`auto` をエンジンが選んだ値に置き換えた組を返す。
    pub(crate) fn from_params(params: &ParamValues) -> (Self, Vec<(&'static str, ParamValue)>) {
        let mut resolved = Vec::new();
        let variable_selection = match params.choice(VARIABLE_SELECTION) {
            Some("input_order") => VariableSelection::InputOrder,
            Some("first_fail") => VariableSelection::FirstFail,
            Some("dom_wdeg") => VariableSelection::DomWdeg,
            _ => {
                resolved.push((
                    VARIABLE_SELECTION,
                    ParamValue::Enum(Cow::Borrowed("dom_wdeg")),
                ));
                VariableSelection::DomWdeg
            }
        };
        let value_selection = match params.choice(VALUE_SELECTION) {
            Some("middle") => ValueSelection::Middle,
            Some("lower") => ValueSelection::Lower,
            _ => {
                resolved.push((VALUE_SELECTION, ParamValue::Enum(Cow::Borrowed("lower"))));
                ValueSelection::Lower
            }
        };
        let all_different = match params.choice(ALL_DIFFERENT) {
            Some("forward_checking") => AllDifferentRule::ForwardChecking,
            Some("hall_intervals") => AllDifferentRule::HallIntervals,
            _ => {
                resolved.push((
                    ALL_DIFFERENT,
                    ParamValue::Enum(Cow::Borrowed("hall_intervals")),
                ));
                AllDifferentRule::HallIntervals
            }
        };
        let no_overlap = match params.choice(NO_OVERLAP) {
            Some("pairwise") => NoOverlapRule::Pairwise,
            Some("edge_finding") => NoOverlapRule::EdgeFinding,
            _ => {
                resolved.push((NO_OVERLAP, ParamValue::Enum(Cow::Borrowed("edge_finding"))));
                NoOverlapRule::EdgeFinding
            }
        };
        (
            Self {
                variable_selection,
                restarts: params.feature(RESTARTS).unwrap_or(true),
                no_overlap,
                all_different,
                value_selection,
                precedence_branching: params.feature(PRECEDENCE_BRANCHING).unwrap_or(true),
            },
            resolved,
        )
    }
}
