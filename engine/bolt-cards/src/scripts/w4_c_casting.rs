//! Push 4, core lane casting: spells and abilities at another time (flash permissions, instant-speed
//! equip, the end of combat step), extra loyalty activations, a card-returning emblem, and spells
//! that exile themselves with time counters. Engine pieces: bolt-core's game/w4c_casting.rs.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_casting.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    W4cCastingEffect, W4cCastingFlash, W4cCastingIf, W4cCastingLoss, W4cCastingSpells, W4cCastingWhile,
};

const fn lane(e: W4cCastingEffect) -> Effect {
    Effect::LaneW4cCasting(e)
}

/// "You may cast [spells] as though they had flash."
fn flash_for(d: &mut CardDef, spells: W4cCastingSpells) {
    d.mana_ext.w4c_casting.flash.push(W4cCastingFlash::yours(spells));
}

/// The same, only while `while_` holds.
fn flash_while(d: &mut CardDef, spells: W4cCastingSpells, while_: W4cCastingWhile) {
    d.mana_ext.w4c_casting.flash.push(W4cCastingFlash {
        while_,
        ..W4cCastingFlash::yours(spells)
    });
}

/// "Any player may cast [spells] as though they had flash."
fn flash_for_anyone(d: &mut CardDef, spells: W4cCastingSpells) {
    d.mana_ext.w4c_casting.flash.push(W4cCastingFlash {
        any_player: true,
        ..W4cCastingFlash::yours(spells)
    });
}

