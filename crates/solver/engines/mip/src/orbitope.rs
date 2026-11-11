//! 割り当て型の対称性を崩す固定([`break_symmetry`]、`mip.symmetry`):係数 1・右辺 1 の 0-1 変数の等式(各行で
//! ちょうど 1 つが 1)が同じ長さ K で並ぶ表を見つけ、列(色・箱)を隣どうし入れ替えても問題が変わらない
//! (`col_swap.rs` で確かめる)なら、列は自由に並べ替えられる。色を初めて使う行の順に並べ直せばどの解も
//! 「行 v は列 v 以下」にできるので、行 v の列 c > v の変数を 0 に固定する(最適解は残る)。`mip.symmetry_rows`
//! なら、さらに列の並びの行 `x_{v,c} ≤ Σ_{u<v} x_{u,c−1}`(列 c を初めて使う行より前に列 c − 1 が使われる)を足す。
//! もとからある両立する崩しの行(`sym_compat.rs`)は確かめから外す。
//! 説明は `docs/book/src/techniques/mip/symmetry.md`。関連:`solver.rs`(呼ぶ側)。

use wingopt_ir::VarId;
use wingopt_solver_lp::LpData;

use crate::col_swap::SwapCheck;
use crate::sym_compat::compatible_rows;
use crate::tolerance::{INTEGRALITY, SYMMETRY_WORK_LIMIT};

/// 割り当て型の表を見つけ、対称性なら固定し、`order_rows` なら列の並びの行も足す。固定した変数の数を返す
/// (見つからなければ 0)。
pub(crate) fn break_symmetry(data: &mut LpData, integer: &[bool], order_rows: bool) -> usize {
    let Some(table) = find_table(data, integer) else {
        return 0;
    };
    let width = table[0].len();
    // 確かめの手間(列の入れ替えの数 × 非零の数)が大きすぎる問題では試さない
    let nonzeros: usize = (0..data.rows_len()).map(|i| data.rows.row(i).0.len()).sum();
    if width.saturating_mul(nonzeros) > SYMMETRY_WORK_LIMIT {
        return 0;
    }
    let mut in_table = vec![false; data.vars()];
    for &j in table.iter().flatten() {
        in_table[j] = true;
    }
    let skip = compatible_rows(data, integer, &table);
    let check = SwapCheck::new(data, &in_table, &skip);
    // 隣の列の入れ替え (c, c + 1) が全て対称性なら、列の並べ替えは全て対称性(隣の互換は対称群を生成する)
    for c in 0..width - 1 {
        let mut perm: Vec<usize> = (0..data.vars()).collect();
        for row in &table {
            perm.swap(row[c], row[c + 1]);
        }
        if !check.holds(data, integer, perm) {
            return 0;
        }
    }
    let ordered: Vec<&Vec<usize>> = clique_first(data, &table)
        .iter()
        .map(|&r| &table[r])
        .collect();
    let mut fixed = 0;
    for (v, row) in ordered.iter().enumerate() {
        for &j in row.iter().skip(v + 1) {
            data.upper[j] = 0.0;
            fixed += 1;
        }
    }
    if order_rows {
        add_order_rows(data, &ordered);
    }
    fixed
}

/// 列の並びの行 `x_{v,c} − Σ_{u<v} x_{u,c−1} ≤ 0`(`1 ≤ c ≤ v`。c > v は固定で 0)を足す。列を「初めて使う行」の
/// 順に並べ直した解はこれを全て満たす(列 c を初めて使う行より前の行が、列 c − 1 を初めて使う)ので、最適解は残る。
fn add_order_rows(data: &mut LpData, ordered: &[&Vec<usize>]) {
    for (v, row) in ordered.iter().enumerate() {
        for c in 1..row.len().min(v + 1) {
            let earlier = ordered[..v].iter().map(|u| (u[c - 1], -1.0));
            let terms = std::iter::once((row[c], 1.0))
                .chain(earlier)
                .filter_map(|(j, a)| VarId::from_index(j).map(|var| (var, a)));
            data.rows.push_row(terms);
            data.row_lower.push(f64::NEG_INFINITY);
            data.row_upper.push(0.0);
        }
    }
}

