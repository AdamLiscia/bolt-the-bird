//! Cards push 5, lane Z: parked cards unlocked by the additive core lane core-small (w5c_small), card-only.
//! Card text: assets/CMD_oracle*.json. Tests: tests/w5_z.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBWho};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAStat, W3cAWhat, W3cAWho};
use bolt_core::{
    LpPaEffect, W3cBCond, W3cBEffect, W4cP910Effect, W5cSmallCond, W5cSmallEffect, W5cSmallWhen,
};

/// "If `cond`, `then`", checked as it resolves (w3_c_b's `when`).
fn when(cond: W3cBCond, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: &[],
    })
}

/// "You may pay `cost`. If you do, `then`." (w3_c_b's `may`).
fn may_pay(cost: &str, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who: W3cBWho::You,
        act: W3cBAct::PayMana(ManaCost::parse(cost).expect("a mana cost")),
        then: then.leak(),
        otherwise: &[],
    })
}

fn small2(e: W5cSmallEffect) -> Effect {
    Effect::LaneW5cSmall(e)
}

/// A Duskmourn / Murders land: "This land enters tapped unless a player has 13 or less life.
/// {T}: Add {A} or {B}."
fn thirteen_land(d: &mut CardDef, a: Color, b: Color) {
    d.lp_pb.w5c_small.enters_tapped_unless_life_at_most = Some(13);
    d.mana = Some(ManaSource::of(&[a, b]));
}

const THIRTEEN: &str = "This land enters tapped unless a player has 13 or less life.";

fn small(c: W5cSmallCond) -> Condition {
    Condition::W5cSmall(c)
}

