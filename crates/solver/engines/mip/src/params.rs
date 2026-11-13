//! MIP エンジンのパラメータの宣言([`PARAMS`])。パラメータの唯一の情報源。
//!
//! 工夫の段は `auto`(エンジンが選ぶ)を既定にし、ベースと発展形を切り替えて比べられるようにする。
//! エンジンが受け付けるのは、これに LP のパラメータ(`lp.*`。LP 緩和に効く)を同じ ID のまま足したもの([`ACCEPTED`])。
//! パラメータの値は [`MipConfig::from_params`] で解釈する(`auto` の解決もここ)。
//! 追加の手順は skill: add-parameter。解説ページは `docs/book/src/techniques/mip/`。

use std::borrow::Cow;
use std::sync::LazyLock;

use crate::cuts::{CoverStyle, CutKinds};
use wingopt_solver_api::{ParamKind, ParamSpec, ParamValue, ParamValues, Stability};
use wingopt_solver_lp::LpConfig;

/// ノードの選び方の選択(`auto` は hybrid)。
pub(crate) const NODE_SELECTION: &str = "mip.node_selection";
/// 子ノードを親の最適基底から解き直すか。
pub(crate) const WARM_START: &str = "mip.warm_start";
/// 分枝する変数の選び方。
pub(crate) const BRANCHING: &str = "mip.branching";
/// 丸めのヒューリスティックを使うか。
pub(crate) const ROUNDING: &str = "mip.rounding";
/// ロックの無い向きに丸めるヒューリスティックを使うか。
pub(crate) const LOCK_ROUNDING: &str = "mip.lock_rounding";
/// 整数変数を固定して連続変数の LP を解き直すヒューリスティックを使うか。
pub(crate) const FIX_AND_RESOLVE: &str = "mip.fix_and_resolve";
/// 見つけた点を 1 変数ずつ改善する(1-opt)か。
pub(crate) const ONE_OPT: &str = "mip.one_opt";
/// 飛び込みのヒューリスティックを使うか。
pub(crate) const DIVING: &str = "mip.diving";
/// 飛び込みで行き詰まったら前の歩へ戻り、暫定解が無い間は飛び込みを多く試すか。
pub(crate) const DIVE_BACKTRACKING: &str = "mip.dive_backtracking";
/// 暫定解と LP 緩和の解で値が同じ整数変数を固定した部分問題を解く(RINS)か。
pub(crate) const RINS: &str = "mip.rins";
/// 目的値の整数性で限界を切り上げるか。
pub(crate) const OBJECTIVE_INTEGRALITY: &str = "mip.objective_integrality";
/// ノードの上下限の伝播を使うか。
pub(crate) const PROPAGATION: &str = "mip.propagation";
/// 上下限の伝播で「ちょうど 1 つが 1」の組を使うか。
pub(crate) const EXACTLY_ONE: &str = "mip.exactly_one";
/// 根で被覆の切除平面を足すか。
pub(crate) const COVER_CUTS: &str = "mip.cover_cuts";
/// 根でクリークの切除平面を足すか。
pub(crate) const CLIQUE_CUTS: &str = "mip.clique_cuts";
/// 被覆の切除平面で、被覆の外の変数を重みに応じた係数で持ち上げるか。
pub(crate) const COVER_LIFTING: &str = "mip.cover_lifting";
/// LP を解き直さずに、LP 緩和の値の大きい整数変数から固定と伝播を繰り返して実行可能解を探すか。
pub(crate) const FIX_PROPAGATE: &str = "mip.fix_propagate";
/// 割り当て型の対称性を、列の並べ方を固定して崩すか。
pub(crate) const SYMMETRY: &str = "mip.symmetry";
/// 割り当て型の対称性を崩すとき、列の並びの行も足すか。
pub(crate) const SYMMETRY_ROWS: &str = "mip.symmetry_rows";
/// 暫定解が十分良くなったら、問題を締め直して探索をやり直すか。
pub(crate) const RESTART: &str = "mip.restart";
/// 根で在庫の経路の切除平面((l, S) 不等式)を足すか。
pub(crate) const PATH_CUTS: &str = "mip.path_cuts";
/// 根で混合整数丸めの切除平面を足すか。
pub(crate) const MIR_CUTS: &str = "mip.mir_cuts";

