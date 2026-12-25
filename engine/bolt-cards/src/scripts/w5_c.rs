//! Cards push 5, lane C: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_c.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{G13Hook, LpPdSlot, W4cP910What as P9What, W4cP910When as P9When};

/// Count on resolution, then do it (lane W3cA).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "[scope] gets +power/+toughness for each ...", continuously (as w3_c_a's).
fn per(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, n: N) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(n.scale()));
}

/// Prowess (CR 702.108), as pg_grow_r10_pa's: a trigger.
fn prowess(d: &mut CardDef) {
    on(
        d,
        When::YouCastNoncreature,
        vec![],
        vec![Effect::PumpSelf {
            power: 1,
            toughness: 1,
        }],
    );
}

/// A prepare card's spell half (as w3_s17's).
fn prepare(d: &mut CardDef, enters: bool, name: &str, cost: &str, instant: bool, spell: Ability) {
    d.prepare.card = true;
    d.prepare.enters_prepared = enters;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant,
        spell,
    });
}

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Deathtouch is a keyword line. Enroot as Konstrari Improviser's Soul Tether.
        "Carnivorous Cultivator // Enroot" => s(
            &[
                "This creature enters prepared.",
                "Whenever this creature deals combat damage to a player, return target land card from your graveyard to your hand.",
            ],
            |d, _| {
                let enroot = Ability::new(vec![], vec![search(SearchFor::Land, SearchTo::Graveyard)]);
                prepare(d, true, "Enroot", "{G}", false, enroot);
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::DealsCombatDamageToPlayer, vec![land], vec![Effect::Bounce(0)]);
            },
        ),
        // Affinity as Gearseeker Serpent's; the draw as Doctor Octopus's; the pump as Emissary Escort's.
        "Krang, Master Mind" => s(
            &[
                "Affinity for artifacts",
                "When Krang enters, if you have fewer than four cards in hand, draw cards equal to the difference.",
                "Krang gets +1/+0 for each other artifact you control.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                on(d, When::Enters, vec![], vec![Effect::DrawUpToHandSize(4)]);
                per(d, Scope::This, 1, 0, N::Permanents(W::You, What::ARTIFACT.other()));
            },
        ),
        // Improvise as Organic Extinction's.
        "Metallic Rebuke" => s(&["Improvise", "Counter target spell unless its controller pays {3}."], |d, _| {
            d.mana_ext.improvise = true;
            spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 3, 3)]);
        }),
        // The -7 as Riverchurn Monument's "any number of target players".
        "Jace, Memory Adept" => s(
            &[
                "+1: Draw a card. Target player mills a card.",
                "0: Target player mills ten cards.",
                "\u{2212}7: Any number of target players each draw twenty cards.",
            ],
            |d, _| {
                let mill = |n| Effect::Mill { who: Who::TargetPlayer(0), n };
                loyalty(d, 1, Ability::new(vec![Filter::PLAYER], vec![draw(1), mill(1)]));
                loyalty(d, 0, Ability::new(vec![Filter::PLAYER], vec![mill(10)]));
                let twenty = per_slot(Filter::PLAYER, |k| Effect::Draw { who: Who::TargetPlayer(k), n: 20 });
                let mut ult = Ability::new(per_player(Filter::PLAYER, LpPdSlot::EachUpTo), twenty);
                ult.min_targets = Some(0);
                loyalty(d, -7, ult);
            },
        ),
        // As Hidden Cataract (w3_l11).
        "Hidden Courtyard" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W}.",
                "{4}{W}, {T}, Sacrifice this land: Discover 4. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                let n = activated(d, "{4}{W}", true, vec![], vec![Effect::Discover(4)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Germinate Recruits" => s(
            &["Create X 2/2 colorless Wizard Soldier creature tokens named Cadet, where X is the amount of life you gained this turn."],
            |d, t| {
                let cadets = run(N::LifeGained(W::You), Do::Tokens { who: W::You, def: t.grown("cadet") });
                spell(d, vec![], vec![cadets]);
            },
        ),
        // As Bloodbond March's trigger (game/grow13.rs); the grown Mutagen token.
        "Mona Lisa, Ever Adaptable" => s(
            &["Whenever a player casts a creature spell, you create a Mutagen token."],
            |d, t| {
                let n = d.triggers.len();
                let mutagen = Effect::CreateToken { who: Who::You, def: t.grown("mutagen"), n: 1 };
                d.triggers.push(Trigger { when: When::Never, ability: Ability::new(vec![], vec![mutagen]) });
                d.lp_pb.g13_hook = Some((G13Hook::PlayerCastsCreature, n));
            },
        ),
        // The attacks-alone trigger as w4_c_p910's.
        "Peggy Carter, Secret Agent" => s(
            &["Whenever a creature you control attacks alone, it gains indestructible until end of turn."],
            |d, _| {
                let alone = When::W4cP910(P9When::AttacksAlone { what: P9What::Any, or_this: false });
                let it = Filter { triggering: true, ..CREATURE };
                on(d, alone, vec![it], vec![Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]);
            },
        ),
        "Flame Rift" => s(&["Flame Rift deals 4 damage to each player."], |d, _| {
            spell(d, vec![], vec![damage(4, Recipient::EachPlayer)]);
        }),
        "Ancestral Reminiscence" => s(&["Draw three cards, then discard a card."], |d, _| {
            spell(d, vec![], vec![draw(3), discard(1)]);
        }),
        // As Tinder Wall's mana ability.
        "Reckless Barbarian" => s(&["Sacrifice this creature: Add {R}{R}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Red]));
            d.mana_amount = 2;
            d.sac_for_mana = true;
            d.mana_ext.sac_mana_no_tap = true;
        }),
        // As Noggle Robber.
        "Patron of the Arts" => s(&["When this creature enters or dies, create a Treasure token."], |d, t| {
            let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
            on(d, When::Enters, vec![], vec![treasure]);
            on(d, When::Dies, vec![], vec![treasure]);
        }),
        // As Aether Adept.
        "Man-o'-War" => s(&["When this creature enters, return target creature to its owner's hand."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![Effect::Bounce(0)]);
        }),
        // As Sabotender.
        "Tunneling Geopede" => s(
            &["Landfall \u{2014} Whenever a land you control enters, this creature deals 1 damage to each opponent."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![damage(1, Recipient::EachOpponent)]),
        ),
        "Auriok Salvagers" => s(
            &["{1}{W}: Return target artifact card with mana value 1 or less from your graveyard to your hand."],
            |d, _| {
                let card = Filter { artifact_cards: true, max_mana_value: Some(1), ..graveyard_cards(false, Controller::You) };
                activated(d, "{1}{W}", false, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        // A Saga creature as Summon: Bahamut; II as Aftermath Analyst's (pg_c).
        "Summon: Titan" => s(
            &[
                "I \u{2014} Mill five cards.",
                "II \u{2014} Return all land cards from your graveyard to the battlefield tapped.",
                "III \u{2014} Until end of turn, another target creature you control gains trample and gets +X/+X, where X is the number of lands you control.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![], vec![Effect::Mill { who: Who::You, n: 5 }]));
                chapter(d, 2, Ability::new(vec![], vec![Effect::ReturnLandsFromGraveyardTapped]));
                let another = Filter { other: true, ..YOUR_CREATURE };
                let grow = vec![
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                    run(N::Permanents(W::You, What::LAND), Do::Pump { on: On::Slot(0), power: 1, toughness: 1 }),
                ];
                chapter(d, 3, Ability::new(vec![another], grow));
            },
        ),
        // As Curiosity.
        "Keen Sense" => s(
            &["Enchant creature", "Whenever enchanted creature deals damage to an opponent, you may draw a card."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                may(d, When::EnchantedDealsDamageToOpponent, vec![], vec![draw(1)]);
            },
        ),
        // One ability per mode, each with the whole cost, as Cankerbloom's (pg_t7).
        "Insidious Fungus" => s(
            &[
                "{2}, Sacrifice this creature: Choose one \u{2014}",
                "\u{2022} Destroy target artifact.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Draw a card. Then you may put a land card from your hand onto the battlefield tapped.",
            ],
            |d, _| {
                for (targets, effects) in [
                    (vec![ARTIFACT], vec![Effect::Destroy(0)]),
                    (vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                    (vec![], vec![draw(1), Effect::MayPutLandFromHandTapped]),
                ] {
                    let n = activated(d, "{2}", false, targets, effects);
                    d.activated[n].sacrifice_self = true;
                }
            },
        ),
        "Phylath, World Sculptor" => s(
            &[
                "When Phylath enters, create a 0/1 green Plant creature token for each basic land you control.",
                "Landfall \u{2014} Whenever a land you control enters, put four +1/+1 counters on target Plant you control.",
            ],
            |d, t| {
                let basics = N::Permanents(W::You, What { basic: true, ..What::LAND });
                on(d, When::Enters, vec![], vec![run(basics, Do::Tokens { who: W::You, def: t.plant })]);
                let plant = Filter { subtype: Some("Plant"), ..YOUR_CREATURE };
                on(d, When::LandYouControlEnters, vec![plant], vec![Effect::Counters { slot: 0, n: 4 }]);
            },
        ),
        // Prototype as Skitterbeam Battalion's; the choice of keyword is the trigger's mode.
        "Steel Seraph" => s(
            &[
                "Prototype {1}{W}{W} \u{2014} 3/3",
                "At the beginning of combat on your turn, target creature you control gains your choice of flying, vigilance, or lifelink until end of turn.",
            ],
            |d, _| {
                let cost = ManaCost::parse("{1}{W}{W}").expect("cost");
                d.mana_ext.prototype = Some((cost, 3, 3, [true, false, false, false, false]));
                let gain = |k| Ability::new(vec![YOUR_CREATURE], vec![Effect::Grant { slot: 0, keywords: k }]);
                let modes = vec![gain(Keywords::FLYING), gain(Keywords::VIGILANCE), gain(Keywords::LIFELINK)];
                on_modal(d, When::BeginCombatYourTurn, None, modes);
            },
        ),
        // The transform as Jennifer Walters's; prowess as Stormcatch Mentor's (a trigger, not a keyword).
        "Monica Rambeau // Photon, Living Light" => s(
            &[
                "Flying, prowess",
                "{2}{R}{W}{W}: Transform Monica Rambeau. Activate only as a sorcery.",
                "Back: Flying, hexproof, prowess",
                "Back: Whenever you cast a noncreature spell, put a +1/+1 counter on each other creature you control.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                prowess(d);
                let n = activated(d, "{2}{R}{W}{W}", false, vec![], vec![Effect::TransformSelf]);
                d.activated[n].sorcery = true;
                let b = d.back.as_mut().expect("Photon, Living Light");
                b.keywords = b.keywords.with(Keywords::FLYING).with(Keywords::HEXPROOF);
                prowess(b);
                let others = run(N::Fixed(1), Do::Counters(On::Each(W::You, What::CREATURE.other())));
                on(b, When::YouCastNoncreature, vec![], vec![others]);
            },
        ),
        _ => None,
    }
}

pub const W5_C_SCRIPTED: &[&str] = &[
    "Carnivorous Cultivator // Enroot",
    "Krang, Master Mind",
    "Metallic Rebuke",
    "Jace, Memory Adept",
    "Hidden Courtyard",
    "Germinate Recruits",
    "Mona Lisa, Ever Adaptable",
    "Peggy Carter, Secret Agent",
    "Flame Rift",
    "Ancestral Reminiscence",
    "Reckless Barbarian",
    "Patron of the Arts",
    "Man-o'-War",
    "Tunneling Geopede",
    "Auriok Salvagers",
    "Summon: Titan",
    "Keen Sense",
    "Insidious Fungus",
    "Phylath, World Sculptor",
    "Steel Seraph",
    "Monica Rambeau // Photon, Living Light",
];
