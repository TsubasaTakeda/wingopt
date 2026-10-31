//! 求解オプション([`SolveOptions`]):スレッド数・時間制限・シード・検証済みパラメータ。
//!
//! 関連:`registry.rs`(`ParamValues` を作る)、`solver.rs`(`SolverFactory::create` が受け取る)。

use std::time::Duration;

use crate::{ConfigError, ParamValues};

/// 求解オプション。
#[derive(Debug, Clone, PartialEq)]
pub struct SolveOptions {
    /// 使うスレッド数(1 以上)。
    pub threads: u32,
    /// 時間制限。`None` なら無制限。
    pub time_limit: Option<Duration>,
    /// 乱数のシード。同じシードなら同じ結果になる。
    pub seed: u64,
    /// 検証済みのパラメータ。
    pub params: ParamValues,
}

impl Default for SolveOptions {
    fn default() -> Self {
        Self {
            threads: 1,
            time_limit: None,
            seed: 0,
            params: ParamValues::default(),
        }
    }
}

impl SolveOptions {
    /// スレッド数などの値の範囲を検査する。
    ///
    /// # Errors
    ///
    /// スレッド数が 0 の場合。
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.threads == 0 {
            return Err(ConfigError::InvalidOption(
                "threads は 1 以上です".to_owned(),
            ));
        }
        Ok(())
    }
}
