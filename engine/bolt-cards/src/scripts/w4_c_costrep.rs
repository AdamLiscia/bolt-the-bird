//! Cards push 4, lane costrep: cost reductions lane D lacks and a few "instead" effects (bolt-core
//! game/w4c_costrep.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_costrep.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    T8Effect, W3cDAmount, W3cDCond, W3cDCount, W3cDSpellCost, W3cDSpells, W3cEAfter, W3cECards, W3cEEffect,
    W3cEMv, W3cEPool, W3cEThen, W3cHEffect, W3cHSet, W4cCostrepCond, W4cCostrepCount, W4cCostrepEffect,
    W4cCostrepFlags, W4cCostrepSpells,
};

const OTHER_YOURS: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};

const fn lane(e: W4cCostrepEffect) -> Effect {
    Effect::LaneW4cCostrep(e)
}

const fn cond(c: W4cCostrepCond, n: u8) -> W3cDAmount {
    W3cDAmount::If(W3cDCond::W4cCostrep(c), n)
}

/// {1} for each.
const fn per(c: W4cCostrepCount) -> W3cDAmount {
    W3cDAmount::Per(W3cDCount::W4cCostrep(c), 1)
}

/// "This spell costs {N} less to cast ..."
fn less(d: &mut CardDef, amount: W3cDAmount) {
    d.mana_ext.w3c_d.reduction = Some(amount);
}

fn keyword(d: &mut CardDef, k: Keywords) {
    d.keywords = d.keywords.with(k);
}

