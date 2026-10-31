//! パラメータレジストリ([`ParamRegistry`])と、検証済みの値の集合([`ParamValues`])。
//!
//! 未知のキー・型違い・範囲外を求解前にエラーにする。関連:`param.rs`。

use std::collections::BTreeMap;

use crate::{ConfigError, ParamKind, ParamSpec, ParamValue};

/// 登録済みパラメータの一覧。
#[derive(Debug, Clone, Default)]
pub struct ParamRegistry {
    specs: BTreeMap<&'static str, &'static ParamSpec>,
}

/// 検証済みのパラメータ値。指定されなかったパラメータは既定値で埋まっている。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParamValues {
    values: BTreeMap<&'static str, ParamValue>,
}

impl ParamRegistry {
    /// 宣言の一覧からレジストリを作る。
    ///
    /// # Errors
    ///
    /// 同じ ID が 2 回宣言された場合。
    pub fn new(specs: impl IntoIterator<Item = &'static ParamSpec>) -> Result<Self, ConfigError> {
        let mut map = BTreeMap::new();
        for spec in specs {
            if map.insert(spec.id, spec).is_some() {
                return Err(ConfigError::DuplicateParam(spec.id));
            }
        }
        Ok(Self { specs: map })
    }

    /// 登録済みの宣言を ID 順に返す。
    pub fn specs(&self) -> impl Iterator<Item = &'static ParamSpec> + '_ {
        self.specs.values().copied()
    }

    /// 利用者が指定した値を検証し、既定値で埋めた [`ParamValues`] を返す。
    ///
    /// 整数は実数パラメータにも渡せる(実数に変換する)。
    ///
    /// # Errors
    ///
    /// 未知のキー・型違い・範囲外・選択肢に無い値・NaN の場合。
    pub fn validate(&self, raw: &BTreeMap<String, ParamValue>) -> Result<ParamValues, ConfigError> {
        let mut values: BTreeMap<_, _> = self
            .specs
            .values()
            .map(|s| (s.id, s.default.clone()))
            .collect();
        for (id, value) in raw {
            let spec = self
                .specs
                .get(id.as_str())
                .ok_or_else(|| ConfigError::UnknownParam(id.clone()))?;
            values.insert(spec.id, check_value(spec, value)?);
        }
        Ok(ParamValues { values })
    }
}

impl ParamValues {
    /// パラメータの値。登録されていない ID なら `None`。
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&ParamValue> {
        self.values.get(id)
    }

    /// 全パラメータ(ID 順)。
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &ParamValue)> + '_ {
        self.values.iter().map(|(&id, v)| (id, v))
    }

    /// Enum パラメータの値。型が違うか未登録なら `None`。
    #[must_use]
    pub fn choice(&self, id: &str) -> Option<&str> {
        match self.get(id)? {
            ParamValue::Enum(v) => Some(v.as_ref()),
            _ => None,
        }
    }

    /// Feature パラメータの値。型が違うか未登録なら `None`。
    #[must_use]
    pub fn feature(&self, id: &str) -> Option<bool> {
        match self.get(id)? {
            ParamValue::Feature(on) => Some(*on),
            _ => None,
        }
    }
}

fn check_value(spec: &ParamSpec, value: &ParamValue) -> Result<ParamValue, ConfigError> {
    let out_of_range = || ConfigError::OutOfRange {
        id: spec.id.to_owned(),
        value: value.to_string(),
        range: spec.kind.range_text(),
    };
    let accept_if = |ok: bool, v: ParamValue| if ok { Ok(v) } else { Err(out_of_range()) };
    match (&spec.kind, value) {
        (ParamKind::Feature, ParamValue::Feature(_)) => Ok(value.clone()),
        (ParamKind::Int { min, max }, ParamValue::Int(v)) => {
            accept_if((min..=max).contains(&v), value.clone())
        }
        (ParamKind::Float { min, max }, ParamValue::Float(v)) => {
            accept_if((min..=max).contains(&v), value.clone())
        }
        (ParamKind::Float { min, max }, ParamValue::Int(i)) => {
            #[expect(
                clippy::cast_precision_loss,
                reason = "整数を実数パラメータに渡すときの変換。2^53 を超える精度は求めない"
            )]
            let v = *i as f64;
            accept_if((*min..=*max).contains(&v), ParamValue::Float(v))
        }
        (ParamKind::Enum { choices }, ParamValue::Enum(v)) => {
            accept_if(choices.contains(&v.as_ref()), value.clone())
        }
        _ => Err(ConfigError::TypeMismatch {
            id: spec.id.to_owned(),
            expected: spec.kind.type_name(),
            found: value.type_name(),
        }),
    }
}
