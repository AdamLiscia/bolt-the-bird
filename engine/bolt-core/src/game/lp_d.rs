//! Lane D, Faerie Tribal (NL 103) and Prosper (NL 2346): the pieces their cards need. Reached only
//! by these cards' scripts (`Effect::LaneLpD`) and the state they set, so no other card's behaviour
//! depends on them.

use super::*;
use crate::effect::LpDEffect;

/// Lane D's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpDState {
    /// Spells cast for their prowl cost, remembered for the permanent each becomes: (card, its zcc
    /// on the battlefield) (Latchkey Faerie: "if its prowl cost was paid").
    pub prowled: Vec<(ObjId, u32)>,
}

impl Game {
    pub(super) fn lpd_effect(&mut self, item: &StackItem, legal: &[bool], e: LpDEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpDEffect::AddManaPerKindCounter(color) => {
                let n = self.obj(src).kind_counters.max(0) as usize;
                self.players[p]
                    .pool
                    .extend(std::iter::repeat_n(ManaSource::of(&[color]), n));
            }
            LpDEffect::GainLifePerArtifactYouControl(per) => {
                let n = self.permanents(p).filter(|&x| self.types_of(x).artifact).count() as i32;
                if n > 0 {
                    self.gain_life(p, per * n);
                }
            }
            LpDEffect::TargetPlayerLifeBecomes(life) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(0)) {
                    // CR 119.5: the player gains or loses the difference.
                    let now = self.players[q].life;
                    if life > now {
                        self.gain_life(q, life - now);
                    } else if life < now {
                        self.lose_life(q, now - life);
                    }
                }
            }
            LpDEffect::SlotSpellControllerCantCastThisTurn(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if let Some(i) = self
                        .items
                        .iter()
                        .find(|i| i.kind == StackKind::Spell && i.source == id)
                    {
                        let q = i.controller;
                        self.no_more_spells_turn[q] = self.turn;
                    }
                }
            }
            LpDEffect::DrawIfProwled => {
                let key = (src, self.obj(src).zcc);
                if self.lp_d.prowled.contains(&key) {
                    self.draw(p);
                }
            }
            LpDEffect::DestroyMvXOfPlayersDamagedBySource => {
                let turn = self.turn;
                let zcc = self.obj(src).zcc;
                let hit = self
                    .combat_damaged_player
                    .iter()
                    .any(|&(s, z, t)| s == src && z == zcc && t == turn);
                if hit {
                    let q = opponent(self.obj(src).controller);
                    let x = item.x as u32;
                    let all: Vec<ObjId> = self
                        .permanents(q)
                        .filter(|&c| !self.types_of(c).land && self.def_of(c).cost.mana_value() == x)
                        .collect();
                    for c in all {
                        self.destroy(c);
                    }
                }
            }
        }
    }

    /// Prowl's condition (CR 702.76a): `p` dealt combat damage to a player this turn with a creature
    /// that shared a creature type with `card` (Latchkey Faerie: a Faerie or Rogue).
    pub(super) fn lpd_prowl_ok(&self, p: PlayerId, card: ObjId) -> bool {
        let turn = self.turn;
        let types = &self.def_of(card).subtypes;
        self.combat_damaged_player.iter().any(|&(s, _, t)| {
            t == turn
                && self.obj(s).controller == p
                && types
                    .iter()
                    .any(|ty| self.has_subtype(s, ty) || self.def_of(s).subtypes.iter().any(|x| x == ty))
        })
    }

    /// A spell cast for its prowl cost: remembered for the permanent it becomes.
    pub(super) fn lpd_prowled(&mut self, card: ObjId) {
        let zcc = self.obj(card).zcc + 1;
        self.lp_d.prowled.retain(|e| e.0 != card);
        self.lp_d.prowled.push((card, zcc));
    }

    /// Jubilant Skybonder: the extra generic mana a spell `p` casts pays for its targets, {N} for
    /// each targeted creature with flying an opponent of `p` controls, per Skybonder that opponent
    /// controls.
    pub(super) fn lpd_targeted_tax(&self, p: PlayerId, targets: &[Chosen]) -> u8 {
        let mut tax: u32 = 0;
        for t in targets {
            if let &Chosen::Object(x, _) = t {
                let o = self.obj(x);
                if o.zone != Zone::Battlefield
                    || o.controller == p
                    || !self.types_of(x).creature
                    || !self.keywords(x).has(Keywords::FLYING)
                {
                    continue;
                }
                tax += self
                    .permanents(o.controller)
                    .filter(|&s| !self.lost_abilities(s))
                    .map(|s| self.def_of(s).mana_ext.your_fliers_targeted_tax as u32)
                    .sum::<u32>();
            }
        }
        tax.min(255) as u8
    }
}
