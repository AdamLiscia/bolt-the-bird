//! Cards push 4, core lane copy2: storm-like copies, copies of cards elsewhere, tokens that enter
//! blocking, and granted replicate (game/w4c_copy2.rs in bolt-core). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_copy2.rs.

use super::*;
use bolt_core::card::W3cEnter;
use bolt_core::effect::{W3cEnterExtra, W3cRider, W4cCopy2Effect, W4cCopy2When};
use bolt_core::LpPbEffect;

const fn fx(e: W4cCopy2Effect) -> Effect {
    Effect::LaneW4cCopy2(e)
}

/// {2}{U}.
const TWO_AND_BLUE: ManaCost = ManaCost {
    generic: 2,
    colored: [0, 1, 0, 0, 0],
    hybrid: [0; 10],
    x: 0,
    twobrid: [0; 5],
    colorless: 0,
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ----------------------------------------------------- storm, gravestorm, loyalty copies
        "Crackling Spellslinger" => s(
            &["When this creature enters, if you cast it, the next instant or sorcery spell you cast this turn has storm."],
            |d, _| on_if(d, Condition::CastIt, vec![], vec![fx(W4cCopy2Effect::NextSpellHasStorm)]),
        ),
        "Follow the Bodies" => s(&["Gravestorm", "Investigate."], |d, t| {
            on(d, When::YouCastThis, vec![], vec![fx(W4cCopy2Effect::CopyGravestorm)]);
            spell(d, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        "Jaya's Phoenix" => s(
            &[
                "Whenever this creature deals combat damage to a player or planeswalker, copy the next loyalty ability you activate this turn when you activate it. You may choose new targets for the copy.",
                "Whenever you cast a planeswalker spell, you may return this card from your graveyard to the battlefield.",
            ],
            |d, _| {
                let hits = When::W4cCopy2(W4cCopy2When::HitsPlayerOrPlaneswalker);
                on(d, hits, vec![], vec![fx(W4cCopy2Effect::CopyNextLoyalty)]);
                let back = vec![
                    Effect::LaneLpPb(LpPbEffect::YouMay),
                    fx(W4cCopy2Effect::ReturnThisFromGraveyard),
                ];
                on(d, When::W4cCopy2(W4cCopy2When::CastPlaneswalkerFromGraveyard), vec![], back);
            },
        ),
        // --------------------------------------------------------- copies of cards elsewhere
        "Nascent Metamorph" => s(
            &["Whenever this creature attacks or blocks, target opponent reveals cards from the top of their library until they reveal a creature card. This creature becomes a copy of that card until end of turn. Then that player puts all cards revealed this way on the bottom of their library in a random order."],
            |d, _| {
                let opponent = Filter { controller: Controller::Opponent, ..Filter::PLAYER };
                for when in [When::Attacks, When::Blocks] {
                    on(d, when, vec![opponent], vec![fx(W4cCopy2Effect::RevealAndBecome(0))]);
                }
            },
        ),
        "Spirit of Resilience" => s(
            &["Whenever one or more cards leave your graveyard, put a +1/+1 counter on this creature, then you may have this creature become a copy of an artifact or creature card from among those cards until end of turn."],
            |d, _| {
                let effects = vec![Effect::CountersSelf { n: 1 }, fx(W4cCopy2Effect::MayBecomeLeftCard)];
                on(d, When::W4cCopy2(W4cCopy2When::CardsLeftYourGraveyard), vec![], effects);
            },
        ),
        "March from Velis Vel" => s(
            &[
                "Choose a nonbasic land type. Each land you control of that type becomes a copy of target creature you control until end of turn and gains haste until end of turn.",
                "Flashback {4}{U}",
            ],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![fx(W4cCopy2Effect::LandsBecome(0))]);
                d.flashback = ManaCost::parse("{4}{U}");
            },
        ),
        "The Master, Formed Anew" => s(
            &[
                "Body Thief — When you cast this spell, you may exile a creature you control and put a takeover counter on it.",
                "You may have The Master enter as a copy of a creature card in exile with a takeover counter on it.",
            ],
            |d, _| {
                on(d, When::YouCastThis, vec![], vec![fx(W4cCopy2Effect::MayExileWithTakeover)]);
                d.gr_pc.w3c_c.enter = Some(W3cEnter {
                    creature: true,
                    artifact: false,
                    land: false,
                    enchantment: false,
                    any: false,
                    yours: None,
                    min_power: None,
                    died_this_turn: false,
                    rider: W3cRider(|_| {}),
                    extra: W3cEnterExtra::None,
                });
                d.gr_pc.w4c_copy2.enter_from_takeover = true;
            },
        ),
        // ------------------------------------------------------------ tokens that enter blocking
        "Mirror Match" => s(
            &[
                "Cast this spell only during the declare blockers step.",
                "For each creature attacking you or a planeswalker you control, create a token that's a copy of that creature and that's blocking that creature. Exile those tokens at end of combat.",
            ],
            |d, _| {
                d.gr_pc.w4c_copy2.only_declare_blockers = true;
                spell(d, vec![], vec![fx(W4cCopy2Effect::BlockWithCopies)]);
            },
        ),
        // ------------------------------------------------------------------ granted to spells
        "Hugh, First of Many" => s(&["Artifact spells you cast have replicate {2}{U}."], |d, _| {
            d.gr_pc.w4c_copy2.grants_replicate = Some(&TWO_AND_BLUE);
        }),
        // Frontline Heroism: [needs:token=1/1 red Soldier with haste] only the token (branch core-w4-tokens,
        // key soldier_1_1_red_haste). Ready to use once it's in the base:
        //
        // "Frontline Heroism" => s(
        //     &[
        //         "When this enchantment enters, create a 1/1 red Soldier creature token with haste.",
        //         "Whenever you cast a spell that targets only a single creature you control, create a 1/1 red Soldier creature token with haste, then copy that spell. The copy targets that token.",
        //     ],
        //     |d, t| {
        //         let soldier = Effect::CreateToken { who: Who::You, def: t.grown("soldier_1_1_red_haste"), n: 1 };
        //         on(d, When::Enters, vec![], vec![soldier]);
        //         let copy = vec![soldier, fx(W4cCopy2Effect::CopyThatSpellOntoCreated)];
        //         on(d, When::W4cCopy2(W4cCopy2When::CastTargetingOneOfYours), vec![], copy);
        //     },
        // ),
        //
        // Wort, the Raidmother: [needs:token=1/1 red and green Goblin Warrior] only the token (branch
        // core-w4-tokens, key goblin_warrior_1_1_red_green). Ready to use once it's in the base:
        //
        // "Wort, the Raidmother" => s(
        //     &[
        //         "When Wort enters, create two 1/1 red and green Goblin Warrior creature tokens.",
        //         "Each red or green instant or sorcery spell you cast has conspire.",
        //     ],
        //     |d, t| {
        //         let def = t.grown("goblin_warrior_1_1_red_green");
        //         on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 2 }]);
        //         d.gr_pc.w4c_copy2.grants_conspire = true;
        //     },
        // ),
        //
        // Infinite Reflection: [needs:copy] the first ability is W3cCEffect::Become; the second needs a
        // question for creatures that enter without being cast: with two of these on different creatures,
        // the player chooses which copy applies last (CR 616.1).
        // Vesuvan Shapeshifter: [needs:facedown] lane facedown first; then "turn this creature face down", the
        // copy question as it's turned face up, and a copy that lasts until it's turned face down.
        _ => None,
    }
}

/// Every card scripted here.
pub const W4_C_COPY2_SCRIPTED: &[&str] = &[
    "Crackling Spellslinger",
    "Follow the Bodies",
    "Jaya's Phoenix",
    "Nascent Metamorph",
    "Spirit of Resilience",
    "March from Velis Vel",
    "The Master, Formed Anew",
    "Mirror Match",
    "Hugh, First of Many",
];
