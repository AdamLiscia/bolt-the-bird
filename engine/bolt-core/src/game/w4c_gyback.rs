//! Push 4 core, lane gyback: a few graveyard effects.
//!
//! No decision of its own: [`W4cGybackEffect::PlayerExilesFromGraveyard`] asks
//! `Decision::ExileFromGraveyard`, and [`W4cGybackEffect::RevealForTokens`] the shared pick of cards
//! (`LpPbWhy::G13Pick`, kind `G13PickKind::W4cGybackReveal`). Two target checks are here too, for
//! `Filter::lp_pd_check`: a sorcery card, and an activated ability.

use super::grow13::{G13Pick, G13PickKind};
use super::*;

/// This lane's effects ([`Effect::LaneW4cGyback`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGybackEffect {
    /// The player in this slot exiles a card of their choice from their graveyard.
    PlayerExilesFromGraveyard(u8),
    /// Each target still on the battlefield is sacrificed at the beginning of the next end step.
    SacrificeTargetsAtNextEnd,
    /// Reveal up to `max` nonland cards from your hand. For each of them with the same mana value as
    /// another card revealed this way, create a `def` token.
    RevealForTokens { max: u8, def: usize },
}

impl W4cGybackEffect {
    /// This as an [`Effect`]. The payload is shared, as `W3cAEffect::effect`'s.
    pub fn effect(self) -> Effect {
        static ALL: std::sync::Mutex<Vec<&'static W4cGybackEffect>> = std::sync::Mutex::new(Vec::new());
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&e) = all.iter().find(|e| ***e == self) {
            return Effect::LaneW4cGyback(e);
        }
        let e: &'static W4cGybackEffect = Box::leak(Box::new(self));
        all.push(e);
        Effect::LaneW4cGyback(e)
    }
}

impl Game {
    pub(super) fn w4c_gyback_effect(&mut self, item: &StackItem, legal: &[bool], e: &W4cGybackEffect) {
        let p = item.controller;
        match *e {
            W4cGybackEffect::PlayerExilesFromGraveyard(slot) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    match self.players[q].graveyard[..] {
                        [] => {}
                        [one] => self.move_to(one, Zone::Exile),
                        _ => {
                            let ask = Decision::ExileFromGraveyard {
                                left: 1,
                                creature_only: false,
                                started: true, // it isn't optional
                            };
                            self.ask(q, ask);
                        }
                    }
                }
            }
            W4cGybackEffect::SacrificeTargetsAtNextEnd => {
                for &t in &item.targets {
                    // The card was in the graveyard as it was targeted, one zone change ago.
                    if let Chosen::Object(x, zcc) = t {
                        let o = self.obj_mut(x);
                        if o.zone == Zone::Battlefield && o.zcc == zcc + 1 {
                            o.sacrifice_at_end = true;
                        }
                    }
                }
            }
            W4cGybackEffect::RevealForTokens { max, def } => {
                let mut cards = self.players[p].hand.clone();
                cards.retain(|&c| !self.types_of(c).land);
                if cards.is_empty() {
                    return;
                }
                self.lppb.g13.pick = Some(G13Pick {
                    kind: G13PickKind::W4cGybackReveal,
                    src: item.source,
                    controller: p,
                    player: p,
                    cards,
                    chosen: Vec::new(),
                    max,
                    may_stop: true,
                    rest: Vec::new(),
                    options: Vec::new(),
                    budget: 0,
                    quota: Vec::new(),
                    token: def,
                    paid: Vec::new(),
                    any_paid: false,
                    next: Vec::new(),
                    n: 0,
                });
                let ask = Decision::LpPbAsk {
                    source: item.source,
                    player: p,
                    why: LpPbWhy::G13Pick,
                };
                self.ask(p, ask);
            }
        }
    }

    /// `p` revealed `cards`: a `def` token for each with another's mana value.
    pub(super) fn w4c_gyback_revealed(&mut self, p: PlayerId, cards: &[ObjId], def: usize) {
        let values: Vec<u32> = cards.iter().map(|&c| self.def_of(c).cost.mana_value()).collect();
        for v in &values {
            if values.iter().filter(|w| *w == v).count() > 1 {
                self.create_token(p, def);
            }
        }
    }

    /// `LpPdCheck::W4cGybackActivatedAbility`: `x` is the source of an activated ability on the stack
    /// (the one looked at, if it has several there; game/w3c_p.rs).
    pub(super) fn w4c_gyback_activated_on_stack(&self, x: ObjId) -> bool {
        self.obj(x).zone != Zone::Stack
            && self.ability_on_stack(x).is_some_and(|n| {
                matches!(
                    self.items[n].kind,
                    StackKind::Activated(_) | StackKind::Loyalty(_)
                )
            })
    }
}
