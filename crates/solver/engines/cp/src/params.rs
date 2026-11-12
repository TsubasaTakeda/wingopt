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
/// 再出発の間隔の伸ばし方。
pub(crate) const RESTART_INTERVAL: &str = "cp.restart_interval";
/// 暫定解が続けて良くならなければ再出発をやめるか。
pub(crate) const RESTART_STALL: &str = "cp.restart_stall";
/// `no_overlap` の伝播の強さ。
pub(crate) const NO_OVERLAP: &str = "cp.no_overlap";
/// 分けた変数で最初に試す値の選び方。
pub(crate) const VALUE_SELECTION: &str = "cp.value_selection";
/// `all_different` の伝播の強さ。
pub(crate) const ALL_DIFFERENT: &str = "cp.all_different";
/// `no_overlap` の区間の順序で先に分けるか。
pub(crate) const PRECEDENCE_BRANCHING: &str = "cp.precedence_branching";
/// 目的の上限と費用の上限の行の伝播の強さ。
pub(crate) const COST_BOUND: &str = "cp.cost_bound";
/// 費用の上限の行の下限で、割当の等式ごとに費用をずらすか。
pub(crate) const SHIFT_COSTS: &str = "cp.shift_costs";
/// 再出発のたびに暫定解の近くを探す(大近傍探索)か、どう近傍を選ぶか。
pub(crate) const LNS: &str = "cp.lns";

