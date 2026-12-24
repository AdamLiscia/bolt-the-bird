//! Cards push 4, engine lane want5: storied and the cards around it (bolt-core game/w4c_want5.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_want5.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAWhat, W3cAWho};
use bolt_core::{TriggerDoubler, W4cWant5Effect as Want, W4cWant5When as Watch};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// Artifact tokens you control.
const ARTIFACT_TOKENS: W3cACount = W3cACount::Permanents(
    W3cAWho::You,
    W3cAWhat {
        token: true,
        ..W3cAWhat::ARTIFACT
    },
);

fn want(e: Want) -> Effect {
    Effect::LaneW4cWant5(e)
}

fn storied(d: &mut CardDef) {
    d.mana_ext.w4c_want5.storied = true;
}

/// "[scope] get(s) +power/+toughness (and [keywords])", always or as long as you have an enduring story.
fn gets(d: &mut CardDef, scope: Scope, story: bool, power: i32, toughness: i32, keywords: Keywords) {
    attached(d, false, power, toughness, keywords);
    let s = d.statics.last_mut().expect("just added");
    s.scope = scope;
    s.condition = story.then_some(StaticCondition::W4cWant5Story);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Bifur, Melodic Rider" => s(
            &[
                "Storied",
                "Whenever Bifur enters or attacks, put a +1/+1 counter on target creature.",
                "As long as you have an enduring story, if a triggered ability of a Dwarf you control triggers, that ability triggers an additional time.",
            ],
            |d, _| {
                storied(d);
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                }
                d.doubles_triggers_of = Some(TriggerDoubler::W4cWant5DwarfWithStory);
            },
        ),
        "Bilbo, Fellow Conspirator" => s(
            &["If you would create a Food token, instead create a Food token and a Treasure token."],
            |d, t| d.mana_ext.w4c_want5.food_and = Some(t.treasure),
        ),
        "Dáin Ironfoot" => s(
            &[
                "When Dáin enters, create a colorless Equipment artifact token named Axe with \"Equipped creature gets +1/+0\" and equip {2}. When you do, attach it to target creature you control.",
                "Whenever Dáin attacks, each equipped attacking creature gains double strike until end of turn.",
            ],
            |d, t| {
                let then = d.triggers.len();
                on(d, When::Never, vec![YOUR_CREATURE], vec![want(Want::AttachCreatedTo(0))]);
                let def = t.grown("axe");
                on(d, When::Enters, vec![], vec![want(Want::CreateWhenYouDo { def, then })]);
                let equipped = W3cAWhat { attacking: true, equipped: true, ..W3cAWhat::CREATURE };
                let each = W3cAOn::Each(W3cAWho::Everyone, equipped);
                on(d, When::Attacks, vec![], vec![W3cAEffect::Grant(each, Keywords::DOUBLE_STRIKE).effect()]);
            },
        ),
        "Dáin, Lord of the Iron Hills" => s(
            &[
                "Storied",
                "As long as you have an enduring story, creatures can't attack you unless their controller pays {1} for each of those creatures.",
            ],
            |d, _| {
                storied(d);
                d.mana_ext.w4c_want5.story_attack_tax = 1;
            },
        ),
        "Fíli and Kíli, Joyous" => s(
            &["{T}: Add {R}{R}. Spend this mana only to cast Dwarf, Equipment, and Saga spells."],
            |d, _| {
                activated(d, "", true, vec![], vec![want(Want::AddRedRedForDwarves)]);
            },
        ),
        "Fíli the Pathfinder" => s(
            &[
                "Storied",
                "As long as you have an enduring story, creatures you control get +1/+1.",
                "Whenever Fíli or another nontoken Dwarf you control enters, create a 2/2 red Dwarf creature token.",
            ],
            |d, t| {
                storied(d);
                gets(d, Scope::YourCreatures, true, 1, 1, Keywords::NONE);
                let when = When::W4cWant5(Watch::ThisOrAnotherEnters { sub: "Dwarf", nontoken: true });
                on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.dwarf_red, n: 1 }]);
            },
        ),
        // Cap: the free equip is always taken when there is one, as with Bruenor Battlehammer.
        "Kíli the Resourceful" => s(
            &[
                "Storied",
                "As long as you have an enduring story, you may pay {0} rather than pay the equip cost of the first equip ability you activate each turn.",
                "Whenever another Dwarf or Equipment you control enters, draw a card. This ability triggers only once each turn.",
            ],
            |d, _| {
                storied(d);
                d.mana_ext.w4c_want5.story_first_equip_free = true;
                let when = When::W4cWant5(Watch::AnotherEntersOnceEachTurn(&["Dwarf", "Equipment"]));
                on(d, when, vec![], vec![draw(1)]);
            },
        ),
        "Óin the Brave" => s(
            &[
                "Storied",
                "As long as you have an enduring story, Óin gets +1/+0 and has haste.",
                "{1}, {T}, Discard a card: Draw a card.",
            ],
            |d, _| {
                storied(d);
                gets(d, Scope::This, true, 1, 0, Keywords::HASTE);
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].discard_any_card = true;
            },
        ),
        "Ori, Plate Stacker" => s(
            &["When Ori enters, destroy all artifacts and enchantments your opponents control. You gain 1 life for each permanent destroyed this way."],
            |d, _| {
                let what = W3cAWhat { artifact: true, enchantment: true, ..W3cAWhat::ANY };
                let destroyed = W3cACount::ThisWay(W3cAWho::Everyone, W3cAWhat::ANY);
                let effects = vec![
                    W3cAEffect::Destroy(W3cAOn::Each(W3cAWho::Opponents, what)).effect(),
                    W3cAEffect::Run(destroyed, W3cADo::GainLife(W3cAWho::You)).effect(),
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        "Sting, Bilbo's Sword" => s(
            &[
                "When Sting enters, put a hone counter on Sting for each creature target opponent controls. Attach Sting to up to one target creature you control.",
                "Equip {3}",
            ],
            |d, _| {
                d.mana_ext.w4c_want5.hone = true;
                let effects = vec![want(Want::HonePerCreatureOf(0)), want(Want::AttachThisTo(1))];
                let mut ability = Ability::new(vec![OPPONENT, YOUR_CREATURE], effects);
                ability.min_targets = Some(1); // the creature is "up to one"
                d.triggers.push(Trigger { when: When::Enters, ability });
                equip(d, "{3}");
            },
        ),
        "The Master of Lake-town" => s(
            &[
                "Whenever a player loses life, that player mills that many cards.",
                "When The Master of Lake-town dies, draw a card for each graveyard with seven or more cards in it.",
            ],
            |d, _| {
                on(d, When::W4cWant5(Watch::PlayerLosesLife), vec![], vec![want(Want::ThatPlayerMillsAmount)]);
                on(d, When::Dies, vec![], vec![want(Want::DrawPerGraveyardWithAtLeast(7))]);
            },
        ),
        "The Misty Mountains Cold" => s(
            &["I, II, III, IV — Create a Treasure token. Then if you control four or more Treasures, sacrifice this Saga. If you do, create a 6/6 red Dragon creature token with flying."],
            |d, t| {
                for n in 1..=4 {
                    let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                    let dragon = Want::SacrificeThisForToken { sub: "Treasure", n: 4, def: t.dragon_6_6 };
                    chapter(d, n, Ability::new(vec![], vec![treasure, want(dragon)]));
                }
            },
        ),
        "Thorin, King of Durin's Folk" => s(
            &[
                "Whenever Thorin or another Dwarf you control enters, create a Treasure token.",
                "Other Dwarves you control get +1/+0 for each artifact token you control.",
            ],
            |d, t| {
                let when = When::W4cWant5(Watch::ThisOrAnotherEnters { sub: "Dwarf", nontoken: false });
                on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                gets(d, Scope::OtherYourSubtype("Dwarf"), false, 1, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::W3cA(&ARTIFACT_TOKENS));
            },
        ),
        _ => None,
    }
}

pub const W4_C_WANT5_SCRIPTED: &[&str] = &[
    "Bifur, Melodic Rider",
    "Bilbo, Fellow Conspirator",
    "Dáin Ironfoot",
    "Dáin, Lord of the Iron Hills",
    "Fíli and Kíli, Joyous",
    "Fíli the Pathfinder",
    "Kíli the Resourceful",
    "Óin the Brave",
    "Ori, Plate Stacker",
    "Sting, Bilbo's Sword",
    "The Master of Lake-town",
    "The Misty Mountains Cold",
    "Thorin, King of Durin's Folk",
];
