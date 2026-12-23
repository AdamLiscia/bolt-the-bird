//! Cards push 4, core lane cmdr4: precon commanders, on game/w4c_cmdr4.rs in bolt-core.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_cmdr4.rs.

use super::*;
use bolt_core::effect::{W3cCEffect, W3cObjs, W3cOnly, W3cRider, W3cTokens};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAStat};
use bolt_core::game::w3c_c::{w3c_also, w3c_only_color, w3c_set_pt};
use bolt_core::{W4cCmdr4Effect, W4cP2Gives, W4cP2Who};

fn lane(e: W4cCmdr4Effect) -> Effect {
    Effect::LaneW4cCmdr4(e)
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// Anikthea: "a 3/3 black Zombie creature in addition to its other types".
fn anikthea_zombie(d: &mut CardDef) {
    d.types.creature = true;
    w3c_also(d, &["Zombie"]);
    w3c_set_pt(d, 3, 3);
    w3c_only_color(d, Color::Black);
}

#[rustfmt::skip]
pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Prossh, Skyraider of Kher" => s(
            &[
                "When you cast this spell, create X 0/1 red Kobold creature tokens named Kobolds of Kher Keep, where X is the amount of mana spent to cast it.",
                "Sacrifice another creature: Prossh gets +1/+0 until end of turn.",
            ],
            |d, t| {
                on(d, When::YouCastThis, vec![], vec![lane(W4cCmdr4Effect::TokensPerManaSpent { def: t.kobold })]);
                let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Dogmeat, Ever Loyal" => s(
            &[
                "When Dogmeat enters, mill five cards, then return an Aura or Equipment card from your graveyard to your hand.",
                "Whenever a creature you control that's enchanted or equipped attacks, create a Junk token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 5 }, lane(W4cCmdr4Effect::ReturnAuraOrEquipment)]);
                on(d, When::W4cEnchantedOrEquippedCreatureAttacks, vec![], vec![token(t.grown("junk"), 1)]);
            },
        ),
        "Strefan, Maurer Progenitor" => s(
            &[
                "At the beginning of your end step, create a Blood token for each player who lost life this turn.",
                "Whenever Strefan attacks, you may sacrifice two Blood tokens. If you do, you may put a Vampire card from your hand onto the battlefield tapped and attacking. It gains indestructible until end of turn.",
            ],
            |d, t| {
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![lane(W4cCmdr4Effect::TokensPerPlayerWhoLostLife { def: t.blood })]);
                on(d, When::Attacks, vec![], vec![lane(W4cCmdr4Effect::BloodForVampire)]);
            },
        ),
        "Anikthea, Hand of Erebos" => s(
            &[
                "Other enchantment creatures you control have menace.",
                "Whenever Anikthea enters or attacks, exile up to one target non-Aura enchantment card from your graveyard. Create a token that's a copy of that card, except it's a 3/3 black Zombie creature in addition to its other types.",
            ],
            |d, _| {
                // Menace on a noncreature enchantment does nothing, so "your other enchantments" is the same.
                static_on(d, Scope::OtherYourEnchantments, false, Keywords::MENACE);
                let card = Filter { enchantment_cards: true, w3cc: W3cOnly::NonAura, ..graveyard_cards(false, Controller::You) };
                for when in [When::Enters, When::Attacks] {
                    let copy = W3cTokens { rider: Some(W3cRider(anikthea_zombie)), ..W3cTokens::of(W3cObjs::Found) };
                    let exile = Effect::LaneW3cC(W3cCEffect::Exile { what: W3cObjs::Slot(0), stop: true });
                    d.triggers.push(Trigger { when, ability: up_to(vec![card], vec![exile, copy.effect()]) });
                }
            },
        ),
        "Nahiri, the Lithomancer" => s(
            &[
                "+2: Create a 1/1 white Kor Soldier creature token. You may attach an Equipment you control to it.",
                "−2: You may put an Equipment card from your hand or graveyard onto the battlefield.",
                "−10: Create a colorless Equipment artifact token named Stoneforged Blade. It has indestructible, \"Equipped creature gets +5/+5 and has double strike,\" and equip {0}.",
                "Nahiri, the Lithomancer can be your commander.",
            ],
            |d, t| {
                let soldier = token(t.grown("kor_soldier_1_1_white"), 1);
                loyalty(d, 2, Ability::new(vec![], vec![soldier, lane(W4cCmdr4Effect::AttachEquipmentToToken)]));
                loyalty(d, -2, Ability::new(vec![], vec![lane(W4cCmdr4Effect::PutEquipment)]));
                loyalty(d, -10, Ability::new(vec![], vec![token(t.grown("stoneforged_blade"), 1)]));
                // "can be your commander": a deckbuilding permission; the engine takes any commander.
            },
        ),
        "Lord Windgrace" => s(
            &[
                "+2: Discard a card, then draw a card. If a land card is discarded this way, draw an additional card.",
                "−3: Return up to two target land cards from your graveyard to the battlefield.",
                "−11: Destroy up to six target nonland permanents, then create six 2/2 green Cat Warrior creature tokens with forestwalk.",
                "Lord Windgrace can be your commander.",
            ],
            |d, t| {
                loyalty(d, 2, Ability::new(vec![], vec![lane(W4cCmdr4Effect::DiscardOne), draw(1), lane(W4cCmdr4Effect::DrawIfLandDiscarded)]));
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                loyalty(d, -3, up_to(vec![land; 2], vec![Effect::Reanimate(0), Effect::Reanimate(1)]));
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                let mut effects: Vec<Effect> = (0..6).map(Effect::Destroy).collect();
                effects.push(token(t.grown("cat_warrior_2_2_green_forestwalk"), 6));
                loyalty(d, -11, up_to(vec![nonland; 6], effects));
                // "can be your commander": a deckbuilding permission; the engine takes any commander.
            },
        ),
        "Esika, God of the Tree // The Prismatic Bridge" => s(
            &[
                "{T}: Add one mana of any color.",
                "Other legendary creatures you control have vigilance and \"{T}: Add one mana of any color.\"",
                "Back: At the beginning of your upkeep, reveal cards from the top of your library until you reveal a creature or planeswalker card. Put that card onto the battlefield and the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                static_on(d, Scope::W4cOtherYourLegendaryCreatures, false, Keywords::VIGILANCE);
                let legends = W4cP2Who { legendary: true, ..W4cP2Who::YOUR_OTHER_CREATURES };
                d.mana_ext.w4c_p2.grant(legends, W4cP2Gives::any_color()); // game/w4c_p2.rs
                d.modal_back = true;
                let b = d.back.as_mut().expect("The Prismatic Bridge");
                on(b, When::Upkeep { your_turn_only: true }, vec![], vec![lane(W4cCmdr4Effect::RevealUntilCreatureOrPlaneswalker)]);
            },
        ),
        "Jared Carthalion" => s(
            &[
                "+1: Create a 3/3 Kavu creature token with trample that's all colors.",
                "−3: Choose up to two target creatures. For each of them, put a number of +1/+1 counters on it equal to the number of colors it is.",
                "−6: Return target multicolored card from your graveyard to your hand. If that card was all colors, draw a card and create two Treasure tokens.",
                "Jared Carthalion can be your commander.",
            ],
            |d, t| {
                loyalty(d, 1, Ability::new(vec![], vec![token(t.grown("kavu_3_3_all_colors_trample"), 1)]));
                let first = Effect::LaneW3cA(&W3cAEffect::Run(W3cACount::Slot(0, W3cAStat::Colors), W3cADo::Counters(W3cAOn::Slot(0))));
                let second = Effect::LaneW3cA(&W3cAEffect::Run(W3cACount::Slot(1, W3cAStat::Colors), W3cADo::Counters(W3cAOn::Slot(1))));
                loyalty(d, -3, up_to(vec![CREATURE; 2], vec![first, second]));
                let card = Filter { w3cc: W3cOnly::Multicolored, ..graveyard_cards(false, Controller::You) };
                loyalty(d, -6, Ability::new(vec![card], vec![lane(W4cCmdr4Effect::ReturnThenRewardAllColors { treasure: t.treasure })]));
                // "can be your commander": a deckbuilding permission; the engine takes any commander.
            },
        ),
        "Gavi, Nest Warden" => s(
            &[
                "You may pay {0} rather than pay the cycling cost of the first card you cycle each turn.",
                "Whenever you draw your second card each turn, create a 2/2 red and white Dinosaur Cat creature token.",
            ],
            |d, t| {
                d.mana_ext.w4c_cmdr4.first_cycling_free = true;
                on(d, When::YouDrawSecond, vec![], vec![token(t.grown("dinosaur_cat_2_2_red_white"), 1)]);
            },
        ),
        "Anhelo, the Painter" => s(
            &["The first instant or sorcery spell you cast each turn has casualty 2."],
            |d, _| d.mana_ext.w4c_addcost.castcost.first_instant_sorcery_casualty = 2, // game/w4c_castcost.rs
        ),
        "Ulalek, Fused Atrocity" => s(
            &[
                "Devoid",
                "Whenever you cast an Eldrazi spell, you may pay {C}{C}. If you do, copy all spells you control, then copy all other activated and triggered abilities you control. You may choose new targets for the copies.",
            ],
            |d, _| {
                // Devoid: the card's colors are already none (CR 702.114a). Its {C/W}...{C/G} cost: lib.rs.
                let pay = Effect::MayPay(ManaCost::parse("{C}{C}").expect("cost"));
                on(d, When::YouCastSubtype("Eldrazi"), vec![], vec![pay, lane(W4cCmdr4Effect::CopyAllSpellsThenAbilities)]);
            },
        ),
        _ => None,
    }
}

#[rustfmt::skip]
pub const W4_C_CMDR4_SCRIPTED: &[&str] = &[
    "Prossh, Skyraider of Kher",
    "Dogmeat, Ever Loyal",
    "Strefan, Maurer Progenitor",
    "Anikthea, Hand of Erebos",
    "Nahiri, the Lithomancer",
    "Lord Windgrace",
    "Esika, God of the Tree // The Prismatic Bridge",
    "Jared Carthalion",
    "Gavi, Nest Warden",
    "Anhelo, the Painter",
    "Ulalek, Fused Atrocity",
];
