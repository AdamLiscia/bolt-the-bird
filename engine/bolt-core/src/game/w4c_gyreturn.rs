//! Push 4 core, lane GYRETURN: returns from the graveyard that change what comes back or attach it,
//! "one or more" combat damage triggers with the damage dealt, and cards exiled with a permanent.
//! Scripts in bolt-cards/src/scripts/w4_c_gyreturn.rs, tests in bolt-cards/tests/w4_c_gyreturn.rs.
//!
//! Hooks in game.rs: the combat damage triggers and "enters with twice X" sit behind
//! [`W4cGyreturnState::on`], set only when a card using them is added to the game; the target checks
//! behind `Filter::w4c_gyreturn`; the bottom of the library instead of a graveyard behind
//! `W4cGyreturnState::bottom` not being empty.
//!
//! What a creature put onto the battlefield attacking attacks (`Decision::W4cGyreturnAttacks`, CR
//! 508.4) isn't behind a flag: it's asked for older cards too, when there's a planeswalker or battle.
//!
//! Known limit: with Rest in Peace or Leyline of the Void, Quintorius's spell always goes to the bottom
//! of its owner's library. Its owner should choose between the two replacements (CR 616.1).

use super::*;
use crate::card::Keywords;

/// A target restriction ([`crate::Filter::w4c_gyreturn`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cGyreturnCards {
    #[default]
    Any,
    /// With `graveyard`: an artifact, creature or non-Aura enchantment card (Excava).
    ArtifactCreatureOrNonAuraEnchantment,
    /// A card in exile exiled with the ability's source (Quintorius, Loremaster).
    ExiledWithSource,
}

/// A card's pieces of this lane (`LpPbExt::w4c_gyreturn`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cGyreturnExt {
    /// "This creature enters with twice X +1/+1 counters on it."
    pub enters_with_twice_x_counters: bool,
}

/// This lane's triggers ([`crate::When::W4cGyreturn`]). The combat damage ones trigger once for each
/// player damaged (CR 603.2c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGyreturnWhen {
    /// The source itself; the damage is the trigger's X (`Filter::mana_value_at_most_x`) and amount.
    ThisWithDamageAsX,
    /// "One or more creature tokens you control."
    YourCreatureTokens,
    /// "One or more creatures you control with base power 0"; the damage they dealt that player
    /// together is the amount.
    YourBasePowerZeroCreatures,
    /// "Whenever you draw your second card each turn", of a card in your graveyard (Wolfbat). Not a
    /// combat damage trigger.
    InGraveyardYouDrawSecond,
}

/// This lane's effects ([`crate::Effect::LaneW4cGyreturn`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGyreturnEffect {
    /// Return the graveyard card in this slot to the battlefield with a finality counter on it. It's
    /// a 1/1 Spirit creature with flying in addition to its other types.
    ReturnAsSpirit(u8),
    /// Return the graveyard card in `slot` to the battlefield with a finality counter on it;
    /// `attacking`: tapped and attacking (its controller chooses whom).
    ReturnWithFinality { slot: u8, attacking: bool },
    /// Return this card from your graveyard to the battlefield, `tapped` or not, with a finality
    /// counter on it.
    ReturnThisWithFinality { tapped: bool },
    /// "When you do", after creating tokens: the source's trigger `.0` triggers, about those tokens
    /// (for `ReturnAttached`). Nothing if none was created.
    WhenYouCreate(u8),
    /// Return the Aura or Equipment card in this slot to the battlefield attached to "that token".
    ReturnAttached(u8),
    /// Create a `.0` token and put +1/+1 counters on it equal to the trigger's amount.
    TokenWithAmountCounters(usize),
    /// Exile the graveyard card in this slot, "exiled with" the source.
    ExileWithSource(u8),
    /// You may cast the exiled card in this slot this turn without paying its mana cost. If that
    /// spell would be put into a graveyard, it's put on the bottom of its owner's library instead.
    CastFreeThenBottom(u8),
    /// The exiled `extra` card is "the exiled card" of the tokens just created.
    LinkTokens,
    /// "Return the exiled card to its owner's graveyard", as the source token leaves.
    ReturnLinkedToGraveyard,
}

/// An object and its zone-change count.
type Ref = (ObjId, u32);

