//! 求解中のイベントを受け取る [`Observer`] と、中断用の [`StopToken`]。
//!
//! ライブラリは標準出力を使わず、ログや進捗はすべて Observer 経由で返す。
//! 関連:`wingopt_ir::Event`。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use wingopt_ir::Event;

/// 求解中のイベントの受け取り手。
pub trait Observer {
    /// イベントを 1 件受け取る。
    fn on_event(&mut self, event: &Event);
}

/// イベントを捨てる Observer。
#[derive(Debug, Clone, Copy, Default)]
pub struct NullObserver;

impl Observer for NullObserver {
    fn on_event(&mut self, _event: &Event) {}
}

/// イベントをすべて記録する Observer。テストと Log の組み立てに使う。
#[derive(Debug, Clone, Default)]
pub struct RecordingObserver {
    /// 受け取った順のイベント。
    pub events: Vec<Event>,
}

impl Observer for RecordingObserver {
    fn on_event(&mut self, event: &Event) {
        self.events.push(event.clone());
    }
}

/// 求解の中断要求。複製したトークンはすべて同じ状態を共有する。
///
/// ```
/// use wingopt_solver_api::StopToken;
/// let token = StopToken::default();
/// let shared = token.clone();
/// shared.stop();
/// assert!(token.is_stopped());
/// ```
#[derive(Debug, Clone, Default)]
pub struct StopToken(Arc<AtomicBool>);

impl StopToken {
    /// 中断を要求する。
    pub fn stop(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// 中断が要求されていれば `true`。エンジンは区切りのよいところで確認する。
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}
