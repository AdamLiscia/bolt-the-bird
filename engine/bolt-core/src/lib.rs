//! Rules core for the Bolt the Bird Magic engine.
//!
//! Game state is plain, cloneable data, and [`Game::apply`] is the only thing that changes it.
//! Rules cite the Comprehensive Rules (CR) section they follow.

pub mod baseline;
pub mod card;
pub mod effect;
pub mod fuzz;
pub mod game;
pub mod loops;
pub mod mana;
pub mod rng;
pub mod rollout;

pub use card::G13Hook;
pub use card::G5Hook;
pub use card::G9Hook;
pub use card::LpAExt;
pub use card::LpBExt;
pub use card::LpClExt;
pub use card::LpDkExt;
pub use card::LpFExt;
pub use card::LpHzExt;
pub use card::LpJnExt;
pub use card::LpMillExt;
pub use card::LpNsExt;
pub use card::LpOExt;
pub use card::LpPExt;
pub use card::LpPaExt;
pub use card::LpQExt;
pub use card::LpRExt;
pub use card::LpTaxExt;
pub use card::LpUExt;
pub use card::LpXExt;
pub use card::MpPbExt;
pub use card::ProtectionSpares;
pub use card::SubsystemExt;
pub use card::ZonesExt;
pub use card::{
    Activated, Behold, CardDef, EntryDoubler, ExtraCost, Keywords, Omen, Reduction, Stage, Types,
};
pub use card::{ChaosHook, GrowPcExt, GrowPdExt, LpPcExt, MpMbExt, MpPcExt, MpPcRole};
pub use card::{EncoreGrant, HitConnives, Offering, W3cFExt};
pub use card::{LpGuCost, LpGuExt, LpPdExt};
pub use card::{LpPbExt, LpPbGrant, LpPbManaUse};
pub use card::{LpVActivated, LpVExt};
pub use card::{Suppression, TriggerDoubler};
pub use card::{W3cHCost, W3cHExt};
pub use effect::G13Effect;
pub use effect::G5Effect;
pub use effect::G9Effect;
pub use effect::GrowPcEffect;
pub use effect::GrowPdEffect;
pub use effect::LpAEffect;
pub use effect::LpBEffect;
pub use effect::LpCEffect;
pub use effect::LpClEffect;
pub use effect::LpDEffect;
pub use effect::LpFEffect;
pub use effect::LpGEffect;
pub use effect::LpGuEffect;
pub use effect::LpHEffect;
pub use effect::LpHzEffect;
pub use effect::LpJEffect;
pub use effect::LpKEffect;
pub use effect::LpNEffect;
pub use effect::LpNsEffect;
pub use effect::LpOEffect;
pub use effect::LpPEffect;
pub use effect::LpPbEffect;
pub use effect::LpPcEffect;
pub use effect::LpPdCheck;
pub use effect::LpPdEffect;
pub use effect::LpPdSlot;
pub use effect::LpQEffect;
pub use effect::LpREffect;
pub use effect::LpTEffect;
pub use effect::LpUEffect;
pub use effect::LpVEffect;
pub use effect::LpWEffect;
pub use effect::LpXEffect;
pub use effect::MpPbEffect;
pub use effect::MpPdEffect;
pub use effect::RestrictedManaUse;
pub use effect::W3cFEffect;
pub use effect::{
    Ability, Condition, Controller, Effect, Filter, Recipient, Scope, SearchFor, SearchTo, Static, Trigger,
    When, Who,
};
pub use effect::{Dungeon, SubsystemEffect};
pub use effect::{EmblemKind, LookRest, LookTo, Pick, StaticCondition};
pub use effect::{LpEEffect, LpSEffect, MpPaEffect, OneTypeMana, S13Effect, S15Effect, S16Effect, T8Effect};
pub use effect::{LpPaCount, LpPaEffect};
pub use effect::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho};
pub use effect::{W3cHCount, W3cHEffect, W3cHFrom, W3cHKinds, W3cHSet, W3cHWhen};
pub use effect::{W4cAslStatic, W4cAslWhen};
pub use effect::{W4cManaCount, W4cManaEffect, W4cManaRider, W4cManaUse};
pub use game::mp_md::SecretChoice;
pub use game::w3c_d::{
    W3cDAbilities, W3cDAbilityCost, W3cDAmount, W3cDCond, W3cDCount, W3cDEffect, W3cDExt, W3cDPermanents,
    W3cDSpellCost, W3cDSpells, W3cDTurnChange, W3cDWhose,
};
pub use game::w3c_e::{
    W3cEAfter, W3cECards, W3cEEffect, W3cEExt, W3cEFrom, W3cEGrant, W3cEGranted, W3cEMana, W3cEMv, W3cEN,
    W3cEOnce, W3cEPlay, W3cEPool, W3cEThen, W3cEUntil, W3cEWay, W3cEWhen, W3cEWhile, W3cEWho, W3CE_WAY,
};
pub use game::w4c_actcost::{
    w4c_actcost2_other_kind, w4c_actcost2_x, W4cActcost2Cost, W4cActcost2Ext, W4cActcost2From, W4cActcost2X,
};
pub use game::w4c_actcost::{
    W4cActcostAsk, W4cActcostCost, W4cActcostEffect, W4cActcostExt, W4cActcostPart, W4cActcostPrice,
    W4cActcostThen, W4cActcostVerb, W4cActcostWhat,
};
pub use game::w4c_addcost::{
    W4cAddcostAsk, W4cAddcostEffect, W4cAddcostExt, W4cAdditional, W4cCount, W4cObjects, W4cPay,
    W4cPermanents, W4cSpells,
};
pub use game::w4c_asl::{W4cAslEffect, W4cAslExt, W4cAslFrom, W4cAslHaste, W4cAslKind, W4cAslPut, W4cAslWhy};
pub use game::w4c_batch::{
    W4cBatchAsk, W4cBatchCounters, W4cBatchEffect, W4cBatchGroup, W4cBatchPer, W4cBatchTo, W4cBatchWhen,
    W4cBatchWhose,
};
pub use game::w4c_becomes2::{W4cBecomes2Effect, W4cBecomes2Ext, W4cBecomes2Static};
pub use game::w4c_dietrig::{W4cDrEffect, W4CDR_BOUNTY, W4CDR_COIN};
pub use game::w4c_fromexile::{
    W4cFromexileAsk, W4cFromexileEffect, W4cFromexileExt, W4cFromexileIf, W4cFromexileTargets,
    W4cFromexileWhen,
};
pub use game::w4c_gyreturn::{W4cGyreturnCards, W4cGyreturnEffect, W4cGyreturnExt, W4cGyreturnWhen};
pub use game::w4c_p1::{
    W4cP1Amount, W4cP1Ask, W4cP1Effect, W4cP1Event, W4cP1Group, W4cP1Return, W4cP1Was, W4cP1When, W4cP1Who,
    W4cP1Whose,
};
pub use game::w4c_p11::{W4cP11Check, W4cP11Effect};
pub use game::w4c_p2::{W4cP2Effect, W4cP2Ext, W4cP2Gives, W4cP2Grant, W4cP2To, W4cP2Until, W4cP2Who};
pub use game::w4c_p4::{
    W4cP4Ask, W4cP4Count, W4cP4Effect, W4cP4Ext, W4cP4From, W4cP4How, W4cP4HowMany, W4cP4If, W4cP4Look,
    W4cP4Match, W4cP4Rest, W4cP4Take, W4cP4To, W4cP4When, W4cP4Who,
};
pub use game::w4c_p5::{P5Is, P5Static, W4cP5Effect};
pub use game::w4c_restrict::w4c_restrict2::W4cRestrict2Effect;
pub use game::w4c_restrict::{
    W4cRestrictAsk, W4cRestrictBlockers, W4cRestrictEffect, W4cRestrictExt, W4cRestrictGoal,
    W4cRestrictHolds, W4cRestrictOn, W4cRestrictPlayers, W4cRestrictRule, W4cRestrictSpells,
    W4cRestrictUntil, W4cRestrictWhen, W4cRestrictWhich, W4cRestrictWho, W4cRestrictWhom, W4cRestrictWhose,
};
pub use game::w4c_singles::{W4cSinglesAsk, W4cSinglesEffect, W4cSinglesExt, W4cSinglesKind};
pub use game::w4c_tokpieces::{W4cRally, W4cTokEffect, W4cTokExt};
pub use game::w4c_types2::{W4cTypes2Effect, W4cTypes2Ext};
pub use game::w4c_p3::{W4cP3Effect, W4cP3From, W4cP3Keep, W4cP3Pick, W4cP3Then, W4cP3What, W4cP3Who};
pub use game::w4c_convoke::{W4cConvokeEffect, W4cConvokeExt, W4cConvokeSpells};
pub use game::w4c_type::{
    W4cBecome, W4cPt, W4cTypeDoes, W4cTypeEffect, W4cTypeExt, W4cTypeOf, W4cTypeStatic, W4cTypeWho,
};
pub use game::CommanderOptions;
pub use game::{rooms, Room, ROOM_UNLOCK, VENTURE_CHOICES};
pub use game::{
    Action, Chosen, Decision, Event, FaceDownSlot, Game, LpPbWhy, Modifier, ObjId, Outcome, Pending,
    PlayerId, PlayerPurpose, Resolving, RulesError, StackItem, StackKind, Step, Target, Zone,
    COMMANDER_DAMAGE_LOSS, COMMANDER_LIFE,
};
pub use mana::{ManaCost, ManaSource};

/// The five colors of Magic, in WUBRG order (CR 105.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Color {
    White,
    Blue,
    Black,
    Red,
    Green,
}

impl Color {
    /// All five colors in WUBRG order.
    pub const ALL: [Color; 5] = [Color::White, Color::Blue, Color::Black, Color::Red, Color::Green];

    /// The one-letter symbol used in mana costs and by 17lands (`W`, `U`, `B`, `R`, `G`).
    pub fn symbol(self) -> char {
        match self {
            Color::White => 'W',
            Color::Blue => 'U',
            Color::Black => 'B',
            Color::Red => 'R',
            Color::Green => 'G',
        }
    }

    /// Parses a one-letter color symbol.
    pub fn from_symbol(c: char) -> Option<Color> {
        Color::ALL.into_iter().find(|col| col.symbol() == c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_symbols_round_trip() {
        for c in Color::ALL {
            assert_eq!(Color::from_symbol(c.symbol()), Some(c));
        }
        assert_eq!(Color::from_symbol('X'), None);
    }

    #[test]
    fn wubrg_order() {
        let s: String = Color::ALL.iter().map(|c| c.symbol()).collect();
        assert_eq!(s, "WUBRG");
    }
}
