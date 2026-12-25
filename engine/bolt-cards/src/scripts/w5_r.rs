//! Cards push 5, lane R (re-sweep): parked cards that existing engine pieces already cover, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_r.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cAEffect, W3cAOn, W3cAWhat, W3cAWho};
use bolt_core::W4cMassAct as Act;
use bolt_core::W4cMassCmp::AtMost;
use bolt_core::W4cMassEffect as Mass;
use bolt_core::W4cMassKind::{Artifact, Color as OfColor, Commander, Creature, Planeswalker};
use bolt_core::W4cMassNum::XPlus;
use bolt_core::W4cMassTest::{ManaValue, NoneOf, NotSource, OneOf};
use bolt_core::W4cMassWho::{Everyone, You};
use bolt_core::{LpPaEffect, W4cMassTest, W4cMassWho};
use bolt_core::{W3cECards, W3cEOnce, W3cEWay};
use bolt_core::{W4cP3Effect, W4cP3From, W4cP3Pick, W4cP3Then, W4cP3What, W4cP3Who};

/// `acts` on every permanent of `who` that passes `tests` (as w4_c_mass's `all`).
fn all(who: W4cMassWho, tests: &'static [W4cMassTest], acts: &'static [Act]) -> Effect {
    Effect::LaneW4cMass(Mass::All { who, tests, acts })
}

fn prepared() -> Effect {
    Effect::LaneLpPa(LpPaEffect::BecomePrepared)
}

/// A prepare card's spell half (game/prepare.rs), as Studious First-Year's.
fn prepare(d: &mut CardDef, enters_prepared: bool, name: &str, cost: &str, spell: Ability) {
    d.prepare.card = true;
    d.prepare.enters_prepared = enters_prepared;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant: false,
        spell,
    });
}

/// Kirol, History Buff (two pool rows): Pack a Punch.
fn kirol(d: &mut CardDef, _t: &Tokens) {
    let punch = vec![
        Effect::Mill { who: Who::You, n: 1 },
        Effect::Counters { slot: 0, n: 2 },
        Effect::Grant {
            slot: 0,
            keywords: Keywords::TRAMPLE,
        },
    ];
    prepare(
        d,
        false,
        "Pack a Punch",
        "{1}{R}{W}",
        Ability::new(vec![CREATURE], punch),
    );
    on(d, When::CardsLeaveYourGraveyard, vec![], vec![prepared()]);
}

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// Amass Orcs `n`.
fn orcs(t: &Tokens, n: u8) -> Effect {
    Effect::Amass {
        subtype: "Orc",
        n,
        def: t.orc_army,
    }
}

/// Amass Goblins `n` (the Goblin Army grown by lane T, built like the Orc Army).
fn goblins(t: &Tokens, n: u8) -> Effect {
    Effect::Amass {
        subtype: "Goblin",
        n,
        def: t.grown("goblin_army"),
    }
}

