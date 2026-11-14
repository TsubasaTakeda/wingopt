//! MIP エンジンの設定([`MipConfig`])と、検証済みのパラメータからの解釈([`MipConfig::from_params`]。`auto` の解決もここ)。
//! パラメータの宣言は `params.rs`。関連:`solver.rs`(作る側)、`branch.rs`・`heuristic.rs` など(使う側)。

use std::borrow::Cow;

use wingopt_solver_api::{ParamValue, ParamValues};
use wingopt_solver_lp::LpConfig;

use crate::cuts::{ConflictSource, CoverStyle, CutKinds};
use crate::params::{
    BRANCHING, CLIQUE_CUTS, CLIQUE_PROBING, COVER_CUTS, COVER_LIFTING, DIVE_BACKTRACKING, DIVING,
    EXACTLY_ONE, FIX_AND_RESOLVE, FIX_PROPAGATE, LOCK_ROUNDING, MIR_CUTS, NODE_SELECTION,
    OBJECTIVE_INTEGRALITY, ONE_OPT, PATH_CUTS, PROPAGATION, REDUCED_COST_FIXING, RESTART, RINS,
    ROUNDING, SYMMETRY, SYMMETRY_ROWS, WARM_START,
};

/// 次に調べるノードの選び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeSelection {
    /// 最後に作ったノード(深さ優先)。
    DepthFirst,
    /// 下界が最小のノード(最良優先)。同点は後に作った方。
    BestFirst,
    /// 暫定解が見つかるまで深さ優先、見つかった後は最良優先。
    Hybrid,
}

/// 分枝する変数の選び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Branching {
    /// 整数でない変数のうち添字が最小のもの。
    First,
    /// 分数部分が 0.5 に最も近いもの。
    MostFractional,
    /// 擬似費用の点数(下向きと上向きの増え幅の見込みの積)が最大のもの。
    PseudoCost,
    /// 擬似費用。記録の少ない変数は 2 つの子の LP を解いて測る(信頼度分枝)。
    Reliability,
}

/// 割り当て型の対称性の崩し方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Symmetry {
    /// 崩さない。
    Off,
    /// 行 v の列 c > v を 0 に固定する(`mip.symmetry`)。
    Fix,
    /// 固定に加えて列の並びの行を足す(`mip.symmetry_rows`)。
    FixAndRows,
}

/// 限定(枝刈り)を強める工夫。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pruning {
    /// 目的値の整数性で限界を切り上げる(`mip.objective_integrality`)。
    pub(crate) objective_integrality: bool,
    /// ノードの上下限の伝播(`mip.propagation`)。
    pub(crate) propagation: bool,
    /// 伝播で「ちょうど 1 つが 1」の組を使う(`mip.exactly_one`)。
    pub(crate) exactly_one: bool,
}

/// 暫定値を使って問題を締める工夫。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tightening {
    /// 暫定解が十分良くなったら締め直してやり直す(`mip.restart`。`restart.rs`)。
    pub(crate) restart: bool,
    /// 暫定解があれば、ノードの被約費用で整数変数の幅を詰める(`mip.reduced_cost_fixing`。`reduced_fix.rs`)。
    pub(crate) reduced_cost_fixing: bool,
}

/// 毎ノード試す丸め(`heuristic.rs`)。
#[derive(Debug, Clone, Copy)]
pub(crate) struct RoundingOptions {
    /// 最も近い整数への丸め(`mip.rounding`)。
    pub(crate) nearest: bool,
    /// ロックの無い向きへの丸め(`mip.lock_rounding`)。
    pub(crate) locks: bool,
    /// LP を解き直さずに固定と伝播を繰り返す(`mip.fix_propagate`)。
    pub(crate) propagate: bool,
}

/// 見つけた点・暫定解を改善するヒューリスティック。
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImprovementOptions {
    /// 見つけた点の 1-opt(`mip.one_opt`)。
    pub(crate) one_opt: bool,
    /// 部分問題を解く改善(`mip.rins`、`rins.rs`)。
    pub(crate) rins: bool,
}

/// 暫定解を探すヒューリスティック(`heuristic.rs`)。
#[derive(Debug, Clone, Copy)]
pub(crate) struct HeuristicOptions {
    /// 毎ノード試す丸め。
    pub(crate) rounding: RoundingOptions,
    /// 整数変数を固定して解き直す(`mip.fix_and_resolve`)。
    pub(crate) fix_and_resolve: bool,
    /// 飛び込み(`mip.diving`)。
    pub(crate) diving: bool,
    /// 飛び込みで前の歩へ戻り、暫定解が無い間は多く試す(`mip.dive_backtracking`)。
    pub(crate) dive_backtracking: bool,
    pub(crate) improvement: ImprovementOptions,
}

