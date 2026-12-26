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
pub use card::W4cP910Ext;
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
pub use effect::{
    W4cMassAct, W4cMassCards, W4cMassCmp, W4cMassEffect, W4cMassKind, W4cMassNum, W4cMassTest, W4cMassWho,
};
pub use effect::{W4cP910At, W4cP910Condition, W4cP910Effect, W4cP910What, W4cP910When};
pub use game::mp_md::SecretChoice;
pub use game::w3c_d::{
    W3cDAbilities, W3cDAbilityCost, W3cDAmount, W3cDCond, W3cDCount, W3cDEffect, W3cDExt, W3cDPermanents,
    W3cDSpellCost, W3cDSpells, W3cDTurnChange, W3cDWhose,
};
pub use game::w3c_e::{
    W3cEAfter, W3cECards, W3cEEffect, W3cEExt, W3cEFrom, W3cEGrant, W3cEGranted, W3cEMana, W3cEMv, W3cEN,
    W3cEOnce, W3cEPlay, W3cEPool, W3cEThen, W3cEUntil, W3cEWay, W3cEWhen, W3cEWhile, W3cEWho, W3CE_WAY,
};
pub use game::w4c_p2::{W4cP2Effect, W4cP2Ext, W4cP2Gives, W4cP2Grant, W4cP2To, W4cP2Until, W4cP2Who};
pub use game::w4c_p3::{
    W4cP3Effect, W4cP3From, W4cP3Keep, W4cP3Pick, W4cP3Shown, W4cP3Then, W4cP3What, W4cP3Who,
};
pub use game::w4c_ready5::W4cReady5Effect;
pub use game::w4c_small::{W4cSmallAsk, W4cSmallEffect, W4cSmallExt, W4cSmallThan, W4cSmallWhen};
pub use game::w4c_trigcond::{
    W4cTrigcondAttack, W4cTrigcondCast, W4cTrigcondCondition, W4cTrigcondEffect, W4cTrigcondSpell,
    W4cTrigcondWhen,
};
pub use game::w4c_zonecast2::{
    W4cZonecast2Effect, W4cZonecast2Ext, W4zc2Cards, W4zc2From, W4zc2If, W4zc2Spells, W4zc2While, W4zc2Why,
};
pub use game::w5c_attack::{W5cAttackAct, W5cAttackEffect, W5cAttackOnly, W5cAttackWhen};
pub use game::w5c_branch::{
    W5cBranchEffect, W5cBranchExt, W5cBranchIf, W5cBranchKinds, W5cBranchSlot, W5cBranchTest, W5cBranchTo,
};
pub use game::w5c_choice::{
    W5cChoiceAct, W5cChoiceAnother, W5cChoiceAsk, W5cChoiceCard, W5cChoiceEffect, W5cChoiceExt,
    W5cChoiceTake, W5cChoiceTo, W5cChoiceWhen, W5cChoiceWho,
};
pub use game::w5c_cnt1::{W5cCnt1Count, W5cCnt1Effect, W5cCnt1Ext, W5cCnt1If};
pub use game::w5c_cnt2::{W5cCnt2Count, W5cCnt2Effect, W5cCnt2Ext, W5cCnt2When};
pub use game::w5c_cond::{W5cCondCheck, W5cCondCost, W5cCondEffect, W5cCondExt, W5cCondIf};
pub use game::w5c_copy::{W5cCopyEffect, W5cCopyExt, W5cCopyOnly, W5cCopyWhen};
pub use game::w5c_cost1::{
    W5cCost1Act, W5cCost1Count, W5cCost1Do, W5cCost1Ext, W5cCost1From, W5cCost1If, W5cCost1Kind,
};
pub use game::w5c_cost2::{
    W5cCost2Act, W5cCost2Card, W5cCost2Check, W5cCost2Cond, W5cCost2Effect, W5cCost2Ext, W5cCost2If,
    W5cCost2Kind, W5cCost2Sac, W5cCost2Waterbend,
};
pub use game::w5c_ctrs::{
    W5cCtrsCond, W5cCtrsEffect, W5cCtrsExt, W5cCtrsOf, W5cCtrsScope, W5cCtrsStatic, W5cCtrsWhen,
};
pub use game::w5c_kwt1::{W5cKwt1Cond, W5cKwt1Effect, W5cKwt1Enters, W5cKwt1Ext, W5cKwt1When};
pub use game::w5c_kwt2::{W5cKwt2Cond, W5cKwt2Effect, W5cKwt2Ext, W5cKwt2When};
pub use game::w5c_meta::{W5cMetaCond, W5cMetaEffect, W5cMetaStaticCond, W5cMetaWhen};
pub use game::w5c_meta2::{W5cMeta2Ask, W5cMeta2Effect, W5cMeta2Ext};
pub use game::w5c_meta3::{W5cMeta3Effect, W5cMeta3Ext, W5cMeta3Only};
pub use game::w5c_meta4::{
    W5cM4Act, W5cM4Cond, W5cM4Cost, W5cM4Count, W5cM4Effect, W5cM4Kind, W5cM4Need, W5cM4Way, W5cM4What,
    W5cMeta4Ext,
};
pub use game::w5c_meta5::{
    W5cMeta5Cond, W5cMeta5Count, W5cMeta5Effect, W5cMeta5Ext, W5cMeta5If, W5cMeta5Reveal, W5cMeta5Target,
};
pub use game::w5c_meta6::{W5cMeta6Ask, W5cMeta6Effect, W5cMeta6Ext, W5cMeta6When};
pub use game::w5c_mod1::{W5cMod1Check, W5cMod1Effect, W5cMod1Ext, W5cMod1Search, W5cMod1When};
pub use game::w5c_mod2::{W5cMod2Count, W5cMod2Effect, W5cMod2Ext, W5cMod2Opening};
pub use game::w5c_mod3::{W5cMod3Check, W5cMod3Effect, W5cMod3Ext};
pub use game::w5c_oth1::{W5cOth1Effect, W5cOth1Ext, W5cOth1If, W5cOth1When};
pub use game::w5c_oth2::{W5cOth2Effect, W5cOth2Ext, W5cOth2Only, W5cOth2Sources};
pub use game::w5c_oth3::{W5cOth3Effect, W5cOth3Only, W5cOth3Use};
pub use game::w5c_oth4::{W5cOth4Check, W5cOth4Effect, W5cOth4Ext};
pub use game::w5c_oth5::{
    W5cOth5Ask, W5cOth5Card, W5cOth5Effect, W5cOth5Ext, W5cOth5N, W5cOth5Pro, W5cOth5Rest, W5cOth5Take,
    W5cOth5To, W5cOth5Until, W5cOth5While,
};
pub use game::w5c_post1::{W5cPost1Cond, W5cPost1Count, W5cPost1Effect, W5cPost1Ext, MAX_SPEED};
pub use game::w5c_scope::{W5cFlashFor, W5cScopeEffect, W5cScopeExt, W5cScopeOf, W5cWhose};
pub use game::w5c_small::{
    W5cSmallCond, W5cSmallDiscard, W5cSmallEffect, W5cSmallExt, W5cSmallKinds, W5cSmallWhen,
};
pub use game::w5c_std1::{W5cStd1Count, W5cStd1Effect, W5cStd1Ext};
pub use game::w5c_stdm1::{W5cStdm1Check, W5cStdm1Effect, W5cStdm1Ext, W5cStdm1StaticCond, W5cStdm1When};
pub use game::w5c_stdm2::{W5cStdm2Effect, W5cStdm2Ext, W5cStdm2If, W5cStdm2Only, W5cStdm2Static};
pub use game::w5c_zone1::{
    W5cZ1If, W5cZ1Mv, W5cZ1Once, W5cZ1Pool, W5cZ1Then, W5cZ1Zone, W5cZone1Effect, W5cZone1Ext, W5cZone1When,
};
pub use game::w5c_zone2::{W5cZ2Bound, W5cZ2Hold, W5cZ2Top, W5cZone2Effect, W5cZone2Ext};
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
