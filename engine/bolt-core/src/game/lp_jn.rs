//! Lane JN: Jinnie Fay, Jetmir's Second's token replacement, and New Blood's additional cost.
//!
//! **Jinnie Fay** ("If you would create one or more tokens, you may instead create that many 2/2
//! green Cat creature tokens with haste or that many 3/1 green Dog creature tokens with
//! vigilance.") is a replacement effect (CR 614.1a) its controller chooses to apply (CR 614.1a
//! "you may instead"; CR 616.1). It is reached from the one place every token enters the
//! battlefield, `Game::zone_triggers` (a token from `Zone::Gone`: `create_token` and its extras,
//! Academy Manufactor's and Chatterfang's included; or from `Zone::Hand`: every token copy, which is
//! made in the hand and moved onto the battlefield). So treasures, clues, food, creature tokens and
//! token copies are all covered. A copy of a permanent spell becoming a token as it resolves (CR
//! 707.10f) isn't "created", so `continue_resolving` marks it (`LpJnState::not_created`) and it
//! isn't replaced.
//!
//! The engine can't stop in the middle of the code that creates tokens, so the tokens of one
//! token-creation event are made as the event says (after every other replacement: Doubling
//! Season, Ojer Taq, Academy Manufactor, Chatterfang, Fisher's Talent, applied in the order the
//! engine already applies them) and held back: their enters-the-battlefield triggers wait
//! (`LpJnState::held`). **Jinnie Fay is applied last** (CR 616.1: the affected player orders the
//! replacements; this engine always puts Jinnie Fay last, so "that many" is the count after the
//! others). Before anything else happens, the player is asked once for the event
//! (`Decision::LpJnTokensInstead`): `Mode(0)` keeps the tokens, `Mode(1)` makes them that many
//! Cats, `Mode(2)` that many Dogs. A replaced token becomes the Cat or Dog in place (the same
//! object, so what the creating effect did to it, "tapped and attacking", counters, "sacrifice it
//! at end of turn", still applies, as Jinnie Fay's rulings say); then the held triggers happen,
//! for what entered.
//!
//! The question is asked at the first of: the next effect of the resolving spell or ability
//! (`continue_resolving`), any other decision being asked (that decision waits, `stashed`), or
//! priority (`give_priority`, for tokens made outside a resolution). So one effect that creates
//! several tokens (in one or more `create_token` calls) asks once; two separate effects ask twice.
//! Each player's tokens are their own event: only a player who controls Jinnie Fay (with her
//! abilities) is asked, so an opponent's tokens are never affected.
//!
//! Known approximation: a token copy's own "enters tapped"/"enters with counters" replacement has
//! already been applied when it becomes a Cat or Dog, and stays.
//!
//! **New Blood** ("As an additional cost to cast this spell, tap an untapped Vampire you control.",
//! CR 601.2b, 601.2h): `ExtraCost::TapUntappedSubtype`, cast with `Action::CastWith` naming the
//! Vampire (one action per untapped Vampire, so the player picks which). The named creature is
//! tapped as the cost is paid and can't also tap for the spell's mana (`Game::lpjn_tapped_for_cost`).

use super::*;

/// Lane JN's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpJnState {
    /// Tokens made since the last question whose controller controls Jinnie Fay, held back with
    /// their enters triggers: (token, where it came from, its last controller, the (Cat, Dog)
    /// definitions of the Jinnie Fay that applies).
    pub held: Vec<(ObjId, Zone, PlayerId, (usize, usize))>,
    /// A decision asked while tokens were held: asked again once Jinnie Fay's question is answered.
    pub stashed: Vec<(PlayerId, Decision)>,
    /// Asked from `give_priority` (no resolution): whose priority it was.
    pub then: Option<PlayerId>,
    /// Set while held tokens' triggers are replayed, and while a permanent spell's copy becomes a
    /// token (not created), so `zone_triggers` doesn't hold them.
    pub not_created: bool,
}

