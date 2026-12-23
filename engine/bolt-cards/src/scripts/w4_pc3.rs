//! Cards push 4, lane PC3: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc3.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAStat, W3cATo};
use bolt_core::{S13Effect, W3cHEffect, W3cHSet};
use bolt_core::{W3cEEffect, W3cEGrant, W3cEN, W3cEPlay, W3cEUntil, W3cEWay, W3cEWho};

const OTHER_YOURS: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};

fn investigate(clue: usize) -> Effect {
    Effect::Investigate { def: clue, n: 1 }
}

/// A lane B branch: "if `cond`, `then`; otherwise, `otherwise`".
fn branch(cond: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Graft as Vigean Graftmage's (pg_s13), on a land.
        "Llanowar Reborn" => s(&["This land enters tapped.", "{T}: Add {G}.", "Graft 1"], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green]));
            d.enters_counters = Some((1, Condition::Always));
            let it = Filter { triggering: true, ..CREATURE };
            for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                let give = Effect::LaneS13(S13Effect::MoveOnePlusCounterFromSourceTo(0));
                let mut ability = Ability::new(vec![it], vec![give]).optional();
                ability.condition = Some(Condition::SourceHasCounters);
                d.triggers.push(Trigger { when, ability });
            }
        }),
        "Nymris, Oona's Trickster" => s(
            &["Whenever you cast your first spell during each opponent's turn, look at the top two cards of your library. Put one of those cards into your hand and the other into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 2,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::GraveyardTakeOne,
                };
                conditional(d, When::LpPbYouCastFirstSpellEachTurn, Condition::NotYourTurn, vec![], vec![look]);
            },
        ),
        "Bellowing Aegisaur" => s(
            &["Enrage — Whenever this creature is dealt damage, put a +1/+1 counter on each other creature you control."],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let grow = W3cHEffect::PutEach { set: W3cHSet::Filter(&OTHER_YOURS), n: 1, untap: false };
                on(d, When::DealtDamage, vec![], vec![Effect::LaneW3cH(grow)]);
            },
        ),
        // Level counters are its kind counters, as Guul Draz Assassin's; lane H's flag takes them off
        // it as it leaves the battlefield (CR 122.2).
        "Coralhelm Commander" => s(
            &[
                "Level up {1}",
                "LEVEL 2-3",
                "3/3",
                "LEVEL 4+",
                "4/4",
                "Other Merfolk creatures you control get +1/+1.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let n = activated(d, "{1}", false, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].sorcery = true;
                d.mana_ext.level_pt = [(2, 3, 3), (4, 4, 4)];
                static_on(d, Scope::This, false, Keywords::FLYING);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(2));
                lord(d, "Merfolk");
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(4));
            },
        ),
        "Deathgorge Scavenger" => s(
            &["Whenever this creature enters or attacks, you may exile target card from a graveyard. If a creature card is exiled this way, you gain 2 life. If a noncreature card is exiled this way, this creature gets +1/+1 until end of turn."],
            |d, _| {
                for when in [When::Enters, When::Attacks] {
                    let life = Effect::GainLife { who: Who::You, n: 2 };
                    let pump = Effect::PumpSelf { power: 1, toughness: 1 };
                    let which = branch(W3cBCond::SlotIsCreature(0), vec![life], vec![pump]);
                    let card = graveyard_cards(false, Controller::Any);
                    may(d, when, vec![card], vec![Effect::Exile(0), which]);
                }
            },
        ),
        "Ramirez DePietro, Pillager" => s(
            &[
                "When Ramirez DePietro enters, you lose 2 life and create two Treasure tokens.",
                "Whenever one or more Pirates you control deal combat damage to a player, exile the top card of that player's library. You may cast that card for as long as it remains exiled.",
            ],
            |d, t| {
                let life = Effect::LoseLife { who: Who::You, n: 2 };
                on(d, When::Enters, vec![], vec![life, Effect::CreateToken { who: Who::You, def: t.treasure, n: 2 }]);
                let exile = W3cEEffect::ExileTop {
                    who: W3cEWho::DamagedPlayer,
                    n: W3cEN::Fixed(1),
                    play: Some(W3cEPlay::cast(W3cEUntil::WhileExiled)),
                    link: false,
                    face_down: false,
                };
                on(d, When::YourSubtypeDealCombatDamageToPlayer("Pirate"), vec![], vec![Effect::LaneW3cE(exile)]);
            },
        ),
        "Confession Dial" => s(
            &[
                "When this artifact enters, surveil 3.",
                "{T}: Target legendary creature card in your graveyard gains escape until end of turn. The escape cost is equal to its mana cost plus exile three other cards from your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 3 }]);
                let legend = Filter { legendary_only: true, ..graveyard_cards(true, Controller::You) };
                let grant = W3cEGrant::Way(W3cEWay::escape(3));
                activated(d, "", true, vec![legend], vec![Effect::LaneW3cE(W3cEEffect::GrantSlot { slot: 0, grant })]);
            },
        ),
        "Duggan, Private Detective" => s(
            &[
                "Duggan's power and toughness are each equal to the number of cards in your hand.",
                "Whenever Duggan enters or attacks, investigate.",
                "The Most Important Punch in History — {1}{G}, {T}: Duggan deals damage equal to twice its power to another target creature. Activate only once.",
            ],
            |d, t| {
                d.pt_hand_size = true;
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![investigate(t.clue)]);
                }
                let twice = W3cACount::Times(2, &W3cACount::Source(W3cAStat::Power));
                let punch = W3cAEffect::Run(twice, W3cADo::Damage(W3cATo::Slot(0))).effect();
                let n = activated(d, "{1}{G}", true, vec![Filter { other: true, ..CREATURE }], vec![punch]);
                d.activated[n].once = true;
            },
        ),
        // "You may planeswalk": outside a Planechase game (CR 901) there is no planar deck, so it does
        // nothing, as Path of the Ghosthunter's.
        "Start the TARDIS" => s(&["Surveil 2, then draw a card. You may planeswalk.", "Jump-start"], |d, _| {
            spell(d, vec![], vec![Effect::Surveil { n: 2 }, draw(1)]);
            d.zones.w3c_e.ways = vec![W3cEWay::JUMP_START];
        }),
        "The Fugitive Doctor" => s(
            &[
                "When The Fugitive Doctor enters, investigate.",
                "Whenever The Fugitive Doctor attacks, you may sacrifice a Clue. When you do, target instant or sorcery card in your graveyard gains flashback {2}{R}{G} until end of turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![investigate(t.clue)]);
                // Asked only with a Clue to sacrifice; then which one.
                let ask = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::Choose,
                    then: vec![Effect::SacrificeYourSubtype("Clue"), Effect::Reflexive(2)].leak(),
                    otherwise: &[],
                });
                let clue = W3cBCond::Holds(Condition::ControlSubtypeAtLeast("Clue", 1));
                on(d, When::Attacks, vec![], vec![branch(clue, vec![ask], vec![])]);
                // Trigger 2: "when you do".
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                let grant = W3cEGrant::Way(W3cEWay::flashback(ManaCost::parse("{2}{R}{G}")));
                on(d, When::Never, vec![card], vec![Effect::LaneW3cE(W3cEEffect::GrantSlot { slot: 0, grant })]);
            },
        ),
        "Alela, Cunning Conqueror" => s(
            &[
                "Whenever you cast your first spell during each opponent's turn, create a 1/1 black Faerie Rogue creature token with flying.",
                "Whenever one or more Faeries you control deal combat damage to a player, goad target creature that player controls.",
            ],
            |d, t| {
                let rogue = Effect::CreateToken { who: Who::You, def: t.faerie_rogue, n: 1 };
                conditional(d, When::LpPbYouCastFirstSpellEachTurn, Condition::NotYourTurn, vec![], vec![rogue]);
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                on(d, When::YourSubtypeDealCombatDamageToPlayer("Faerie"), vec![theirs], vec![Effect::Goad(0)]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC3_SCRIPTED: &[&str] = &[
    "Llanowar Reborn",
    "Nymris, Oona's Trickster",
    "Bellowing Aegisaur",
    "Coralhelm Commander",
    "Deathgorge Scavenger",
    "Ramirez DePietro, Pillager",
    "Confession Dial",
    "Duggan, Private Detective",
    "Start the TARDIS",
    "The Fugitive Doctor",
    "Alela, Cunning Conqueror",
];
