//! Push 4 core, lane foretell: foretelling and plotting are special actions. Tests: bolt-cards/tests/w4_c_foretell.rs.
use super::w3c_e::W3cEPlay;
use super::*;

/// This lane's effects ([`Effect::LaneW4cForetell`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cForetellEffect {
    /// "Exile it face down. It becomes foretold." (CR 702.143d): the source, still on the battlefield.
    SourceBecomesForetold,
    /// The rest only "if this spell was cast from exile".
    StopUnlessCastFromExile,
    /// "For each opponent, choose an artifact or land that player controls. Destroy the chosen
    /// permanents."; `done`: how many opponents it has been asked for.
    DestroyArtifactOrLandOfEachOpponent { done: u8 },
    /// The damaged player's top `n` cards: look at them and exile one as `play` says; the rest go where
    /// it says.
    LookAtDamagedPlayersTop { n: u8, play: W3cEPlay },
}

impl Game {
    /// `a`, offered and paid for like an activated ability, is a special action: it isn't one, and it
    /// doesn't use the stack (CR 116.2h, 702.143b: foretell; CR 116.2k, 702.170b: plot). Suspend, scripted
    /// as a plot with an effect of its own, isn't handled here.
    pub(super) fn w4c_special_action(a: &Activated) -> bool {
        a.foretell || (a.plot && a.ability.effects.is_empty())
    }

    /// What the mana for `a` of `source` is spent on: mana for "abilities" alone can't pay for a
    /// special action (CR 106.6).
    pub(super) fn w4c_pay_for(a: &Activated, source: ObjId) -> PayFor {
        if Game::w4c_special_action(a) {
            PayFor::Other
        } else {
            PayFor::Ability(source)
        }
    }

    pub(super) fn w4c_foretell_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cForetellEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cForetellEffect::SourceBecomesForetold => {
                if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
                    return; // it died or left: a new object (CR 400.7)
                }
                self.move_to(src, Zone::Exile);
                if self.obj(src).zone != Zone::Exile || self.is_token(src) {
                    return;
                }
                let owner = self.obj(src).owner;
                self.w4bugs_exiled_face_down(src, Some(owner), None);
                // "It may be cast for any foretell cost it has": a card without one can't be.
                if self.def_of(src).mana_ext.foretell.is_some() {
                    let zcc = self.obj(src).zcc;
                    self.foretold.retain(|e| e.0 != src);
                    self.foretold.push((src, zcc)); // castable from the next turn on (`ready_foretold`)
                }
            }
            W4cForetellEffect::StopUnlessCastFromExile => {
                // A copy wasn't cast (CR 707.10).
                let cast = item.kind == StackKind::Spell && self.obj(src).zone == Zone::Stack;
                if !(cast && self.obj(src).from_exile) {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                }
            }
            W4cForetellEffect::DestroyArtifactOrLandOfEachOpponent { done } => {
                let Some(q) = self.opponents(p).nth(done as usize) else {
                    let chosen: Vec<ObjId> = (0..item.targets.len() as u8)
                        .filter_map(|k| Game::slot_object(item, legal, k))
                        .collect();
                    for x in chosen {
                        self.destroy(x);
                    }
                    return;
                };
                let next = W4cForetellEffect::DestroyArtifactOrLandOfEachOpponent { done: done + 1 };
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.push_front(Effect::LaneW4cForetell(next));
                }
                let from: Vec<Chosen> = self
                    .permanents(q)
                    .filter(|&x| self.types_of(x).land || self.types_of(x).artifact)
                    .map(|x| Chosen::Object(x, self.obj(x).zcc))
                    .collect();
                self.w3cg_choose(p, from, item.targets.len() as u8, false);
            }
            W4cForetellEffect::LookAtDamagedPlayersTop { n, play } => {
                let q = self.damaged_player(item);
                self.w3ce_look_one(p, src, q, n as usize, play);
            }
        }
    }
}
