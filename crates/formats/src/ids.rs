//! コンテナで使う ID の一覧(セクション種別・符号化 ID・圧縮 ID・列の前処理 ID・フラグ)。
//! ID の定義はここだけに置く。
//!
//! 未知の ID は [`FormatError`] で明示的に拒否する(ただし任意のセクションは読み飛ばす)。ID を追加したら
//! `docs/book/src/ir/container.md` の ID 一覧も更新する。関連:`container.rs`、`columnar/`。

use crate::FormatError;

/// セクションのフラグ:このセクションを理解できない読み手はエラーにする。
pub const FLAG_REQUIRED: u32 = 1;

/// 実装済みのセクション種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SectionKind {
    /// メタ情報。
    Meta = 1,
    /// 変数の表。
    Variables = 2,
    /// 制約グループの表。
    Groups = 3,
    /// 線形制約の表。
    Linear = 4,
    /// 目的関数。
    Objective = 5,
    /// 変数名と制約名(任意)。
    Names = 6,
    /// 指示制約の表(IR スキーマ版 3 から)。
    Indicator = 18,
    /// 大域制約(`all_different`・element・table・節)の表(IR スキーマ版 3 から)。
    Global = 20,
    /// 区間・`no_overlap`・cumulative の表(IR スキーマ版 3 から)。
    Scheduling = 22,
}

/// 番号だけ予約したセクション種別(16〜31 は解の意味を変える情報、32 以降はヒント)。
pub const RESERVED_SECTIONS: [(u16, &str); 6] = [
    (16, "quadratic_objective"),
    (17, "quadratic_constraints"),
    (19, "sos"),
    (21, "domains"),
    (32, "initial_solution"),
    (33, "branching_priority"),
];

impl SectionKind {
    /// 実装済みの全種別(書き出す順)。
    pub const ALL: [Self; 9] = [
        Self::Meta,
        Self::Variables,
        Self::Groups,
        Self::Linear,
        Self::Objective,
        Self::Names,
        Self::Indicator,
        Self::Global,
        Self::Scheduling,
    ];

    /// IR スキーマ版 3 で足した種別(版 2 のファイルには無く、空の表として読む)。
    pub const SINCE_V3: [Self; 3] = [Self::Indicator, Self::Global, Self::Scheduling];

    /// 数値からの変換。未知なら `None`(読み飛ばすかどうかはフラグで決める)。
    #[must_use]
    pub fn from_u16(id: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|k| *k as u16 == id)
    }

    /// 表示用の名前。
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Meta => "meta",
            Self::Variables => "variables",
            Self::Groups => "groups",
            Self::Linear => "linear",
            Self::Objective => "objective",
            Self::Names => "names",
            Self::Indicator => "indicator",
            Self::Global => "global_constraints",
            Self::Scheduling => "scheduling",
        }
    }

    /// 書き出すときのフラグ(名前だけが任意)。
    #[must_use]
    pub fn flags(self) -> u32 {
        if self == Self::Names {
            0
        } else {
            FLAG_REQUIRED
        }
    }
}

/// 番号から種別の表示名を返す(予約番号は予約名、未知なら `unknown`)。
#[must_use]
pub fn section_name(id: u16) -> &'static str {
    match SectionKind::from_u16(id) {
        Some(kind) => kind.name(),
        None => RESERVED_SECTIONS
            .iter()
            .find(|(n, _)| *n == id)
            .map_or("unknown", |(_, name)| name),
    }
}

/// セクションの符号化方式(構造 → バイト列)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodingId {
    /// セクションの表を JSON で書く(デバッグ用)。
    Json = 1,
    /// 列の並び(`columnar/`)。
    Columnar = 2,
}

impl EncodingId {
    /// 数値からの変換。
    ///
    /// # Errors
    ///
    /// 未知の ID の場合。
    pub fn from_u8(id: u8) -> Result<Self, FormatError> {
        match id {
            1 => Ok(Self::Json),
            2 => Ok(Self::Columnar),
            _ => Err(FormatError::UnknownEncoding(id)),
        }
    }

    /// 表示用の名前。
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Columnar => "columnar",
        }
    }
}

/// セクションの圧縮方式(バイト列 → バイト列)。1 以降は予約(実測してから ADR で決める)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionId {
    /// 無圧縮。
    None = 0,
}

impl CompressionId {
    /// 数値からの変換。
    ///
    /// # Errors
    ///
    /// 未知の ID の場合。
    pub fn from_u8(id: u8) -> Result<Self, FormatError> {
        match id {
            0 => Ok(Self::None),
            _ => Err(FormatError::UnknownCompression(id)),
        }
    }

    /// 表示用の名前。
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
        }
    }
}

/// 列の前処理(符号化 `columnar` の中で列ごとに選ぶ)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnCodec {
    /// そのままのリトルエンディアン。
    Raw = 0,
    /// 差分を zigzag と可変長整数で書く(整数の列)。
    DeltaVarint = 1,
    /// `f64` のバイトを位置ごとに並べ替える(実数の列)。
    ByteShuffle = 2,
    /// 同じ値の連続を (値, 個数) で書く(整数の列)。
    RunLength = 3,
}

impl ColumnCodec {
    /// 数値からの変換。
    ///
    /// # Errors
    ///
    /// 未知の ID の場合。
    pub fn from_u8(id: u8) -> Result<Self, FormatError> {
        match id {
            0 => Ok(Self::Raw),
            1 => Ok(Self::DeltaVarint),
            2 => Ok(Self::ByteShuffle),
            3 => Ok(Self::RunLength),
            _ => Err(FormatError::UnknownColumnCodec(id)),
        }
    }
}
