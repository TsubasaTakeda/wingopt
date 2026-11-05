//! 再現できる擬似乱数([`Rng`]、xorshift64)。種は `SolveOptions::seed` から作る。
//!
//! 依存を増やさず、エンジンどうしも依存しないので、MIP の中に自作する(CP・局所探索エンジンの `rng.rs` と同じ作り)。
//! 関連:`rins.rs`(使う側)。

/// xorshift64。
pub(crate) struct Rng(u64);

impl Rng {
    /// 種から作る(0 にならないよう混ぜる)。
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// `[0, n)` の整数(`n` は 1 以上)。
    pub(crate) fn below(&mut self, n: usize) -> usize {
        let n = u64::try_from(n).unwrap_or(u64::MAX).max(1);
        usize::try_from(self.next() % n).unwrap_or(0)
    }
}