impl Game {
    /// The (Cat, Dog) token definitions if `p` controls Jinnie Fay (with her abilities), other than
    /// `except` (a token copy of Jinnie Fay doesn't replace its own creation).
    fn lpjn_jinnie(&self, p: PlayerId, except: ObjId) -> Option<(usize, usize)> {
        self.permanents(p)
            .filter(|&x| x != except && !self.lost_abilities(x))
            .find_map(|x| self.def_of(x).lp_jn.tokens_instead_cat_or_dog)
    }

    /// `zone_triggers`' hook: a token `id` just created (from `Gone`, or a token copy from `Hand`)
    /// under the control of a player with Jinnie Fay is held (returns true: its triggers wait for
    /// the question).
    pub(super) fn lpjn_holds(&mut self, id: ObjId, from: Zone, last_controller: PlayerId) -> bool {
        if self.lpjn.not_created || !matches!(from, Zone::Gone | Zone::Hand) {
            return false;
        }
        if self.obj(id).zone != Zone::Battlefield || !self.is_token(id) {
            return false;
        }
        let p = self.obj(id).controller;
        let Some(defs) = self.lpjn_jinnie(p, id) else {
            return false;
        };
        self.lpjn.held.push((id, from, last_controller, defs));
        true
    }

    /// `Game::ask`'s hook: while tokens are held, another decision waits until Jinnie Fay's
    /// question is answered (returns true: stashed, and the question is asked instead).
    pub(super) fn lpjn_stashes(&mut self, p: PlayerId, d: &Decision) -> bool {
        if self.lpjn.held.is_empty() || matches!(d, Decision::LpJnTokensInstead { .. }) {
            return false;
        }
        self.lpjn.stashed.push((p, d.clone()));
        self.lpjn_ask();
        true
    }

    /// Asks about the held tokens of the first player who has some (returns true if asked). Tokens left
    /// with their player aren't asked about (lane bugs105).
    pub(super) fn lpjn_ask(&mut self) -> bool {
        if self.n_players() > 2 && !self.lpjn.held.is_empty() {
            let mut held = std::mem::take(&mut self.lpjn.held);
            held.retain(|h| self.obj(h.0).zone != Zone::Left && !self.has_left(self.obj(h.0).controller));
            self.lpjn.held = held;
            if self.lpjn.held.is_empty() {
                return self.lpjn_ask_stashed();
            }
        }
        let Some(&(first, _, _, (cat, dog))) = self.lpjn.held.first() else {
            return false;
        };
        let p = self.obj(first).controller;
        let tokens: Vec<ObjId> = self
            .lpjn
            .held
            .iter()
            .filter(|h| self.obj(h.0).controller == p)
            .map(|h| h.0)
            .collect();
        self.ask(
            p,
            Decision::LpJnTokensInstead {
                player: p,
                tokens,
                cat,
                dog,
            },
        );
        true
    }

    /// Asks the first question that waited, of a player still in the game (returns true if asked).
    fn lpjn_ask_stashed(&mut self) -> bool {
        while !self.lpjn.stashed.is_empty() {
            let (q, d) = self.lpjn.stashed.remove(0);
            if !self.has_left(q) {
                self.ask(q, d);
                return true;
            }
        }
        false
    }

    /// `give_priority`'s hook: tokens made outside a resolution are asked about before anyone gets
    /// priority (returns true if asked).
    pub(super) fn lpjn_ask_before_priority(&mut self, p: PlayerId) -> bool {
        if self.lpjn.held.is_empty() || self.decision.is_some() {
            return false;
        }
        // Still set if the player asked conceded: priority goes where it was going (lane bugs105).
        let to = self.lpjn.then.take().unwrap_or(p);
        if self.lpjn_ask() {
            self.lpjn.then = Some(to);
            return true;
        }
        if to != p {
            self.give_priority(to); // nothing is held now
            return true;
        }
        false
    }

