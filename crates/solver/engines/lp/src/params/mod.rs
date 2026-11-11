//! LP エンジンのパラメータの宣言([`PARAMS`])。パラメータの唯一の情報源。
//!
//! 工夫は 1 つずつパラメータにし、ベース(工夫なし)と発展形を切り替えて比べられるようにする。選択肢を持つものは
//! `auto`(エンジンが選ぶ)を既定にする。値の解釈は `config.rs` の [`LpConfig::from_params`]。
//! 追加の手順は skill: add-parameter。解説ページは `docs/book/src/techniques/lp/`。

mod config;

use std::borrow::Cow;

pub use config::{
    IpmOptions, LpAlgorithm, LpConfig, PresolveOptions, PresolveRules, SimplexOptions,
};
use wingopt_solver_api::{ParamKind, ParamSpec, ParamValue, Stability};

/// アルゴリズムの選択(`auto` は単体法)。
pub(crate) const ALGORITHM: &str = "lp.algorithm";
/// 単体法の種類(主・双対)。
pub(crate) const SIMPLEX_METHOD: &str = "lp.simplex.method";
/// 単体法の pricing の選択。
pub(crate) const SIMPLEX_PRICING: &str = "lp.simplex.pricing";
/// 双対単体法の出る変数の選び方。
pub(crate) const SIMPLEX_DUAL_PRICING: &str = "lp.simplex.dual_pricing";
/// 双対単体法の比の検定。
pub(crate) const SIMPLEX_DUAL_RATIO: &str = "lp.simplex.dual_ratio";
/// 双対単体法の費用の摂動。
pub(crate) const SIMPLEX_DUAL_PERTURBATION: &str = "lp.simplex.dual_perturbation";
/// 単体法の基底の持ち方。
pub(crate) const SIMPLEX_FACTORIZATION: &str = "lp.simplex.factorization";
/// 主単体法で、入る変数の候補の一覧を持つか(dantzig・devex)。
pub(crate) const SIMPLEX_CANDIDATE_LIST: &str = "lp.simplex.candidate_list";
/// 単体法の被約費用の求め方。
pub(crate) const SIMPLEX_REDUCED_COSTS: &str = "lp.simplex.reduced_costs";
/// 内点法の方式の選択。
pub(crate) const IPM_METHOD: &str = "lp.ipm.method";
/// 内点法の正規方程式の解き方。
pub(crate) const IPM_LINEAR_SOLVER: &str = "lp.ipm.linear_solver";
/// 主双対内点法の上限の扱い。
pub(crate) const IPM_UPPER_BOUNDS: &str = "lp.ipm.upper_bounds";
/// 主双対内点法の初期点。
pub(crate) const IPM_STARTING_POINT: &str = "lp.ipm.starting_point";
/// 係数の尺度の調整。
pub(crate) const SCALING: &str = "lp.scaling";
/// presolve の on / off。
pub(crate) const PRESOLVE: &str = "lp.presolve";
/// presolve の規則:冗長な行の削除。
pub(crate) const PRESOLVE_REDUNDANT_ROWS: &str = "lp.presolve.redundant_rows";
/// presolve の規則:強制される行による変数の固定。
pub(crate) const PRESOLVE_FORCING_ROWS: &str = "lp.presolve.forcing_rows";
/// presolve の規則:平行な行をまとめる。
pub(crate) const PRESOLVE_PARALLEL_ROWS: &str = "lp.presolve.parallel_rows";

/// 列挙型のパラメータを宣言する(既定は `auto`、experimental)。
const fn choice(
    id: &'static str,
    choices: &'static [&'static str],
    summary: &'static str,
    doc: &'static str,
) -> ParamSpec {
    ParamSpec {
        id,
        kind: ParamKind::Enum { choices },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary,
        doc,
        since: "0.0.0",
        stability: Stability::Experimental,
    }
}

/// on / off のパラメータを宣言する(experimental)。
const fn feature(
    id: &'static str,
    default: bool,
    summary: &'static str,
    doc: &'static str,
) -> ParamSpec {
    ParamSpec {
        id,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(default),
        summary,
        doc,
        since: "0.0.0",
        stability: Stability::Experimental,
    }
}

