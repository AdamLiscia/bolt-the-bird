//! Push 4 core, lane ready5: two small pieces for cards built on lanes p2 and mass.
//!
//! - [`W4cReady5Effect::AddManaNextSpellCascades`]: "Target player adds N mana of any one color. The next
//!   spell they cast this turn has cascade." (Bigger on the Inside)
//! - `Scope::W4cReady5OtherYourLegendaryCreatures`: "Other legendary creatures you control" (Arvad the
//!   Cursed), an arm of `Game::statics_on_giving`.
//! - `Game::w4cready5_can_attach`: a permanent that is no longer an Equipment as its equip ability resolves
//!   doesn't become attached (Arterial Alchemy's Blood tokens).
//!
//! Known limits, in older effects that live cards use too; each goes with the merge of the lane named:
//! - Giant Inheritance's return, the persist Dusk Legion Sergeant gives, and the counter of the ability Clan
//!   Crafter gives also find a new object that the same card has become since (CR 400.7). Lane bugs5 fixes
//!   `Effect::ReturnSelfToHand` and `Effect::Persist`, lane bugs60 `Effect::CountersSelf`.
//! - Exalted (Order of Sacred Dusk) looks at the creatures still attacking as it resolves, not at how many
//!   were declared as attackers (CR 702.83b): lane bugs74.
//!
//! Nothing here runs unless a card uses one of them: the cast hook looks at nothing while
//! [`W4cReady5State::next_cascades`] is empty. Scripts in bolt-cards/src/scripts/w4_c_ready5.rs, tests in
//! bolt-cards/tests/w4_c_ready5.rs.

use super::*;

/// Lane ready5's effects ([`Effect::LaneW4cReady5`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cReady5Effect {
    /// The player in target `slot` adds `n` mana of any one color, which they choose
    /// (`Decision::ManaOfOneColor`), and the next spell they cast this turn has cascade.
    AddManaNextSpellCascades { slot: u8, n: u8 },
    /// Cascade (CR 702.85a) for a spell whose mana value was the item's `amount` as it was cast.
    Cascade,
}

/// Lane ready5's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cReady5State {
    /// "The next spell they cast this turn has cascade": the player and the turn, once for each effect
    /// that said so.
    pub next_cascades: Vec<(PlayerId, u32)>,
}

impl Game {
    pub(super) fn w4cready5_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cReady5Effect) {
        match e {
            W4cReady5Effect::AddManaNextSpellCascades { slot, n } => {
                let turn = self.turn;
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    self.w4cready5.next_cascades.push((q, turn));
                    let source = item.source;
                    self.ask(q, Decision::ManaOfOneColor { source, n });
                }
            }
            W4cReady5Effect::Cascade => self.w4cready5_cascade(item),
        }
    }

    /// `p` cast the spell `card`, now on the stack: if it's the next one an effect waits for, it has
    /// cascade, once for each such effect, and each instance triggers (CR 702.85a, 702.85c). The trigger
    /// is the spell's own, numbered after those its definition lists and kept in
    /// `Game::trigger_snapshots`, so it resolves whatever becomes of the spell.
    pub(super) fn w4cready5_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        let turn = self.turn;
        let waiting = std::mem::take(&mut self.w4cready5.next_cascades);
        let (now, later): (Vec<_>, Vec<_>) = waiting
            .into_iter()
            .filter(|w| w.1 == turn)
            .partition(|w| w.0 == p);
        self.w4cready5.next_cascades = later;
        if now.is_empty() {
            return;
        }
        let amount = self.w4cready5_spell_mana_value(card) as i32;
        let zcc = self.obj(card).zcc;
        let first = self.def_of(card).triggers.len();
        for k in 0..now.len() {
            let cascade = Effect::LaneW4cReady5(W4cReady5Effect::Cascade);
            let ability = Ability::new(Vec::new(), vec![cascade]);
            self.trigger_snapshots.push((card, zcc, first + k, ability));
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(first + k),
                extra: Some(card),
                amount,
                source_zcc: Some(zcc),
                ..Game::casting(card, p)
            });
        }
    }

    /// The mana value of the spell `card`, just cast: from the mana cost of the half or face it was cast
    /// as (CR 202.3b, 202.3d, 716.3b, 719.3b, 721.3b), with X as chosen (CR 202.3e).
    fn w4cready5_spell_mana_value(&self, card: ObjId) -> u32 {
        let o = self.obj(card);
        let def = self.def_of(card);
        let Some(item) = self
            .items
            .iter()
            .rfind(|i| i.source == card && i.kind == StackKind::Spell)
        else {
            return def.cost.mana_value();
        };
        let front = &self.defs[o.def];
        let cost = match (&def.omen, def.mana_ext.prototype) {
            // An Adventure or Omen half; `cast_mana_cost` knows a split card's halves.
            (Some(half), _) if item.mode == Some(OMEN_MODE) && !def.subsystems.split_card => half.cost,
            (_, Some(prototype)) if item.alt => prototype.0,
            // The back face of a card that isn't modal has its front face's mana value.
            _ if o.transformed && !o.face_down && !front.modal_back => front.cost,
            _ => self.cast_mana_cost(item),
        };
        cost.mana_value() + cost.x as u32 * item.x as u32
    }

    /// `Effect::Cascade`, with the mana value the spell had as it was cast.
    fn w4cready5_cascade(&mut self, item: &StackItem) {
        let mv = item.amount.max(0) as u32;
        let p = item.controller;
        let (mut exiled, mut hit) = (Vec::new(), None);
        while let Some(&c) = self.players[p].library.last() {
            self.move_to(c, Zone::Exile);
            if !self.def_of(c).types.land && self.def_of(c).cost.mana_value() < mv {
                hit = Some(c);
                break;
            }
            exiled.push(c);
        }
        if self.lppc.chaos_game && self.lppc_averna_cascade(p, &exiled, hit) {
            return; // Averna: a land first (game/lp_pc.rs)
        }
        for &c in &exiled {
            self.move_to(c, Zone::Library);
        }
        self.put_among_rest(p, exiled, false);
        if let Some(c) = hit {
            self.obj_mut(c).cast_free = true;
            self.free_casts.push(c);
            self.free_caster = p;
            self.free_casts_to_bottom = true;
        }
    }

    /// Whether `Effect::Attach` can attach `source`: an object that is no Aura or Equipment doesn't move
    /// (CR 701.3b). Asked only in games with a card that gives abilities (game/w4c_p2.rs), where a
    /// permanent can be an Equipment for a while.
    pub(super) fn w4cready5_can_attach(&self, source: ObjId) -> bool {
        !self.w4cp2.on || self.has_subtype(source, "Equipment") || self.has_subtype(source, "Aura")
    }
}