/// 解釈済みの設定。
#[derive(Debug, Clone, Copy)]
pub(crate) struct MipConfig {
    pub(crate) node_selection: NodeSelection,
    pub(crate) warm_start: bool,
    pub(crate) branching: Branching,
    pub(crate) heuristics: HeuristicOptions,
    pub(crate) pruning: Pruning,
    /// LP 緩和の解き方(`lp.*` のパラメータ。解き直しでは presolve を切る)。
    pub(crate) lp: LpConfig,
    /// 根で足す切除平面の種類(`mip.cover_cuts`・`mip.cover_lifting`・`mip.clique_cuts`・`mip.mir_cuts`)。
    pub(crate) cuts: CutKinds,
    /// 割り当て型の対称性の崩し方(`mip.symmetry`・`mip.symmetry_rows`。`solver.rs` で探索の前に崩す)。
    pub(crate) symmetry: Symmetry,
    /// `mip.mir_cuts = auto`(解く問題に変数の上下限の行があるかで `cuts.mir` を決める。`solver.rs` で解決する)。
    pub(crate) mir_auto: bool,
    /// `mip.clique_cuts = auto`(「ちょうど 1 つが 1」の組を 2 つ丸ごと含む行があるかで `cuts.clique` を決める。
    /// `solver.rs` で解決する)。
    pub(crate) clique_auto: bool,
    /// 暫定値を使って問題を締める工夫(`mip.restart`・`mip.reduced_cost_fixing`)。
    pub(crate) tightening: Tightening,
    /// 乱数の種(`SolveOptions::seed`。RINS の無作為な固定に使う。`from_params` では 0)。
    pub(crate) seed: u64,
}

impl MipConfig {
    /// 検証済みのパラメータから設定を作り、`auto` をエンジンが選んだ値に置き換えた組を返す(LP のものも含む)。
    pub(crate) fn from_params(params: &ParamValues) -> (Self, Vec<(&'static str, ParamValue)>) {
        let mut resolved = Vec::new();
        let (lp, lp_resolved) = LpConfig::from_params(params);
        let node_selection = match params.choice(NODE_SELECTION) {
            Some("depth_first") => NodeSelection::DepthFirst,
            Some("best_first") => NodeSelection::BestFirst,
            Some("hybrid") => NodeSelection::Hybrid,
            _ => {
                resolved.push((NODE_SELECTION, ParamValue::Enum(Cow::Borrowed("hybrid"))));
                NodeSelection::Hybrid
            }
        };
        let branching = match params.choice(BRANCHING) {
            Some("first") => Branching::First,
            Some("most_fractional") => Branching::MostFractional,
            Some("pseudocost") => Branching::PseudoCost,
            Some("reliability") => Branching::Reliability,
            // auto は集合被覆・多次元ナップサック・一般化割当の実測で決めた(branching-and-rounding.md の表)
            _ => {
                resolved.push((BRANCHING, ParamValue::Enum(Cow::Borrowed("reliability"))));
                Branching::Reliability
            }
        };
        (
            Self {
                node_selection,
                warm_start: params.feature(WARM_START).unwrap_or(true),
                branching,
                heuristics: HeuristicOptions {
                    rounding: RoundingOptions {
                        nearest: params.feature(ROUNDING).unwrap_or(true),
                        locks: params.feature(LOCK_ROUNDING).unwrap_or(true),
                        propagate: params.feature(FIX_PROPAGATE).unwrap_or(true),
                    },
                    fix_and_resolve: params.feature(FIX_AND_RESOLVE).unwrap_or(true),
                    diving: params.feature(DIVING).unwrap_or(true),
                    dive_backtracking: params.feature(DIVE_BACKTRACKING).unwrap_or(true),
                    improvement: ImprovementOptions {
                        one_opt: params.feature(ONE_OPT).unwrap_or(true),
                        rins: params.feature(RINS).unwrap_or(true),
                    },
                },
                pruning: Pruning {
                    objective_integrality: params.feature(OBJECTIVE_INTEGRALITY).unwrap_or(true),
                    propagation: params.feature(PROPAGATION).unwrap_or(true),
                    exactly_one: params.feature(EXACTLY_ONE).unwrap_or(true),
                },
                lp,
                cuts: CutKinds {
                    cover: params.feature(COVER_CUTS).unwrap_or(false).then(|| {
                        if params.feature(COVER_LIFTING).unwrap_or(true) {
                            CoverStyle::Lifted
                        } else {
                            CoverStyle::Extended
                        }
                    }),
                    clique: (params.choice(CLIQUE_CUTS) != Some("off")).then(|| {
                        if params.feature(CLIQUE_PROBING).unwrap_or(true) {
                            ConflictSource::RowsAndProbing
                        } else {
                            ConflictSource::Rows
                        }
                    }),
                    mir: params.choice(MIR_CUTS) == Some("on"),
                    path: params.feature(PATH_CUTS).unwrap_or(true),
                },
                symmetry: match (
                    params.feature(SYMMETRY).unwrap_or(true),
                    params.feature(SYMMETRY_ROWS).unwrap_or(true),
                ) {
                    (false, _) => Symmetry::Off,
                    (true, false) => Symmetry::Fix,
                    (true, true) => Symmetry::FixAndRows,
                },
                mir_auto: matches!(params.choice(MIR_CUTS), None | Some("auto")),
                clique_auto: matches!(params.choice(CLIQUE_CUTS), None | Some("auto")),
                tightening: Tightening {
                    restart: params.feature(RESTART).unwrap_or(true),
                    reduced_cost_fixing: params.feature(REDUCED_COST_FIXING).unwrap_or(true),
                },
                seed: 0,
            },
            resolved.into_iter().chain(lp_resolved).collect(),
        )
    }
}
