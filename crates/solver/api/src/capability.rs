//! エンジンが対応する要素の宣言([`Capabilities`])と、モデルとの照合。
//!
//! 合成ルートが求解の前に [`Capabilities::check`] を呼ぶ。関連:`error.rs` の `Unsupported`。

use wingopt_ir::{ConstraintKind, Model, VarKind};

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
    /// 対応する線形以外の制約の種類(大域制約・論理制約・スケジューリング)。
    pub constraints: &'static [ConstraintKind],
}

impl Capabilities {
    /// モデルがこのエンジンで解けるかを照合する。無効グループの制約も種別の照合には含める。
    ///
    /// # Errors
    ///
    /// 対応していない変数種別・制約種別(線形以外の制約を含む)・複数レベルの目的が含まれる場合。
    pub fn check(&self, model: &Model) -> Result<(), Unsupported> {
        for &kind in &model.vars.kind {
            let (supported, feature) = match kind {
                VarKind::Continuous => (self.continuous, "連続変数"),
                VarKind::Integer => (self.integer, "整数変数"),
                VarKind::Binary => (self.binary, "0-1 変数"),
            };
            if !supported {
                return Err(Unsupported { feature });
            }
        }
        // 制約の種類を足したら、その表もここで照合する
        if !model.linear.is_empty() && !self.linear_constraints {
            return Err(Unsupported {
                feature: "線形制約",
            });
        }
        for kind in model.global.kinds() {
            if !self.constraints.contains(&kind) {
                return Err(Unsupported {
                    feature: constraint_name(kind),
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

/// 線形以外の制約の種類の表示名。
fn constraint_name(kind: ConstraintKind) -> &'static str {
    match kind {
        ConstraintKind::Linear => "線形制約",
        ConstraintKind::AllDifferent => "all_different",
        ConstraintKind::Element => "element",
        ConstraintKind::Table => "table",
        ConstraintKind::Clause => "節",
        ConstraintKind::Indicator => "指示制約",
        ConstraintKind::NoOverlap => "no_overlap",
        ConstraintKind::Cumulative => "cumulative",
        _ => "未知の制約",
    }
}
