//! エンジンが対応する要素の宣言([`Capabilities`])と、モデルとの照合。
//!
//! 合成ルートが求解の前に [`Capabilities::check`] を呼ぶ。関連:`error.rs` の `Unsupported`。

use wingopt_ir::{Constraint, Model, VarKind};

use crate::Unsupported;

/// エンジンが対応する変数種別・制約種別・目的の形。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "対応の有無を項目ごとに並べる宣言で、状態機械ではない"
)]
pub struct Capabilities {
    /// 連続変数に対応する。
    pub continuous: bool,
    /// 整数変数に対応する。
    pub integer: bool,
    /// 0-1 変数に対応する。
    pub binary: bool,
    /// 線形制約に対応する。
    pub linear_constraints: bool,
    /// 複数レベルの辞書式目的をエンジン内で直接扱える。
    pub native_lexicographic: bool,
}

impl Capabilities {
    /// モデルがこのエンジンで解けるかを照合する。無効グループの制約も種別の照合には含める。
    ///
    /// # Errors
    ///
    /// 対応していない変数種別・制約種別・複数レベルの目的が含まれる場合。
    pub fn check(&self, model: &Model) -> Result<(), Unsupported> {
        for var in &model.variables {
            let (supported, feature) = match var.kind() {
                VarKind::Continuous => (self.continuous, "連続変数"),
                VarKind::Integer => (self.integer, "整数変数"),
                VarKind::Binary => (self.binary, "0-1 変数"),
            };
            if !supported {
                return Err(Unsupported { feature });
            }
        }
        for constraint in &model.constraints {
            // Constraint は non_exhaustive。未知の種別は対応外として扱う
            let supported = matches!(constraint, Constraint::Linear(_)) && self.linear_constraints;
            if !supported {
                return Err(Unsupported {
                    feature: "この種類の制約",
                });
            }
        }
        if model.objective.levels.len() > 1 && !self.native_lexicographic {
            return Err(Unsupported {
                feature: "複数レベルの辞書式目的",
            });
        }
        Ok(())
    }
}
