//! Cards push 4, lane C_READY5: cards built on lane p2 (abilities given to other permanents, bolt-core
//! game/w4c_p2.rs) and lane mass (effects on many permanents, game/w4c_mass.rs), with two small pieces of
//! their own (game/w4c_ready5.rs).
//! Card text: assets/CMD_oracle*.json. Tests: tests/w4_c_ready5.rs.

use std::sync::Arc;

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect};
use bolt_core::W4cMassKind::{Creature, Flier, Subtype};
use bolt_core::W4cMassTest::{NotChosenType, OneOf};
use bolt_core::{
    LpPaEffect, W4cMassAct, W4cMassCards, W4cMassEffect, W4cMassNum, W4cMassTest, W4cMassWho, W4cP2Effect,
    W4cP2Gives, W4cP2To, W4cP2Until, W4cP2Who, W4cReady5Effect,
};

fn mass(e: W4cMassEffect) -> Effect {
    Effect::LaneW4cMass(e)
}

/// `acts` on every permanent of `who` that passes `tests`.
fn all(who: W4cMassWho, tests: &'static [W4cMassTest], acts: &'static [W4cMassAct]) -> Effect {
    mass(W4cMassEffect::All { who, tests, acts })
}

/// Every card in your graveyard that passes `tests`, onto the battlefield.
fn reanimate(tests: &'static [W4cMassTest]) -> Effect {
    mass(W4cMassEffect::Reanimate(W4cMassCards {
        all_graveyards: false,
        tests,
        tapped: false,
        haste: false,
        black_zombies: false,
    }))
}

fn grant(d: &mut CardDef, who: W4cP2Who, g: Arc<W4cP2Gives>) {
    d.mana_ext.w4c_p2.grant(who, g);
}

/// "[Cost]: [effect]", an ability to give.
fn gives_activated(cost: &str, tap: bool, targets: Vec<Filter>, effects: Vec<Effect>) -> Activated {
    Activated {
        mana: ManaCost::parse(cost).expect("cost"),
        tap,
        ability: Ability::new(targets, effects),
        ..Activated::default()
    }
}

/// An Aura's "Enchant [this]".
fn enchant(d: &mut CardDef, what: Filter) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![what], vec![]));
}

/// "Sliver creatures you control".
fn your_sliver_creatures() -> W4cP2Who {
    W4cP2Who {
        creature: true,
        ..W4cP2Who::yours("Sliver")
    }
}

const ARTIFACT_OR_LAND: Filter = Filter {
    lands: true,
    ..ARTIFACT
};

