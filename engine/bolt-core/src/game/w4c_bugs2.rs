//! Push 4, lane bugs2: helpers for rules fixes.
use super::*;

impl Game {
    /// The source's own-kind counters for an effect of `item` that reads them: those of the object
    /// the item came from, as it last existed if it has left and come back as a new one since (CR
    /// 400.7, 608.2h).
    pub(super) fn w4bugs2_kind_counters(&self, item: &StackItem) -> i32 {
        let o = self.obj(item.source);
        if o.zone == Zone::Battlefield && !self.still_same_source(item) {
            o.w4bugs2_last_kind_counters
        } else {
            o.kind_counters
        }
    }

    /// `Effect::DoubleEachCounter`, for the kinds that effect doesn't count itself: incubation,
    /// soul, revival, fellowship, bait, slime, shield and lore (`counter_kinds_on`' codes).
    pub(super) fn w4bugs2_double_other_kinds(&mut self, p: PlayerId, id: ObjId) {
        let o = self.obj(id);
        let kinds = [
            (3, o.incubation),
            (4, o.soul),
            (5, o.revival),
            (6, o.fellowship),
            (7, o.bait),
            (10, o.slime),
            (12, i32::from(o.shield_counters)),
            (14, i32::from(o.lore)),
        ];
        let mut n = 0;
        for (k, have) in kinds {
            for _ in 0..have.max(0) {
                n += self.add_counter_kind(id, k);
            }
        }
        self.counters_placed(p, n);
    }

    /// Whether the card `d` has the subtype `sub` in any zone: printed, or every creature type with
    /// changeling (CR 702.73a, a characteristic-defining ability: CR 604.3).
    pub(super) fn w4bugs2_card_has_subtype(d: &CardDef, sub: &str) -> bool {
        d.subtypes.iter().any(|s| s == sub) || (d.changeling && !NONCREATURE_SUBTYPES.contains(&sub))
    }

    /// `Effect::Reanimate` on an Aura card that enchants a permanent: `p`, under whose control it
    /// would enter, chooses what it enters attached to, not as a target (CR 303.4f); with nothing
    /// it could enchant it stays in the graveyard (CR 303.4g). False for any other card, and for an
    /// Aura that enchants a player or a card in a graveyard: the choice can't offer those.
    pub(super) fn w4bugs2_returns_as_aura(&mut self, aura: ObjId, p: PlayerId) -> bool {
        let d = self.def_of(aura);
        let enchants_permanent = d
            .spell
            .as_ref()
            .and_then(|s| s.targets.first())
            .is_some_and(|f| !f.players && f.graveyard.is_none());
        if !d.aura || d.reanimating_aura || !enchants_permanent {
            return false;
        }
        if !self.aura_hosts(aura, p).is_empty() {
            let (auras, rest) = (Vec::new(), Vec::new());
            self.ask(p, Decision::AuraEntersAttachedTo { aura, auras, rest });
        }
        true
    }
}
