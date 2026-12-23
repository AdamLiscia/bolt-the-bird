//! Push 4, lane bugs3: helpers for rules fixes.
use super::*;

impl Game {
    // ---- Item 1: a spell's mana value ----

    /// The mana value of the spell `item`: X is the value chosen for it (CR 202.3e), a split card
    /// has only the half being cast (CR 709.3b), an Adventure or Omen only that half's cost
    /// (CR 715.3b, 720.3b), and a face-down spell none (CR 708.2a, through `def_of`).
    pub(super) fn w4bugs3_item_mv(&self, item: &StackItem) -> u32 {
        let def = self.def_of(item.source);
        let cost = match &def.omen {
            Some(o) if item.mode == Some(OMEN_MODE) && !def.subsystems.split_card => o.cost,
            _ => self.cast_mana_cost(item),
        };
        cost.mana_value() + cost.x as u32 * item.x as u32
    }

    /// "That spell's mana value": of the spell `spell` on the stack, or as it was cast if it has
    /// left the stack since (last known information, CR 608.2h).
    pub(super) fn w4bugs3_spell_mv(&self, spell: ObjId) -> u32 {
        self.items
            .iter()
            .rfind(|i| i.source == spell && i.kind == StackKind::Spell)
            .map_or(self.obj(spell).w4bugs3_spell_mv, |i| self.w4bugs3_item_mv(i))
    }

    // ---- Item 1b: the mana value of the spell a cascade casts ----

    /// Card `c`, offered in a free-cast window, may only be cast as a spell of mana value at most
    /// `max` (cascade, CR 702.85a: "if the resulting spell's mana value is less"; discover,
    /// CR 701.57a: "N or less").
    pub(super) fn w4bugs3_limit_free_cast(&mut self, c: ObjId, max: u32) {
        self.w4bugs3_free_cast_max.retain(|e| e.0 != c);
        self.w4bugs3_free_cast_max.push((c, max));
    }

    /// Whether casting `c` as `mode` from a free-cast window keeps to its limit: the half of a split
    /// card or the Adventure being cast is the spell that counts (CR 709.3b, 715.3b).
    pub(super) fn w4bugs3_free_cast_ok(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        let Some(&(_, max)) = self.w4bugs3_free_cast_max.iter().find(|e| e.0 == c) else {
            return true;
        };
        let item = StackItem {
            x: mode.x,
            kicked: mode.kicked,
            alt: mode.alt,
            mode: mode.mode,
            ..Game::casting(c, p)
        };
        self.w4bugs3_item_mv(&item) <= max
    }

    // ---- Item 3: a player leaves while votes or secret choices are being made ----

    /// `p` just left the game. If a vote or a secret choice was being made: when it was the spell
    /// or ability of `p`, it has left the stack, so nothing more of it happens (CR 800.4a);
    /// otherwise `p` isn't asked and the others still are. Votes `p` had cast stay votes; what
    /// `p` had chosen for "each player/opponent chooses" isn't revealed, as `p` is no longer one of
    /// them. Returns whether the game already goes on (a new question, or the rest of the turn), so
    /// that `after_concede` has nothing left to do.
    pub(super) fn w4bugs3_voter_left(&mut self, p: PlayerId) -> bool {
        let Some(caster) = self.resolving.as_ref().map(|r| r.item.controller) else {
            return false;
        };
        let open = self.mpmd.vote.is_some()
            || self.lppb.pd_vote.is_some()
            || self.lppb.numbers.is_some()
            || !self.lpo.dilemma.is_empty()
            || !self.mppb.votes.is_empty();
        if !open {
            return false;
        }
        if caster == p {
            self.mpmd.vote = None;
            self.lppb.pd_vote = None;
            self.lppb.numbers = None;
            self.lpo.dilemma.clear();
            self.mppb.votes.clear();
            self.chosen_player = None;
            self.decision = None;
            let (source, kind) = {
                let r = self.resolving.as_mut().expect("resolving");
                r.remaining.clear();
                r.acts = false;
                (r.item.source, r.item.kind.clone())
            };
            if kind == StackKind::Spell && self.obj(source).zone == Zone::Stack {
                self.move_to(source, Zone::Exile); // another player's card (CR 800.4a)
            }
            self.continue_resolving();
            if self.pending.player().is_some_and(|x| self.has_left(x)) {
                self.give_priority(p);
            }
            return true;
        }
        let asked = self.pending == Pending::Decide(p);
        let was = if asked { self.decision.take() } else { None };
        let vote = self.lppb.pd_vote.is_some() || !self.mppb.votes.is_empty();
        if let Some(v) = self.mpmd.vote.as_mut() {
            // Who has voted stays listed with their vote; who hadn't is no longer waited for.
            let voted = vote && v.choices.iter().any(|e| e.0 == p);
            if !voted {
                v.voters.retain(|&q| q != p);
                v.choices.retain(|e| e.0 != p);
            }
        }
        if let Some(v) = self.lppb.pd_vote.as_mut() {
            v.left.retain(|&q| q != p);
            if let Some(Decision::LpPbAsk { why, .. }) = was {
                self.pdv_ask_next(why);
            }
        } else if let Some(r) = self.lppb.numbers.as_mut() {
            r.left.retain(|&q| q != p);
            r.chosen.retain(|e| e.0 != p);
            if asked {
                self.lppb_number_next();
            }
        } else if let Some(Decision::SecretlyChooseCreature { .. }) = was {
            self.mpmd_close(); // Malik: the creatures left with their controller
        } else {
            self.lpo.dilemma.retain(|e| e.0 != p);
            if let Some(Decision::LpOSilenceOrSnitch { caster, card }) = was {
                match self.chain_after(p) {
                    Some(n) => self.ask(n, Decision::LpOSilenceOrSnitch { caster, card }),
                    None => self.w4bugs3_dilemma_count(card),
                }
            }
        }
        // Mob Verdict: the effect runs again (it waits in `remaining`) and asks the next voter.
        if !asked {
            // Malik: `p`'s creatures are gone, so there is nothing for the caster to choose.
            if let Some(Decision::SecretlyChooseCreature { victim, .. }) = self.decision {
                if victim == p {
                    self.mpmd_close();
                    self.decision = None;
                    self.continue_resolving();
                }
            }
            return true; // the player being asked is still here
        }
        self.decision.is_some()
    }

