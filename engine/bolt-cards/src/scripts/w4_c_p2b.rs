//! Cards push 4, lane P2B: cards that need what lane p2 gives other permanents (bolt-core
//! game/w4c_p2.rs), with a trigger of lane atktrig (Idolized) and of lane p1 (Lazotep Sliver).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_p2b.rs.

use std::sync::Arc;

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{
    W4cAtktrigAttackers, W4cAtktrigWhen, W4cAtktrigWho, W4cAtktrigWhose, W4cP1Event, W4cP1Was, W4cP1When,
    W4cP1Who, W4cP1Whose, W4cP2Effect, W4cP2Gives, W4cP2To, W4cP2Until, W4cP2Who,
};

/// "target player or planeswalker"
const PLAYER_OR_PLANESWALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};

/// "[Cost]: [effect]", an ability to give.
fn gives_activated(cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> Activated {
    Activated {
        mana: ManaCost::parse(cost).expect("cost"),
        ability: Ability::new(targets, effects),
        ..Activated::default()
    }
}

fn grant(d: &mut CardDef, who: W4cP2Who, g: Arc<W4cP2Gives>) {
    d.mana_ext.w4c_p2.grant(who, g);
}

/// "Sliver creatures you control".
const YOUR_SLIVERS: W4cP2Who = W4cP2Who {
    creature: true,
    ..W4cP2Who::yours("Sliver")
};

/// Afflict N (CR 702.130a), as Neheb, the Eternal's: "Whenever this creature becomes blocked, defending
/// player loses N life."
fn afflict(n: i32) -> Arc<W4cP2Gives> {
    let who = Who::OpponentThatPlayer;
    W4cP2Gives::trigger(When::BecomesBlocked, vec![], vec![Effect::LoseLife { who, n }])
}

fn enchant_creature(d: &mut CardDef) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Gemcutter Buccaneer's Treasures (w4_c_p2).
        "Armed with Proof" => s(
            &[
                "When this enchantment enters, investigate twice.",
                "Clues you control are Equipment in addition to their other types and have \"Equipped creature gets +2/+0\" and equip {2}.",
            ],
            |d, t| {
                let clue = Effect::Investigate { def: t.clue, n: 1 };
                on(d, When::Enters, vec![], vec![clue, clue]);
                let clues = W4cP2Who::yours("Clue");
                grant(d, clues, Arc::new(W4cP2Gives::Subtype("Equipment")));
                let mut of = d.clone();
                of.statics.clear();
                attached(&mut of, false, 2, 0, Keywords::NONE);
                grant(d, clues, Arc::new(W4cP2Gives::Static(of.statics[0])));
                let mut a = gives_activated("{2}", vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                a.sorcery = true; // CR 702.6a
                grant(d, clues, W4cP2Gives::activated(a));
            },
        ),
        // Lieutenant as Loyal Guardian's (pre_rc), the gain as Mass of Mysteries's (w4_c_p2).
        "Ironwill Forger" => s(
            &["Lieutenant — At the beginning of combat on your turn, if you control your commander, target nonlegendary creature you control gains myriad until end of turn."],
            |d, _| {
                d.mana_ext.w4c_p2.gifts.push(("Ironwill Forger", Arc::new(W4cP2Gives::Myriad)));
                let gain = Effect::LaneW4cP2(W4cP2Effect::Give {
                    to: W4cP2To::Slot(0),
                    gift: "Ironwill Forger",
                    until: W4cP2Until::EndOfTurn,
                });
                let it = Filter { nonlegendary: true, ..YOUR_CREATURE };
                conditional(d, When::BeginCombatYourTurn, Condition::ControlCommander, vec![it], vec![gain]);
            },
        ),
        // ---- Auras and Equipment: "you" in what they give is the creature's controller (CR 109.5) ----
        "Idolized" => s(
            &[
                "Enchant creature",
                "Enchanted creature has \"Whenever this creature attacks alone, it gets +X/+X until end of turn, where X is the number of nonland permanents you control.\"",
            ],
            |d, _| {
                enchant_creature(d);
                let alone = W4cAtktrigWho {
                    whose: W4cAtktrigWhose::This,
                    attackers: W4cAtktrigAttackers::One,
                    ..W4cAtktrigWho::YOURS
                };
                let when = When::W4cAtktrig(W4cAtktrigWhen::CreatureAttacks(alone));
                let x = N::Permanents(W::You, What { nonland: true, ..What::ANY });
                let grow = W3cAEffect::Run(x, Do::Pump { on: On::Source, power: 1, toughness: 1 }).effect();
                grant(d, W4cP2Who::ATTACHED, W4cP2Gives::trigger(when, vec![], vec![grow]));
            },
        ),
        "Power Fist" => s(
            &[
                "Equipped creature has trample and \"Whenever this creature deals combat damage to a player, put that many +1/+1 counters on it.\"",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::TRAMPLE);
                let g = W4cP2Gives::trigger(When::DealsCombatDamageToPlayer, vec![], vec![Effect::CountersSelfAmount]);
                grant(d, W4cP2Who::ATTACHED, g);
                equip(d, "{2}");
            },
        ),
        "Sticky Fingers" => s(
            &[
                "Enchant creature",
                "Enchanted creature has menace and \"Whenever this creature deals combat damage to a player, create a Treasure token.\"",
                "When enchanted creature dies, draw a card.",
            ],
            |d, t| {
                enchant_creature(d);
                attached(d, false, 0, 0, Keywords::MENACE);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                let g = W4cP2Gives::trigger(When::DealsCombatDamageToPlayer, vec![], vec![treasure]);
                grant(d, W4cP2Who::ATTACHED, g);
                on(d, When::EnchantedCreatureDies, vec![], vec![draw(1)]);
            },
        ),
        "Verdant Embrace" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +3/+3 and has \"At the beginning of each upkeep, create a 1/1 green Saproling creature token.\"",
            ],
            |d, t| {
                enchant_creature(d);
                attached(d, false, 3, 3, Keywords::NONE);
                let saproling = Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 };
                let when = When::Upkeep { your_turn_only: false };
                grant(d, W4cP2Who::ATTACHED, W4cP2Gives::trigger(when, vec![], vec![saproling]));
            },
        ),
        "Cyberman Patrol" => s(&["Artifact creatures you control have afflict 3."], |d, _| {
            let who = W4cP2Who { artifact: true, ..W4cP2Who::YOUR_CREATURES };
            grant(d, who, afflict(3));
        }),
        // ---- Slivers ----
        "Clot Sliver" => s(&["All Slivers have \"{2}: Regenerate this permanent.\""], |d, _| {
            let a = gives_activated("{2}", vec![], vec![Effect::RegenerateSelf]);
            grant(d, W4cP2Who::all("Sliver"), W4cP2Gives::activated(a));
        }),
        // The exile as Banisher Priest's (week_wb).
        "Constricting Sliver" => s(
            &["Sliver creatures you control have \"When this creature enters, you may exile target creature an opponent controls until this creature leaves the battlefield.\""],
            |d, _| {
                let ability = Ability::new(vec![OPP_CREATURE], vec![Effect::ExileUntilSourceLeaves(0)]).optional();
                let t = Trigger { when: When::Enters, ability };
                grant(d, YOUR_SLIVERS, Arc::new(W4cP2Gives::Trigger(Box::new(t))));
            },
        ),
        // The haste as Blade Sliver's +1/+0 (w3_d15).
        "Firewake Sliver" => s(
            &[
                "All Sliver creatures have haste.",
                "All Slivers have \"{1}, Sacrifice this permanent: Target Sliver creature gets +2/+2 until end of turn.\"",
            ],
            |d, _| {
                static_on(d, Scope::LpJSubtypeCreatures("Sliver"), false, Keywords::HASTE);
                let sliver = Filter { subtype: Some("Sliver"), ..CREATURE };
                let grow = Effect::Pump { slot: 0, power: 2, toughness: 2 };
                let mut a = gives_activated("{1}", vec![sliver], vec![grow]);
                a.sacrifice_self = true;
                grant(d, W4cP2Who::all("Sliver"), W4cP2Gives::activated(a));
            },
        ),
        "Lavabelly Sliver" => s(
            &["Sliver creatures you control have \"When this creature enters, it deals 1 damage to target player or planeswalker and you gain 1 life.\""],
            |d, _| {
                let effects = vec![damage(1, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 1 }];
                grant(d, YOUR_SLIVERS, W4cP2Gives::trigger(When::Enters, vec![PLAYER_OR_PLANESWALKER], effects));
            },
        ),
        "Lazotep Sliver" => s(
            &[
                "Sliver creatures you control have afflict 2.",
                "Whenever a nontoken Sliver you control dies, amass Slivers 2.",
            ],
            |d, t| {
                grant(d, YOUR_SLIVERS, afflict(2));
                const WAS: &[W4cP1Was] = &[W4cP1Was::Nontoken, W4cP1Was::Subtype("Sliver")];
                let dies = W4cP1When::new(W4cP1Event::Dies, W4cP1Who::Any, W4cP1Whose::You, WAS);
                let amass = Effect::Amass { subtype: "Sliver", n: 2, def: t.grown("sliver_army") };
                on(d, When::LaneW4cP1(dies), vec![], vec![amass]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_P2B_SCRIPTED: &[&str] = &[
    "Armed with Proof",
    "Ironwill Forger",
    "Idolized",
    "Power Fist",
    "Sticky Fingers",
    "Verdant Embrace",
    "Cyberman Patrol",
    "Clot Sliver",
    "Constricting Sliver",
    "Firewake Sliver",
    "Lavabelly Sliver",
    "Lazotep Sliver",
];