#[derive(Clone, Debug, Default)]
pub struct W4cGyreturnState {
    /// A card with one of this lane's triggers or enters-with counters has been in the game.
    pub on: bool,
    /// Tokens created before a "when you do" trigger, by that trigger's amount.
    made: Vec<(i32, Vec<Ref>)>,
    batches: i32,
    /// Exiled cards that may be cast this turn and go to the bottom of their owner's library instead
    /// of a graveyard: (the card in exile, the turn).
    pub(super) bottom: Vec<(Ref, u32)>,
    /// (a token, the card exiled as it was created).
    links: Vec<(ObjId, Ref)>,
    /// Permanents this lane returned with a finality counter. While they have it they're exiled
    /// instead of going to a graveyard, creatures or not (CR 122.1h).
    pub(super) finality: Vec<Ref>,
}

impl Game {
    pub(super) fn w4c_gyreturn_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4c_gyreturn.on |= d.lp_pb.w4c_gyreturn != W4cGyreturnExt::default()
            || d.triggers.iter().any(|t| matches!(t.when, When::W4cGyreturn(_)));
    }

    /// As `id` enters: "with twice X +1/+1 counters on it".
    pub(super) fn w4c_gyreturn_entered(&mut self, id: ObjId) {
        if self.def_of(id).lp_pb.w4c_gyreturn.enters_with_twice_x_counters {
            let x = self.obj(id).x as i32;
            self.enter_add_counters(id, 2 * x);
        }
    }

    /// `Filter::w4c_gyreturn` for the target `x` of `item`.
    pub(super) fn w4c_gyreturn_slot_ok(&self, cards: W4cGyreturnCards, item: &StackItem, x: ObjId) -> bool {
        match cards {
            W4cGyreturnCards::Any => true,
            W4cGyreturnCards::ArtifactCreatureOrNonAuraEnchantment => {
                let d = self.def_of(x);
                let aura = d.subtypes.iter().any(|s| s == "Aura");
                d.types.artifact || d.types.creature || (d.types.enchantment && !aura)
            }
            W4cGyreturnCards::ExiledWithSource => {
                let source = (item.source, self.w4c_gyreturn_source_zcc(item));
                let zcc = self.obj(x).zcc;
                self.obj(x).zone == Zone::Exile
                    && self
                        .exiled_with
                        .iter()
                        .any(|&(s, z, c, cz)| (s, z) == source && (c, cz) == (x, zcc))
            }
        }
    }

    /// The source's zone-change count as the ability went on the stack, or now.
    fn w4c_gyreturn_source_zcc(&self, item: &StackItem) -> u32 {
        item.source_zcc.unwrap_or(self.obj(item.source).zcc)
    }

    /// Combat damage was dealt to players: each attacker, its damage and whom it hit.
    pub(super) fn w4c_gyreturn_combat_hits(&mut self, hits: &[(ObjId, i32, PlayerId)]) {
        for &(a, dealt, _) in hits {
            let before = self.triggered.len();
            self.fire_source(a, When::W4cGyreturn(W4cGyreturnWhen::ThisWithDamageAsX));
            for t in &mut self.triggered[before..] {
                t.amount = dealt;
                t.x = dealt.clamp(0, u8::MAX as i32) as u8;
            }
        }
        for p in self.seats() {
            for q in self.seats() {
                let theirs = || {
                    hits.iter()
                        .filter(|h| h.2 == q && self.obj(h.0).controller == p && self.types_of(h.0).creature)
                };
                let tokens = theirs().any(|h| self.is_token(h.0));
                let zeros: Vec<i32> = theirs()
                    .filter(|h| self.base_pt(h.0).0 == 0)
                    .map(|h| h.1)
                    .collect();
                if tokens {
                    self.fire(p, When::W4cGyreturn(W4cGyreturnWhen::YourCreatureTokens), None);
                }
                if !zeros.is_empty() {
                    let before = self.triggered.len();
                    let when = When::W4cGyreturn(W4cGyreturnWhen::YourBasePowerZeroCreatures);
                    self.fire(p, when, None);
                    for t in &mut self.triggered[before..] {
                        t.amount = zeros.iter().sum();
                    }
                }
            }
        }
    }

    /// The spell `id`, on the stack, goes to the bottom of its owner's library instead of a
    /// graveyard: it was cast as `CastFreeThenBottom` allowed.
    pub(super) fn w4c_gyreturn_to_bottom(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.w4c_gyreturn
            .bottom
            .iter()
            .any(|&((c, z), turn)| c == id && zcc == z + 1 && turn == self.turn)
    }

    pub(super) fn w4c_gyreturn_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cGyreturnEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cGyreturnEffect::ReturnAsSpirit(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.w4c_gyreturn_return_spirit(c, p);
                }
            }
            W4cGyreturnEffect::ReturnWithFinality { slot, attacking } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.w4c_gyreturn_return(c, p) && attacking {
                        self.w4c_gyreturn_attacks(c);
                    }
                }
            }
            W4cGyreturnEffect::ReturnThisWithFinality { tapped } => {
                if self.still_same_source(item) && self.w4c_gyreturn_return(src, p) {
                    self.obj_mut(src).tapped |= tapped;
                } else if let Some(r) = self.resolving.as_mut() {
                    // Whatever is on the battlefield now is another object (CR 400.7): nothing is
                    // attached to it (Winter Soldier).
                    r.remaining.clear();
                }
            }
            W4cGyreturnEffect::WhenYouCreate(n) => {
                let made: Vec<Ref> = self
                    .last_created
                    .iter()
                    .filter(|&&t| self.obj(t).zone == Zone::Battlefield)
                    .map(|&t| (t, self.obj(t).zcc))
                    .collect();
                if made.is_empty() {
                    return;
                }
                self.w4c_gyreturn_forget_made();
                let state = &mut self.w4c_gyreturn;
                state.batches += 1;
                let batch = state.batches;
                let first = made[0].0;
                state.made.push((batch, made));
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n as usize),
                    extra: Some(first),
                    amount: batch,
                    ..Game::casting(src, p)
                });
            }
            W4cGyreturnEffect::ReturnAttached(slot) => {
                let Some(card) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(card).zone != Zone::Graveyard {
                    return;
                }
                let made = self.w4c_gyreturn.made.iter().find(|m| m.0 == item.amount);
                let hosts: Vec<ObjId> = made
                    .map_or(&[][..], |m| &m.1)
                    .iter()
                    .filter(|&&(t, z)| self.obj(t).zcc == z && self.w4c_gyreturn_can_host(card, t, p))
                    .map(|h| h.0)
                    .collect();
                self.w4c_gyreturn_forget_made();
                match hosts[..] {
                    [] => self.w4c_gyreturn_return_attached(card, None, p),
                    [host] => self.w4c_gyreturn_return_attached(card, Some(host), p),
                    _ => self.ask(p, Decision::W4cGyreturnHost { card, hosts }),
                }
            }
            W4cGyreturnEffect::TokenWithAmountCounters(def) => {
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    self.add_counters(t, item.amount);
                }
            }
            W4cGyreturnEffect::ExileWithSource(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone == Zone::Exile {
                    let entry = (src, self.w4c_gyreturn_source_zcc(item), c, self.obj(c).zcc);
                    self.exiled_with.push(entry);
                }
            }
            W4cGyreturnEffect::CastFreeThenBottom(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Exile {
                    return;
                }
                let (zcc, turn) = (self.obj(c).zcc, self.turn);
                self.w4c_gyreturn.bottom.retain(|b| b.1 == turn);
                self.w4c_gyreturn.bottom.push(((c, zcc), turn));
                self.w3ce_permit_free_this_turn(p, c);
            }
            W4cGyreturnEffect::LinkTokens => {
                if let Some(c) = item.extra.filter(|&c| self.obj(c).zone == Zone::Exile) {
                    let card = (c, self.obj(c).zcc);
                    for t in self.last_created.clone() {
                        self.w4c_gyreturn.links.push((t, card));
                    }
                }
            }
            W4cGyreturnEffect::ReturnLinkedToGraveyard => {
                let links = std::mem::take(&mut self.w4c_gyreturn.links);
                let (mine, rest): (Vec<_>, Vec<_>) = links.into_iter().partition(|l| l.0 == src);
                self.w4c_gyreturn.links = rest;
                for (_, (c, zcc)) in mine {
                    if self.obj(c).zone == Zone::Exile && self.obj(c).zcc == zcc {
                        self.move_to(c, Zone::Graveyard);
                    }
                }
            }
        }
    }

    /// Excava: it enters as a 1/1 flying Spirit creature with a finality counter, so what sees it
    /// enter sees that. None of it is copiable.
    fn w4c_gyreturn_return_spirit(&mut self, c: ObjId, p: PlayerId) {
        if self.obj(c).zone != Zone::Graveyard {
            return;
        }
        let zcc = self.obj(c).zcc + 1; // on the battlefield
        let o = self.obj_mut(c);
        o.granted = o.granted.with(Keywords::FLYING);
        o.type_changes.push(TypeChange {
            zcc,
            turn: u32::MAX,
            base_pt: Some((1, 1)),
            subtypes: &["Spirit"],
            creature: true,
            ..TypeChange::default()
        });
        if !self.w4c_gyreturn_return(c, p) {
            let o = self.obj_mut(c);
            o.granted = Keywords::NONE;
            o.type_changes.retain(|t| t.zcc != zcc);
        }
    }

    /// Returns the card from a graveyard under `p`'s control with a finality counter on it. Whether it
    /// entered.
    fn w4c_gyreturn_return(&mut self, c: ObjId, p: PlayerId) -> bool {
        if self.obj(c).zone != Zone::Graveyard {
            return false;
        }
        self.move_to_under(c, p);
        if self.obj(c).zone != Zone::Battlefield {
            return false;
        }
        let entry = (c, self.obj(c).zcc);
        self.obj_mut(c).finality = true;
        self.counter_put_on(c);
        self.w4c_gyreturn.finality.retain(|e| e.0 != c);
        self.w4c_gyreturn.finality.push(entry);
        true
    }

    /// Whether `id`, headed from the battlefield to a graveyard, is exiled instead.
    pub(super) fn w4c_gyreturn_finality(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.finality && self.w4c_gyreturn.finality.contains(&(id, o.zcc))
    }

    /// `c`, just returned, is tapped and attacking, if its controller is attacking.
    fn w4c_gyreturn_attacks(&mut self, c: ObjId) {
        self.obj_mut(c).tapped = true;
        if self.obj(c).controller != self.active || !self.types_of(c).creature {
            return;
        }
        let Some(combat) = self.combat.as_mut() else {
            return;
        };
        combat.attackers.push(c);
        if self.multi_combat_now() || !self.w4c_gyreturn_attackable(c).is_empty() {
            if let Some(r) = self.resolving.as_mut() {
                let choose = crate::effect::W3cCEffect::ChooseAttacked(c);
                r.remaining.push_front(Effect::LaneW3cC(choose));
            }
        }
    }

    /// What `c`, put onto the battlefield attacking, may attack (CR 508.4), if that includes a
    /// planeswalker or battle; empty if there are only players.
    pub(super) fn w4c_gyreturn_attackable(&self, c: ObjId) -> Vec<Action> {
        let mut v = self.lppa_reselect_actions(c);
        v.retain(|&a| a != Action::No);
        if v.iter().any(|a| matches!(a, Action::Pick(_))) {
            v
        } else {
            Vec::new()
        }
    }

    /// Drops the noted tokens of "when you do" triggers once none can be waiting: nothing else is
    /// on the stack or about to go there (a copy of such a trigger still needs them).
    fn w4c_gyreturn_forget_made(&mut self) {
        if self.items.is_empty() && self.triggered.is_empty() {
            self.w4c_gyreturn.made.clear();
        }
    }

    /// `p` drew their second card this turn: cards in their graveyard that trigger on it.
    pub(super) fn w4c_gyreturn_second_draw(&mut self, p: PlayerId) {
        let when = When::W4cGyreturn(W4cGyreturnWhen::InGraveyardYouDrawSecond);
        for c in self.players[p].graveyard.clone() {
            self.fire_source(c, when);
        }
    }

    /// Whether the Aura or Equipment card could be attached to `host` as it enters under `p`'s
    /// control (CR 301.5c, 303.4d).
    fn w4c_gyreturn_can_host(&self, card: ObjId, host: ObjId, p: PlayerId) -> bool {
        if self.obj(host).zone != Zone::Battlefield {
            return false;
        }
        if self.has_subtype(card, "Aura") {
            return self.could_enchant(card, host, p);
        }
        self.types_of(host).creature && !self.types_of(card).creature && !self.protected_from(host, card)
    }

    /// Returns the card attached to `host`. Without one, an Aura stays where it is and an Equipment
    /// enters unattached (CR 303.4i, 301.5e).
    fn w4c_gyreturn_return_attached(&mut self, card: ObjId, host: Option<ObjId>, p: PlayerId) {
        let host = host.map(|h| (h, self.obj(h).zcc));
        if self.has_subtype(card, "Aura") {
            if let Some((h, zcc)) = host {
                self.put_aura_attached(card, h, zcc, p);
            }
            return;
        }
        self.move_to_under(card, p);
        if self.obj(card).zone == Zone::Battlefield {
            self.obj_mut(card).attached_to = host;
        }
    }

    /// The answer to `Decision::W4cGyreturnHost`.
    pub(super) fn w4c_gyreturn_host_chosen(&mut self, p: PlayerId, card: ObjId, a: Action) {
        let Action::Pick(host) = a else {
            unreachable!("only the tokens are offered");
        };
        self.w4c_gyreturn_return_attached(card, Some(host), p);
    }
}