    /// Mob Verdict: the first player of `order` who hasn't voted.
    pub(super) fn w4bugs3_next_voter(&self, order: &[PlayerId]) -> Option<PlayerId> {
        let voted = |q: PlayerId| self.mppb.votes.iter().any(|v| v.0 == q);
        order.iter().copied().find(|&q| !voted(q))
    }

    /// Prisoner's Dilemma, more than two players: every choice is made, so they're revealed and
    /// counted. All silence: 4 to each; all snitch: 8 to each; else 12 to each who chose silence.
    pub(super) fn w4bugs3_dilemma_count(&mut self, card: ObjId) {
        self.mpmd_reveal();
        let all = std::mem::take(&mut self.lpo.dilemma);
        let silent = all.iter().filter(|e| e.1).count();
        for (q, s) in all.iter().copied() {
            let n = if silent == all.len() {
                4
            } else if silent == 0 {
                8
            } else if s {
                12
            } else {
                0
            };
            if n > 0 && !self.has_left(q) {
                self.deal_damage(card, Target::Player(q), n);
            }
        }
    }

    // ---- Items 5 and 6: untapping during another player's untap step ----

    /// Whether `id` can't untap at all (Blossombind's "can't become untapped"). "Doesn't untap
    /// during its controller's untap step" (its own, an Aura's or Intruder Alarm's) says nothing
    /// about another player's untap step (CR 502.3).
    pub(super) fn w4bugs3_cant_become_untapped(&self, id: ObjId) -> bool {
        self.attached_aura_has(id, |d| d.enchanted_cant_become_untapped)
    }

    // ---- Item 15: damage dealt in the form of -1/-1 counters ----

    /// Creature `id` was dealt `amount` damage by a source with infect: the counters are the result
    /// of damage that was dealt (CR 120.3d, 702.90c), so what looks at damage dealt to a creature
    /// sees it, in `deal_damage`'s order.
    pub(super) fn w4bugs3_dealt_as_counters(&mut self, source: ObjId, id: ObjId, amount: i32) {
        if amount <= 0 {
            return;
        }
        let (by, turn) = (self.obj(source).controller, self.turn);
        let o = self.obj_mut(id);
        if o.damage_by.0 != turn {
            o.damage_by = (turn, [0; MAX_SEATS]);
        }
        o.damage_by.1[by] += amount;
        if self.grpd.on {
            self.grpd_creature_dealt_damage(id, amount); // She-Hulk (game/gr_pd.rs)
        }
        let before = self.triggered.len();
        self.fire_source(id, When::DealtDamage);
        for t in &mut self.triggered[before..] {
            t.amount = amount;
            t.extra = t.extra.or(Some(source));
        }
        if !self.lppa.watch.is_empty() {
            self.lppa_dealt_damage(id, amount); // Wrathful Red Dragon (game/lp_pa.rs)
        }
        if self.lppb.g5.damage_seen {
            self.g5_damaged(id, amount); // Smaug (game/grow5.rs)
        }
    }

    // ---- Item 14: one search for two cards that go to different places ----

    /// Whether the search that just ended is the first part of one search whose other part is next:
    /// "Search your library for up to two basic land cards, ... put one onto the battlefield tapped
    /// and the other into your hand, then shuffle" (Cultivate) is written as two `Effect::Search` in
    /// a row, but the library is searched once and shuffled once (CR 701.23, 608.2c). Only within
    /// one ability as written, so a mode with a search chosen twice stays two searches.
    pub(super) fn w4bugs3_search_goes_on(&self) -> bool {
        let Some(r) = self.resolving.as_ref() else {
            return false;
        };
        matches!(r.remaining.front(), Some(Effect::Search { .. }))
            && self
                .ability_of(&r.item)
                .effects
                .windows(2)
                .any(|w| matches!(w, [Effect::Search { .. }, Effect::Search { .. }]))
    }
}
