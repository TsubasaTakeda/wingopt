//! 検証モード `all` 用のデコレータ:Observer を包み、暫定解イベントのたびに検証する。
//!
//! ソルバー本体は検証の有無を意識しない。関連:`run.rs`、`wingopt_verify::check`。

use wingopt_ir::{Event, EventKind, Model};
use wingopt_solver_api::Observer;
use wingopt_verify::{Tolerances, check};

/// 暫定解の検証の集計。
#[derive(Debug, Clone, Copy, Default)]
pub struct CheckSummary {
    /// 検証にかかった秒数の合計。
    pub secs: f64,
    /// 検証した解の数。
    pub count: u32,
    /// 有効な要素に違反があった解の数。
    pub invalid: u32,
}

/// 暫定解を検証してから内側の Observer に渡す。
pub struct VerifyingObserver<'a> {
    model: &'a Model,
    tol: Tolerances,
    inner: &'a mut dyn Observer,
    /// ここまでの集計。
    pub summary: CheckSummary,
}

impl<'a> VerifyingObserver<'a> {
    pub fn new(model: &'a Model, tol: Tolerances, inner: &'a mut dyn Observer) -> Self {
        Self {
            model,
            tol,
            inner,
            summary: CheckSummary::default(),
        }
    }
}

impl Observer for VerifyingObserver<'_> {
    fn on_event(&mut self, event: &Event) {
        if let EventKind::Incumbent { solution, .. } = &event.kind {
            self.summary.count += 1;
            match check(self.model, solution, &self.tol) {
                Ok(report) => {
                    self.summary.secs += report.elapsed_secs;
                    if !report.is_feasible() {
                        self.summary.invalid += 1;
                    }
                }
                Err(_) => self.summary.invalid += 1,
            }
        }
        self.inner.on_event(event);
    }
}

#[cfg(test)]
mod tests {
    use wingopt_ir::{Solution, VarKind, Variable};
    use wingopt_solver_api::RecordingObserver;

    use super::*;

    fn incumbent(values: Vec<f64>) -> Event {
        Event {
            elapsed_secs: 0.0,
            work: 0,
            kind: EventKind::Incumbent {
                solution: Solution { values },
                levels: Vec::new(),
            },
        }
    }

    #[test]
    fn checks_every_incumbent_and_forwards_events() {
        let mut model = Model::default();
        let x = Variable::new("x", VarKind::Integer, 0.0, 1.0).unwrap();
        model.variables.push(x);
        let mut recorder = RecordingObserver::default();
        let mut observer = VerifyingObserver::new(&model, Tolerances::default(), &mut recorder);
        observer.on_event(&incumbent(vec![1.0]));
        observer.on_event(&incumbent(vec![0.5])); // 整数性の違反
        let summary = observer.summary;
        assert_eq!(summary.count, 2);
        assert_eq!(summary.invalid, 1);
        assert!(summary.secs >= 0.0);
        assert_eq!(recorder.events.len(), 2);
    }
}