/// 固定に使う行の順:先頭の行から始め、それまでに選んだ行と衝突する(同じ列の変数を両方 1 にできない
/// `x_{uc} + x_{vc} ≤ 1` の行がある)行の数が最も多い行を次に選ぶ(同数なら衝突の総数、添字の順)。互いに衝突する
/// 行(グラフ彩色のクリーク)が先に並ぶので、固定と伝播で根から別々の列に決まる。どの順でも固定は正しい。
fn clique_first(data: &LpData, table: &[Vec<usize>]) -> Vec<usize> {
    let mut row_of = vec![usize::MAX; data.vars()];
    for (r, row) in table.iter().enumerate() {
        for &j in row {
            row_of[j] = r;
        }
    }
    let mut conflicts: Vec<Vec<usize>> = vec![Vec::new(); table.len()];
    for i in 0..data.rows_len() {
        let (vars, coefs) = data.rows.row(i);
        if vars.len() != 2 || coefs.iter().any(|&a| (a - 1.0).abs() > INTEGRALITY) {
            continue;
        }
        let (u, w) = (row_of[vars[0].index()], row_of[vars[1].index()]);
        if u != usize::MAX && w != usize::MAX && u != w && data.row_upper[i] < 2.0 - INTEGRALITY {
            conflicts[u].push(w);
            conflicts[w].push(u);
        }
    }
    for list in &mut conflicts {
        list.sort_unstable();
        list.dedup();
    }
    let mut order = vec![0];
    let mut chosen = vec![false; table.len()];
    chosen[0] = true;
    let mut links = vec![0usize; table.len()];
    for &w in &conflicts[0] {
        links[w] += 1;
    }
    while order.len() < table.len() {
        let next = (0..table.len())
            .filter(|&r| !chosen[r])
            .max_by_key(|&r| (links[r], conflicts[r].len(), std::cmp::Reverse(r)))
            .unwrap_or(0);
        chosen[next] = true;
        order.push(next);
        for &w in &conflicts[next] {
            links[w] += 1;
        }
    }
    order
}

/// 係数 1・右辺 1 の 0-1 変数の等式で、最も多く現れる長さ(2 以上)のものを、変数が重ならない範囲で集める。各行の
/// 変数は添字の昇順(列の順)。2 行以上なければ `None`。
fn find_table(data: &LpData, integer: &[bool]) -> Option<Vec<Vec<usize>>> {
    let near = |a: f64, b: f64| (a - b).abs() <= INTEGRALITY;
    let binary = |j: usize| integer[j] && near(data.lower[j], 0.0) && near(data.upper[j], 1.0);
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for i in 0..data.rows_len() {
        let (vars, coefs) = data.rows.row(i);
        let partition = near(data.row_lower[i], 1.0)
            && near(data.row_upper[i], 1.0)
            && vars.len() >= 2
            && coefs.iter().all(|&a| near(a, 1.0))
            && vars.iter().all(|v| binary(v.index()));
        if partition {
            let mut row: Vec<usize> = vars.iter().map(|v| v.index()).collect();
            row.sort_unstable();
            rows.push(row);
        }
    }
    // 最も多い長さ
    let mut lengths: Vec<usize> = rows.iter().map(Vec::len).collect();
    lengths.sort_unstable();
    let width = most_common(&lengths)?;
    let mut used = vec![false; data.vars()];
    let mut table = Vec::new();
    for row in rows.into_iter().filter(|r| r.len() == width) {
        if row.iter().any(|&j| used[j]) {
            continue;
        }
        for &j in &row {
            used[j] = true;
        }
        table.push(row);
    }
    (table.len() >= 2).then_some(table)
}

/// 昇順の列で最も多く現れる値(同数なら大きい方)。
fn most_common(sorted: &[usize]) -> Option<usize> {
    let mut best: Option<(usize, usize)> = None;
    for run in sorted.chunk_by(|a, b| a == b) {
        if best.is_none_or(|(n, _)| run.len() >= n) {
            best = Some((run.len(), run[0]));
        }
    }
    best.map(|(_, v)| v)
}