/// CP エンジンのパラメータ。
pub static PARAMS: [ParamSpec; 11] = [
    ParamSpec {
        id: COST_BOUND,
        kind: ParamKind::Enum {
            choices: &["auto", "linear", "cardinality", "shared"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "目的の上限と、係数が 0 以上の費用の上限の行の、左辺の下限の求め方(auto は shared)",
        doc: "linear は目的を 1 本の線形の行として、各項の最小の和を下限にする(ベース)。cardinality は 0-1 変数の\n          「k 個以上を 1 にする」行(係数が全て等しい行)を互いに素に選び、行ごとに安い順に k 個の費用を足して下限を\n          強め、暫定値との差で 0-1 変数を固定する。shared は行を互いに素に選ばず、k の小さい行から順に、各変数の費用を\n          行の k 番目に安い組の費用までずつ分けて持たせる(変数を共有する行も使える)。選べる行が無ければ linear と同じ。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: LNS,
        kind: ParamKind::Enum {
            choices: &["auto", "off", "random", "graph", "mixed"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "再出発のたびに、暫定解の変数の大半を固定して残りを探す(大近傍探索。auto は mixed)",
        doc: "off は探索だけ(ベース)。random と graph は、目的があり暫定解があるとき、再出発のたびに直前の区間と同じ数の          失敗を近傍に使う。近傍 1 回では、暫定解のうち緩める変数以外を固定し、失敗 50 回まで探す。random は緩める変数を          無作為に、graph は無作為な変数から同じ制約に入る変数をたどって選び、mixed は近傍ごとに graph と random を          入れ替える。緩める割合は選び方ごとに、探し尽くしたら増やし、打ち切ったら減らす。`cp.restarts = off` では効かない。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: SHIFT_COSTS,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "費用の上限の行の下限(cardinality・shared)で、割当の等式ごとに費用を最小の費用だけずらす",
        doc: "off なら費用をそのまま使う(ベース)。on なら「ちょうど 1 つが 1」の 0-1 変数の行(割当の等式)ごとに、行の\
          変数の費用から行の最小の費用 m を引き、m を定数に足す(どの解でも左辺は変わらない)。費用が負の変数\
          (確定済みのシフトとの違い 1 − x など)が 0 以上になり、被覆の行で数えられる。`cp.cost_bound = linear` では効かない。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: VALUE_SELECTION,
        kind: ParamKind::Enum {
            choices: &["auto", "lower", "middle", "objective"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "分けた変数で最初に試す値(auto は objective)",
        doc: "lower は下限(ベース)、middle は取りうる値のうち上下限の真ん中に最も近い値(値ごとの印を持たない広い変数は\n          下限)。objective は、目的と費用の上限の行の下限(`cp.cost_bound` の cardinality・shared)が被覆の行で選ぶ 0-1 変数を 1、
          それ以外を下限にする(選べる行が無ければ lower と同じ)。左の枝で x = 値、右の枝で x ≠ 値 とする。",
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
        doc: "forward_checking は値の決まった変数の値を他の変数から外すだけ(前の呼び出しのあとに新しく決まった変数の分だけ)。\n          hall_intervals(ベース)はそれに加え、取りうる値が区間 [a, b] に収まる変数がちょうど b − a + 1 個ある区間の値を\n          他の変数から外す(1 回 O(n²))。",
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
        id: RESTART_INTERVAL,
        kind: ParamKind::Enum {
            choices: &["auto", "luby", "geometric", "hybrid"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "再出発までの失敗の数の伸ばし方(auto は hybrid)",
        doc: "luby(ベース)は Luby 列 1, 1, 2, 1, 1, 2, 4, … × 100。geometric は 100 から 1.5 倍ずつ伸ばす(短い区間で\n          暫定解を探し、伸びた区間で証明の探索木を捨てずに済む)。hybrid は暫定解が見つかるまで luby、見つかってからは\n          geometric(最初の解を探す間は短い区間を挟み続け、証明では探索木を捨てない)。`cp.restarts = off` では効かない。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: RESTART_STALL,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "暫定解が見つかったあと、続けて 8 回の再出発(大近傍探索を含む)で良くならなければ、以後は再出発しない",
        doc: "off なら最後まで再出発する(ベース)。on なら、暫定解が見つかってから、再出発の区間と大近傍探索で暫定解が\
          良くならない回が続けて 8 回になったら、以後は 1 本の深さ優先の探索にする(学習の無い探索では、再出発のたびに\
          木の上の方を探し直すだけになり、証明が遅くなる)。良くなれば数え直す。`cp.restarts = off` では効かない。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: RESTARTS,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "失敗の数が上限(`cp.restart_interval` で伸ばす)に達したら根に戻って探し直す",
        doc: "off なら 1 本の深さ優先の探索(ベース)。on なら失敗の数が上限に達するたびに根へ戻る(上限の伸ばし方は\
          `cp.restart_interval`)。\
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
    /// 目的の下限が選ぶ 0-1 変数は 1、それ以外は下限。
    Objective,
}

/// 再出発の間隔の伸ばし方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RestartInterval {
    /// Luby 列 × `RESTART_BASE`。
    Luby,
    /// `RESTART_BASE` から `RESTART_GROWTH` 倍ずつ。
    Geometric,
    /// 暫定解が見つかるまで Luby 列、見つかってからは等比。
    Hybrid,
}

/// 大近傍探索の近傍の選び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lns {
    /// 大近傍探索をしない。
    Off,
    /// 緩める変数を無作為に選ぶ。
    Random,
    /// 同じ制約に入る変数をたどって選ぶ。
    Graph,
    /// 近傍ごとに、制約でたどる選び方と無作為な選び方を入れ替える。
    Mixed,
}

/// 目的と費用の上限の行の左辺の下限の求め方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CostBound {
    /// 各項の最小の和(線形の行)。
    Linear,
    /// 互いに素に選んだ被覆の行。
    Cardinality,
    /// 費用を分けて持たせた、変数を共有しうる被覆の行。
    Shared,
}

/// `all_different` の伝播の強さ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AllDifferentRule {
    /// 決まった値を外すだけ。
    ForwardChecking,
    /// 決まった値と Hall 区間。
    HallIntervals,
}

/// 再出発のしかた。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Restarting {
    /// 再出発しない(1 本の深さ優先の探索)。
    Off,
    /// 最後まで再出発する。
    Always,
    /// 暫定解が続けて良くならなくなるまで再出発する(`cp.restart_stall`)。
    UntilStalled,
}

/// 解釈済みの設定。
#[derive(Debug, Clone, Copy)]
pub(crate) struct CpConfig {
    pub(crate) variable_selection: VariableSelection,
    /// 再出発するか(`cp.restarts`・`cp.restart_stall`)。
    pub(crate) restarts: Restarting,
    pub(crate) restart_interval: RestartInterval,
    pub(crate) no_overlap: NoOverlapRule,
    pub(crate) all_different: AllDifferentRule,
    pub(crate) value_selection: ValueSelection,
    pub(crate) precedence_branching: bool,
    pub(crate) cost_bound: CostBound,
    /// 割当の等式ごとに費用をずらす(`cp.shift_costs`)。
    pub(crate) shift_costs: bool,
    pub(crate) lns: Lns,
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
            Some("objective") => ValueSelection::Objective,
            _ => {
                resolved.push((
                    VALUE_SELECTION,
                    ParamValue::Enum(Cow::Borrowed("objective")),
                ));
                ValueSelection::Objective
            }
        };
        let all_different = match params.choice(ALL_DIFFERENT) {
            Some("forward_checking") => AllDifferentRule::ForwardChecking,
            Some("hall_intervals") => AllDifferentRule::HallIntervals,
            _ => {
                resolved.push((
                    ALL_DIFFERENT,
                    ParamValue::Enum(Cow::Borrowed("forward_checking")),
                ));
                AllDifferentRule::ForwardChecking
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
                restarts: match (
                    params.feature(RESTARTS).unwrap_or(true),
                    params.feature(RESTART_STALL).unwrap_or(true),
                ) {
                    (false, _) => Restarting::Off,
                    (true, false) => Restarting::Always,
                    (true, true) => Restarting::UntilStalled,
                },
                restart_interval: restart_interval(params, &mut resolved),
                no_overlap,
                all_different,
                value_selection,
                precedence_branching: params.feature(PRECEDENCE_BRANCHING).unwrap_or(true),
                cost_bound: cost_bound(params, &mut resolved),
                shift_costs: params.feature(SHIFT_COSTS).unwrap_or(true),
                lns: lns(params, &mut resolved),
            },
            resolved,
        )
    }
}

/// `cp.restart_interval`(auto は hybrid)。
fn restart_interval(
    params: &ParamValues,
    resolved: &mut Vec<(&'static str, ParamValue)>,
) -> RestartInterval {
    match params.choice(RESTART_INTERVAL) {
        Some("luby") => RestartInterval::Luby,
        Some("geometric") => RestartInterval::Geometric,
        Some("hybrid") => RestartInterval::Hybrid,
        _ => {
            resolved.push((RESTART_INTERVAL, ParamValue::Enum(Cow::Borrowed("hybrid"))));
            RestartInterval::Hybrid
        }
    }
}

/// `cp.lns`(auto は mixed)。
fn lns(params: &ParamValues, resolved: &mut Vec<(&'static str, ParamValue)>) -> Lns {
    match params.choice(LNS) {
        Some("off") => Lns::Off,
        Some("random") => Lns::Random,
        Some("graph") => Lns::Graph,
        Some("mixed") => Lns::Mixed,
        _ => {
            resolved.push((LNS, ParamValue::Enum(Cow::Borrowed("mixed"))));
            Lns::Mixed
        }
    }
}

/// `cp.cost_bound`(auto は shared)。
fn cost_bound(params: &ParamValues, resolved: &mut Vec<(&'static str, ParamValue)>) -> CostBound {
    match params.choice(COST_BOUND) {
        Some("linear") => CostBound::Linear,
        Some("cardinality") => CostBound::Cardinality,
        Some("shared") => CostBound::Shared,
        _ => {
            resolved.push((COST_BOUND, ParamValue::Enum(Cow::Borrowed("shared"))));
            CostBound::Shared
        }
    }
}
