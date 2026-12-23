//! Cards push 4, engine lane "p5b": more cards on lane P5's groups of permanents (`Scope::W4cP5`,
//! `Effect::LaneW4cP5`; bolt-core game/w4c_p5.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_p5b.rs.

use super::*;

use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAStat as Stat, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::game::w3c_g::{W3cGCard, W3cGEffect, W3cGNum, W3cGPool};
use bolt_core::{LpPdEffect, P5Is, P5Static, W3cBAct, W3cBEffect, W3cBWho, W4cP5Effect};

// Ready once merged: another lane's piece is missing. The scripts, for when it's there:
//
// Crossway Troublemakers: [needs:keyword-trigger] ready once merged: lane p1. Its dies triggers see Vampires that die at the same time as the source
//   &["Attacking Vampires you control have deathtouch and lifelink.", "Whenever a Vampire you control dies, you may pay 2 life. If you do, draw a card."]
//   group(d, P5Static::of(&[P5Is::You, P5Is::Attacking, P5Is::Subtype("Vampire")]), 0, 0, Keywords::DEATHTOUCH.with(Keywords::LIFELINK));
//   let dies = W4cP1When::new(W4cP1Event::Dies, W4cP1Who::Any, W4cP1Whose::You, &[W4cP1Was::Subtype("Vampire")]);
//   let pay = W3cBEffect::May { who: W3cBWho::You, act: W3cBAct::PayLife(2), then: &[Effect::Draw { who: Who::You, n: 1 }], otherwise: &[] };
//   on(d, When::LaneW4cP1(dies), vec![], vec![Effect::LaneW3cB(pay)]);
//
// Elderfang Venom: [needs:keyword-trigger] ready once merged: lane p1. Elves destroyed at the same time as it (all nonland permanents) are missed by today's trigger
//   &["Attacking Elves you control have deathtouch.", "Whenever an Elf you control dies, each opponent loses 1 life and you gain 1 life."]
//   group(d, P5Static::of(&[P5Is::You, P5Is::Attacking, P5Is::Subtype("Elf")]), 0, 0, Keywords::DEATHTOUCH);
//   let dies = W4cP1When::new(W4cP1Event::Dies, W4cP1Who::Any, W4cP1Whose::You, &[W4cP1Was::Subtype("Elf")]);
//   on(d, When::LaneW4cP1(dies), vec![], vec![run(N::Fixed(1), Do::LoseLife(W::Opponents)), run(N::Fixed(1), Do::GainLife(W::You))]);
//
// Brenard, Ginger Sculptor: [needs:keyword-trigger] ready once merged: lane p1. Creatures dying at the same time as Brenard are missed by today's trigger
//   &["Each creature you control that's a Food or a Golem gets +2/+2 and has trample.", (the second line of its text)]
//   let who = &[P5Is::You, P5Is::Creature, P5Is::Any(&[P5Is::Subtype("Food"), P5Is::Subtype("Golem")])];
//   group(d, P5Static::of(who), 2, 2, Keywords::TRAMPLE);
//   The trigger: W4cP1When::new(Dies, Another, You, &[Creature, Nontoken]), then exile and copy as Nightmare's maker in w3_c_c.rs (`W3cTokens` with `lki: true`), its rider: w3c_set_pt(c, 1, 1); w3c_also(c, &["Food", "Golem"]); c.types.artifact = true; c.types.creature = true; let n = activated(c, "{2}", true, vec![], vec![gain 3]); c.activated[n].sacrifice_self = true
//
// Zombie Master: [needs:keyword-trigger] ready once merged: lane p2. It gives permanents an activated ability
//   &["Other Zombie creatures have swampwalk.", "Other Zombies have \"{B}: Regenerate this permanent.\""]
//   let walk = P5Static { landwalk: Some("Swamp"), ..P5Static::of(&[P5Is::Other, P5Is::Creature, P5Is::Subtype("Zombie")]) };
//   group(d, walk, 0, 0, Keywords::NONE);
//   The second line: a `W4cP2Grant` on all other Zombies, as Crypt Sliver's in w4_c_p2.rs: gives_activated("{B}", false, vec![], vec![Effect::RegenerateSelf])
//
// Cathedral Acolyte: [needs:choice] ready once merged: lane p11. Its filter for a creature that entered this turn
//   &["Each creature you control with a counter on it has ward {1}.", "{T}: Put a +1/+1 counter on target creature that entered this turn."]
//   group(d, P5Static { ward: 1, ..P5Static::of(&[P5Is::You, P5Is::Creature, P5Is::Counter]) }, 0, 0, Keywords::NONE);
//   The second line: activated(d, "", true, vec![CREATURE with W4cP11Check::EnteredThisTurn], vec![Effect::Counters { slot: 0, n: 1 }]);
//
// On Wings of Gold: [needs:token=zombie_1_1_white][needs:keyword-trigger] ready once merged: lanes tokens and copy2
//   &["Creatures you control that are Zombies and/or tokens get +1/+1 and have flying.", "Whenever one or more cards leave your graveyard, create a 1/1 white Zombie creature token."]
//   group(d, P5Static::of(&[P5Is::You, P5Is::Creature, P5Is::Any(&[P5Is::Subtype("Zombie"), P5Is::Token])]), 1, 1, Keywords::FLYING);
//   on(d, When::W4cCopy2(W4cCopy2When::CardsLeftYourGraveyard), vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("zombie_1_1_white"), n: 1 }]);