static HAND: W3cACount = W3cACount::Hand(W3cAWho::You);
static FOUR: W3cACount = W3cACount::Fixed(4);
static DRAWN: W3cACount = W3cACount::Drawn(W3cAWho::You);
static KEPT: W3cACount = W3cACount::Kept;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // "That player": at three or more seats, the active player's creatures only (as Citadel
        // Siege's Dragons).
        "Topplegeist" => s(
            &[
                "When this creature enters, tap target creature an opponent controls.",
                "Delirium \u{2014} At the beginning of each opponent's upkeep, if there are four or more card types among cards in your graveyard, tap target creature that player controls.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
                let theirs = Filter { mppb_active_player: true, ..OPP_CREATURE };
                let cond = Condition::Both(Box::new(Condition::NotYourTurn), Box::new(small(W5cSmallCond::Delirium)));
                conditional(d, When::Upkeep { your_turn_only: false }, cond, vec![theirs], vec![Effect::Tap(0)]);
            },
        ),
        // "draw a card if ...": not an intervening if, checked only as it resolves.
        "Abzan Beastmaster" => s(
            &["At the beginning of your upkeep, draw a card if you control the creature with the greatest toughness or tied for the greatest toughness."],
            |d, _| {
                let most = W3cBCond::Holds(small(W5cSmallCond::ControlGreatestToughness));
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![when(most, vec![draw(1)])]);
            },
        ),
        // The cast trigger as Kulrath Mystic's (LpPbYouCastMvAtLeast).
        "Ascendant Packleader" => s(
            &[
                "This creature enters with a +1/+1 counter on it if you control a permanent with mana value 4 or greater.",
                "Whenever you cast a spell with mana value 4 or greater, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.enters_counters = Some((1, small(W5cSmallCond::ControlPermanentManaValueAtLeast(4))));
                on(d, When::LpPbYouCastMvAtLeast(4), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Baird, Argivian Recruiter" => s(
            &["At the beginning of your end step, if you control a creature with power greater than its base power, create a 1/1 white Soldier creature token."],
            |d, t| {
                let soldier = Effect::CreateToken { who: Who::You, def: t.grown("soldier_1_1_white"), n: 1 };
                let cond = small(W5cSmallCond::ControlCreaturePowerAboveBase);
                conditional(d, When::EndStep { your_turn_only: true }, cond, vec![], vec![soldier]);
            },
        ),
        "Guildpact Informant" => s(
            &["Whenever this creature deals combat damage to a player or planeswalker, proliferate."],
            |d, _| {
                let hit = When::LaneW5cSmall(W5cSmallWhen::CombatDamageToPlayerOrPlaneswalker);
                on(d, hit, vec![], vec![Effect::Proliferate]);
            },
        ),
        "On Wings of Gold" => s(
            &[
                "Creatures you control that are Zombies and/or tokens get +1/+1 and have flying.",
                "Whenever one or more cards leave your graveyard, create a 1/1 white Zombie creature token.",
            ],
            |d, t| {
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: None,
                    scope: Scope::W5cSmallYourSubtypeOrToken("Zombie"),
                    your_turn_only: false,
                    condition: None,
                    power: 1,
                    toughness: 1,
                    keywords: Keywords::FLYING,
                    set_colors: None,
                    becomes_land: false,
                });
                let zombie = Effect::CreateToken { who: Who::You, def: t.grown("zombie_1_1_white"), n: 1 };
                on(d, When::CardsLeaveYourGraveyard, vec![], vec![zombie]);
            },
        ),
        // Below 0 (fewer than four cards in hand) it gains nothing.
        "Ivory Tower" => s(
            &["At the beginning of your upkeep, you gain X life, where X is the number of cards in your hand minus 4."],
            |d, _| {
                let gain = W3cAEffect::Run(W3cACount::Minus(&HAND, &FOUR), W3cADo::GainLife(W3cAWho::You)).effect();
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![gain]);
            },
        ),
        // Read ahead as The Elder Dragon War's (w4_c_small).
        "The Weatherseed Treaty" => s(
            &[
                "Read ahead",
                "I \u{2014} Search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "II \u{2014} Create a 1/1 green Saproling creature token.",
                "III \u{2014} Domain \u{2014} Target creature you control gets +X/+X and gains trample until end of turn, where X is the number of basic land types among lands you control.",
            ],
            |d, t| {
                d.lp_pb.w4c_small.on = true;
                d.lp_pb.w4c_small.read_ahead = true;
                let basic = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                chapter(d, 1, Ability::new(vec![], vec![basic]));
                let saproling = Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 };
                chapter(d, 2, Ability::new(vec![], vec![saproling]));
                let pump = W3cADo::Pump { on: W3cAOn::Slot(0), power: 1, toughness: 1 };
                let pump = W3cAEffect::Run(W3cACount::Domain, pump).effect();
                let trample = Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE };
                chapter(d, 3, Ability::new(vec![YOUR_CREATURE], vec![pump, trample]));
            },
        ),
        // The token as L'Rell's (SacrificeCreatedAtEnd): made on your turn, so the next end step
        // is your next one.
        "Harried Dronesmith" => s(
            &["At the beginning of combat on your turn, create a 1/1 colorless Thopter artifact creature token with flying. It gains haste until end of turn. Sacrifice it at the beginning of your next end step."],
            |d, t| {
                let thopter = Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 };
                let fx = vec![thopter, Effect::GrantCreated(Keywords::HASTE), Effect::SacrificeCreatedAtEnd];
                on(d, When::BeginCombatYourTurn, vec![], fx);
            },
        ),
        // "The number of cards drawn this way": the cards you've drawn this turn after the draw,
        // less those before it (a short library draws fewer).
        "Rise of the Deathbringer" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Draw cards equal to the greatest power among creatures you control. You lose life equal to the number of cards drawn this way.",
                "\u{2022} All creatures get -3/-3 until end of turn.",
            ],
            |d, _| {
                let before = W3cAEffect::Keep(W3cACount::Drawn(W3cAWho::You)).effect();
                let most = W3cACount::Greatest(W3cAStat::Power, W3cAWho::You, W3cAWhat::CREATURE);
                let draw = W3cAEffect::Run(most, W3cADo::Draw(W3cAWho::You)).effect();
                let lose = W3cAEffect::Run(W3cACount::Minus(&DRAWN, &KEPT), W3cADo::LoseLife(W3cAWho::You)).effect();
                let shrink = vec![
                    Effect::PumpAll { who: Who::You, power: -3, toughness: -3 },
                    Effect::PumpAll { who: Who::EachOpponent, power: -3, toughness: -3 },
                ];
                modes(d, vec![Ability::new(vec![], vec![before, draw, lose]), Ability::new(vec![], shrink)]);
            },
        ),
        // Battle cry as Ria Ivor's (LpPaEffect::BattleCry).
        "Signal Pest" => s(
            &["Battle cry", "This creature can't be blocked except by creatures with flying or reach."],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::LaneLpPa(LpPaEffect::BattleCry)]);
                d.lp_pb.w5c_small.unblockable_except_fly_reach = true;
            },
        ),
        // The Aura as Brilliant Wings'; "can't be the target of spells or abilities your opponents
        // control" is hexproof (CR 702.11b).
        "Canopy Cover" => s(
            &[
                "Enchant creature",
                "Enchanted creature can't be blocked except by creatures with flying or reach.",
                "Enchanted creature can't be the target of spells or abilities your opponents control.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::HEXPROOF);
                d.lp_pb.w5c_small.attached_unblockable_except_fly_reach = true;
            },
        ),
        "Abandoned Campground" => s(&[THIRTEEN, "{T}: Add {W} or {U}."], |d, _| {
            thirteen_land(d, Color::White, Color::Blue)
        }),
        "Bleeding Woods" => s(&[THIRTEEN, "{T}: Add {R} or {G}."], |d, _| {
            thirteen_land(d, Color::Red, Color::Green)
        }),
        "Etched Cornfield" => s(&[THIRTEEN, "{T}: Add {G} or {W}."], |d, _| {
            thirteen_land(d, Color::Green, Color::White)
        }),
        "Murky Sewer" => s(&[THIRTEEN, "{T}: Add {U} or {B}."], |d, _| {
            thirteen_land(d, Color::Blue, Color::Black)
        }),
        "Peculiar Lighthouse" => s(&[THIRTEEN, "{T}: Add {U} or {R}."], |d, _| {
            thirteen_land(d, Color::Blue, Color::Red)
        }),
        "Raucous Carnival" => s(&[THIRTEEN, "{T}: Add {R} or {W}."], |d, _| {
            thirteen_land(d, Color::Red, Color::White)
        }),
        "Razortrap Gorge" => s(&[THIRTEEN, "{T}: Add {B} or {R}."], |d, _| {
            thirteen_land(d, Color::Black, Color::Red)
        }),
        "Strangled Cemetery" => s(&[THIRTEEN, "{T}: Add {B} or {G}."], |d, _| {
            thirteen_land(d, Color::Black, Color::Green)
        }),
        "Goldmeadow Dodger" => s(&["This creature can't be blocked by creatures with power 4 or greater."], |d, _| {
            d.lp_pb.w5c_small.unblockable_by_power_at_least = Some(4);
        }),
        // Lifelink: its keyword line.
        "Beloved Princess" => s(&["This creature can't be blocked by creatures with power 3 or greater."], |d, _| {
            d.lp_pb.w5c_small.unblockable_by_power_at_least = Some(3);
        }),
        // The attacking token as Fire Navy Trebuchet's (you choose what it attacks, CR 508.4).
        "Kavaron Harrier" => s(
            &["Whenever this creature attacks, you may pay {2}. If you do, create a 2/2 colorless Robot artifact creature token that's tapped and attacking. Sacrifice that token at end of combat."],
            |d, t| {
                let robot = W4cP910Effect::TokenAttackingYourChoice { def: t.grown("robot_2_2_artifact") };
                let then = vec![Effect::LaneW4cP910(robot), small2(W5cSmallEffect::SacrificeCreatedAtEndOfCombat)];
                on(d, When::Attacks, vec![], vec![may_pay("{2}", then)]);
            },
        ),
        // Defender: its keyword line. The Boulder as Fire Navy Trebuchet's.
        "Mordor Trebuchet" => s(
            &["Whenever you attack with one or more Goblins and/or Orcs, create a 2/1 colorless Construct artifact creature token with flying named Ballistic Boulder that's tapped and attacking. Sacrifice that token at end of combat."],
            |d, t| {
                let boulder = W4cP910Effect::TokenAttackingYourChoice { def: t.grown("ballistic_boulder") };
                let fx = vec![Effect::LaneW4cP910(boulder), small2(W5cSmallEffect::SacrificeCreatedAtEndOfCombat)];
                on(d, When::LaneW5cSmall(W5cSmallWhen::YouAttackWithEither("Goblin", "Orc")), vec![], fx);
            },
        ),
        // Flash: its keyword line.
        "Merfolk Trickster" => s(
            &["When this creature enters, tap target creature an opponent controls. It loses all abilities until end of turn."],
            |d, _| {
                let fx = vec![Effect::Tap(0), small2(W5cSmallEffect::LoseAllAbilitiesEot(0))];
                on(d, When::Enters, vec![OPP_CREATURE], fx);
            },
        ),
        "Keeper of Kookus" => s(&["{R}: This creature gains protection from red until end of turn."], |d, _| {
            let red = W5cSmallEffect::ProtectionFromColorEot { slot: None, color: 3 };
            activated(d, "{R}", false, vec![], vec![small2(red)]);
        }),
        // "Each creature you don't control": every creature an opponent controls (as Artistic
        // Process). Ferocious is checked as it resolves.
        "Barrage of Boulders" => s(
            &[
                "Barrage of Boulders deals 1 damage to each creature you don't control.",
                "Ferocious \u{2014} If you control a creature with power 4 or greater, creatures can't block this turn.",
            ],
            |d, _| {
                let sweep = Effect::DamageEachOpponentAndTheirs { amount: 1, player: false, planeswalkers: false };
                let ferocious = W3cBCond::Holds(Condition::ControlPowerAtLeast(4));
                let no_blocks = when(ferocious, vec![small2(W5cSmallEffect::CreaturesCantBlockThisTurn)]);
                spell(d, vec![], vec![sweep, no_blocks]);
            },
        ),
        _ => None,
    }
}

pub const W5_Z_SCRIPTED: &[&str] = &[
    "Topplegeist",
    "Abzan Beastmaster",
    "Ascendant Packleader",
    "Baird, Argivian Recruiter",
    "Guildpact Informant",
    "On Wings of Gold",
    "Ivory Tower",
    "The Weatherseed Treaty",
    "Harried Dronesmith",
    "Rise of the Deathbringer",
    "Signal Pest",
    "Canopy Cover",
    "Abandoned Campground",
    "Bleeding Woods",
    "Etched Cornfield",
    "Murky Sewer",
    "Peculiar Lighthouse",
    "Raucous Carnival",
    "Razortrap Gorge",
    "Strangled Cemetery",
    "Goldmeadow Dodger",
    "Beloved Princess",
    "Kavaron Harrier",
    "Mordor Trebuchet",
    "Merfolk Trickster",
    "Keeper of Kookus",
    "Barrage of Boulders",
];
