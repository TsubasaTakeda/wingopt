//! LU 分解の三角の部分:残りの行列で列か行に非ゼロが 1 つだけのものを、数え上げだけで枢軸に取る。
//!
//! 列に 1 つだけ(列の 1 要素)なら消去が要らず、行に 1 つだけ(行の 1 要素)なら U の行が空なので、どちらも埋まりも
//! 値の更新も起きない。単体法の基底はスラックと三角に近い列が多く、ほとんどの枢軸がここで決まる。残りの核は
//! `lu_markowitz.rs` が消去する。関連:`lu.rs`(使う側)、`../tolerance.rs`。

use super::lu::{Packed, Steps};
use crate::tolerance::{LU_PIVOT_THRESHOLD, SINGULAR_PIVOT};

/// 三角の部分を取ったあとに残った行と列(true が取ったもの)。
pub(super) struct Remaining {
    pub(super) row_done: Vec<bool>,
    pub(super) col_done: Vec<bool>,
}

/// 列 `cols`(位置ごとの非ゼロの `(行, 値)`)の行列から三角の部分を取り、`steps` に足す。
pub(super) fn take(cols: &Packed, steps: &mut Steps) -> Remaining {
    let m = cols.lists();
    let rows = cols.transpose(m);
    let mut col_count: Vec<usize> = (0..m).map(|k| cols.get(k).len()).collect();
    let mut row_count: Vec<usize> = (0..m).map(|i| rows.get(i).len()).collect();
    let (mut row_done, mut col_done) = (vec![false; m], vec![false; m]);

    // 列の 1 要素:行 p の残りが U の行になる。行 p を消すと、その列の非ゼロが 1 つ減る
    let mut queue: Vec<usize> = (0..m).filter(|&k| col_count[k] == 1).collect();
    while let Some(q) = queue.pop() {
        if col_done[q] || col_count[q] != 1 {
            continue;
        }
        let Some(&(p, value)) = cols.get(q).iter().find(|&&(i, _)| !row_done[i]) else {
            continue;
        };
        if value.abs() <= SINGULAR_PIVOT {
            continue;
        }
        let upper = rows
            .get(p)
            .iter()
            .filter(|&&(k, _)| k != q && !col_done[k])
            .copied();
        steps.pivot((p, q, value), [], upper);
        (row_done[p], col_done[q]) = (true, true);
        for &(k, _) in rows.get(p) {
            if !col_done[k] {
                col_count[k] -= 1;
                if col_count[k] == 1 {
                    queue.push(k);
                }
            }
        }
    }

    // 行の 1 要素:列 q の他の行が L の列になる。列 q を消すと、その行の非ゼロが 1 つ減る。
    // 枢軸が列の最大の LU_PIVOT_THRESHOLD 倍に満たなければ、L が大きくなるので核に残す
    let mut queue: Vec<usize> = (0..m)
        .filter(|&i| !row_done[i] && row_count[i] == 1)
        .collect();
    while let Some(p) = queue.pop() {
        if row_done[p] || row_count[p] != 1 {
            continue;
        }
        let Some(&(q, value)) = rows.get(p).iter().find(|&&(k, _)| !col_done[k]) else {
            continue;
        };
        let active = || cols.get(q).iter().filter(|&&(i, _)| !row_done[i]);
        let largest = active().fold(0.0f64, |a, &(_, v)| a.max(v.abs()));
        if value.abs() < LU_PIVOT_THRESHOLD * largest || value.abs() <= SINGULAR_PIVOT {
            continue;
        }
        let lower = active()
            .filter(|&&(i, _)| i != p)
            .map(|&(i, v)| (i, v / value));
        steps.pivot((p, q, value), lower, []);
        (row_done[p], col_done[q]) = (true, true);
        for &(i, _) in cols.get(q) {
            if !row_done[i] {
                row_count[i] -= 1;
                if row_count[i] == 1 {
                    queue.push(i);
                }
            }
        }
    }
    Remaining { row_done, col_done }
}