fn small(e: bolt_core::W4cSmallEffect) -> Effect {
    Effect::LaneW4cSmall(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As w4_c_mass's sweeps; the creatures are fixed as it resolves (CR 611.2c).
        "Festergloom" => s(&["Nonblack creatures get -1/-1 until end of turn."], |d, _| {
            let shrink = all(Everyone, &[OneOf(&[Creature]), NoneOf(&[OfColor(2)])], &[Act::Pump(-1, -1)]);
            spell(d, vec![], vec![shrink]);
        }),
        "Slash the Ranks" => s(&["Destroy all creatures and planeswalkers except for commanders."], |d, _| {
            let wipe = all(Everyone, &[OneOf(&[Creature, Planeswalker]), NoneOf(&[Commander])], &[Act::Destroy]);
            spell(d, vec![], vec![wipe]);
        }),
        "Copperhorn Scout" => s(&["Whenever this creature attacks, untap each other creature you control."], |d, _| {
            on(d, When::Attacks, vec![], vec![all(You, &[OneOf(&[Creature]), NotSource], &[Act::Untap])]);
        }),
        // X life as Toxic Deluge's (X capped at 30, as its cast modes are); X read as w4_c_mass's XPlus.
        "Vicious Rivalry" => s(
            &[
                "As an additional cost to cast this spell, pay X life.",
                "Destroy all artifacts and creatures with mana value X or less.",
            ],
            |d, _| {
                d.mana_ext.pay_x_life = true;
                let tests = &[OneOf(&[Artifact, Creature]), ManaValue(AtMost, XPlus(0))];
                spell(d, vec![], vec![all(Everyone, tests, &[Act::Destroy])]);
            },
        ),
        // Surveil order: w3c_k's ScryOrder once two or more are kept.
        "Notion Rain" => s(&["Surveil 2, then draw two cards. Notion Rain deals 2 damage to you."], |d, _| {
            spell(d, vec![], vec![Effect::Surveil { n: 2 }, draw(2), damage(2, Recipient::You)]);
        }),
        "Valkyrie Aerial Unit" => s(&["Affinity for artifacts", "When this creature enters, surveil 2."], |d, _| {
            d.reduction = Some(Reduction::PerArtifactYouControl);
            on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
        }),
        // "Sacrifice three Treasures" as Peregrin Took's; w3c_p asks for the other two.
        "Ruthless Knave" => s(
            &["{2}{B}, Sacrifice a creature: Create two Treasure tokens.", "Sacrifice three Treasures: Draw a card."],
            |d, t| {
                let treasures = Effect::CreateToken { who: Who::You, def: t.treasure, n: 2 };
                let n = activated(d, "{2}{B}", false, vec![], vec![treasures]);
                d.activated[n].sacrifice_creature = true;
                let n = activated(d, "", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_subtype = Some("Treasure");
                d.activated[n].sacrifice_subtype_count = 3;
            },
        ),
        // Prepare halves: w3c_k reads the spell half's own types (cast triggers, prowess, "cast an
        // instant or sorcery spell this turn").
        "Pompous Battlemage // Improvised Act" => s(&["Prowess", "This creature enters prepared."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            prepare(d, true, "Improvised Act", "{R}", Ability::new(vec![], vec![Effect::MayDiscardToDraw]));
        }),
        "Abigale, Poet Laureate // Heroic Stanza" => s(
            &["Whenever you cast a creature spell, Abigale becomes prepared."],
            |d, _| {
                let counter = Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                prepare(d, false, "Heroic Stanza", "{1}{W/B}", counter);
                on(d, When::YouCastCreature, vec![], vec![prepared()]);
            },
        ),
        "Kirol, History Buff" | "Kirol, History Buff // Pack a Punch" => {
            s(&["Whenever one or more cards leave your graveyard, Kirol becomes prepared."], kirol)
        }
        // Striking Palette's delayed copy as Ether's.
        "Pigment Wrangler // Striking Palette" => s(&["This creature enters prepared."], |d, _| {
            on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
            let palette = Ability::new(vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(0)]);
            prepare(d, true, "Striking Palette", "{R}", palette);
        }),
        // The Treasure ability as Potioner's Trove's gain.
        "Sanar, Unfinished Genius // Wild Idea" => s(
            &[
                "Sanar enters prepared.",
                "{T}: Create a Treasure token. Activate only if you've cast an instant or sorcery spell this turn.",
            ],
            |d, t| {
                let idea = Ability::new(vec![], vec![search(SearchFor::InstantOrSorcery, SearchTo::Hand)]);
                prepare(d, true, "Wild Idea", "{3}{U}{R}", idea);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                let n = activated(d, "", true, vec![], vec![treasure]);
                d.activated[n].min_instants_sorceries_this_turn = 1;
            },
        ),
        // Amass: w3c_p asks which Army gets the counters (Decision::W3cPAmassArmy) when there are two.
        "Mordor Muster" => s(&["You draw a card and you lose 1 life.", "Amass Orcs 1."], |d, t| {
            spell(d, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }, orcs(t, 1)]);
        }),
        "Saruman the White" => s(&["Ward {2}", "Whenever you cast your second spell each turn, amass Orcs 2."], |d, t| {
            d.ward = ManaCost::parse("{2}");
            on(d, When::YouCastSecondSpell, vec![], vec![orcs(t, 2)]);
        }),
        // The discard as Render Speechless's.
        "The Torment of Gollum" => s(
            &[
                "Target opponent reveals their hand. You choose a nonland card from it. That player discards that card.",
                "Amass Orcs 2.",
            ],
            |d, t| spell(d, vec![OPPONENT], vec![Effect::ChooseDiscard { slot: 0 }, orcs(t, 2)]),
        ),
        "Saruman's Trickery" => s(&["Counter target spell.", "Amass Orcs 1."], |d, t| {
            spell(d, vec![SPELL], vec![Effect::Counter(0), orcs(t, 1)]);
        }),
        // The token anthem as Somberwald Beastmaster's.
        "Gothmog, Morgul Lieutenant" => s(
            &["When Gothmog enters, amass Orcs 1.", "Creature tokens you control have deathtouch."],
            |d, t| {
                on(d, When::Enters, vec![], vec![orcs(t, 1)]);
                static_on(d, Scope::YourCreatureTokens, false, Keywords::DEATHTOUCH);
            },
        ),
        "Warg Rider" => s(
            &[
                "Other Orcs and Goblins you control have menace.",
                "At the beginning of combat on your turn, amass Orcs 2.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourSubtype("Orc"), false, Keywords::MENACE);
                static_on(d, Scope::OtherYourSubtype("Goblin"), false, Keywords::MENACE);
                on(d, When::BeginCombatYourTurn, vec![], vec![orcs(t, 2)]);
            },
        ),
        // Ruthless Winnower's upkeep sacrifice (w4c_p3) and Pyrohemia's end-step check.
        "Call to the Grave" => s(
            &[
                "At the beginning of each player's upkeep, that player sacrifices a non-Zombie creature of their choice.",
                "At the beginning of the end step, if no creatures are on the battlefield, sacrifice this enchantment.",
            ],
            |d, _| {
                let sacrifice = Effect::LaneW4cP3(W4cP3Effect::Pick(W4cP3Pick {
                    who: W4cP3Who::Active,
                    by_you: false,
                    from: W4cP3From::Controls(W4cP3What::CreatureNot("Zombie")),
                    may: false,
                    distinct: false,
                    then: W4cP3Then::Sacrifice,
                }));
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![sacrifice]);
                let end = When::EndStep { your_turn_only: false };
                conditional(d, end, Condition::NoCreaturesOnBattlefield, vec![], vec![Effect::SacrificeSource]);
            },
        ),
        // As Banon's "once during each of your turns" way (w3c_e).
        "Danitha, New Benalia's Light" => s(
            &["Once during each of your turns, you may cast an Aura or Equipment spell from your graveyard."],
            |d, _| {
                let cards = W3cECards::SubtypesAny(&["Aura", "Equipment"]);
                d.zones.w3c_e.ways = vec![W3cEWay { cards, once: W3cEOnce::EachYourTurn, ..W3cEWay::NONE }];
            },
        ),
        // Surveil 2+: w3c_k asks the kept cards' order (Decision::ScryOrder).
        "A.I.M. Synthoids" | "Wreckage Wickerfolk" => s(&["When this creature enters, surveil 2."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
        }),
        "Textbook Tabulator" => s(&["Increment", "When this creature enters, surveil 2."], |d, _| {
            on(d, When::YouCast, vec![], vec![Effect::IncrementSelf]);
            on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
        }),
        // Warp as Weftstalker Ardent's.
        "Starbreach Whale" => s(&["When this creature enters, surveil 2.", "Warp {1}{U}"], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
            d.warp = ManaCost::parse("{1}{U}");
        }),
        "Unwelcome Sprite" => s(&["Whenever you cast a spell during an opponent's turn, surveil 2."], |d, _| {
            on(d, When::YouCastOnOpponentsTurn, vec![], vec![Effect::Surveil { n: 2 }]);
        }),
        "Rogue Artificial Intelligence" => s(
            &["When this creature enters, choose one —", "• You gain 3 life.", "• Surveil 2.", "Basic landcycling {2}"],
            |d, _| {
                let gain = Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                on_modal(d, When::Enters, None, vec![gain, Ability::new(vec![], vec![Effect::Surveil { n: 2 }])]);
                let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // The first mode as Distortion Strike's.
        "Lore, Positronic Provocateur" => s(
            &[
                "When Lore enters, choose one —",
                "• Target creature gets +1/+0 until end of turn and can't be blocked this turn.",
                "• Surveil 2.",
            ],
            |d, _| {
                let sneak = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE },
                ];
                let surveil = Ability::new(vec![], vec![Effect::Surveil { n: 2 }]);
                on_modal(d, When::Enters, None, vec![Ability::new(vec![CREATURE], sneak), surveil]);
            },
        ),
        // The token as Artistic Process's.
        "Muse's Encouragement" => s(
            &["Create a 3/3 blue and red Elemental creature token with flying.", "Surveil 2."],
            |d, t| {
                let elemental = Effect::CreateToken { who: Who::You, def: t.grown("elemental_3_3_blue_red_flying"), n: 1 };
                spell(d, vec![], vec![elemental, Effect::Surveil { n: 2 }]);
            },
        ),
        "Grim Bauble" => s(
            &[
                "When this artifact enters, target creature an opponent controls gets -2/-2 until end of turn.",
                "{2}{B}, {T}, Sacrifice this artifact: Surveil 2.",
            ],
            |d, _| {
                let theirs = CREATURE.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![theirs], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }]);
                let n = activated(d, "{2}{B}", true, vec![], vec![Effect::Surveil { n: 2 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // The flicker as the "next end step" return of pg_c's.
        "Test of Priorities" => s(
            &[
                "Choose one —",
                "• Power to Engines — Surveil 2, then draw a card.",
                "• Power to Life Support — Exile target creature you control. Return that card to the battlefield under its owner's control at the beginning of the next end step.",
            ],
            |d, _| {
                let engines = Ability::new(vec![], vec![Effect::Surveil { n: 2 }, draw(1)]);
                let support = Ability::new(vec![YOUR_CREATURE], vec![Effect::Flicker(0)]);
                modes(d, vec![engines, support]);
            },
        ),
        "Emergency Holographic Crew" => s(
            &[
                "When this creature enters, choose one —",
                "• Return target Spacecraft card from your graveyard to your hand.",
                "• Surveil 2.",
            ],
            |d, _| {
                let spacecraft = Filter { subtype: Some("Spacecraft"), ..graveyard_cards(false, Controller::You) };
                let back = Ability::new(vec![spacecraft], vec![Effect::Bounce(0)]);
                on_modal(d, When::Enters, None, vec![back, Ability::new(vec![], vec![Effect::Surveil { n: 2 }])]);
            },
        ),
        // Station as Hearthhull's: the keywords are printed and matter only while it's a creature.
        "Wurmwall Sweeper" => s(&["When this Spacecraft enters, surveil 2.", "Station", "4+ | Flying"], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
            let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
            d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
            d.activated[n].sorcery = true;
            d.activated[n].amount_from_victim_power = true;
            d.station_creature_at = 4;
            d.keywords = d.keywords.with(Keywords::FLYING);
        }),
        "Book of Mazarbul" => s(
            &["I — Amass Orcs 1.", "II — Amass Orcs 2.", "III — Creatures you control get +1/+0 and gain menace until end of turn."],
            |d, t| {
                chapter(d, 1, Ability::new(vec![], vec![orcs(t, 1)]));
                chapter(d, 2, Ability::new(vec![], vec![orcs(t, 2)]));
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 0 };
                let menace = Effect::GrantAll { who: Who::You, keywords: Keywords::MENACE };
                chapter(d, 3, Ability::new(vec![], vec![pump, menace]));
            },
        ),
        "Easterling Vanguard" => s(&["When this creature dies, amass Orcs 1."], |d, t| {
            on(d, When::Dies, vec![], vec![orcs(t, 1)]);
        }),
        // The Zombie Army as Lazotep Reaver's.
        "Angrath, Captain of Chaos" => s(&["Creatures you control have menace.", "\u{2212}2: Amass Zombies 2."], |d, t| {
            static_on(d, Scope::YourCreatures, false, Keywords::MENACE);
            let amass = Effect::Amass { subtype: "Zombie", n: 2, def: t.grown("zombie_army") };
            loyalty(d, -2, Ability::new(vec![], vec![amass]));
        }),
        // A random mode as Umaro's (w3c_g); Thay as Steel Overseer's counters.
        "Cult of Skaro" => s(
            &[
                "Whenever Cult of Skaro attacks, choose one at random —",
                "• Thay — Put a +1/+1 counter on each artifact creature you control.",
                "• Caan — Draw two cards.",
                "• Sec — Create a 3/3 black Dalek artifact creature token with menace.",
                "• Jast — Each opponent loses 4 life.",
            ],
            |d, t| {
                let dalek = Effect::CreateToken { who: Who::You, def: t.grown("dalek_3_3_black_artifact_menace"), n: 1 };
                let modes = vec![
                    Ability::new(vec![], vec![Effect::LaneLpGu(bolt_core::LpGuEffect::CountersOnEachYourArtifactCreature)]),
                    Ability::new(vec![], vec![draw(2)]),
                    Ability::new(vec![], vec![dalek]),
                    Ability::new(vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 4 }]),
                ];
                on_modal(d, When::Attacks, None, modes);
                d.lp_pb.w3c_g.modes = bolt_core::game::w3c_g::W3cGModes::Random;
            },
        ),
        // Backup as w3_c_f's (the backed creature gains the trigger below it); no battles in this pool.
        "Archpriest of Shadows" => s(
            &[
                "Backup 1",
                "Whenever this creature deals combat damage to a player or battle, return target creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                let backup = bolt_core::W3cFEffect::Backup { slot: 0, n: 1, keywords: Keywords::DEATHTOUCH };
                on(d, When::Enters, vec![CREATURE], vec![Effect::LaneW3cF(backup)]);
                let card = graveyard_cards(true, Controller::You);
                on(d, When::DealsCombatDamageToPlayer, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        // "Remove a counter from this creature" as Glen Elendra Guardian's: w3c_p asks the kind when
        // there are several (Decision::W3cPRemoveCounter).
        "Burdened Stoneback" => s(
            &[
                "This creature enters with two -1/-1 counters on it.",
                "{1}{W}, Remove a counter from this creature: Target creature gains indestructible until end of turn. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 2;
                let grant = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                let n = activated(d, "{1}{W}", false, vec![CREATURE], vec![grant]);
                d.activated[n].remove_counters_self = 1;
                d.activated[n].sorcery = true;
            },
        ),
        "Moonlit Lamenter" => s(
            &[
                "This creature enters with a -1/-1 counter on it.",
                "{1}{W}, Remove a counter from this creature: Draw a card. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 1;
                let n = activated(d, "{1}{W}", false, vec![], vec![draw(1)]);
                d.activated[n].remove_counters_self = 1;
                d.activated[n].sorcery = true;
            },
        ),
        "Hovel Hurler" => s(
            &[
                "This creature enters with two -1/-1 counters on it.",
                "{R/W}{R/W}, Remove a counter from this creature: Another target creature you control gets +1/+0 and gains flying until end of turn. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 2;
                let another = Filter { other: true, ..YOUR_CREATURE };
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::FLYING },
                ];
                let n = activated(d, "{R/W}{R/W}", false, vec![another], effects);
                d.activated[n].remove_counters_self = 1;
                d.activated[n].sorcery = true;
            },
        ),
        // As Choreographed Sparks's creature-spell copy (w3c_c), "except it isn't legendary".
        "Double Major" => s(
            &["Copy target creature spell you control, except it isn't legendary if the spell is legendary."],
            |d, _| {
                let creature = Filter { spell_creature: Some(true), controller: Controller::You, ..SPELL };
                let copy = Effect::LaneW3cC(bolt_core::effect::W3cCEffect::CopySpell {
                    of: bolt_core::effect::W3cSpell::Slot(0),
                    n: bolt_core::effect::W3cTimes::N(1),
                    rider: Some(bolt_core::effect::W3cRider(bolt_core::game::w3c_c::w3c_nonlegendary)),
                    gains: None,
                });
                spell(d, vec![creature], vec![copy]);
            },
        ),
        // ---- Part 2: the Goblin Army (lane T's goblin_army); w3c_p asks which Army when there are two ----
        "Bothersome Noisemaker" => s(&["Whenever you cast a noncreature spell, amass Goblins 1."], |d, t| {
            on(d, When::YouCastNoncreature, vec![], vec![goblins(t, 1)]);
        }),
        // The discard as The Torment of Gollum's; four chapters as Summon: Bahamut's.
        "Down, Down to Goblin-town" => s(
            &[
                "I \u{2014} Target opponent reveals their hand. You choose a nonland card from it. That player discards that card.",
                "II \u{2014} Amass Goblins 1.",
                "III, IV \u{2014} Target opponent loses 1 life and you gain 1 life.",
            ],
            |d, t| {
                chapter(d, 1, Ability::new(vec![OPPONENT], vec![Effect::ChooseDiscard { slot: 0 }]));
                chapter(d, 2, Ability::new(vec![], vec![goblins(t, 1)]));
                for n in [3, 4] {
                    let drain = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                    chapter(d, n, Ability::new(vec![OPPONENT], drain));
                }
            },
        ),
        // The leave trigger as Syr Konrad's (each creature card, tokens aren't cards).
        "Along the Crooked Way" => s(
            &[
                "When this enchantment enters, return target creature card from your graveyard to your hand.",
                "Whenever a creature card leaves your graveyard, amass Goblins 1.",
                "{1}{B}: Goblins and Orcs you control gain menace until end of turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                on(d, When::CreatureCardLeavesYourGraveyard, vec![], vec![goblins(t, 1)]);
                let what = W3cAWhat { creature: true, ..W3cAWhat::sub(&["Goblin", "Orc"]) };
                let menace = W3cAEffect::Grant(W3cAOn::Each(W3cAWho::You, what), Keywords::MENACE).effect();
                activated(d, "{1}{B}", false, vec![], vec![menace]);
            },
        ),
        "Tidings of War" => s(
            &[
                "Amass Goblins 1. If this spell was cast from a graveyard, amass Goblins 3 instead.",
                "Flashback {3}{R}",
            ],
            |d, t| {
                let amass = bolt_core::W4cSmallEffect::AmassMoreFromGraveyard {
                    subtype: "Goblin",
                    n: 1,
                    graveyard: 3,
                    def: t.grown("goblin_army"),
                };
                spell(d, vec![], vec![small(amass)]);
                d.flashback = ManaCost::parse("{3}{R}");
            },
        ),
        "Rhovanion Rampager" => s(
            &[
                "Whenever this creature attacks, you may sacrifice another creature. If you do, put a number of +1/+1 counters on this creature equal to the sacrificed creature's power.",
                "When this creature dies, amass Goblins X, where X is this creature's power.",
            ],
            |d, t| {
                let grow = small(bolt_core::W4cSmallEffect::CountersForSacrificedPower);
                on(d, When::Attacks, vec![], vec![Effect::MaySacrificeAnother, grow]);
                let amass = bolt_core::W4cSmallEffect::AmassSourcePower { subtype: "Goblin", def: t.grown("goblin_army") };
                on(d, When::Dies, vec![], vec![small(amass)]);
            },
        ),
        // The anthem as Gnarlid Colony's; the adventure as Realm-Cloaked Giant's.
        "Great Ugly-Looking Goblin // Clap! Snap!" => s(
            &["Each creature you control with a +1/+1 counter on it has menace.", "Omen: Amass Goblins 2."],
            |d, t| {
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::MENACE);
                omen(d, Ability::new(vec![], vec![goblins(t, 2)]));
                d.adventure = true;
            },
        ),
        "Great Goblin, Foul-Hearted" => s(
            &["Whenever Great Goblin enters or attacks, amass Goblins 3.", "Armies you control have trample."],
            |d, t| {
                on(d, When::Enters, vec![], vec![goblins(t, 3)]);
                on(d, When::Attacks, vec![], vec![goblins(t, 3)]);
                static_on(d, Scope::OtherYourSubtype("Army"), false, Keywords::TRAMPLE);
            },
        ),
        // With no target chosen the amass still happens.
        "Gathering of Darkness" => s(
            &["Return up to one target creature card from your graveyard to your hand.", "Amass Goblins 3."],
            |d, t| {
                d.spell = Some(up_to(vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0), goblins(t, 3)]));
            },
        ),
        "Misty Mountains Raider" => s(&["Whenever you attack, amass Goblins 2."], |d, t| {
            on(d, When::YouAttack, vec![], vec![goblins(t, 2)]);
        }),
        "Fearsome Goblin Pair" => s(&["When this creature dies, amass Goblins 4."], |d, t| {
            on(d, When::Dies, vec![], vec![goblins(t, 4)]);
        }),
        "Rage into the Valley" => s(&["You draw a card and lose 1 life.", "Amass Goblins 2."], |d, t| {
            spell(d, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }, goblins(t, 2)]);
        }),
        "Goblin-town Flunkies" => s(&["When this creature enters, amass Goblins 1."], |d, t| {
            on(d, When::Enters, vec![], vec![goblins(t, 1)]);
        }),
        // ---- Part 2: other cards lane T's tokens unlock ----
        // Chapter I as In the Darkness Bind Them's IV (lane PD's one slot per opponent); II as Darksteel Splicer's (one per opponent still in the game).
        "Age of Ultron" => s(
            &[
                "I \u{2014} For each opponent, destroy up to one target nonartifact creature that player controls.",
                "II \u{2014} For each opponent, you create a 2/2 colorless Robot Villain artifact creature token.",
                "III \u{2014} Artifact creatures you control gain deathtouch until end of turn. Put a +1/+1 counter on each of them.",
            ],
            |d, t| {
                let theirs = Filter { nonartifact: true, ..OPP_CREATURE };
                let slots = per_player(theirs, bolt_core::LpPdSlot::EachUpTo);
                chapter(d, 1, up_to(slots, per_slot(theirs, Effect::Destroy)));
                let robots = Effect::LaneLpPa(LpPaEffect::CreateTokenPerOpponent(t.grown("robot_villain_2_2_artifact")));
                chapter(d, 2, Ability::new(vec![], vec![robots]));
                let what = W3cAWhat { artifact_creature: true, ..W3cAWhat::sub(&[]) };
                let deathtouch = W3cAEffect::Grant(W3cAOn::Each(W3cAWho::You, what), Keywords::DEATHTOUCH).effect();
                let counters = Effect::LaneLpGu(bolt_core::LpGuEffect::CountersOnEachYourArtifactCreature);
                chapter(d, 3, Ability::new(vec![], vec![deathtouch, counters]));
            },
        ),
        // Merfolk from the top as Traveling Chocobo's Birds; the token as Ultron, Unlimited's.
        "Emperor Mihail II" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may cast Merfolk spells from the top of your library.",
                "Whenever you cast a Merfolk spell, you may pay {1}. If you do, create a 1/1 blue Merfolk creature token.",
            ],
            |d, t| {
                d.top_spells_subtype = Some("Merfolk");
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                let merfolk = Effect::CreateToken { who: Who::You, def: t.grown("merfolk_1_1_blue"), n: 1 };
                on(d, When::YouCastSubtype("Merfolk"), vec![], vec![pay, merfolk]);
            },
        ),
        // Wipe Away's bounce (pg_b) with Tendrils of Agony's storm (w5_j); put_pending_copies asks
        // each copy for a new target.
        "Temporal Fissure" => s(&["Return target permanent to its owner's hand.", "Storm"], |d, _| {
            let any = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
            spell(d, vec![any], vec![Effect::Bounce(0)]);
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
        }),
        _ => None,
    }
}