/// LP エンジンのパラメータ。
pub static PARAMS: [ParamSpec; 18] = [
    choice(
        ALGORITHM,
        &["auto", "simplex", "ipm"],
        "LP のアルゴリズム(auto は simplex)",
        "simplex は上下限付き変数の改訂単体法、ipm は内点法(方式は lp.ipm.method)。",
    ),
    choice(
        IPM_METHOD,
        &["auto", "affine_scaling", "path_following", "mehrotra"],
        "内点法の方式(auto は mehrotra)",
        "affine_scaling は主問題だけのアフィンスケーリング法(ベース)、path_following は σ 固定の主双対パス追跡法、\
         mehrotra は Mehrotra の予測子・修正子法。",
    ),
    choice(
        IPM_STARTING_POINT,
        &["auto", "ones", "mehrotra"],
        "主双対内点法の初期点(auto は mehrotra)",
        "ones は z = s = 1、y = 0(ベース)、mehrotra は最小ノルムの解を正の側へずらした点。affine_scaling には効かない。",
    ),
    choice(
        IPM_LINEAR_SOLVER,
        &["auto", "dense", "sparse"],
        "内点法の正規方程式の解き方(auto は sparse)",
        "dense は M D Mᵀ を密な m × m の行列にして Cholesky 分解する(ベース。1 反復が m³、メモリが m²)、sparse は最小次数で         並べ替えた疎な Cholesky 分解(並べ替えと非ゼロの位置は 1 回だけ求め、反復ごとに値だけを計算し直す)。",
    ),
    choice(
        IPM_UPPER_BOUNDS,
        &["auto", "rows", "implicit"],
        "主双対内点法の、両側に上下限のある変数の上限の扱い(auto は implicit)",
        "rows は上限ごとに行 z + w = u を足す(ベース。行の数が増える)、implicit は行を足さず、上限までの余裕とその双対を\
         正規方程式の対角の項に入れる。affine_scaling は常に rows。",
    ),
    choice(
        SIMPLEX_METHOD,
        &["auto", "primal", "dual"],
        "単体法の種類(auto は dual。費用が全て 0 の LP では primal)",
        "primal は主単体法(第 1 段階 → 第 2 段階、ベース)、dual は双対単体法(双対実行可能な基底から始め、第 1 段階が\
         要らない。始められなければ primal で解く)。auto は dual だが、費用が全て 0 の LP(実行可能解を探すだけ)では\
         双対の目的が動かず進み具合を測れないので primal で解く。",
    ),
    choice(
        SIMPLEX_PRICING,
        &["auto", "bland", "dantzig", "partial", "devex"],
        "単体法の入る変数の選び方(auto は devex)",
        "bland は添字最小(ベース、巡回しない)、dantzig は被約費用が最大、partial は列を区間に分けて区間ごとに dantzig、\
         devex は辺の長さの近似で正規化した被約費用が最大。どれも退化が続くと一時的に bland。",
    ),
    choice(
        SIMPLEX_DUAL_PRICING,
        &["auto", "largest_infeasibility", "steepest_edge"],
        "双対単体法の出る変数の選び方(auto は steepest_edge)",
        "largest_infeasibility は上下限からのはみ出しが最大の基底変数(ベース)、steepest_edge は はみ出しの 2 乗を\
         B⁻¹ の行のノルムの 2 乗で割った値が最大のもの(双対の最急辺。重みは Forrest–Goldfarb の式で更新)。",
    ),
    choice(
        SIMPLEX_DUAL_RATIO,
        &["auto", "textbook", "harris", "bound_flipping"],
        "双対単体法の比の検定(auto は textbook)",
        "textbook は双対の歩幅が最小の折れ点で止める(ベース)、harris は比に許容の幅を足した上限の内で枢軸が最大の\
         変数を選ぶ(小さすぎる枢軸を避ける)、bound_flipping は双対の目的の傾きが正の間は折れ点を越え、越えた変数\
         (両側に上下限のあるもの)を反対の上下限へ移す(長い歩幅)。",
    ),
    choice(
        SIMPLEX_CANDIDATE_LIST,
        &["auto", "off", "on"],
        "主単体法の dantzig・devex で、改善する変数を区間ごとに集めた上位の候補を一覧に残し、次の数反復は一覧の中から選ぶ\
         (auto は行の平均の非ゼロが 32 以上なら on)",
        "off なら毎反復で全ての列を調べる(ベース)。on なら、前回の続きの区間から改善する変数を 32 個以上集めて上位 32 個を\
         一覧に残し、一覧が空になるか 16 反復たつまでは一覧の変数だけを今の被約費用と重みで比べ直して選ぶ。被約費用は\
         一覧なら計算し直し、無ければ更新する(lp.simplex.reduced_costs が auto のとき)。partial・bland では使わない。",
    ),
    feature(
        SIMPLEX_DUAL_PERTURBATION,
        true,
        "双対単体法で退化した枢軸が続いたら、費用を摂動して同点を崩す(off は Bland の規則に切り替える)",
        "非基底変数の費用を、双対実行可能性を保つ向きに少しずつ違う量だけずらす。摂動した費用で最適になったら、元の費用に\
         戻して主単体法で仕上げる。目的が 0 の問題のように被約費用が揃った問題で、巡回と停滞を防ぐ。",
    ),
    choice(
        SIMPLEX_FACTORIZATION,
        &["auto", "dense_inverse", "lu"],
        "単体法の基底の持ち方(auto は lu)",
        "dense_inverse は密な B⁻¹ を m × m で持ち枢軸ごとに更新する(ベース。メモリと 1 回の更新が m²)、lu は疎な LU 分解\
         (Markowitz の枢軸選択)と積形式の更新で、一定の枢軸ごとに分解し直す。",
    ),
    choice(
        SIMPLEX_REDUCED_COSTS,
        &["auto", "recompute", "update"],
        "単体法の被約費用の求め方(auto は主単体法なら recompute、双対単体法なら update)",
        "recompute は毎反復で単体乗数から計算し直す(ベース)、update は枢軸行で前の値を更新する(主単体法では\
         第 2 段階のみ。一定の反復ごとに計算し直す)。",
    ),
    choice(
        SCALING,
        &["auto", "off", "geometric", "equilibration"],
        "係数の尺度の調整(auto は geometric)",
        "off は調整なし(ベース)、geometric は行と列を係数の幾何平均で割る(数回繰り返す)、equilibration は行と列を\
         最大の係数で割る。倍率は 2 のべきに丸める。",
    ),
    feature(
        PRESOLVE,
        true,
        "求解の前に presolve でモデルを縮小する(固定変数・空の行・単一要素の行・空の列)",
        "等価な変換で変数と行を減らしてから解き、解を元の変数へ戻す。on / off は手動で選ぶ。",
    ),
    feature(
        PRESOLVE_REDUNDANT_ROWS,
        true,
        "presolve で冗長な行(変数の上下限から常に満たされる行)を消す",
        "行の取りうる値の範囲が行の上下限に収まるなら、その行は解に影響しないので消す。lp.presolve が off なら効かない。",
    ),
    feature(
        PRESOLVE_FORCING_ROWS,
        true,
        "presolve で強制される行(上下限ぎりぎりでしか満たせない行)の変数を固定する",
        "行の取りうる値の最大(最小)が行の下限(上限)に等しいなら、全変数をその値を作る上下限に固定する。\
         lp.presolve が off なら効かない。",
    ),
    feature(
        PRESOLVE_PARALLEL_ROWS,
        true,
        "presolve で平行な行(項が定数倍の 2 行)を 1 行にまとめる",
        "行 k の項が行 i の λ 倍なら、行 k の範囲を λ で割って行 i の範囲と重ね、行 k を消す(同じ係数の下限の行と\
         上限の行が 1 本の範囲の行になる)。lp.presolve が off なら効かない。",
    ),
];