/// "[Group] get +P/+T and have [keywords]."
fn group(d: &mut CardDef, who: P5Static, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, Scope::W4cP5(who), false, keywords);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
}

/// "[Group] have ward {N}."
fn ward(d: &mut CardDef, who: &'static [P5Is], n: u8) {
    let who = P5Static {
        ward: n,
        ..P5Static::of(who)
    };
    group(d, who, 0, 0, Keywords::NONE);
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Thelonite Hermit" => s(
            &[
                "All Saprolings get +1/+1.",
                "Morph {3}{G}{G}",
                "When this creature is turned face up, create four 1/1 green Saproling creature tokens.",
            ],
            |d, t| {
                group(d, P5Static::of(&[P5Is::Subtype("Saproling")]), 1, 1, Keywords::NONE);
                d.morph = ManaCost::parse("{3}{G}{G}");
                on(d, When::TurnedFaceUp, vec![], vec![token(t.grown("saproling_1_1_green"), 4)]);
            },
        ),
        "Preston Garvey, Minuteman" => s(
            &[
                "At the beginning of combat on your turn, create a green Aura enchantment token named Settlement attached to up to one target land you control. It has enchant land and \"Enchanted land has '{T}: Add one mana of any color.'\"",
                "Whenever Preston Garvey attacks, untap each enchanted permanent you control.",
            ],
            |d, t| {
                // An Aura token on a chosen permanent, as a Role; with no target there's no token.
                let settle = Effect::CreateRoleAttached { def: t.grown("settlement"), slot: 0 };
                on(d, When::BeginCombatYourTurn, vec![YOUR_LAND], vec![settle]);
                d.triggers.last_mut().expect("just added").ability.min_targets = Some(0);
                let untap = Effect::LaneW4cP5(W4cP5Effect::UntapGroup(&[P5Is::You, P5Is::Enchanted]));
                on(d, When::Attacks, vec![], vec![untap]);
            },
        ),
        // Undying is a keyword, read from the card's text.
        "Hancock, Ghoulish Mayor" => s(
            &["Each other creature you control that's a Zombie or Mutant gets +X/+X, where X is the number of counters on Hancock."],
            |d, _| {
                let either = P5Is::Any(&[P5Is::Subtype("Zombie"), P5Is::Subtype("Mutant")]);
                const COUNTERS: N = N::Source(Stat::AnyCounters);
                group(d, P5Static::of(&[P5Is::You, P5Is::Other, P5Is::Creature, either]), 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(COUNTERS.scale());
            },
        ),
        "Radagast, Wizard of Wilds" => s(
            &[
                "Ward {1}",
                "Beasts and Birds you control have ward {1}.",
                "Whenever you cast a spell with mana value 5 or greater, choose one —",
                "• Create a 3/3 green Beast creature token.",
                "• Create a 2/2 blue Bird creature token with flying.",
            ],
            |d, t| {
                d.ward = ManaCost::parse("{1}");
                ward(d, &[P5Is::You, P5Is::Any(&[P5Is::Subtype("Beast"), P5Is::Subtype("Bird")])], 1);
                let modes = ["beast_3_3_green", "bird_2_2_blue_flying"];
                let modes = modes.map(|def| Ability::new(vec![], vec![token(t.grown(def), 1)]));
                on_modal(d, When::LpPbYouCastMvAtLeast(5), None, modes.to_vec());
            },
        ),
        "Wondrous Crucible" => s(
            &[
                "Permanents you control have ward {2}.",
                "At the beginning of your end step, mill two cards, then exile a nonland card at random from your graveyard. Copy it. You may cast the copy without paying its mana cost.",
            ],
            |d, _| {
                ward(d, &[P5Is::You], 2);
                let random = W3cGEffect::PickRandom { pool: W3cGPool::YourGraveyard(W3cGCard::Nonland), n: 1, at: 0 };
                let effects = vec![
                    Effect::Mill { who: Who::You, n: 2 },
                    Effect::LaneW3cG(random),
                    Effect::ExileCastCopyFree(0),
                ];
                on(d, When::EndStep { your_turn_only: true }, vec![], effects);
            },
        ),
        "Saruman, the White Hand" => s(
            &[
                "Whenever you cast a noncreature spell, amass Orcs X, where X is that spell's mana value.",
                "Goblins and Orcs you control have ward {2}.",
            ],
            |d, t| {
                // The amount is the spell's mana value, its X included.
                let x = Effect::LaneW3cG(W3cGEffect::SetX(W3cGNum::Amount));
                let amass = Effect::LaneLpPd(LpPdEffect::AmassX { subtype: "Orc", def: t.orc_army });
                on(d, When::YouCastNoncreatureMv, vec![], vec![x, amass]);
                ward(d, &[P5Is::You, P5Is::Any(&[P5Is::Subtype("Goblin"), P5Is::Subtype("Orc")])], 2);
            },
        ),
        "Vizier of the Scorpion" => s(
            &["When this creature enters, amass Zombies 1.", "Zombie tokens you control have deathtouch."],
            |d, t| {
                let amass = Effect::Amass { subtype: "Zombie", n: 1, def: t.grown("zombie_army") };
                on(d, When::Enters, vec![], vec![amass]);
                let tokens = &[P5Is::You, P5Is::Token, P5Is::Subtype("Zombie")];
                group(d, P5Static::of(tokens), 0, 0, Keywords::DEATHTOUCH);
            },
        ),
        "Tomb Blade" => s(
            &[
                "Whenever this creature deals combat damage to a player, that player loses life equal to the number of creatures they control unless they sacrifice a creature of their choice.",
                "Unearth {6}{B}{B}",
            ],
            |d, _| {
                let lose = W3cAEffect::Run(N::Permanents(W::About, What::CREATURE), Do::LoseLife(W::About)).effect();
                let unless = W3cBEffect::May {
                    who: W3cBWho::ThatPlayer,
                    act: W3cBAct::SacrificeCreature(None),
                    then: &[],
                    otherwise: vec![lose].leak(),
                };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::LaneW3cB(unless)]);
                let n = activated(d, "{6}{B}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_P5B_SCRIPTED: &[&str] = &[
    "Thelonite Hermit",
    "Preston Garvey, Minuteman",
    "Hancock, Ghoulish Mayor",
    "Radagast, Wizard of Wilds",
    "Wondrous Crucible",
    "Saruman, the White Hand",
    "Vizier of the Scorpion",
    "Tomb Blade",
];