/// MIP エンジンが受け付ける全てのパラメータ:MIP の [`PARAMS`] と、LP 緩和に渡す LP のパラメータ(ADR 0021)。
pub(crate) static ACCEPTED: LazyLock<Vec<ParamSpec>> = LazyLock::new(|| {
    PARAMS
        .iter()
        .chain(wingopt_solver_lp::PARAMS.iter())
        .cloned()
        .collect()
});

/// MIP エンジンのパラメータ。
pub static PARAMS: [ParamSpec; 22] = [
    ParamSpec {
        id: NODE_SELECTION,
        kind: ParamKind::Enum {
            choices: &["auto", "depth_first", "best_first", "hybrid"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "分枝限定法で次に調べるノードの選び方(auto は hybrid)",
        doc: "depth_first は最後に作ったノード(ベース)、best_first は LP 緩和の下界が最小のノード、hybrid は暫定解が\
          見つかるまで depth_first、見つかった後は best_first(発展形)。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: WARM_START,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "子ノードの LP 緩和を、親の最適基底から双対単体法で解き直す",
        doc: "off なら毎回最初から解く(ベース)。on なら LP 緩和の presolve を切り、親の基底を受け渡す(ADR 0015)。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: BRANCHING,
        kind: ParamKind::Enum {
            choices: &[
                "auto",
                "first",
                "most_fractional",
                "pseudocost",
                "reliability",
            ],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "分枝する変数の選び方(auto は reliability)",
        doc: "first は整数でない変数のうち添字が最小のもの(ベース)、most_fractional は分数部分が 0.5 に最も近いもの、\n          pseudocost は分枝した子の下界の増え幅の平均(擬似費用)から見込んだ下向きと上向きの増え幅の積が最大のもの、\n          reliability は pseudocost のうち記録の少ない変数だけ、2 つの子の LP を解いて増え幅を測る(強い分枝)。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: ROUNDING,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "丸めのヒューリスティック:各ノードの LP 解を丸め、実行可能なら暫定解にする",
        doc: "off なら暫定解は整数の LP 解だけ(ベース)。on なら整数変数を最も近い整数に丸めた点を試す(O(非ゼロの数))。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: LOCK_ROUNDING,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "ロックの丸め:各ノードの LP 解の整数変数を、行を新たに破らない向きに丸め、実行可能なら暫定解にする",
        doc: "off なら使わない(ベース)。on なら、下げても(上げても)どの行も破れない変数を切り下げ(切り上げ)、両方に\n          ロックのある変数は最も近い整数に丸めた点を試す(O(非ゼロの数))。集合被覆の Σ x ≥ 1 などで効く。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: FIX_AND_RESOLVE,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "固定して解き直す:根と一定のノードごとに、整数変数を丸めて固定し、連続変数の LP を解いて暫定解を探す",
        doc: "off なら使わない(ベース)。on なら、ロックの丸めと全て切り上げの 2 通りで整数変数を固定し、連続変数だけの\n          LP を解く(LP を最大 2 回)。固定費の 0-1 変数と連続変数を持つ問題(ロットサイジング・施設配置)で効く。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: ONE_OPT,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "1-opt:ヒューリスティックで見つけた点の整数変数を 1 つずつ、行を破らない限り目的が良くなる向きへ動かす",
        doc: "off なら見つけた点をそのまま使う(ベース)。on なら |費用| の大きい整数変数から順に、全ての行と上下限を\n          満たす最大の整数の幅だけ動かす(O(非ゼロの数))。集合被覆で、切り上げた点の余分な列を外す。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: FIX_PROPAGATE,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "LP を解き直さずに、LP 緩和の値の大きい整数変数から順に固定して上下限を伝播し、実行可能解を探す",
        doc: "off なら試さない(ベース)。on なら根と、暫定解が無い間は 10 ノードごと(見つかってからは 200 ノードごと)に、
          値の大きい整数変数から固定し(0-1 変数は値が正なら 1 から)、伝播で範囲が空になればもう一方の値に変える。
          整数変数が全て決まれば連続変数の LP を解く。`mip.propagation` の伝播を使う。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: DIVING,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "飛び込み:根と一定のノードごとに、分数の整数変数を 1 つずつ切り上げて固定し、伝播して LP を解き直す",
        doc: "off なら使わない(ベース)。on なら切り上げまでの距離が最も小さい変数を固定し、上下限を伝播して前の基底から\n          LP を解き直すことを、解が整数になるまで繰り返す(実行不能ならその歩を切り下げに変える)。実行可能解を探す\n          だけの 0-1 の問題で効く。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: DIVE_BACKTRACKING,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "飛び込みで切り上げも切り下げも駄目なら前の歩へ戻り、暫定解が無い間は飛び込みを 10 ノードごとに試す",
        doc: "off なら行き詰まったら諦め、飛び込みは根と 200 ノードごと(ベース)。on なら切り下げを試していない前の歩へ\n          戻ってそちらを試し(1 回の飛び込みで 50 回まで)、暫定解が見つかるまでは 10 ノードごとに飛び込む。\n          `mip.diving = off` では効かない。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: RINS,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "RINS:暫定解があるとき、LP 緩和の解と暫定解で値が同じ整数変数を固定し、残りを小さな分枝限定法で解く",
        doc: "off なら使わない(ベース)。on なら暫定解が変わったノードと一定のノードごとに、ノードの LP 緩和の解と暫定解で\n          値が同じ整数変数を暫定解の値に固定し(固定できる整数変数が 3 割未満なら試さない)、暫定値より良い解を\n          ノード 500 までの分枝限定法で探す。部分問題のノードの合計は、元の探索のノード数までにする。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: OBJECTIVE_INTEGRALITY,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "目的値が整数の刻みになる問題で、LP 緩和の限界を切り上げて枝刈りする",
        doc: "off なら限界は LP 緩和の値のまま(ベース)。on なら、整数変数の費用が全て整数で連続変数の費用が全て 0 のとき、\
          限界 z を c0 + ⌈z − c0⌉ に強める(c0 は目的の定数項)。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: PROPAGATION,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "ノードの上下限の伝播:行の取りうる範囲から変数の上下限を詰め、LP を解く前に実行不能なノードを捨てる",
        doc: "off なら上下限は分枝で変えたものだけ(ベース)。on なら各ノードで LP を解く前に、分枝した変数を含む行から          上下限を詰める(整数変数は整数に丸める)。暫定解があれば「暫定値より良い」を目的の行として加える。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: COVER_CUTS,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(false),
        summary: "根で、0-1 変数だけの行から被覆の切除平面(被覆 C の全ては 1 にできない)を足して LP 緩和を締める",
        doc: "off なら切除平面を足さない(ベース)。on なら根の LP 緩和の解で破られる被覆の切除平面を行として足し、前の\n          基底から解き直すことを 30 回まで繰り返す(緩和の値の伸びが小さくなれば止める)。足した行は全てのノードで使う。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: COVER_LIFTING,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "被覆の切除平面で、被覆の外の変数に、重みが被覆の重い方から h 個の和以上なら係数 h を付ける(持ち上げ)",
        doc: "off なら被覆で最も重い変数以上に重いものだけを係数 1 で足す(広げた被覆、ベース)。on なら被覆の重みを重い順に
          並べた部分和 μ_h で、μ_h ≤ 重み となる最大の h(被覆の大きさ − 1 まで)を係数にする。`mip.cover_cuts = off` では
          効かない。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: CLIQUE_CUTS,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(false),
        summary: "根で、両方を 1 にできない 0-1 のリテラルの組(衝突グラフ)からクリークの切除平面を足して LP 緩和を締める",
        doc: "off なら足さない(ベース)。on なら 2 変数の行と、高々 1 つしか 1 にできない行から衝突グラフを作り、根の LP\n          緩和の解で値の和が 1 を超えるクリークを貪欲に探して足す(グラフ彩色では Σ_{v∈K} x_vc ≤ y_c になる)。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: MIR_CUTS,
        kind: ParamKind::Enum {
            choices: &["auto", "off", "on"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "根で、行(か連続変数を消すように足し合わせた数本の行)から混合整数丸めの切除平面を足して LP 緩和を締める(auto では、在庫の経路が無ければ根で試し、根の限界が 0.75% 以上上がれば残す)",
        doc: "off なら足さない(ベース)。on なら連続変数を上下限か変数の上下限 x ≤ d + e y で置き換え、整数変数を近い方の
          上下限から測り、δ で割って丸める。破られなければ、上下限から遠い連続変数を消すように 6 本まで行を足し合わせる。
          ロットサイジングの (l, S) 不等式や流れの被覆の切除平面はこの形で出る。auto は変数の上下限の行(連続変数 1 つと
          整数変数 1 つの行)があり、`mip.path_cuts` の在庫の経路が無ければ on を選ぶ(0-1 変数だけの問題では LP が重く
          なるだけで、在庫の経路があれば (l, S) 不等式の方が強かった)。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: PATH_CUTS,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "根で、在庫の行の経路(ロットサイジングなど)から (l, S) 不等式を足して LP 緩和を締める(経路が無い問題では何もしない)",
        doc: "off なら足さない(ベース)。on なら在庫の行 s_{t−1} + x_t − s_t = d_t(x_t ≤ M y_t)が在庫の変数でつながった
          経路を根で見つけ、期 l ごとに Σ_{t∈S} x_t ≤ Σ_{t∈S} d_{tl} y_t + s_l が最も破られる S(x*_t > d_{tl} y*_t の期)
          を足す。d_{tl} は t〜l 期の需要の和。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: SYMMETRY,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "列(色・箱)を入れ替えても変わらない割り当て型の表を見つけ、行 v の列 v より後ろの変数を 0 に固定して対称性を崩す",
        doc: "off なら何もしない(ベース)。on なら係数 1・右辺 1 の 0-1 変数の等式が同じ長さで並ぶ表を見つけ、隣の列の
          入れ替えが行・目的・上下限を全て写すことを確かめてから、行 v の列 c > v を 0 に固定する(色を初めて使う行の
          順に並べ直せば、どの解もこの形にできる)。表が無いか、対称でなければ何もしない。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: SYMMETRY_ROWS,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "割り当て型の対称性を崩すとき、列の並びの行(列 c を使う行より前に列 c − 1 が使われる)も足す",
        doc: "off なら `mip.symmetry` の固定だけ(ベース)。on なら行 v・列 c(1 ≤ c ≤ v)ごとに
          x_{v,c} ≤ Σ_{u<v} x_{u,c−1} を足す(固定はこの行から導ける形の一部)。`mip.symmetry` が off か、
          表が見つからなければ何もしない。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: RESTART,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "暫定解が出発時より 10% 以上良くなったら、暫定値で上下限と 0-1 変数の係数を締めた問題を根から解き直す",
        doc: "off なら 1 本の探索で解く(ベース)。on なら暫定解が出発時の値(前回の暫定解か、最初の暫定解)から
          10%(× (1 + |値|))以上良くなるたびに、暫定値を目的の上限にして根の上下限を伝播で詰め、0-1 変数を 1 つだけ
          含む片側の行の係数を詰めた上下限から決まる値まで締めて(選言型の大きな M など)、暫定解を引き継いで根から
          解き直す。やり直すのは 8 回まで。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: EXACTLY_ONE,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "上下限の伝播で、「ちょうど 1 つが 1」の 0-1 変数の組の寄与を、1 になる 1 つの変数の係数として扱う",
        doc: "off なら行の項を 1 つずつ数える(ベース)。on なら係数が全て 1 で右辺が 1 の 0-1 変数の等式を組にし、組の\n          全ての変数を含む行では、組の寄与を 1 になりうる変数の係数の最小〜最大として数え、行を外れる変数を 0 に\n          固定する(時刻添字型の開始時刻の和から時間窓が出る)。`mip.propagation = off` では効かない。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
];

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
    /// 暫定解が十分良くなったら締め直してやり直す(`mip.restart`。`restart.rs`)。
    pub(crate) restart: bool,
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
                    clique: params.feature(CLIQUE_CUTS).unwrap_or(false),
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
                restart: params.feature(RESTART).unwrap_or(true),
                seed: 0,
            },
            resolved.into_iter().chain(lp_resolved).collect(),
        )
    }
}
