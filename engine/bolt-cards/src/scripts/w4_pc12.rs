//! Cards push 4, lane PC12: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc12.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cATo as To, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::LpOEffect;
use bolt_core::{W3cHCount as Count, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W3cHSet};

/// "Other creatures", anyone's.
const OTHER_CREATURE: Filter = Filter {
    other: true,
    ..CREATURE
};

/// Count on resolution, then do it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The keyword for your attackers as Frontier Warmonger's.
        "Thunderhawk Gunship" => s(
            &[
                "When this Vehicle enters, create two 2/2 white Astartes Warrior creature tokens with vigilance.",
                "Whenever this Vehicle attacks, attacking creatures you control gain flying until end of turn.",
                "Crew 2",
            ],
            |d, t| {
                let def = t.grown("astartes_warrior_2_2_white_vigilance");
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 2 }]);
                let flying = Effect::LaneLpO(LpOEffect::GrantYourAttackersEot(Keywords::FLYING));
                on(d, When::Attacks, vec![], vec![flying]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        // The land's ability as Gift of Paradise's.
        "New Horizons" => s(
            &[
                "Enchant land",
                "When this Aura enters, put a +1/+1 counter on target creature you control.",
                "Enchanted land has \"{T}: Add two mana of any one color.\"",
            ],
            |d, _| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let n = activated(d, "", false, vec![], vec![Effect::AddManaOneColor(2)]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
            },
        ),
        "Ashling the Pilgrim" => s(
            &["{1}{R}: Put a +1/+1 counter on Ashling. If this is the third time this ability has resolved this turn, remove all +1/+1 counters from Ashling, and it deals that much damage to each creature and each player."],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let to = To::EachPlayerAndTheir(W::Everyone, What::CREATURE);
                let hit: &'static Effect = Box::leak(Box::new(run(N::Amount, Do::Damage(to))));
                let effects = vec![
                    Effect::CountersSelf { n: 1 },
                    Effect::StopUnlessNthResolutionThisTurn(3),
                    Effect::LaneW3cH(Op::RemoveAll { from: At::Source, kinds: Kinds::PLUS }),
                    Effect::LaneW3cH(Op::With { count: Count::Removed, e: hit }),
                ];
                activated(d, "{1}{R}", false, vec![], effects);
            },
        ),
        "Lavalanche" => s(
            &["Lavalanche deals X damage to target player or planeswalker and each creature that player or that planeswalker's controller controls."],
            |d, _| {
                let target = Filter { planeswalkers: true, ..Filter::PLAYER };
                // A planeswalker that's a creature too is dealt the damage once.
                let theirs = On::EachBut(0, W::Slot(0), What::CREATURE);
                let effects = vec![
                    run(N::X, Do::Damage(To::Slot(0))),
                    run(N::X, Do::Damage(To::Objects(theirs))),
                ];
                spell(d, vec![target], effects);
            },
        ),
        // "Choose a Background" is a rule of deck building.
        "Burakos, Party Leader" => s(
            &[
                "Burakos is also a Cleric, Rogue, Warrior, and Wizard.",
                "Whenever Burakos attacks, defending player loses X life and you create X Treasure tokens, where X is the number of creatures in your party.",
                "Choose a Background",
            ],
            |d, t| {
                for sub in ["Cleric", "Rogue", "Warrior", "Wizard"] {
                    d.subtypes.push(sub.to_string());
                }
                let lose = run(N::Party, Do::LoseLife(W::About));
                let make = run(N::Party, Do::Tokens { who: W::You, def: t.treasure });
                on(d, When::Attacks, vec![], vec![lose, make]);
            },
        ),
        "Deathbringer Regent" => s(
            &["When this creature enters, if you cast it from your hand and there are five or more other creatures on the battlefield, destroy all other creatures."],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let five = Condition::W3cHAtLeast(Count::Size(W3cHSet::Filter(&OTHER_CREATURE)), 5);
                let when = Condition::Both(Box::new(Condition::CastFromHand), Box::new(five));
                let others = What { other: true, ..What::CREATURE };
                let sweep = W3cAEffect::Destroy(On::Each(W::Everyone, others)).effect();
                conditional(d, When::Enters, when, vec![], vec![sweep]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC12_SCRIPTED: &[&str] = &[
    "Thunderhawk Gunship",
    "New Horizons",
    "Ashling the Pilgrim",
    "Lavalanche",
    "Burakos, Party Leader",
    "Deathbringer Regent",
];
