//! 求解中のイベント([`Event`])、実行情報([`RunInfo`])、検証モード([`VerifyMode`])。
//!
//! イベントはソルバーが Observer 経由で通知し、実行情報は合成ルート(CLI・Python)が組み立てる。
//! 関連:`result.rs`、`wingopt-solver-api` の `Observer`。

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use crate::{LevelResult, Solution};

/// 求解中に起きた出来事 1 件。経過時間と作業量カウンタを必ず持つ。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Event {
    /// 求解開始からの経過秒数。
    pub elapsed_secs: f64,
    /// エンジン固有の作業量カウンタ(反復回数など)。実行環境によらず再現する。
    pub work: u64,
    /// 探索木のノード数(分枝限定法など、ノードを数えるエンジンだけ)。古い JSON には無いので省略できる。
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub nodes: Option<u64>,
    /// 出来事の内容。
    pub kind: EventKind,
}

/// イベントの内容。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "type", rename_all = "snake_case")
)]
pub enum EventKind {
    /// 暫定解が更新された。
    Incumbent {
        /// 新しい暫定解。
        solution: Solution,
        /// レベルごとの値と限界。
        levels: Vec<LevelResult>,
    },
    /// 限界(下界・上界)が更新された。
    BoundUpdate {
        /// レベルごとの値と限界。
        levels: Vec<LevelResult>,
    },
    /// 処理の段階が切り替わった(例:`presolve`)。
    Phase {
        /// 段階の名前。
        name: String,
    },
}

/// 検証のモード。既定は [`VerifyMode::Final`]。
///
/// ```
/// use wingopt_ir::VerifyMode;
/// assert_eq!("all".parse::<VerifyMode>(), Ok(VerifyMode::All));
/// assert!("full".parse::<VerifyMode>().is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum VerifyMode {
    /// 検証しない(違反リストは「未検証」)。
    Off,
    /// 最終解だけ検証する。
    #[default]
    Final,
    /// 暫定解が見つかるたびに検証する。
    All,
}

impl FromStr for VerifyMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "off" => Ok(Self::Off),
            "final" => Ok(Self::Final),
            "all" => Ok(Self::All),
            _ => Err(format!("verify は off / final / all のいずれかです: {s}")),
        }
    }
}

impl fmt::Display for VerifyMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Off => "off",
            Self::Final => "final",
            Self::All => "all",
        })
    }
}

/// 1 回の求解の実行情報。合成ルートが組み立てて Log に含める。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RunInfo {
    /// 使ったエンジンの ID(例:`wingopt.lp`)。
    pub solver_id: String,
    /// 求解にかかった秒数(検証を除く)。
    pub solve_secs: f64,
    /// 検証のモード。
    pub verify_mode: VerifyMode,
    /// 検証にかかった秒数の合計(`all` では全暫定解の合計)。`off` では 0。
    pub verify_secs: f64,
    /// 検証した解の数。
    pub verified_solutions: u32,
    /// 暫定解のうち、有効な要素に違反があった数(`all` のときだけ数える)。
    pub invalid_solutions: u32,
    /// 実際に使ったパラメータの値(ID → 値の表示)。`auto` はエンジンが選んだものに置き換わる。
    pub params: BTreeMap<String, String>,
}