/// "This creature gets +P/+T as long as you have `life` or more life."
fn bigger_at_life(d: &mut CardDef, life: i32, power: i32, toughness: i32) {
    d.statics.push(Static {
        scope: Scope::This,
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        your_turn_only: false,
        condition: Some(StaticCondition::LifeAtLeast(life)),
        power,
        toughness,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- "... cost {N} less to cast" ----
        "Killian, Ink Duelist" => s(
            &["Spells you cast that target a creature cost {2} less to cast."],
            |d, _| {
                keyword(d, Keywords::LIFELINK);
                keyword(d, Keywords::MENACE);
                let at = W3cDSpells::W4cCostrep(W4cCostrepSpells::TargetsCreature);
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::less(at, W3cDAmount::Flat(2)));
            },
        ),
        "Grim Reaper's Sprint" => s(
            &[
                "Morbid — This spell costs {3} less to cast if a creature died this turn.",
                "Enchant creature",
                "When this Aura enters, untap each creature you control. If it's your main phase, there is an additional combat phase after this phase.",
                "Enchanted creature gets +2/+2 and has haste.",
            ],
            |d, _| {
                less(d, cond(W4cCostrepCond::CreatureDiedThisTurn, 3));
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                let again = lane(W4cCostrepEffect::AdditionalCombatAfterMain);
                on(d, When::Enters, vec![], vec![Effect::UntapCreaturesYouControl, again]);
                attached(d, false, 2, 2, Keywords::HASTE);
            },
        ),
        "Banish to Another Universe" => s(
            &[
                "Affinity for historic permanents",
                "When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield.",
            ],
            |d, _| {
                less(d, per(W4cCostrepCount::YourHistoricPermanents));
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Visions of Glory" => s(
            &[
                "Create a 1/1 white Human creature token for each creature you control.",
                "Flashback {8}{W}{W}. This spell costs {X} less to cast this way, where X is the greatest mana value of a commander you own on the battlefield or in the command zone.",
            ],
            |d, t| {
                let def = t.grown("human_1_1_white");
                spell(d, vec![], vec![Effect::CreateTokensPerCreatureYouControl { def }]);
                d.flashback = ManaCost::parse("{8}{W}{W}");
                less(d, per(W4cCostrepCount::GreatestCommanderManaValueWithFlashback));
            },
        ),
        "Hamza, Guardian of Arashin" => s(
            &[
                "This spell costs {1} less to cast for each creature you control with a +1/+1 counter on it.",
                "Creature spells you cast cost {1} less to cast for each creature you control with a +1/+1 counter on it.",
            ],
            |d, _| {
                let each = per(W4cCostrepCount::YourCreaturesWithPlusCounter);
                less(d, each);
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::less(W3cDSpells::Creature, each));
            },
        ),
        "Valiant Changeling" => s(
            &[
                "This spell costs {1} less to cast for each creature type among creatures you control. This effect can't reduce the amount of mana this spell costs by more than {5}.",
                "Changeling",
            ],
            |d, _| {
                less(d, per(W4cCostrepCount::CreatureTypesUpTo(5)));
                d.lp_pb.w4c_costrep = W4cCostrepFlags::COUNTS_TYPES;
                d.changeling = true;
                keyword(d, Keywords::DOUBLE_STRIKE);
            },
        ),
        "Primeval Protector" => s(
            &[
                "This spell costs {1} less to cast for each creature your opponents control.",
                "When this creature enters, put a +1/+1 counter on each other creature you control.",
            ],
            |d, _| {
                less(d, per(W4cCostrepCount::OpponentsCreatures));
                d.lp_pb.w3c_h.on = true;
                let grow = W3cHEffect::PutEach { set: W3cHSet::Filter(&OTHER_YOURS), n: 1, untap: false };
                on(d, When::Enters, vec![], vec![Effect::LaneW3cH(grow)]);
            },
        ),
        "Oskar, Rubbish Reclaimer" => s(
            &[
                "This spell costs {1} less to cast for each different mana value among cards in your graveyard.",
                "Whenever you discard a nonland card, you may cast it from your graveyard.",
            ],
            |d, _| {
                less(d, per(W4cCostrepCount::ManaValuesInYourGraveyard));
                d.lp_pb.w4c_costrep = W4cCostrepFlags::DISCARD_NONLAND;
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::You) };
                let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                    pool: W3cEPool::Slot(0),
                    cards: W3cECards::Any,
                    mv: W3cEMv::Any,
                    one: true,
                    free: false,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: false,
                    then: W3cEThen::Nothing,
                });
                on(d, When::YouDiscard, vec![that], vec![cast]);
            },
        ),
        "Mortality Spear" => s(
            &[
                "This spell costs {2} less to cast if you gained life this turn.",
                "Destroy target nonland permanent.",
            ],
            |d, _| {
                less(d, cond(W4cCostrepCond::YouGainedLifeThisTurn, 2));
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                spell(d, vec![nonland], vec![Effect::Destroy(0)]);
            },
        ),
        // ---- "This ability costs {N} less to activate ..." ----
        "Razorlash Transmogrant" => s(
            &[
                "This creature can't block.",
                "{4}{B}{B}: Return this card from your graveyard to the battlefield with a +1/+1 counter on it. This ability costs {4} less to activate if an opponent controls four or more nonbasic lands.",
            ],
            |d, _| {
                d.cant_block = true;
                let back = lane(W4cCostrepEffect::ReturnSelfWithPlusCounter);
                let n = activated(d, "{4}{B}{B}", false, vec![], vec![back]);
                d.activated[n].from_graveyard = true;
                d.activated[n].w3c_d_less = Some(cond(W4cCostrepCond::OpponentNonbasicLands(4), 4));
            },
        ),
        "Mariposa Military Base" => s(
            &[
                "You may have this land enter tapped. If you do, you get two rad counters.",
                "{T}: Add {C}.",
                "{5}, {T}: Draw a card. This ability costs {1} less to activate for each rad counter you have.",
            ],
            |d, _| {
                // Trigger 0: the rad counters' own, as Nuclear Fallout's.
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
                d.lp_pb.w4c_costrep = W4cCostrepFlags::MAY_ENTER_TAPPED_RAD;
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{5}", true, vec![], vec![draw(1)]);
                d.activated[n].w3c_d_less = Some(per(W4cCostrepCount::YourRadCounters));
            },
        ),
        "New Perspectives" => s(
            &[
                "When this enchantment enters, draw three cards.",
                "As long as you have seven or more cards in hand, you may pay {0} rather than pay cycling costs.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(3)]);
                d.lp_pb.w4c_costrep = W4cCostrepFlags::FREE_CYCLING;
            },
        ),
        // ---- "... instead" ----
        "Bilbo, Birthday Celebrant" => s(
            &[
                "If you would gain life, you gain that much life plus 1 instead.",
                "{2}{W}{B}{G}, {T}, Exile Bilbo: Search your library for any number of creature cards, put them onto the battlefield, then shuffle. Activate only if you have 111 or more life.",
            ],
            |d, _| {
                d.lp_pb.w4c_costrep = W4cCostrepFlags::LIFE_PLUS_ONE;
                let find = lane(W4cCostrepEffect::SearchAnyCreatures);
                let put = lane(W4cCostrepEffect::PutFoundOntoBattlefield);
                let n = activated(d, "{2}{W}{B}{G}", true, vec![], vec![find, put]);
                d.activated[n].exile_self = true;
                d.activated[n].lpa_only_if = Some(Condition::LifeAtLeast(111));
            },
        ),
        "Honor Troll" => s(
            &[
                "If you would gain life, you gain that much life plus 1 instead.",
                "This creature gets +2/+1 as long as you have 25 or more life.",
            ],
            |d, _| {
                keyword(d, Keywords::VIGILANCE);
                d.lp_pb.w4c_costrep = W4cCostrepFlags::LIFE_PLUS_ONE;
                bigger_at_life(d, 25, 2, 1);
            },
        ),
        "Topography Tracker" => s(
            &[
                "When this creature enters, create a Map token.",
                "If a creature you control would explore, instead it explores, then it explores again.",
            ],
            |d, t| {
                let def = t.grown("map");
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
                d.lp_pb.w4c_costrep = W4cCostrepFlags::EXPLORE_TWICE;
            },
        ),
        "The Master, Multiplied" => s(
            &[
                "Myriad",
                "The \"legend rule\" doesn't apply to creature tokens you control.",
                "Triggered abilities you control can't cause you to sacrifice or exile creature tokens you control.",
            ],
            |d, _| {
                d.mana_ext.myriad = 1;
                d.lp_pb.w4c_costrep = W4cCostrepFlags::TOKENS_STAY;
            },
        ),
        "Don't Blink" => s(
            &[
                "Until end of turn, if one or more creatures would enter from exile or after being cast from exile, their owners shuffle them into their libraries instead.",
                "Cycling {2}",
            ],
            |d, _| {
                spell(d, vec![], vec![lane(W4cCostrepEffect::CreaturesFromExileShuffledThisTurn)]);
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_COSTREP_SCRIPTED: &[&str] = &[
    "Killian, Ink Duelist",
    "Grim Reaper's Sprint",
    "Banish to Another Universe",
    "Visions of Glory",
    "Hamza, Guardian of Arashin",
    "Valiant Changeling",
    "Primeval Protector",
    "Oskar, Rubbish Reclaimer",
    "Mortality Spear",
    "Razorlash Transmogrant",
    "Mariposa Military Base",
    "New Perspectives",
    "Bilbo, Birthday Celebrant",
    "Honor Troll",
    "Topography Tracker",
    "The Master, Multiplied",
    "Don't Blink",
];
