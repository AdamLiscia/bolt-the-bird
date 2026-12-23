//! Push 4 core, lane legend: the "legend rule", with the player choosing.
//!
//! CR 704.5j (rules of November 6, 2026): "If two or more legendary permanents with the same name are
//! controlled by the same player, that player chooses one of them, and the rest are put into their
//! owners' graveyards. This is called the 'legend rule.'"
//!
//! [`Game::state_based_actions`] stops before it does anything while such a choice is missing
//! ([`W4LegendState::waits`]), and whoever called it asks (`Game::w4legend_ask`): one name after another,
//! the players in turn order from the active one (CR 101.4), as `Decision::LpPbAsk` with
//! `LpPbWhy::W4Legend`, answered with `Action::Pick` of the one to keep (the newest is offered first).
//! Then the check starts again, now with every choice made, so that the rest leave at the same time as
//! everything else it finds (CR 704.3). They're put into the graveyard: not destroyed, not
//! sacrificed.
//!
//! [`Game::w4legend_applies`] is where cards that switch the rule off are asked.

use super::*;

/// What goes on once the choices are made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4LegendThen {
    /// This player gets priority.
    Priority(PlayerId),
    /// The checks of the cleanup step (CR 514.3a).
    Cleanup,
}

#[derive(Clone, Debug, Default)]
pub struct W4LegendState {
    /// The last check stopped: a player has to choose first.
    pub waits: bool,
    /// The permanents chosen so far, with their zone change counts, until the check uses them.
    pub kept: Vec<(ObjId, u32)>,
    /// Set while a player is being asked.
    pub then: Option<W4LegendThen>,
    /// The cleanup step's checks put a permanent into the graveyard for the "legend rule" (CR 514.3a).
    pub applied: bool,
}

impl Game {
    /// Whether the "legend rule" applies to `id`: a legendary permanent that nothing exempts. An
    /// exempt one doesn't count for the others either.
    fn w4legend_applies(&self, id: ObjId) -> bool {
        if !self.types_of(id).legendary {
            return false;
        }
        let exempt = self.lppb_not_legendary(id)
            || (self.w3cf.on && self.w3cf_no_legend_rule(id)) // Sliver Gravemother (game/w3c_f.rs)
            || self.legend_rule_off(self.obj(id).controller); // Mirror Box, Hall of Echoes
        !exempt
    }

    /// The permanents of which a player has to keep one, in battlefield order (oldest first).
    fn w4legend_groups(&self) -> Vec<Vec<ObjId>> {
        let mut groups: Vec<Vec<ObjId>> = Vec::new();
        for &x in &self.battlefield {
            if !self.w4legend_applies(x) {
                continue;
            }
            let (p, name) = (self.obj(x).controller, self.name_of(x));
            let same = |g: &&mut Vec<ObjId>| self.obj(g[0]).controller == p && self.name_of(g[0]) == name;
            match groups.iter_mut().find(same) {
                Some(g) => g.push(x),
                None => groups.push(vec![x]),
            }
        }
        groups.retain(|g| g.len() > 1);
        groups
    }

    /// The one of `group` its controller chose to keep.
    fn w4legend_kept(&self, group: &[ObjId]) -> Option<ObjId> {
        let kept = |x: &ObjId| self.w4legend.kept.contains(&(*x, self.obj(*x).zcc));
        group.iter().copied().find(kept)
    }

    /// The permanents the "legend rule" puts into the graveyard in this check, or `None` (and `waits`)
    /// if a player still has to choose.
    pub(super) fn w4legend_losers(&mut self) -> Option<Vec<ObjId>> {
        let mut out = Vec::new();
        for g in self.w4legend_groups() {
            let Some(keep) = self.w4legend_kept(&g) else {
                self.w4legend.waits = true;
                return None;
            };
            out.extend(g.into_iter().filter(|&x| x != keep));
        }
        self.w4legend.applied |= !out.is_empty();
        Some(out)
    }

    /// Whether the question now is one for the "legend rule".
    pub(super) fn w4legend_asks(&self) -> bool {
        matches!(
            self.decision,
            Some(Decision::LpPbAsk {
                why: LpPbWhy::W4Legend,
                ..
            })
        )
    }

    /// The next name whose controller hasn't chosen, in turn order.
    fn w4legend_next(&self) -> Option<Vec<ObjId>> {
        let groups = self.w4legend_groups();
        self.apnap().find_map(|p| {
            groups
                .iter()
                .find(|g| self.obj(g[0]).controller == p && self.w4legend_kept(g).is_none())
                .cloned()
        })
    }

    /// If the state-based actions just checked wait for a choice, asks for it: `true`. `then` goes on
    /// afterwards, beginning with the same check.
    pub(super) fn w4legend_ask(&mut self, then: W4LegendThen) -> bool {
        if !self.w4legend.waits || self.is_over() {
            return false;
        }
        self.w4legend.waits = false;
        let Some(&newest) = self.w4legend_next().as_ref().and_then(|g| g.last()) else {
            return false;
        };
        let player = self.obj(newest).controller;
        self.w4legend.then = Some(then);
        let why = LpPbWhy::W4Legend;
        self.ask(
            player,
            Decision::LpPbAsk {
                source: newest,
                player,
                why,
            },
        );
        self.decision.is_some()
    }

    /// Every one of that name, the newest first.
    pub(super) fn w4legend_legal(&self) -> Vec<Action> {
        let group = self.w4legend_next().unwrap_or_default();
        group.into_iter().rev().map(Action::Pick).collect()
    }

    pub(super) fn w4legend_chosen(&mut self, a: Action) {
        if let Action::Pick(x) = a {
            let zcc = self.obj(x).zcc;
            self.w4legend.kept.push((x, zcc));
        }
        self.w4legend_go_on();
    }

    /// On with what the question interrupted, also when a player has just left the game.
    pub(super) fn w4legend_go_on(&mut self) {
        match self.w4legend.then.take() {
            Some(W4LegendThen::Priority(p)) => self.give_priority(p),
            Some(W4LegendThen::Cleanup) => self.w4legend_cleanup_go_on(),
            None => {}
        }
    }

    /// The checks of the cleanup step (CR 514.3a).
    pub(super) fn w4legend_cleanup_checks(&mut self) {
        self.w4legend.applied = false;
        self.w4legend_cleanup_go_on();
    }

    /// CR 514.3a: if the "legend rule" applies or triggers wait in cleanup (a discard to hand size
    /// triggering "whenever you discard"), the active player gets priority, then another cleanup step.
    /// Other state-based actions there don't give priority by themselves yet.
    fn w4legend_cleanup_go_on(&mut self) {
        self.state_based_actions();
        if self.w4legend_ask(W4LegendThen::Cleanup) {
            return;
        }
        if (self.w4legend.applied || !self.triggered.is_empty()) && !self.is_over() {
            self.cleanup_again = true;
            self.give_priority(self.active);
            return;
        }
        self.end_step();
    }
}
