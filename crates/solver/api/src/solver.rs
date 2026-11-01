//! エンジンが実装するトレイト([`SolverFactory`]、[`Solver`])と求解の結果([`SolveOutcome`])。
//!
//! 合成ルートは ID でファクトリを選び、`create` で設定を検証し、`capabilities` を照合して
//! `solve` を呼ぶ。関連:`options.rs`、`observer.rs`、`capability.rs`。

use wingopt_ir::{LevelResult, Model, Solution, Status, Termination};

use crate::{Capabilities, ConfigError, Observer, ParamSpec, ParamValue, SolveOptions, StopToken};

/// エンジンの入口。ID とパラメータの宣言を持ち、設定済みの [`Solver`] を作る。
pub trait SolverFactory: Send + Sync {
    /// エンジンの ID(例:`wingopt.lp`)。
    fn id(&self) -> &'static str;

    /// このエンジンのパラメータの宣言。
    fn params(&self) -> &'static [ParamSpec];

    /// 設定済みのソルバーを作る。
    ///
    /// # Errors
    ///
    /// オプションがこのエンジンで使えない場合。
    fn create(&self, options: SolveOptions) -> Result<Box<dyn Solver>, ConfigError>;
}

/// 設定済みのソルバー。
pub trait Solver {
    /// 対応する要素。合成ルートが求解前に照合する。
    fn capabilities(&self) -> Capabilities;

    /// モデルを解く。イベントは `observer` に通知し、`stop` が立ったら早めに戻る。
    /// 無効グループ(`active = false`)の制約は無視する。
    fn solve(
        &mut self,
        model: &Model,
        observer: &mut dyn Observer,
        stop: &StopToken,
    ) -> SolveOutcome;
}

/// エンジンの作業量の統計。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SolveStats {
    /// エンジン固有の作業量カウンタの最終値。
    pub work: u64,
    /// 探索木のノード数(ノードを数えるエンジンだけ)。
    pub nodes: Option<u64>,
}

/// 求解の結果。Log への変換は上位層で行う。
#[derive(Debug, Clone, PartialEq)]
pub struct SolveOutcome {
    /// 何が分かったか。
    pub status: Status,
    /// なぜ止まったか。
    pub termination: Termination,
    /// 最良の解(見つかった場合)。
    pub solution: Option<Solution>,
    /// レベルごとの値と限界。
    pub levels: Vec<LevelResult>,
    /// 作業量の統計。
    pub stats: SolveStats,
    /// エラーや中断の理由(人が読む文)。
    pub reason: Option<String>,
    /// `auto` などをエンジンが実際の選択に置き換えたパラメータ(ID, 値)。
    pub resolved: Vec<(&'static str, ParamValue)>,
}

impl SolveOutcome {
    /// エラーで求解できなかったことを表す結果を作る。
    ///
    /// ```
    /// use wingopt_ir::Status;
    /// use wingopt_solver_api::SolveOutcome;
    /// let outcome = SolveOutcome::error("未実装");
    /// assert_eq!(outcome.status, Status::Error);
    /// ```
    #[must_use]
    pub fn error(reason: impl Into<String>) -> Self {
        Self {
            status: Status::Error,
            termination: Termination::Failed,
            solution: None,
            levels: Vec::new(),
            stats: SolveStats::default(),
            reason: Some(reason.into()),
            resolved: Vec::new(),
        }
    }
}
