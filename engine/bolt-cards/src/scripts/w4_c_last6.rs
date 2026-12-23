//! Push 4 core, lane LAST6: the last cards some precon decks lack (bolt-core
//! src/game/w4c_last6.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_last6.rs.

use super::*;
use bolt_core::game::w4c_dmgtrig2::{ExcessDeal, W4cDmgtrig2Effect};
use bolt_core::{
    W3cEFrom, W3cEOnce, W3cEWay, W3cEWhile, W4cAslEffect, W4cAslFrom, W4cAslKind, W4cAslPut, W4cTypes2Effect,
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Eldrazi Displacer" => s(
            &[
                "Devoid",
                "{2}{C}: Exile another target creature, then return it to the battlefield tapped under its owner's control.",
            ],
            |d, _| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                let another = Filter { other: true, ..CREATURE };
                let blink = Effect::LaneW4cAsl(W4cAslEffect::BlinkTapped(0));
                activated(d, "{2}{C}", false, vec![another], vec![blink]);
            },
        ),
        "Riveteers Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "\u{2022} You draw a card and you lose 1 life.",
                "\u{2022} Riveteers Confluence deals 1 damage to each creature and planeswalker you don't control.",
                "\u{2022} You may put a land card from your hand or graveyard onto the battlefield tapped.",
            ],
            |d, _| {
                // Every multiset of three modes is one mode (10), as Verdant Confluence.
                let mut sets = Vec::new();
                for a in 0..3 {
                    for b in a..3 {
                        for c in b..3 {
                            let mut effects = Vec::new();
                            for i in [a, b, c] {
                                match i {
                                    0 => effects.extend([draw(1), Effect::LoseLife { who: Who::You, n: 1 }]),
                                    1 => effects.push(Effect::DamageEachOpponentAndTheirs {
                                        amount: 1,
                                        player: false,
                                        planeswalkers: true,
                                    }),
                                    _ => {
                                        let land = W4cAslPut {
                                            tapped: true,
                                            ..W4cAslPut::one(&[W4cAslKind::Land], W4cAslFrom::YourHandOrGraveyard)
                                        };
                                        effects.push(Effect::LaneW4cAsl(W4cAslEffect::Put(land)));
                                    }
                                }
                            }
                            sets.push(Ability::new(vec![], effects));
                        }
                    }
                }
                modes(d, sets);
            },
        ),
        // A Room (CR 709.5), as Bottomless Pool // Locker Room.
        "Cramped Vents // Access Maze" => s(
            &[
                "When you unlock this door, this Room deals 6 damage to target creature an opponent controls. You gain life equal to the excess damage dealt this way.",
                "Split: Once during each of your turns, you may cast a spell from your hand by paying life equal to its mana value rather than paying its mana cost.",
            ],
            |d, _| {
                d.zones.room = true;
                d.zones.w4c_dmgtrig2 = true;
                omen(d, Ability::new(vec![], vec![]));
                let excess = Effect::LaneW4cDmgtrig2(W4cDmgtrig2Effect::ExcessThen {
                    deal: ExcessDeal::Damage { slot: 0, n: 6 },
                    then: &[Effect::GainLifeAmount],
                });
                d.triggers.push(Trigger {
                    when: When::UnlockThisDoor(0),
                    ability: Ability::new(vec![OPP_CREATURE], vec![excess]),
                });
                d.zones.w3c_e.ways = vec![W3cEWay {
                    from: W3cEFrom::W4cLast6YourHand,
                    once: W3cEOnce::EachYourTurn,
                    while_: W3cEWhile::W4cLast6DoorUnlocked(1),
                    alternative: true,
                    ..W3cEWay::NONE
                }];
            },
        ),
        "Blink" => s(
            &[
                "I, III \u{2014} Choose target creature. Its owner shuffles it into their library, then investigates.",
                "II, IV \u{2014} Create a 2/2 black Alien Angel artifact creature token with first strike, vigilance, and \"Whenever an opponent casts a creature spell, this token isn't a creature until end of turn.\"",
            ],
            |d, t| {
                for n in [1, 3] {
                    let gone = Effect::LaneW4cTypes2(W4cTypes2Effect::OwnerShufflesAwayInvestigates { slot: 0, clue: t.clue });
                    chapter(d, n, Ability::new(vec![CREATURE], vec![gone]));
                }
                let angel = t.grown("alien_angel_2_2_black_first_strike_vigilance");
                for n in [2, 4] {
                    chapter(d, n, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: angel, n: 1 }]));
                }
            },
        ),
        _ => None,
    }
}

/// The cards this module scripts.
pub const W4_C_LAST6_SCRIPTED: &[&str] = &[
    "Eldrazi Displacer",
    "Riveteers Confluence",
    "Cramped Vents // Access Maze",
    "Blink",
];
