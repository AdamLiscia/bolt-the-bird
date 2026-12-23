//! Cards push 4, engine lane last2: the last cards of some precon decks, which set the base power
//! and toughness or the types of a group (engine: bolt-core game/w4c_type.rs, game/w4c_last2.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_last2.rs.

use super::*;
use bolt_core::W4cP11Check::{AnyOf, Creature, Planeswalker, Subtype};
use bolt_core::{
    P5Is, P5Static, W4cBecome, W4cLast2Ext, W4cP1Event, W4cP1Was, W4cP1When, W4cP1Who, W4cP1Whose,
    W4cP5Effect, W4cPt, W4cTypeDoes, W4cTypeEffect, W4cTypeOf, W4cTypeStatic, W4cTypeWho,
};

/// Base power and toughness, and nothing else.
fn base(power: i32, toughness: i32) -> W4cBecome {
    W4cBecome {
        base_pt: Some(W4cPt::Fixed(power, toughness)),
        ..W4cBecome::default()
    }
}

/// "[These] have [how] until end of turn."
fn until_end_of_turn(who: W4cTypeWho, how: W4cBecome) -> Effect {
    Effect::LaneW4cType(W4cTypeEffect::Become {
        who,
        how,
        for_good: false,
    })
}

/// A continuous type-changing effect, listed by a static that says nothing itself.
fn continuous(d: &mut CardDef, of: W4cTypeOf, does: W4cTypeDoes) {
    static_on(d, Scope::This, false, Keywords::NONE);
    d.mana_ext.w4c_type.statics.push(W4cTypeStatic {
        of,
        enchantments: 0,
        does,
    });
}

/// "Put a +1/+1 counter on each [of the group]."
fn counters_on(who: &'static [P5Is]) -> Effect {
    Effect::LaneW4cP5(W4cP5Effect::CountersOnGroup { who, n: 1 })
}

const JUGGERNAUTS: W4cLast2Ext = W4cLast2Ext {
    subtype: "Juggernaut",
    attack: true,
    not_blocked_by: Some("Wall"),
};

const YOUR_CATS: &[P5Is] = &[P5Is::You, P5Is::Subtype("Cat")];

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Itself an Archon.
        "Harmonious Archon" => s(
            &[
                "Non-Archon creatures have base power and toughness 3/3.",
                "When this creature enters, create two 1/1 white Human creature tokens.",
            ],
            |d, t| {
                let others = W4cTypeOf::CreaturesWithout("Archon");
                continuous(d, others, W4cTypeDoes::Become(base(3, 3)));
                let humans = Effect::CreateToken { who: Who::You, def: t.grown("human_1_1_white"), n: 2 };
                on(d, When::Enters, vec![], vec![humans]);
            },
        ),
        "Graaz, Unstoppable Juggernaut" => s(
            &[
                "Juggernauts you control attack each combat if able.",
                "Juggernauts you control can't be blocked by Walls.",
                "Other creatures you control have base power and toughness 5/3 and are Juggernauts in addition to their other creature types.",
            ],
            |d, _| {
                d.mana_ext.w4c_last2 = Some(&JUGGERNAUTS);
                let how = W4cBecome { subtypes: &["Juggernaut"], ..base(5, 3) };
                continuous(d, W4cTypeOf::OtherYourCreatures, W4cTypeDoes::Become(how));
            },
        ),
        "Inkfathom Witch" => s(
            &["{2}{U}{B}: Each unblocked creature has base power and toughness 4/1 until end of turn."],
            |d, _| {
                let effect = until_end_of_turn(W4cTypeWho::UnblockedCreatures, base(4, 1));
                activated(d, "{2}{U}{B}", false, vec![], vec![effect]);
            },
        ),
        // The creatures are the ones there as it resolves (CR 611.2c), whoever controls them later.
        "Mass Diminish" => s(
            &["Until your next turn, creatures target player controls have base power and toughness 1/1.", "Flashback {3}{U}"],
            |d, _| {
                let who = W4cTypeWho::CreaturesOfPlayer(0);
                let effect = W4cTypeEffect::BecomeUntilYourNextTurn { who, how: base(1, 1) };
                spell(d, vec![Filter::PLAYER], vec![Effect::LaneW4cType(effect)]);
                d.flashback = ManaCost::parse("{3}{U}");
            },
        ),
        "Flatline" => s(
            &["Creatures your opponents control have base power and toughness 0/1 until end of turn."],
            |d, _| spell(d, vec![], vec![until_end_of_turn(W4cTypeWho::OpponentsCreatures, base(0, 1))]),
        ),
        // "Nonartifact creatures": anyone's.
        "The Flesh Is Weak" => s(
            &[
                "When this enchantment enters, put a +1/+1 counter on each creature you control.",
                "Creatures you control with +1/+1 counters on them are artifacts in addition to their other types.",
                "Nonartifact creatures get -1/-1.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![counters_on(&[P5Is::You, P5Is::Creature])]);
                let how = W4cBecome { artifact: true, ..W4cBecome::default() };
                continuous(d, W4cTypeOf::YourCreaturesWithPlusCounters, W4cTypeDoes::Become(how));
                let flesh = P5Static::of(&[P5Is::Creature, P5Is::Not(&P5Is::Artifact)]);
                static_on(d, Scope::W4cP5(flesh), false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (-1, -1);
            },
        ),
        // It stays on the Clue it makes.
        "In Too Deep" => s(
            &[
                "Split second",
                "Enchant creature, planeswalker, or Clue",
                "Enchanted permanent is a colorless Clue artifact with \"{2}, Sacrifice this artifact: Draw a card\" and loses all other abilities.",
            ],
            |d, _| {
                d.split_second = true;
                d.aura = true;
                let what = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    w4c_p11: &[AnyOf(&[Creature, Planeswalker, Subtype("Clue")])],
                    ..Filter::ANY
                };
                d.spell = Some(Ability::new(vec![what], vec![]));
                continuous(d, W4cTypeOf::Attached, W4cTypeDoes::Clue);
            },
        ),
        "Hungry Lynx" => s(
            &[
                "Cats you control have protection from Rats.",
                "At the beginning of your end step, target opponent creates a 1/1 black Rat creature token with deathtouch.",
                "Whenever a Rat dies, put a +1/+1 counter on each Cat you control.",
            ],
            |d, t| {
                let cats = P5Static { protection_from: Some("Rat"), ..P5Static::of(YOUR_CATS) };
                static_on(d, Scope::W4cP5(cats), false, Keywords::NONE);
                let who = Who::TargetPlayer(0);
                let rat = Effect::CreateToken { who, def: t.grown("rat_1_1_black_deathtouch"), n: 1 };
                let opponent = Filter { controller: Controller::Opponent, ..Filter::PLAYER };
                on(d, When::EndStep { your_turn_only: true }, vec![opponent], vec![rat]);
                let rats = &[W4cP1Was::Subtype("Rat")];
                let dies = W4cP1When::new(W4cP1Event::Dies, W4cP1Who::Any, W4cP1Whose::Anyone, rats);
                on(d, When::LaneW4cP1(dies), vec![], vec![counters_on(YOUR_CATS)]);
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts.
pub const W4_C_LAST2_SCRIPTED: &[&str] = &[
    "Harmonious Archon",
    "Graaz, Unstoppable Juggernaut",
    "Inkfathom Witch",
    "Mass Diminish",
    "Flatline",
    "The Flesh Is Weak",
    "In Too Deep",
    "Hungry Lynx",
];
