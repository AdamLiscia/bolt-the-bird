//! Cards push 4, lane set2: cards built from pieces lanes p4 (the top cards of a library) and p910 (event
//! triggers) made, with core lanes A, D and H. Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_set2.rs.
//!
//! Known limits, both in older code that live cards share:
//! - Jar of Eyeballs: `W3cHFrom::Source` (game/w3c_h.rs) doesn't check that the source is still the same
//!   object, so a Jar that left and came back with its trigger on the stack gets the counters; it should
//!   get none (CR 400.7).
//! - Lattice Library: `enters_with_x_kind_counters` (game.rs) ignores Doubling Season and the like (and
//!   "can't have counters"), so with X = 3 it enters with 3 study counters, not 6 (CR 122.6).

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cAStat, W3cAWhat, W3cAWho};
use bolt_core::{
    W3cDAmount, W3cDSpellCost, W3cDSpells, W3cHEffect, W3cHFrom, W3cHKinds, W4cP4Count as N, W4cP4Effect,
    W4cP4From as From, W4cP4How as How, W4cP4HowMany as Many, W4cP4Look, W4cP4Match as M, W4cP4Rest as Rest,
    W4cP4Take as Take, W4cP4To as To, W4cP4Who as Whose, W4cP910When, W4cSet2Effect,
};