    /// The answers to `Decision::LpJnTokensInstead`: keep, Cats, Dogs.
    pub(super) fn lpjn_answers(&self) -> Vec<Action> {
        vec![Action::Mode(0), Action::Mode(1), Action::Mode(2)]
    }

    /// Jinnie Fay's answer: `Mode(1)` or `Mode(2)` makes each of `tokens` a `cat` or `dog`; then their
    /// held triggers happen, and the game goes on (the stashed decision, the next player's held
    /// tokens, the resolution, or priority).
    pub(super) fn lpjn_decide(&mut self, tokens: Vec<ObjId>, cat: usize, dog: usize, a: Action) {
        let into = match a {
            Action::Mode(1) => Some(cat),
            Action::Mode(2) => Some(dog),
            _ => None,
        };
        let held: Vec<(ObjId, Zone, PlayerId, (usize, usize))> = self
            .lpjn
            .held
            .iter()
            .copied()
            .filter(|h| tokens.contains(&h.0))
            .collect();
        self.lpjn.held.retain(|h| !tokens.contains(&h.0));
        if let Some(def) = into {
            for &(id, ..) in &held {
                if self.obj(id).zone == Zone::Battlefield {
                    self.lpjn_become(id, def);
                }
            }
        }
        // The held enters triggers, for what entered.
        self.lpjn.not_created = true;
        for (id, from, last, _) in held {
            if self.obj(id).zone == Zone::Battlefield {
                self.zone_triggers(id, from, Zone::Battlefield, last);
            }
        }
        self.lpjn.not_created = false;
        if !self.lpjn.held.is_empty() && self.lpjn_ask() {
            return;
        }
        if self.lpjn_ask_stashed() {
            return;
        }
        if let Some(q) = self.lpjn.then.take() {
            self.give_priority(q);
        } else if self.resolving.is_some() {
            self.continue_resolving();
        }
    }

    /// The token `id` becomes the Cat or Dog `def` instead (the same object: what the creating
    /// effect did to it stays; its copiable values and copy exceptions are the new token's).
    fn lpjn_become(&mut self, id: ObjId, def: usize) {
        self.riot_pending.retain(|r| r.0 != id);
        self.note_def_gates(def); // the lanes' O(1) gates
        if self.obj(id).zone == Zone::Battlefield {
            self.lppd_note_entering(def); // lane PD's on-the-battlefield gates (game/lp_pd.rs)
        }
        let o = self.obj_mut(id);
        o.def = def;
        o.printed_def = None;
        o.copy_token = false;
        o.card_copy = false;
        o.copy_base_pt = None;
        o.extra_subtypes.clear();
        o.subtype_override = None;
        o.copy_changeling = false;
        o.upkeep_copy_token = None;
        o.shock_pending = false;
        o.land_copy_pending = false;
        if self.obj(id).zone == Zone::Battlefield {
            self.lppa_watch_enter(id); // lane PA's per-call hooks (game/lp_pa.rs)
        }
    }

    /// New Blood: the creature named to tap for `card`'s additional cost (`extra`), which the
    /// spell's mana can't be paid with.
    pub(super) fn lpjn_tapped_for_cost(&self, card: ObjId, extra: Option<ObjId>) -> Option<ObjId> {
        extra.filter(|_| {
            matches!(
                self.def_of(card).extra_cost,
                Some(ExtraCost::TapUntappedSubtype(_))
            )
        })
    }

    /// New Blood's cast options: one `CastWith` for each untapped permanent with the subtype `p`
    /// controls.
    pub(super) fn lpjn_tap_subtype_options(
        &self,
        p: PlayerId,
        c: ObjId,
        sub: &str,
    ) -> Vec<(Action, CastMode)> {
        self.permanents(p)
            .filter(|&x| !self.obj(x).tapped && self.has_subtype(x, sub))
            .map(|x| (Action::CastWith(c, x), CastMode::with(x)))
            .collect()
    }
}