/// "Suspend N—{cost}" (CR 702.62), as Rift Sower's; a sorcery's only when it could be cast.
fn suspend(d: &mut CardDef, n: u8, cost: &str, sorcery: bool) {
    let i = activated(d, cost, false, vec![], vec![Effect::SuspendSource(n)]);
    d.activated[i].plot = true;
    d.activated[i].sorcery = sorcery;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- flash ----
        "Raff Capashen, Ship's Mage" => s(&["You may cast historic spells as though they had flash."], |d, _| {
            flash_for(d, W4cCastingSpells::Historic)
        }),
        "Quick Sliver" => s(&["Any player may cast Sliver spells as though they had flash."], |d, _| {
            flash_for_anyone(d, W4cCastingSpells::Subtype("Sliver"))
        }),
        "Shimmer Myr" => s(&["You may cast artifact spells as though they had flash."], |d, _| {
            flash_for(d, W4cCastingSpells::Artifact)
        }),
        "Rattlechains" => s(
            &[
                "When this creature enters, target Spirit gains hexproof until end of turn.",
                "You may cast Spirit spells as though they had flash.",
            ],
            |d, _| {
                let spirit = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    subtype: Some("Spirit"),
                    ..Filter::ANY
                };
                on(d, When::Enters, vec![spirit], vec![Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF }]);
                flash_for(d, W4cCastingSpells::Subtype("Spirit"));
            },
        ),
        // The shield counter: lane K's (game/w3c_k.rs), as Protection Magic's.
        "Singer of Swift Rivers" => s(
            &[
                "When this creature enters, put a shield counter on another target creature you control.",
                "You may cast Merfolk spells as though they had flash.",
            ],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                let shield = Effect::LaneW3cK(bolt_core::effect::W3cKEffect::ShieldCounterOnSlot(0));
                on(d, When::Enters, vec![other], vec![shield]);
                flash_for(d, W4cCastingSpells::Subtype("Merfolk"));
            },
        ),
        "Breath of the Sleepless" => s(
            &[
                "You may cast Spirit spells as though they had flash.",
                "Whenever you cast a creature spell during an opponent's turn, tap up to one target creature.",
            ],
            |d, _| {
                flash_for(d, W4cCastingSpells::Subtype("Spirit"));
                let mut ability = up_to(vec![CREATURE], vec![Effect::Tap(0)]);
                ability.condition = Some(Condition::NotYourTurn);
                d.triggers.push(Trigger { when: When::YouCastCreature, ability });
            },
        ),
        // Hexproof as Dragonlord Ojutai's.
        "Illusion Spinners" => s(
            &[
                "You may cast this spell as though it had flash if you control a Faerie.",
                "This creature has hexproof as long as it's untapped.",
            ],
            |d, _| {
                d.mana_ext.w4c_casting.own_flash_if_you_control = Some("Faerie");
                d.lp_pd.hexproof_while_untapped = true;
            },
        ),
        "Quicksilver, Speedster" => s(
            &["As long as Quicksilver is tapped, you may cast spells as though they had flash."],
            |d, _| flash_while(d, W4cCastingSpells::Any, W4cCastingWhile::SourceTapped),
        ),
        "Captain Mar-Vell, Space-Born" => s(
            &["Cosmic Awareness — As long as an opponent has cast a spell this turn, you may cast spells as though they had flash."],
            |d, _| flash_while(d, W4cCastingSpells::Any, W4cCastingWhile::OpponentCastThisTurn),
        ),
        "Kianne, Corrupted Memory" => s(
            &[
                "As long as Kianne's power is even, you may cast noncreature spells as though they had flash.",
                "As long as Kianne's power is odd, you may cast creature spells as though they had flash.",
                "Whenever you draw a card, put a +1/+1 counter on Kianne.",
            ],
            |d, _| {
                flash_while(d, W4cCastingSpells::Noncreature, W4cCastingWhile::PowerEven);
                flash_while(d, W4cCastingSpells::Creature, W4cCastingWhile::PowerOdd);
                on(d, When::YouDraw, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Final-Word Phantom" => s(
            &["During each opponent's end step, you may cast spells as though they had flash."],
            |d, _| flash_while(d, W4cCastingSpells::Any, W4cCastingWhile::OpponentsEndStep),
        ),
        "Tidal Barracuda" => s(
            &[
                "Any player may cast spells as though they had flash.",
                "Your opponents can't cast spells during your turn.",
            ],
            |d, _| {
                flash_for_anyone(d, W4cCastingSpells::Any);
                d.opponents_cant_cast_your_turn = true;
            },
        ),

        // ---- equip and activate at another time ----
        "Leonin Shikari" => s(
            &["You may activate equip abilities any time you could cast an instant."],
            |d, _| d.mana_ext.w4c_casting.equip_any_time = true,
        ),
        "Desert" => s(
            &[
                "{T}: Add {C}.",
                "{T}: This land deals 1 damage to target attacking creature. Activate only during the end of combat step.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let attacker = Filter { w4casting_attacking: true, ..CREATURE };
                let n = activated(d, "", true, vec![attacker], vec![damage(1, Recipient::Target(0))]);
                d.mana_ext.w4c_casting.end_of_combat_ability = Some(n);
            },
        ),

        // ---- planeswalkers ----
        "Daretti, Scrap Savant" => s(
            &[
                "+2: Discard up to two cards, then draw that many cards.",
                "−2: Sacrifice an artifact. If you do, return target artifact card from your graveyard to the battlefield.",
                "−10: You get an emblem with \"Whenever an artifact is put into your graveyard from the battlefield, return that card to the battlefield at the beginning of the next end step.\"",
                "Daretti, Scrap Savant can be your commander.",
            ],
            |d, _| {
                loyalty(d, 2, Ability::new(vec![], vec![Effect::DiscardUpToThenDrawThatMany(2)]));
                let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                let swap = vec![lane(W4cCastingEffect::SacrificeArtifactIfYouDo), Effect::Reanimate(0)];
                loyalty(d, -2, Ability::new(vec![card], swap));
                // The emblem's trigger, then the delayed trigger it sets up.
                let trigger = d.triggers.len();
                on(d, When::Never, vec![], vec![lane(W4cCastingEffect::ReturnThatCardNextEndStep)]);
                on(d, When::Never, vec![], vec![lane(W4cCastingEffect::ReturnThatCardNow)]);
                d.mana_ext.w4c_casting.end_step_return = Some(trigger + 1);
                let emblem = Effect::Emblem(EmblemKind::W4cCastingYourArtifactDied { trigger });
                loyalty(d, -10, Ability::new(vec![], vec![emblem]));
                // "Can be your commander" (CR 903.3d) is deck construction: nothing in play.
            },
        ),
        "The Chain Veil" => s(
            &[
                "At the beginning of your end step, if you didn't activate a loyalty ability of a planeswalker this turn, you lose 2 life.",
                "{4}, {T}: For each planeswalker you control, you may activate one of its loyalty abilities once this turn as though none of its loyalty abilities have been activated this turn.",
            ],
            |d, _| {
                d.mana_ext.w4c_casting.asks_loyalty = true;
                conditional(
                    d,
                    When::EndStep { your_turn_only: true },
                    Condition::W4cCasting(W4cCastingIf::NoLoyaltyAbilityThisTurn),
                    vec![],
                    vec![Effect::LoseLife { who: Who::You, n: 2 }],
                );
                activated(d, "{4}", true, vec![], vec![lane(W4cCastingEffect::MoreLoyaltyThisTurn)]);
            },
        ),

        // ---- time counters ----
        "Inspiring Refrain" => s(
            &["Draw two cards. Exile Inspiring Refrain with three time counters on it.", "Suspend 3—{2}{U}"],
            |d, _| {
                spell(d, vec![], vec![draw(2), lane(W4cCastingEffect::ExileThisSpellWithTimeCounters(3))]);
                suspend(d, 3, "{2}{U}", true);
            },
        ),
        "Suspended Sentence" => s(
            &[
                "Destroy target creature an opponent controls. That player loses 3 life. Exile Suspended Sentence with three time counters on it.",
                "Suspend 3—{1}{B}",
            ],
            |d, _| {
                let life = W4cCastingLoss::Fixed(3);
                let hit = lane(W4cCastingEffect::DestroyThenItsControllerLoses { slot: 0, life });
                spell(d, vec![OPP_CREATURE], vec![hit, lane(W4cCastingEffect::ExileThisSpellWithTimeCounters(3))]);
                suspend(d, 3, "{1}{B}", false); // an instant
            },
        ),
        "Phthisis" => s(
            &[
                "Destroy target creature. Its controller loses life equal to its power plus its toughness.",
                "Suspend 5—{1}{B}",
            ],
            |d, _| {
                let life = W4cCastingLoss::ItsPowerPlusToughness;
                let hit = lane(W4cCastingEffect::DestroyThenItsControllerLoses { slot: 0, life });
                spell(d, vec![CREATURE], vec![hit]);
                suspend(d, 5, "{1}{B}", true);
            },
        ),
        "Doom's Time Platform" => s(
            &["Whenever you attack, exile target nonland card from your graveyard with two time counters on it. If it doesn't have suspend, it gains suspend."],
            |d, _| {
                let card = Filter { nonland_cards: true, ..graveyard_cards(false, Controller::You) };
                let exile = lane(W4cCastingEffect::ExileSlotWithTimeCounters { slot: 0, n: 2 });
                on(d, When::YouAttack, vec![card], vec![exile]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_CASTING_SCRIPTED: &[&str] = &[
    "Raff Capashen, Ship's Mage",
    "Quick Sliver",
    "Shimmer Myr",
    "Rattlechains",
    "Singer of Swift Rivers",
    "Breath of the Sleepless",
    "Illusion Spinners",
    "Quicksilver, Speedster",
    "Captain Mar-Vell, Space-Born",
    "Kianne, Corrupted Memory",
    "Final-Word Phantom",
    "Tidal Barracuda",
    "Leonin Shikari",
    "Desert",
    "Daretti, Scrap Savant",
    "The Chain Veil",
    "Inspiring Refrain",
    "Suspended Sentence",
    "Phthisis",
    "Doom's Time Platform",
];