pub const W5_R_SCRIPTED: &[&str] = &[
    "Festergloom",
    "Slash the Ranks",
    "Copperhorn Scout",
    "Vicious Rivalry",
    "Notion Rain",
    "Valkyrie Aerial Unit",
    "Ruthless Knave",
    "Pompous Battlemage // Improvised Act",
    "Abigale, Poet Laureate // Heroic Stanza",
    "Kirol, History Buff",
    "Kirol, History Buff // Pack a Punch",
    "Pigment Wrangler // Striking Palette",
    "Sanar, Unfinished Genius // Wild Idea",
    "Mordor Muster",
    "Saruman the White",
    "The Torment of Gollum",
    "Saruman's Trickery",
    "Gothmog, Morgul Lieutenant",
    "Warg Rider",
    "Call to the Grave",
    "Danitha, New Benalia's Light",
    "A.I.M. Synthoids",
    "Wreckage Wickerfolk",
    "Textbook Tabulator",
    "Starbreach Whale",
    "Unwelcome Sprite",
    "Rogue Artificial Intelligence",
    "Lore, Positronic Provocateur",
    "Muse's Encouragement",
    "Grim Bauble",
    "Test of Priorities",
    "Emergency Holographic Crew",
    "Wurmwall Sweeper",
    "Book of Mazarbul",
    "Easterling Vanguard",
    "Angrath, Captain of Chaos",
    "Cult of Skaro",
    "Archpriest of Shadows",
    "Burdened Stoneback",
    "Moonlit Lamenter",
    "Hovel Hurler",
    "Double Major",
    "Bothersome Noisemaker",
    "Down, Down to Goblin-town",
    "Along the Crooked Way",
    "Tidings of War",
    "Rhovanion Rampager",
    "Great Ugly-Looking Goblin // Clap! Snap!",
    "Great Goblin, Foul-Hearted",
    "Gathering of Darkness",
    "Misty Mountains Raider",
    "Fearsome Goblin Pair",
    "Rage into the Valley",
    "Goblin-town Flunkies",
    "Age of Ultron",
    "Emperor Mihail II",
    "Temporal Fissure",
];
