//! Cards push 5, core lane mod3: the parked Modern meta cards its pieces unlock (bolt-core
//! game/w5c_mod3.rs): Damping Sphere, pitch spells of other colors, Skullcrack's turn-wide rules,
//! "until your next turn" at any number of seats, and a few effects. Card text: assets/CMD_oracle.json
//! and assets/CMD_oracle_ext.json. Tests: tests/w5_mod3.rs (cards) and tests/w5_core_mod3.rs (the
//! pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAWhat as What, W3cAWho as W};
use bolt_core::game::w5c_meta3::W5cMeta3Effect;
use bolt_core::{LpREffect, W3cBCond, W3cBEffect, W5cMod3Check, W5cMod3Effect, W5cSmallCond};

const LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    ..Filter::ANY
};

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

/// "target player or planeswalker".
const PLAYER_OR_PLANESWALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};

fn lane(e: W5cMod3Effect) -> Effect {
    Effect::LaneW5cMod3(e)
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// A W3cB branch on a condition: `then` if it holds as this resolves, else `otherwise`.
fn when(c: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(c)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Damping Sphere (W5cMod3Ext::damping_sphere) ----
        "Damping Sphere" => s(
            &[
                "If a land is tapped for two or more mana, it produces {C} instead of any other type and amount.",
                "Each spell a player casts costs {1} more to cast for each other spell that player has cast this turn.",
            ],
            |d, _| d.lp_pb.w5c_mod3.damping_sphere = true,
        ),
        // ---- pitch spells of another color (W5cMod3Ext::pitch_color, game/gr_pc11.rs) ----
        "Soul Spike" => s(
            &[
                "You may exile two black cards from your hand rather than pay this spell's mana cost.",
                "Soul Spike deals 4 damage to any target and you gain 4 life.",
            ],
            |d, _| {
                // As Commandeer's: the first black card named as it's cast, the second picked.
                d.gr_pc.pitch_blue = 2;
                d.lp_pb.w5c_mod3.pitch_color = Some(2);
                spell(d, vec![Filter::ANY], vec![damage(4, Recipient::Target(0)), gain(4)]);
            },
        ),
        "Nourishing Shoal" => s(
            &[
                "You may exile a green card with mana value X from your hand rather than pay this spell's mana cost.",
                "You gain X life.",
            ],
            |d, _| {
                // As Disrupting Shoal's: the pitched card's mana value is X.
                d.mana_ext.pitch_with_life = Some((4, 0));
                d.gr_pc.pitch_mv_is_x = true;
                d.lp_pb.w5c_mod3.pitch_color = Some(4);
                spell(d, vec![], vec![lane(W5cMod3Effect::GainLifePitchedX)]);
            },
        ),
        // ---- turn-wide rules ----
        "Skullcrack" => s(
            &["Players can't gain life this turn. Damage can't be prevented this turn. Skullcrack deals 3 damage to target player or planeswalker."],
            |d, _| {
                let effects = vec![
                    lane(W5cMod3Effect::PlayersCantGainLifeThisTurn),
                    lane(W5cMod3Effect::DamageCantBePreventedThisTurn),
                    damage(3, Recipient::Target(0)),
                ];
                spell(d, vec![PLAYER_OR_PLANESWALKER], effects);
            },
        ),
        // ---- until your next turn, any number of seats ----
        "Liliana, the Last Hope" => s(
            &[
                "+1: Up to one target creature gets -2/-1 until your next turn.",
                "\u{2212}2: Mill two cards, then you may return a creature card from your graveyard to your hand.",
                "\u{2212}7: You get an emblem with \"At the beginning of your end step, create X 2/2 black Zombie creature tokens, where X is two plus the number of Zombies you control.\"",
            ],
            |d, t| {
                let shrink = lane(W5cMod3Effect::PumpUntilYourNextTurn {
                    slot: 0,
                    power: -2,
                    toughness: -1,
                });
                loyalty(d, 1, up_to(vec![CREATURE], vec![shrink]));
                let mill = Effect::Mill { who: Who::You, n: 2 };
                let back = Effect::LaneLpR(LpREffect::ReturnCreatureCardsUpTo(1));
                loyalty(d, -2, Ability::new(vec![], vec![mill, back]));
                // The emblem's trigger: X counted as it resolves (the Zombies "you" control).
                let n = d.triggers.len();
                let parts: &'static [N] = Box::leak(Box::new([N::Fixed(2), N::Permanents(W::You, What::sub(&["Zombie"]))]));
                let x = N::Sum(parts);
                let zombies = W3cAEffect::Run(x, Do::Tokens { who: W::You, def: t.zombie }).effect();
                on(d, When::Never, vec![], vec![zombies]);
                let when = When::EndStep { your_turn_only: true };
                let emblem = Effect::Emblem(EmblemKind::Triggered { when, trigger: n });
                loyalty(d, -7, Ability::new(vec![], vec![emblem]));
            },
        ),
        // ---- target checks and effects ----
        "Break the Ice" => s(
            &["Destroy target land that is snow or could produce {C}.", "Overload {4}{B}{B}"],
            |d, _| {
                let target = Filter {
                    w5c_mod3: W5cMod3Check::SnowOrColorlessLand,
                    ..LAND
                };
                spell(d, vec![target], vec![Effect::Destroy(0)]);
                d.alt_cost = Some((ManaCost::parse("{4}{B}{B}").expect("cost"), 0));
                let each = lane(W5cMod3Effect::DestroyEachSnowOrColorlessLand);
                d.overload_spell = Some(Ability::new(vec![], vec![each]));
            },
        ),
        "Hurkyl's Recall" => s(&["Return all artifacts target player owns to their hand."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![lane(W5cMod3Effect::BounceArtifactsOwnedBy(0))]);
        }),
        "Molten Rain" => s(
            &["Destroy target land. If that land was nonbasic, Molten Rain deals 2 damage to the land's controller."],
            |d, _| {
                let e = lane(W5cMod3Effect::DestroyLandDamageIfNonbasic { slot: 0, n: 2 });
                spell(d, vec![LAND], vec![e]);
            },
        ),
        // The exile replacement is core lane meta3's (a creature or a planeswalker).
        "Fanged Flames" => s(
            &[
                "Devoid",
                "Fanged Flames deals 4 damage to target creature or planeswalker. If that creature or planeswalker would die this turn, exile it instead.",
            ],
            |d, _| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                let exile = Effect::LaneW5cMeta3(W5cMeta3Effect::ExileIfDiesThisTurn(0));
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(4, Recipient::Target(0)), exile]);
            },
        ),
        "Whispers of Emrakul" => s(
            &[
                "Target opponent discards a card at random.",
                "Delirium \u{2014} If there are four or more card types among cards in your graveyard, that player discards two cards at random instead.",
            ],
            |d, _| {
                let random = |n| Effect::DiscardAtRandom { who: Who::TargetPlayer(0), n };
                let delirium = W3cBCond::Holds(Condition::W5cSmall(W5cSmallCond::Delirium));
                spell(d, vec![OPPONENT], vec![when(delirium, vec![random(2)], vec![random(1)])]);
            },
        ),
        // Revealing the top card is information only (as Courser of Kruphix's).
        "Lantern of Insight" => s(
            &["Players play with the top card of their libraries revealed.", "{T}, Sacrifice this artifact: Target player shuffles."],
            |d, _| {
                let n = activated(d, "", true, vec![Filter::PLAYER], vec![lane(W5cMod3Effect::TargetPlayerShuffles(0))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Path of Peril" => s(
            &["Cleave {4}{W}{B}", "Destroy all creatures [with mana value 2 or less]."],
            |d, _| {
                d.mana_ext.cleave = ManaCost::parse("{4}{W}{B}");
                spell(d, vec![], vec![lane(W5cMod3Effect::DestroyAllCreaturesMvAtMostUncleaved(2))]);
            },
        ),
        "Cantankerous Keepers" => s(
            &[
                "Affinity for Elves",
                "When this creature enters, mill four cards, then put all Elf cards from among them into your hand.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerYouControl("Elf")); // affinity (CR 702.41a)
                let e = lane(W5cMod3Effect::MillThenSubtypeToHand { n: 4, sub: "Elf" });
                on(d, When::Enters, vec![], vec![e]);
            },
        ),
        "Hall of Storm Giants" => s(
            &[
                "If you control two or more other lands, this land enters tapped.",
                "{T}: Add {U}.",
                "{5}{U}: Until end of turn, this land becomes a 7/7 blue Giant creature with ward {3}. It's still a land.",
            ],
            |d, _| {
                d.enters_tapped_unless_at_most_lands = Some(1);
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 7,
                    toughness: 7,
                    subtypes: &["Giant"],
                    keywords: Keywords::NONE,
                    colors: Some([false, true, false, false, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{5}{U}", false, vec![], vec![animate, lane(W5cMod3Effect::WardUntilEot(3))]);
            },
        ),
        "Shape Anew" => s(
            &["The controller of target artifact sacrifices it, then reveals cards from the top of their library until they reveal an artifact card. That player puts that card onto the battlefield, then shuffles all other cards revealed this way into their library."],
            |d, _| {
                spell(d, vec![ARTIFACT], vec![lane(W5cMod3Effect::SacrificeArtifactRevealUntilArtifact(0))]);
            },
        ),
        // ---- "choose one or more" with no cards in hand (W5cMod3Ext::more_modes_if_no_hand) ----
        "Captain James T. Kirk" => s(
            &[
                "Whenever Captain Kirk enters or attacks, choose one. If you have no cards in hand, choose one or more instead.",
                "\u{2022} Discard a card, then draw a card.",
                "\u{2022} Create a 1/1 red Officer creature token.",
                "\u{2022} Creatures you control get +1/+0 until end of turn.",
            ],
            |d, t| {
                let loot = vec![Effect::Discard { who: Who::You, n: 1 }, draw(1)];
                let officer = vec![Effect::CreateToken { who: Who::You, def: t.grown("officer_1_1_red"), n: 1 }];
                let pump = vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 0 }];
                // One mode for each nonempty set of the three, in printed order; the sets of two or
                // more only while the hand is empty as the mode is chosen (CR 700.2).
                let parts = [loot, officer, pump];
                let mut modes = Vec::new();
                for set in [0b001u8, 0b010, 0b100, 0b011, 0b101, 0b110, 0b111] {
                    let effects: Vec<Effect> = (0..3)
                        .filter(|i| set & (1 << i) != 0)
                        .flat_map(|i| parts[i].clone())
                        .collect();
                    modes.push(Ability::new(vec![], effects));
                }
                on_modal(d, When::Enters, None, modes.clone());
                on_modal(d, When::Attacks, None, modes);
                d.lp_pb.w5c_mod3.more_modes_if_no_hand = 3;
            },
        ),
        // ---- Class levels (as Wizard Class's) with lane pieces ----
        "Artist's Talent" => s(
            &[
                "Whenever you cast a noncreature spell, you may discard a card. If you do, draw a card.",
                "{2}{R}: Level 2",
                "Noncreature spells you cast cost {1} less to cast.",
                "{2}{R}: Level 3",
                "If a source you control would deal noncombat damage to an opponent or a permanent an opponent controls, it deals that much damage plus 2 instead.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::MayDiscardToDraw]);
                let n = activated(d, "{2}{R}", false, vec![], vec![Effect::ClassLevelUp(2)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 2;
                d.lp_pb.w5c_mod3.class2_noncreature_discount = true;
                let n = activated(d, "{2}{R}", false, vec![], vec![Effect::ClassLevelUp(3)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 3;
                d.lp_pb.w5c_mod3.class3_noncombat_plus_two = true;
            },
        ),
        // ---- trigger filters ----
        // Disturb as Twinblade Geist's; the back's flying from its keywords.
        "Lunarch Veteran // Luminous Phantom" => s(
            &[
                "Whenever another creature you control enters, you gain 1 life.",
                "Disturb {1}{W}",
                "Back: Whenever another creature you control leaves the battlefield, you gain 1 life.",
                "Back: If Luminous Phantom would be put into a graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![gain(1)]);
                d.lp_dk.disturb = ManaCost::parse("{1}{W}");
                let b = d.back.as_mut().expect("Luminous Phantom");
                on(b, When::CreatureYouControlLeavesBattlefield, vec![], vec![gain(1)]);
                b.lp_pb.w5c_mod3.leaves_another_only = true;
                b.lp_dk.exile_instead_of_graveyard = true;
            },
        ),
        "Tunnel Ignus" => s(
            &["Whenever a land enters under an opponent's control, if that player had another land enter the battlefield under their control this turn, this creature deals 3 damage to that player."],
            |d, _| {
                on(d, When::LandOpponentControlsEnters, vec![], vec![lane(W5cMod3Effect::DamageThatPlayer(3))]);
                d.lp_pb.w5c_mod3.second_land_only = true;
            },
        ),
        "Creeping Chill" => s(
            &[
                "Creeping Chill deals 3 damage to each opponent and you gain 3 life.",
                "When Creeping Chill is put into your graveyard from your library, you may exile it. If you do, Creeping Chill deals 3 damage to each opponent and you gain 3 life.",
            ],
            |d, _| {
                spell(d, vec![], vec![damage(3, Recipient::EachOpponent), gain(3)]);
                let n = d.triggers.len();
                let drain = Ability::new(vec![], vec![lane(W5cMod3Effect::ExileFromGraveyardDrain(3))]).optional();
                d.triggers.push(Trigger { when: When::Never, ability: drain });
                d.lp_pb.w5c_mod3.from_library_trigger = Some(n as u8);
            },
        ),
        "Gonti's Machinations" => s(
            &[
                "Whenever you lose life for the first time each turn, you get {E}.",
                "Pay {E}{E}, Sacrifice this enchantment: Each opponent loses 3 life. You gain life equal to the life lost this way.",
            ],
            |d, _| {
                let n = d.triggers.len();
                d.triggers.push(Trigger { when: When::Never, ability: Ability::new(vec![], vec![Effect::Energy(1)]) });
                d.lp_pb.w5c_mod3.first_life_loss_trigger = Some(n as u8);
                // As Kokusho's drain; "Pay {E}{E}" as Demon of Dark Schemes' cost.
                let gain = bolt_core::MpPaEffect::GainLifeLostByEachOpponent(3);
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 3 }, Effect::LaneMpPa(gain)];
                let n = activated(d, "", false, vec![], drain);
                d.activated[n].lppa_energy = 2;
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Enhanced Surveillance" => s(
            &[
                "You may look at an additional two cards each time you surveil.",
                "Exile this enchantment: Shuffle your graveyard into your library.",
            ],
            |d, _| {
                // Surveil N looking at N + 2 is surveil N + 2: any number go to the graveyard.
                d.lp_pb.w5c_mod3.surveil_plus_two = true;
                let n = activated(d, "", false, vec![], vec![lane(W5cMod3Effect::ShuffleYourGraveyardIntoLibrary)]);
                d.activated[n].exile_self = true;
            },
        ),
        "Cosi's Trickster" => s(
            &["Whenever an opponent shuffles their library, you may put a +1/+1 counter on this creature."],
            |d, _| {
                let n = d.triggers.len();
                let grow = Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]).optional();
                d.triggers.push(Trigger { when: When::Never, ability: grow });
                d.lp_pb.w5c_mod3.opponent_shuffles_trigger = Some(n as u8);
            },
        ),
        _ => None,
    }
}

pub const W5_MOD3_SCRIPTED: &[&str] = &[
    "Damping Sphere",
    "Soul Spike",
    "Nourishing Shoal",
    "Skullcrack",
    "Liliana, the Last Hope",
    "Break the Ice",
    "Hurkyl's Recall",
    "Molten Rain",
    "Fanged Flames",
    "Whispers of Emrakul",
    "Lantern of Insight",
    "Path of Peril",
    "Cantankerous Keepers",
    "Hall of Storm Giants",
    "Shape Anew",
    "Captain James T. Kirk",
    "Artist's Talent",
    "Lunarch Veteran // Luminous Phantom",
    "Tunnel Ignus",
    "Creeping Chill",
    "Gonti's Machinations",
    "Enhanced Surveillance",
    "Cosi's Trickster",
];
