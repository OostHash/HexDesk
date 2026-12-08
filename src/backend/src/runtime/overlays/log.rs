//! The log of overlay visits: one operation per visit and the entries for
//! what the tracker decided.

use hexdesk_overlays::{Decision, Millis, Overlay, Screen, Signal, SignalKind, Visit, VisitId};
use tracing::Span;

use super::{now, status, Runtime};

impl Runtime {
    /// The log operation of a visit; a detached span when it has none.
    pub(super) fn op(&self, visit: VisitId) -> Span {
        self.ops.get(&visit).cloned().unwrap_or_else(Span::none)
    }

    pub(super) fn begin_op(&mut self, visit: &Visit) -> Span {
        if let Some(op) = self.key_op.take() {
            self.ops.insert(visit.id, op.clone());
            return op;
        }
        let span = match visit.screen {
            Screen::RelicSelection => hexdesk_diag::op!(relic_pick, "Relic selection"),
            Screen::RelicRefinement => hexdesk_diag::op!(relic_pick, "Relic refinement"),
            Screen::RewardChoice => hexdesk_diag::op!(relic_reward, "Fissure rewards"),
            Screen::Riven => hexdesk_diag::op!(riven, "Riven screen"),
        };
        self.ops.insert(visit.id, span.clone());
        span
    }

    pub(super) fn drop_ended_ops(&mut self) {
        let current = self.tracker.current().map(|v| v.id);
        self.ops.retain(|id, _| Some(*id) == current);
    }

    pub(super) fn log_decision(&mut self, signal: &Signal, decision: &Decision) {
        let by = signal.source();
        let late_ms = now() - signal.at;
        match decision {
            Decision::Entered { visit, overlay_on } => {
                self.log_entered(visit, *overlay_on, &by, late_ms);
                self.testing.enter(visit.id, visit.screen);
            }
            Decision::Left {
                visit,
                reason,
                next,
                next_overlay_on,
            } => {
                let overlay = visit.screen.overlay();
                self.op(visit.id).in_scope(|| {
                    info_for!(
                        overlay,
                        visit = visit.id,
                        screen = visit.screen.name(),
                        reason = reason.name(),
                        by = %by,
                        late_ms,
                        "Screen left"
                    )
                });
                self.testing.leave(visit.id, visit.screen);
                if let Some(next) = next {
                    self.log_entered(next, *next_overlay_on, &by, late_ms);
                    self.testing.enter(next.id, next.screen);
                }
            }
            Decision::Hidden { visit } | Decision::ShownAgain { visit } => {
                let overlay = self
                    .tracker
                    .current()
                    .map_or(Overlay::RelicPick, |v| v.screen.overlay());
                let message = if matches!(decision, Decision::Hidden { .. }) {
                    "Overlay hidden by the player; the screen is still up"
                } else {
                    "Overlay shown again by the overlay key"
                };
                self.op(*visit)
                    .in_scope(|| info_for!(overlay, visit = *visit, "{message}"));
            }
            Decision::Ignored(why) => {
                let overlay = match signal.kind {
                    SignalKind::Title(Some(screen)) => Some(screen.overlay()),
                    _ => self.tracker.current().map(|v| v.screen.overlay()),
                };
                let reason = why.describe();
                match overlay {
                    Some(overlay) => {
                        debug_for!(overlay, by = %by, reason = %reason, late_ms, "Signal ignored")
                    }
                    None => {
                        hexdesk_diag::debug!(overlay, by = %by, reason = %reason, late_ms, "Signal ignored")
                    }
                }
            }
        }
    }

    pub(super) fn log_entered(
        &mut self,
        visit: &Visit,
        overlay_on: bool,
        by: &str,
        late_ms: Millis,
    ) {
        let overlay = visit.screen.overlay();
        self.begin_op(visit).in_scope(|| {
            info_for!(
                overlay,
                visit = visit.id,
                screen = visit.screen.name(),
                by = %by,
                late_ms,
                overlay_on,
                "Screen entered"
            )
        });
        if !overlay_on {
            let text = match overlay {
                Overlay::RelicPick => "Relic Pick overlay is turned off",
                Overlay::RelicReward => "Relic Reward overlay is turned off",
                Overlay::Riven => "Riven overlay is turned off",
            };
            status(&self.app, text);
        }
    }
}