const CREATURES: W4cMassTest = OneOf(&[Creature]);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- lane p2: abilities given to others ----
        "Karametra's Favor" => s(
            &[
                "Enchant creature",
                "When this Aura enters, draw a card.",
                "Enchanted creature has \"{T}: Add one mana of any color.\"",
            ],
            |d, _| {
                enchant(d, CREATURE);
                on(d, When::Enters, vec![], vec![draw(1)]);
                grant(d, W4cP2Who::ATTACHED, W4cP2Gives::any_color());
            },
        ),
        "Harmonic Sliver" => s(
            &["All Slivers have \"When this permanent enters, destroy target artifact or enchantment.\""],
            |d, _| {
                let g = W4cP2Gives::trigger(When::Enters, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                grant(d, W4cP2Who::all("Sliver"), g);
            },
        ),
        "Regal Sliver" => s(
            &["Sliver creatures you control have \"When this creature enters, Slivers you control get +1/+1 until end of turn if you're the monarch. Otherwise, you become the monarch.\""],
            |d, _| {
                // "You" is the entering Sliver's controller, and the monarch is looked at as it resolves.
                const GROW: &[Effect] = &[Effect::LaneW4cP2(W4cP2Effect::Pump {
                    to: W4cP2To::Each(W4cP2Who::yours("Sliver")),
                    power: 1,
                    toughness: 1,
                    keywords: Keywords::NONE,
                })];
                const CROWN: &[Effect] = &[Effect::BecomeMonarch];
                const MONARCH: &W3cBCond = &W3cBCond::YouAreMonarch;
                let e = Effect::LaneW3cB(W3cBEffect::If { cond: MONARCH, then: GROW, otherwise: CROWN });
                grant(d, your_sliver_creatures(), W4cP2Gives::trigger(When::Enters, vec![], vec![e]));
            },
        ),
        "Taunting Sliver" => s(
            &["Sliver creatures you control have \"When this creature enters, goad target creature an opponent controls.\""],
            |d, _| {
                let g = W4cP2Gives::trigger(When::Enters, vec![OPP_CREATURE], vec![Effect::Goad(0)]);
                grant(d, your_sliver_creatures(), g);
            },
        ),
        "Giant Inheritance" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +5/+5 and has \"Whenever this creature attacks, create a Monster Role token attached to up to one target attacking creature.\"",
                "When this Aura is put into a graveyard from the battlefield, return it to its owner's hand.",
            ],
            |d, t| {
                enchant(d, CREATURE);
                attached(d, false, 5, 5, Keywords::NONE);
                // Any attacking creature. No target: no token (ruling, 2023-09-01).
                let attacking = Filter { attacking: true, ..CREATURE };
                let role = Effect::CreateRoleAttached { def: t.grown("monster_role"), slot: 0 };
                let ability = up_to(vec![attacking], vec![role]);
                let g = Arc::new(W4cP2Gives::Trigger(Box::new(Trigger { when: When::Attacks, ability })));
                grant(d, W4cP2Who::ATTACHED, g);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Dusk Legion Sergeant" => s(
            &["{1}{B}, Sacrifice this creature: Each nontoken Vampire creature you control gains persist until end of turn."],
            |d, _| {
                let persist = W4cP2Gives::trigger(When::Dies, vec![], vec![Effect::Persist]);
                d.mana_ext.w4c_p2.gifts.push(("Dusk Legion Sergeant", persist));
                let who = W4cP2Who { creature: true, nontoken: true, ..W4cP2Who::yours("Vampire") };
                let gain = Effect::LaneW4cP2(W4cP2Effect::Give {
                    to: W4cP2To::Each(who),
                    gift: "Dusk Legion Sergeant",
                    until: W4cP2Until::EndOfTurn,
                });
                let n = activated(d, "{1}{B}", false, vec![], vec![gain]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Order of Sacred Dusk" => s(
            &["Convoke", "Exalted", "Other Vampires you control have exalted."],
            |d, _| {
                d.mana_ext.convoke = true;
                on(d, When::YouAttack, vec![], vec![Effect::Exalted]);
                let others = W4cP2Who { other: true, ..W4cP2Who::yours("Vampire") };
                grant(d, others, W4cP2Gives::trigger(When::YouAttack, vec![], vec![Effect::Exalted]));
            },
        ),
        "Arterial Alchemy" => s(
            &[
                "When this enchantment enters, create a Blood token for each opponent you have.",
                "Blood tokens you control are Equipment in addition to their other types and have \"Equipped creature gets +2/+0\" and equip {2}.",
            ],
            |d, t| {
                let blood = Effect::LaneLpPa(LpPaEffect::CreateTokenPerOpponent(t.blood));
                on(d, When::Enters, vec![], vec![blood]);
                let bloods = W4cP2Who { token: true, ..W4cP2Who::yours("Blood") };
                grant(d, bloods, Arc::new(W4cP2Gives::Subtype("Equipment")));
                let mut of = CardDef::default();
                attached(&mut of, false, 2, 0, Keywords::NONE);
                grant(d, bloods, Arc::new(W4cP2Gives::Static(of.statics[0])));
                let mut equip = gives_activated("{2}", false, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                equip.sorcery = true; // CR 702.6a
                grant(d, bloods, W4cP2Gives::activated(equip));
            },
        ),
        "Clan Crafter" => s(
            &["Commander creatures you own have \"{2}, Sacrifice an artifact: Put a +1/+1 counter on this creature and draw a card.\""],
            |d, _| {
                let grow = vec![Effect::CountersSelf { n: 1 }, draw(1)];
                let mut a = gives_activated("{2}", false, vec![], grow);
                a.sacrifice_artifact = true;
                grant(d, W4cP2Who::YOUR_COMMANDER_CREATURES, W4cP2Gives::activated(a));
            },
        ),
        "Bigger on the Inside" => s(
            &[
                "Enchant artifact or land",
                "Enchanted permanent has \"{T}: Target player adds two mana of any one color. The next spell they cast this turn has cascade.\"",
            ],
            |d, _| {
                enchant(d, ARTIFACT_OR_LAND);
                // It has a target, so it isn't a mana ability (CR 605.1a).
                let e = Effect::LaneW4cReady5(W4cReady5Effect::AddManaNextSpellCascades { slot: 0, n: 2 });
                let a = gives_activated("", true, vec![Filter::PLAYER], vec![e]);
                grant(d, W4cP2Who::ATTACHED, W4cP2Gives::activated(a));
            },
        ),
        // ---- a static of its own ----
        "Arvad the Cursed" => s(&["Other legendary creatures you control get +2/+2."], |d, _| {
            static_on(d, Scope::W4cReady5OtherYourLegendaryCreatures, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness) = (2, 2);
        }),
        // ---- lane mass: effects on many permanents ----
        "Crippling Fear" => s(
            &["Choose a creature type. Creatures that aren't of the chosen type get -3/-3 until end of turn."],
            |d, _| {
                let shrink = all(W4cMassWho::Everyone, &[CREATURES, NotChosenType], &[W4cMassAct::Pump(-3, -3)]);
                spell(d, vec![], vec![mass(W4cMassEffect::ChooseCreatureType), shrink]);
            },
        ),
        "Knights' Charge" => s(
            &[
                "Whenever a Knight you control attacks, each opponent loses 1 life and you gain 1 life.",
                "{6}{W}{B}, Sacrifice this enchantment: Return all Knight creature cards from your graveyard to the battlefield.",
            ],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::SubtypeYouControlAttacks("Knight"), vec![], drain);
                let back = reanimate(&[CREATURES, OneOf(&[Subtype("Knight")])]);
                let n = activated(d, "{6}{W}{B}", false, vec![], vec![back]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Thundermaw Hellkite" => s(
            &["When this creature enters, it deals 1 damage to each creature with flying your opponents control. Tap those creatures."],
            |d, _| {
                // The same creatures, damaged or not (ruling, 2017-11-17).
                const HIT: &[W4cMassAct] = &[W4cMassAct::Damage(W4cMassNum::N(1)), W4cMassAct::Tap];
                on(d, When::Enters, vec![], vec![all(W4cMassWho::Opponents, &[OneOf(&[Flier])], HIT)]);
            },
        ),
        "Angel of Glory's Rise" => s(
            &["When this creature enters, exile all Zombies, then return all Human creature cards from your graveyard to the battlefield."],
            |d, _| {
                let exile = all(W4cMassWho::Everyone, &[OneOf(&[Subtype("Zombie")])], &[W4cMassAct::Exile]);
                on(d, When::Enters, vec![], vec![exile, reanimate(&[CREATURES, OneOf(&[Subtype("Human")])])]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_READY5_SCRIPTED: &[&str] = &[
    "Karametra's Favor",
    "Harmonic Sliver",
    "Regal Sliver",
    "Taunting Sliver",
    "Giant Inheritance",
    "Dusk Legion Sergeant",
    "Order of Sacred Dusk",
    "Arterial Alchemy",
    "Clan Crafter",
    "Bigger on the Inside",
    "Arvad the Cursed",
    "Crippling Fear",
    "Knights' Charge",
    "Thundermaw Hellkite",
    "Angel of Glory's Rise",
];
