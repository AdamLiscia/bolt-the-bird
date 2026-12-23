//! Push 4, core lane bugs5: rules faults in live cards. Tests: bolt-cards/tests/w4_c_bugs5.rs.
use super::*;

/// The lane's state (`Game::w4b5`).
#[derive(Clone, Debug, Default)]
pub struct W4cB5State {
    /// Creatures that died in the event going on: cleared as each effect, state-based action check
    /// and player action begins.
    pub died_now: Vec<ObjId>,
}

impl Game {
    /// The opponents of `p` in APNAP order (CR 101.4): "each opponent faces a villainous choice" (CR
    /// 701.55d), whoever's turn it is.
    pub(super) fn w4b5_apnap_opponents(&self, p: PlayerId) -> Vec<PlayerId> {
        self.apnap().filter(|&q| q != p).collect()
    }

    /// CR 303.4c, 704.5m: an Aura enchanting a player who left the game goes to its owner's graveyard.
    pub(super) fn w4b5_auras_on_left_players(&self, dies: &mut Vec<ObjId>) {
        dies.extend(self.battlefield.iter().copied().filter(|&x| {
            let o = self.obj(x);
            o.attached_to.is_none()
                && o.enchanted_player.is_some_and(|q| self.has_left(q))
                && self.def_of(x).aura
                && !self.phased_out_now(x)
        }));
    }

    /// The spell `item` is an Adventure, Omen or prepared half: it has only that half's
    /// characteristics (CR 716.3b). A split card's right half and a Room's door aren't these.
    pub(super) fn w4b5_inset(&self, item: &StackItem) -> bool {
        let d = self.def_of(item.source);
        item.mode == Some(OMEN_MODE) && d.omen.is_some() && !d.zones.room && !d.subsystems.split_card
    }

    /// The mana cost of the spell `item`: the half's being cast (CR 709.3b, 709.5b, 716.3b).
    pub(super) fn w4b5_spell_cost(&self, item: &StackItem) -> ManaCost {
        let d = self.def_of(item.source);
        match &d.omen {
            Some(o) if item.mode == Some(OMEN_MODE) && !d.subsystems.split_card => o.cost,
            _ if d.zones.room => d.subsystems.left_cost.unwrap_or(d.cost),
            _ => self.cast_mana_cost(item),
        }
    }
}