/// `Effect::LaneW4cP4(Look(..))` of a constant [`W4cP4Look`] with one take from your own library.
macro_rules! look {
    ($how:expr, $from:expr, $take:expr, $rest:expr) => {{
        const TAKES: &[Take] = &[$take];
        const LOOK: &W4cP4Look = &W4cP4Look {
            who: Whose::You,
            from: $from,
            how: $how,
            takes: TAKES,
            rest: $rest,
        };
        Effect::LaneW4cP4(W4cP4Effect::Look(LOOK))
    }};
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Jar of Eyeballs" => s(
            &[
                "Whenever a creature you control dies, put two eyeball counters on this artifact.",
                "{3}, {T}, Remove all eyeball counters from this artifact: Look at the top X cards of your library, where X is the number of eyeball counters removed this way. Put one of them into your hand and the rest on the bottom of your library in any order.",
            ],
            |d, _| {
                // Eyeball counters are its own named kind (`Object::kind_counters`).
                d.lp_pb.w3c_h.on = true;
                let put = W3cHEffect::Put { on: W3cHFrom::Source, kind: W3cHKinds::OWN, n: 2 };
                on(d, When::CreatureYouControlDies, vec![], vec![Effect::LaneW3cH(put)]);
                let top = look!(How::Look, From::Top(N::X), Take::new(Many::Exactly(1), M::Any, To::Hand), Rest::BottomAnyOrder);
                let n = activated(d, "{3}", true, vec![], vec![top]);
                d.activated[n].w3c_h.remove_all = Some(W3cHKinds::OWN);
            },
        ),
        "Picklock Prankster // Free the Fae" => s(
            &[
                "Omen: Mill four cards. Then put an instant, sorcery, or Faerie card from among the milled cards into your hand.",
            ],
            |d, _| {
                const FOUND: M = M::AnyOf(&[M::Instant, M::Sorcery, M::Subtype("Faerie")]);
                let four = look!(How::Mill, From::Top(N::Fixed(4)), Take::new(Many::Exactly(1), FOUND, To::Hand), Rest::Stay);
                omen(d, Ability::new(vec![], vec![four]));
                d.adventure = true;
            },
        ),
        "McCoy, Not a Bricklayer" => s(
            &[
                "Whenever McCoy or another Doctor you control enters, put a +1/+1 counter on each creature you control.",
                "Creatures you control with counters on them have lifelink.",
            ],
            |d, _| {
                for when in [When::Enters, When::AnotherYouControlEntersWithAnySubtype(&["Doctor"])] {
                    on(d, when, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
                }
                static_on(d, Scope::W4cP910YourCreaturesWithAnyCounter, false, Keywords::LIFELINK);
            },
        ),
        "Sam Kirk, Xenoanthropologist" => s(
            &["Whenever an opponent casts a creature spell, investigate."],
            |d, t| {
                let when = When::W4cP910(W4cP910When::OpponentCastsCreatureSpell);
                on(d, when, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
            },
        ),
        "Boromir, Gondor's Hope" => s(
            &[
                "Whenever Boromir enters or attacks, look at the top six cards of your library. You may reveal a Human or artifact card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                const FOUND: M = M::AnyOf(&[M::Subtype("Human"), M::Artifact]);
                let six = look!(How::Look, From::Top(N::Fixed(6)), Take::new(Many::UpTo(1), FOUND, To::Hand), Rest::BottomRandom);
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![six]);
                }
            },
        ),
        "Deploy the Gatewatch" => s(
            &[
                "Look at the top seven cards of your library. Put up to two planeswalker cards from among them onto the battlefield. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                let seven = look!(How::Look, From::Top(N::Fixed(7)), Take::new(Many::UpTo(2), M::Planeswalker, To::Battlefield), Rest::BottomRandom);
                spell(d, vec![], vec![seven]);
            },
        ),
        "Lattice Library" => s(
            &[
                "This enchantment enters with X study counters on it.",
                "When this enchantment enters and whenever you cast your first spell with {X} in its mana cost each turn, create a 0/0 green and blue Fractal creature token. Put a number of +1/+1 counters on it equal to the number of study counters on this enchantment.",
            ],
            |d, t| {
                // Study counters are its own named kind; core lane H clears them as it leaves (CR 122.2)
                // and remembers how many there were.
                d.lp_pb.w3c_h.on = true;
                d.mana_ext.enters_with_x_kind_counters = true;
                let fractal = Effect::CreateToken { who: Who::You, def: t.grown("fractal"), n: 1 };
                let grow = Effect::LaneW4cSet2(W4cSet2Effect::OwnCountersOnCreated);
                for when in [When::Enters, When::W4cP910(W4cP910When::YouCastFirstXSpellEachTurn)] {
                    on(d, when, vec![], vec![fractal, grow]);
                }
            },
        ),
        "Glint Raker" => s(
            &[
                "This creature gets +X/+0, where X is the greatest mana value among artifacts you control.",
                "Whenever this creature deals combat damage to a player, you may reveal that many cards from the top of your library. Put an artifact card revealed this way into your hand and the rest into your graveyard.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                let greatest = W3cACount::Greatest(W3cAStat::ManaValue, W3cAWho::You, W3cAWhat::ARTIFACT);
                (st.power, st.toughness, st.scale) = (1, 0, Some(greatest.scale()));
                let top = look!(How::Reveal, From::Top(N::Amount), Take::new(Many::Exactly(1), M::Artifact, To::Hand), Rest::Graveyard);
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![top]);
            },
        ),
        "Sly Instigator" => s(
            &["{U}, {T}: Until your next turn, target creature an opponent controls can't be blocked. Goad that creature."],
            |d, _| {
                let evade = W4cP4Effect::GrantUntilYourNextTurn { slot: 0, keywords: Keywords::UNBLOCKABLE };
                activated(d, "{U}", true, vec![OPP_CREATURE], vec![Effect::LaneW4cP4(evade), Effect::Goad(0)]);
            },
        ),
        "Harper Recruiter" => s(
            &[
                "Whenever this creature attacks, look at the top four cards of your library. You may reveal a Cleric card, a Rogue card, a Warrior card, and/or a Wizard card from among them and put those cards into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                const KINDS: &[M] = &[
                    M::Subtype("Cleric"),
                    M::Subtype("Rogue"),
                    M::Subtype("Warrior"),
                    M::Subtype("Wizard"),
                ];
                let four = look!(How::Look, From::Top(N::Fixed(4)), Take::new(Many::OneForEach { kinds: KINDS, least: 0 }, M::AnyOf(KINDS), To::Hand), Rest::BottomRandom);
                on(d, When::Attacks, vec![], vec![four]);
            },
        ),
        "Time Lord Regeneration" => s(
            &[
                "Until end of turn, target Time Lord you control gains \"When this creature dies, reveal cards from the top of your library until you reveal a Time Lord creature card. Put that card onto the battlefield and the rest on the bottom of your library in a random order.\"",
            ],
            |d, _| {
                // The card data splits subtypes at spaces, so a Time Lord is a "Time" and a "Lord"; no
                // other creature type has the word "Time".
                let time_lord = Filter { subtype: Some("Time"), ..YOUR_CREATURE };
                // The creature's own trigger: whoever controlled it last digs in their library.
                let grant = W4cSet2Effect::GrantDiesTriggerToCreature { slot: 0, trigger: 0 };
                spell(d, vec![time_lord], vec![Effect::LaneW4cSet2(grant)]);
                const FOUND: M = M::All(&[M::Creature, M::Subtype("Time")]);
                let dig = look!(How::Reveal, From::Until(FOUND, N::Fixed(1)), Take::new(Many::All, FOUND, To::Battlefield), Rest::BottomRandom);
                on(d, When::Never, vec![], vec![dig]);
            },
        ),
        "Artificer Class" => s(
            &[
                "The first artifact spell you cast each turn costs {1} less to cast.",
                "{1}{U}: Level 2",
                "When this Class becomes level 2, reveal cards from the top of your library until you reveal an artifact card. Put that card into your hand and the rest on the bottom of your library in a random order.",
                "{5}{U}: Level 3",
                "At the beginning of your end step, create a token that's a copy of target artifact you control.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost {
                    first_each_turn: true,
                    ..W3cDSpellCost::less(W3cDSpells::Artifact, W3cDAmount::Flat(1))
                });
                for (cost, level) in [("{1}{U}", 2), ("{5}{U}", 3)] {
                    let n = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(level)]);
                    d.activated[n].sorcery = true;
                    d.activated[n].level_up_to = level;
                }
                let dig = look!(How::Reveal, From::Until(M::Artifact, N::Fixed(1)), Take::new(Many::All, M::Artifact, To::Hand), Rest::BottomRandom);
                on(d, When::ClassBecomesLevel(2), vec![], vec![dig]);
                let copy = Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false };
                let yours = ARTIFACT.controlled_by(Controller::You);
                // Not an intervening "if": it still resolves if the Class is gone by then (CR 113.7a).
                on(d, When::W4cSet2EndStepAtLevel(3), vec![yours], vec![copy]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_SET2_SCRIPTED: &[&str] = &[
    "Jar of Eyeballs",
    "Picklock Prankster // Free the Fae",
    "McCoy, Not a Bricklayer",
    "Sam Kirk, Xenoanthropologist",
    "Boromir, Gondor's Hope",
    "Deploy the Gatewatch",
    "Lattice Library",
    "Glint Raker",
    "Sly Instigator",
    "Harper Recruiter",
    "Time Lord Regeneration",
    "Artificer Class",
];
