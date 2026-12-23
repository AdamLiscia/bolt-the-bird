//! Cards push 3, desktop lane D2: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, LpPbEffect};

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The Planechase vote as pg_lp_pd's (no planar deck: it changes nothing, so it isn't asked).
        "Path of the Ghosthunter" => s(&["Create X 1/1 white Spirit creature tokens with flying.", "Will of the Planeswalkers — Starting with you, each player votes for planeswalk or chaos. If planeswalk gets more votes, planeswalk. If chaos gets more votes or the vote is tied, chaos ensues."], |d, t| {
            spell(d, vec![], vec![Effect::CreateTokensX { def: t.spirit }]);
        }),
        "Drowner of Hope" => s(&["Devoid", "When this creature enters, create two 1/1 colorless Eldrazi Scion creature tokens. They have \"Sacrifice this token: Add {C}.\"", "Sacrifice an Eldrazi Scion: Tap target creature."], |d, t| {
            d.colors = [false; 5]; // Devoid (CR 702.114a)
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi_scion, n: 2 }]);
            let n = activated(d, "", false, vec![CREATURE], vec![Effect::Tap(0)]);
            d.activated[n].sacrifice_subtype = Some("Scion");
        }),
        // As Ash Barrens.
        "Fiery Fall" => s(&["Fiery Fall deals 5 damage to target creature.", "Basic landcycling {1}{R}"], |d, _| {
            spell(d, vec![CREATURE], vec![damage(5, Recipient::Target(0))]);
            let n = activated(d, "{1}{R}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Aethergeode Miner" => s(&["Whenever this creature attacks, you get {E}{E} .", "Pay {E}{E}: Exile this creature, then return it to the battlefield under its owner's control."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::Energy(2)]);
            let n = activated(d, "", false, vec![], vec![Effect::ExileSelfReturn { transformed: false }]);
            d.activated[n].lppa_energy = 2;
        }),
        "Mind Spring" => s(&["Draw X cards."], |d, _| spell(d, vec![], vec![Effect::DrawX])),
        "Tocasia's Dig Site" => s(&["{T}: Add {C}.", "{3}, {T}: Surveil 1."], |d, _| {
            colorless(d);
            activated(d, "{3}", true, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        // Run the Play's "up to X" as Crackle with Power's: twelve slots, at most X of them filled.
        "Striding Shotcaller" => s(&["Whenever one or more creatures you control deal combat damage to a player, this creature becomes prepared."], |d, _| {
            const UP_TO: u8 = 12;
            let any = Filter { up_to_x: true, ..CREATURE };
            let mut play = up_to(vec![any; UP_TO as usize], vec![]);
            for slot in 0..UP_TO {
                play.effects.push(Effect::Counters { slot, n: 1 });
                play.effects.push(Effect::Grant { slot, keywords: Keywords::FLYING });
            }
            play.effects.push(draw(1));
            d.prepare.card = true;
            d.omen = Some(bolt_core::Omen {
                name: "Run the Play".into(),
                cost: ManaCost::parse("{X}{G}{U}").expect("cost"),
                instant: false,
                spell: play,
            });
            on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
        }),
        // As Hidden Grotto.
        "Painted Bluffs" => s(&["{T}: Add {C}.", "{1}, {T}: Add one mana of any color."], |d, _| {
            colorless(d);
            let any = ManaSource::of(&Color::ALL);
            d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
        }),
        "Stoke the Flames" => s(&["Convoke", "Stoke the Flames deals 4 damage to any target."], |d, _| {
            d.mana_ext.convoke = true;
            spell(d, vec![Filter::ANY], vec![damage(4, Recipient::Target(0))]);
        }),
        "Turbulent Moor" => s(&["This land enters tapped unless your opponents control eight or more lands."], |d, _| {
            d.gr_pc.enters_tapped_unless_opponents_lands = 8;
            d.mana = Some(ManaSource::of(&[Color::White, Color::Black]));
        }),
        "Chaos Terminator Lord" => s(&["Lord of Chaos — At the beginning of combat on your turn, another target creature you control gains double strike until end of turn."], |d, _| {
            let other = Filter { other: true, ..YOUR_CREATURE };
            on(d, When::BeginCombatYourTurn, vec![other], vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]);
        }),
        "Their Name Is Death" => s(&["Destroy all nonartifact creatures."], |d, _| spell(d, vec![], vec![Effect::DestroyAllNonartifactCreatures])),
        // Madness as Markov Baron's.
        "Dark Withering" => s(&["Destroy target nonblack creature.", "Madness {B}"], |d, _| {
            let nonblack = Filter { not_color: Some(Color::Black as u8), ..CREATURE };
            spell(d, vec![nonblack], vec![Effect::Destroy(0)]);
            d.mana_ext.madness = Some(ManaCost::parse("{B}").expect("cost"));
            on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
        }),
        "Obelisk of Jund" => s(&["{T}: Add {B}, {R}, or {G}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Red, Color::Green]));
        }),
        // The search as Sundering Eruption's.
        "White Orchid Phantom" => s(&["When this creature enters, destroy up to one target nonbasic land. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle."], |d, _| {
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, nonbasic: true, ..Filter::ANY };
            d.triggers.push(Trigger {
                when: When::Enters,
                ability: up_to(vec![land], vec![Effect::DestroyControllerMayFetchBasicTapped(0)]),
            });
        }),
        // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
        "Martha Jones" => s(&["Woman Who Walked the Earth — When Martha Jones enters, investigate.", "Whenever you sacrifice a Clue, Martha Jones and up to one other target creature can't be blocked this turn.", "Doctor's companion"], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
            let other = Filter { other: true, ..CREATURE };
            let k = Keywords::UNBLOCKABLE;
            d.triggers.push(Trigger {
                when: When::YouSacrificeSubtype("Clue"),
                ability: up_to(vec![other], vec![Effect::GrantSelf { keywords: k }, Effect::Grant { slot: 0, keywords: k }]),
            });
        }),
        "Baxter, Fly in the Ointment" => s(&["Whenever Baxter enters or attacks, each creature you control with a counter on it gains flying until end of turn.", "Whenever you draw a card, put a +1/+1 counter on Baxter."], |d, _| {
            for when in [When::Enters, When::Attacks] {
                on(d, when, vec![], vec![Effect::GrantYourCreaturesWithCounters(Keywords::FLYING)]);
            }
            on(d, When::YouDraw, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // It's a Clue itself, so the count includes it.
        "Five Hundred Year Diary" => s(&["Five Hundred Year Diary enters tapped.", "{T}: Add {U} for each Clue you control.", "{2}, Sacrifice Five Hundred Year Diary: Draw a card."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue]));
            d.mana_per_subtype = Some("Clue");
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Numot, the Devastator" => s(&["Whenever Numot deals combat damage to a player, you may pay {2}{R}. If you do, destroy up to two target lands."], |d, _| {
            d.mana_ext.w4c_bugs18.leaves_at_once = true;
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
            let pay = Effect::MayPay(ManaCost::parse("{2}{R}").expect("cost"));
            d.triggers.push(Trigger {
                when: When::DealsCombatDamageToPlayer,
                ability: up_to(vec![land; 2], vec![pay, Effect::Destroy(0), Effect::Destroy(1)]),
            });
        }),
        "Lorthos, the Tidemaker" => s(&["Whenever Lorthos attacks, you may pay {8}. If you do, tap up to eight target permanents. Those permanents don't untap during their controllers' next untap steps."], |d, _| {
            let permanent = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
            let mut effects = vec![Effect::MayPay(ManaCost::parse("{8}").expect("cost"))];
            effects.extend((0..8).map(Effect::TapFreeze));
            d.triggers.push(Trigger { when: When::Attacks, ability: up_to(vec![permanent; 8], effects) });
        }),
        // Partner with as Timin, Youthful Geist's: the target player searches their own library.
        "Rocksteady, Mutant Marauder" => s(&["Partner with Bebop, Skull & Crossbones", "Whenever another nontoken creature you control enters, put a +1/+1 counter on target creature."], |d, _| {
            let find = Effect::SlotPlayerSearches { slot: 0, what: SearchFor::Named(&["Bebop, Skull & Crossbones"]), to: SearchTo::Hand };
            on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
            on(d, When::AnotherNontokenCreatureYouControlEnters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        // Partner with as Timin, Youthful Geist's: the target player searches their own library.
        "Silvar, Devourer of the Free" => s(&["Partner with Trynn, Champion of Freedom", "Sacrifice a Human: Put a +1/+1 counter on Silvar. It gains indestructible until end of turn."], |d, _| {
            let find = Effect::SlotPlayerSearches { slot: 0, what: SearchFor::Named(&["Trynn, Champion of Freedom"]), to: SearchTo::Hand };
            on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
            let effects = vec![Effect::CountersSelf { n: 1 }, Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }];
            let n = activated(d, "", false, vec![], effects);
            d.activated[n].sacrifice_subtype = Some("Human");
        }),
        "Bloodhall Priest" => s(&["Whenever this creature enters or attacks, if you have no cards in hand, this creature deals 2 damage to any target.", "Madness {1}{B}{R}"], |d, _| {
            for when in [When::Enters, When::Attacks] {
                conditional(d, when, Condition::HandSizeExactly(0), vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
            }
            d.mana_ext.madness = Some(ManaCost::parse("{1}{B}{R}").expect("cost"));
            on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
        }),
        "Unshakable Tail" => s(&["When this creature enters and at the beginning of your upkeep, surveil 1.", "Whenever one or more creature cards are put into your graveyard from your library, investigate.", "{2}, Sacrifice a Clue: Return this card from your graveyard to your hand."], |d, t| {
            for when in [When::Enters, When::Upkeep { your_turn_only: true }] {
                on(d, when, vec![], vec![Effect::Surveil { n: 1 }]);
            }
            on(d, When::CreatureCardsMilledToYourGraveyard, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
            let n = activated(d, "{2}", false, vec![], vec![Effect::ReturnSelfToHand]);
            d.activated[n].from_graveyard = true;
            d.activated[n].sacrifice_subtype = Some("Clue");
        }),
        "Fantastic Elasticity" => s(&["Choose one —", "• Return target nonland permanent to its owner's hand.", "• Return target instant or sorcery card from your graveyard to your hand.", "Rebound"], |d, _| {
            let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
            let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
            modes(
                d,
                vec![
                    Ability::new(vec![nonland], vec![Effect::Bounce(0), Effect::Rebound]),
                    Ability::new(vec![card], vec![Effect::Bounce(0), Effect::Rebound]),
                ],
            );
        }),
        // Unearth as Sedraxis Specter's kind (`Effect::Unearth`), for energy.
        "Salvation Colossus" => s(&["Whenever you attack, other creatures you control get +2/+2 and gain indestructible until end of turn.", "Unearth—Pay eight {E}."], |d, _| {
            let pump = Effect::PumpOthersAndGrant { power: 2, toughness: 2, keywords: Keywords::INDESTRUCTIBLE };
            on(d, When::YouAttack, vec![], vec![pump]);
            let n = activated(d, "", false, vec![], vec![Effect::Unearth]);
            d.activated[n].lppa_energy = 8;
            d.activated[n].from_graveyard = true;
            d.activated[n].sorcery = true;
        }),
        // The dies trigger as Predator Ooze's.
        "Markov Enforcer" => s(&["Whenever this creature or another Vampire you control enters, this creature fights up to one target creature an opponent controls.", "Whenever a creature dealt damage by this creature this turn dies, create a Blood token."], |d, t| {
            for when in [When::Enters, When::AnotherYouControlEntersWithSubtype("Vampire")] {
                d.triggers.push(Trigger { when, ability: up_to(vec![OPP_CREATURE], vec![Effect::Fight(0)]) });
            }
            d.lp_q.tracks_creatures_damaged = true;
            let blood = Effect::CreateToken { who: Who::You, def: t.blood, n: 1 };
            on(d, When::LpQCreatureDealtDamageByThisDies, vec![], vec![blood]);
        }),
        // Partner with as Timin, Youthful Geist's: the target player searches their own library.
        "Trynn, Champion of Freedom" => s(
            &[
                "Partner with Silvar, Devourer of the Free",
                "At the beginning of your end step, if you attacked this turn, create a 1/1 white Human Soldier creature token.",
            ],
            |d, t| {
                let find = Effect::SlotPlayerSearches { slot: 0, what: SearchFor::Named(&["Silvar, Devourer of the Free"]), to: SearchTo::Hand };
                on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
                let soldier = Effect::CreateToken { who: Who::You, def: t.grown("human_soldier_1_1_white"), n: 1 };
                conditional(d, When::EndStep { your_turn_only: true }, Condition::Attacked, vec![], vec![soldier]);
            },
        ),
        _ => None,
    }
}

pub const W3_D2_SCRIPTED: &[&str] = &[
    "Path of the Ghosthunter",
    "Drowner of Hope",
    "Fiery Fall",
    "Aethergeode Miner",
    "Mind Spring",
    "Tocasia's Dig Site",
    "Striding Shotcaller",
    "Painted Bluffs",
    "Stoke the Flames",
    "Turbulent Moor",
    "Chaos Terminator Lord",
    "Their Name Is Death",
    "Dark Withering",
    "Obelisk of Jund",
    "White Orchid Phantom",
    "Martha Jones",
    "Baxter, Fly in the Ointment",
    "Five Hundred Year Diary",
    "Numot, the Devastator",
    "Lorthos, the Tidemaker",
    "Rocksteady, Mutant Marauder",
    "Silvar, Devourer of the Free",
    "Bloodhall Priest",
    "Unshakable Tail",
    "Fantastic Elasticity",
    "Salvation Colossus",
    "Markov Enforcer",
    "Trynn, Champion of Freedom",
];
