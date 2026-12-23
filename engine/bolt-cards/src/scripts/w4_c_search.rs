//! Cards push 4, lane C_SEARCH: cards unlocked by this lane's piece: library searches with counts and
//! caps worked out on resolution, by each player, or to the top in any order, and new ways to put
//! cards into a library (bolt-core game/w4c_search.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_search.rs.
//!
//! Parked, each with its engine piece built and tested in bolt-core/tests/w4c_search.rs:
//! The Earth King: [needs:token=4/4 green Bear] ready once `bear_4_4_green` is merged:
//!     on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("bear_4_4_green"), n: 1 }]);
//!     on(d, When::W4cSearchYouAttackWithPowerAtLeast(4), vec![], vec![go(W4cSearchEffect::Search(&W4cSearchSpec {
//!         count: W4cSearchCount::Amount,
//!         ..W4cSearchSpec::one(W4cSearchWhat::Card(SearchFor::BasicLand), SearchTo::Battlefield { tapped: true })
//!     }))]);
//! Gate to the Afterlife: [needs:other] "whenever a nontoken creature you control dies" must see creatures that die
//!     at the same time as the Gate leaves (CR 603.10a); `When::AnotherNontokenCreatureYouControlDies` misses them. Else:
//!     on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![gain 1, Effect::MayContinue, draw(1), discard(1)]);
//!     let n = activated(d, "{2}", true, vec![], vec![go(W4cSearchEffect::FromZones(&["God-Pharaoh's Gift"]))]);
//!     d.activated[n].sacrifice_self = true;
//!     d.activated[n].lpa_only_if = Some(Condition::GrPdCreatureCardsInYourGraveyardAtLeast(6));
#![allow(unused_imports)]

use super::*;
use bolt_core::{W4cSearchCount, W4cSearchEffect, W4cSearchSpec, W4cSearchTo, W4cSearchWhat, W4cSearchWho};

fn go(e: W4cSearchEffect) -> Effect {
    Effect::LaneW4cSearch(e)
}

/// "Search your library for any number of [sub] cards, reveal them, then shuffle and put those cards
/// on top in any order."
const fn recruits(sub: &'static str) -> W4cSearchSpec {
    W4cSearchSpec {
        who: W4cSearchWho::You,
        what: W4cSearchWhat::Card(SearchFor::Subtype(sub)),
        count: W4cSearchCount::AnyNumber,
        to: W4cSearchTo::TopInAnyOrder,
        source_to_bottom: false,
    }
}

const GRIM_SERVANT: W4cSearchSpec = W4cSearchSpec::one(
    W4cSearchWhat::ManaValueAtMostDevotion([false, false, true, false, false]),
    SearchTo::Hand,
);

const FIELD_OF_RUIN: W4cSearchSpec = W4cSearchSpec {
    who: W4cSearchWho::EachPlayer,
    ..W4cSearchSpec::one(
        W4cSearchWhat::Card(SearchFor::BasicLand),
        SearchTo::Battlefield { tapped: false },
    )
};

const NISSAS_PILGRIMAGE: W4cSearchSpec = W4cSearchSpec {
    who: W4cSearchWho::You,
    what: W4cSearchWhat::Card(SearchFor::LandTypes {
        types: [false, false, false, false, true],
        basic: true,
    }),
    count: W4cSearchCount::SpellMastery { usual: 2, mastery: 3 },
    to: W4cSearchTo::OneThenHand { tapped: true },
    source_to_bottom: false,
};

const GOBLIN_RECRUITER: W4cSearchSpec = recruits("Goblin");
const DWARVEN_RECRUITER: W4cSearchSpec = recruits("Dwarf");

const CABBAGE_MERCHANT: W4cSearchSpec = W4cSearchSpec {
    source_to_bottom: true,
    ..W4cSearchSpec::one(
        W4cSearchWhat::Card(SearchFor::BasicLand),
        SearchTo::Battlefield { tapped: true },
    )
};

const ORESKOS_EXPLORER: W4cSearchSpec = W4cSearchSpec {
    count: W4cSearchCount::PlayersWithMoreLands,
    ..W4cSearchSpec::one(W4cSearchWhat::Card(SearchFor::Subtype("Plains")), SearchTo::Hand)
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Searches ----
        "Grim Servant" => s(
            &["When this creature enters, search your library for a card with mana value less than or equal to your devotion to black, reveal it, put it into your hand, then shuffle. You lose 3 life."],
            |d, _| {
                let lose = Effect::LoseLife { who: Who::You, n: 3 };
                on(d, When::Enters, vec![], vec![go(W4cSearchEffect::Search(&GRIM_SERVANT)), lose]);
            },
        ),
        "Field of Ruin" => s(
            &[
                "{T}: Add {C}.",
                "{2}, {T}, Sacrifice this land: Destroy target nonbasic land an opponent controls. Each player searches their library for a basic land card, puts it onto the battlefield, then shuffles.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let land = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    nonbasic: true,
                    controller: Controller::Opponent,
                    ..Filter::ANY
                };
                let search = go(W4cSearchEffect::Search(&FIELD_OF_RUIN));
                let n = activated(d, "{2}", true, vec![land], vec![Effect::Destroy(0), search]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Nissa's Pilgrimage" => s(
            &[
                "Search your library for up to two basic Forest cards, reveal those cards, and put one onto the battlefield tapped and the rest into your hand. Then shuffle.",
                "Spell mastery — If there are two or more instant and/or sorcery cards in your graveyard, search your library for up to three basic Forest cards instead of two.",
            ],
            |d, _| spell(d, vec![], vec![go(W4cSearchEffect::Search(&NISSAS_PILGRIMAGE))]),
        ),
        "Goblin Recruiter" => s(
            &["When this creature enters, search your library for any number of Goblin cards, reveal them, then shuffle and put those cards on top in any order."],
            |d, _| on(d, When::Enters, vec![], vec![go(W4cSearchEffect::Search(&GOBLIN_RECRUITER))]),
        ),
        "Dwarven Recruiter" => s(
            &["When this creature enters, search your library for any number of Dwarf cards, reveal them, then shuffle and put those cards on top in any order."],
            |d, _| on(d, When::Enters, vec![], vec![go(W4cSearchEffect::Search(&DWARVEN_RECRUITER))]),
        ),
        "Unlucky Cabbage Merchant" => s(
            &[
                "When this creature enters, create a Food token.",
                "Whenever you sacrifice a Food, you may search your library for a basic land card and put it onto the battlefield tapped. If you search your library this way, put this creature on the bottom of its owner's library, then shuffle.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                let search = go(W4cSearchEffect::Search(&CABBAGE_MERCHANT));
                may(d, When::YouSacrificeSubtype("Food"), vec![], vec![search]);
            },
        ),
        "Oreskos Explorer" => s(
            &["When this creature enters, search your library for up to X Plains cards, where X is the number of players who control more lands than you. Reveal those cards, put them into your hand, then shuffle."],
            |d, _| on(d, When::Enters, vec![], vec![go(W4cSearchEffect::Search(&ORESKOS_EXPLORER))]),
        ),
        // ---- Into libraries ----
        "Memory Lapse" => s(
            &["Counter target spell. If that spell is countered this way, put it on top of its owner's library instead of into that player's graveyard."],
            |d, _| spell(d, vec![SPELL], vec![go(W4cSearchEffect::CounterToTopOfLibrary(0))]),
        ),
        "Oblation" => s(
            &["The owner of target nonland permanent shuffles it into their library, then draws two cards."],
            |d, _| {
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                spell(d, vec![nonland], vec![go(W4cSearchEffect::OwnerShufflesInThenDraws { slot: 0, draw: 2 })]);
            },
        ),
        "Elixir of Immortality" => s(
            &["{2}, {T}: You gain 5 life. Shuffle this artifact and your graveyard into their owner's library."],
            |d, _| {
                let gain = Effect::GainLife { who: Who::You, n: 5 };
                activated(d, "{2}", true, vec![], vec![gain, go(W4cSearchEffect::ShuffleSourceAndGraveyardIn)]);
            },
        ),
        "Portent" => s(
            &[
                "Look at the top three cards of target player's library, then put them back in any order. You may have that player shuffle.",
                "Draw a card at the beginning of the next turn's upkeep.",
            ],
            |d, _| {
                let trigger = d.triggers.len();
                let effects = [
                    W4cSearchEffect::LookAtTopReorder { slot: 0, n: 3 },
                    W4cSearchEffect::MayHaveShuffle(0),
                    W4cSearchEffect::AtNextTurnsUpkeep { trigger },
                ];
                spell(d, vec![Filter::PLAYER], effects.map(go).to_vec());
                on(d, When::Never, vec![], vec![draw(1)]); // only from the delayed entry
            },
        ),
        "Lim-Dûl's Vault" => s(
            &["Look at the top five cards of your library. As many times as you choose, you may pay 1 life, put those cards on the bottom of your library in any order, then look at the top five cards of your library. Then shuffle and put the last cards you looked at this way on top in any order."],
            |d, _| spell(d, vec![], vec![go(W4cSearchEffect::LookPayLifeRepeat { n: 5, life: 1 })]),
        ),
        _ => None,
    }
}

pub const W4_C_SEARCH_SCRIPTED: &[&str] = &[
    "Grim Servant",
    "Field of Ruin",
    "Nissa's Pilgrimage",
    "Goblin Recruiter",
    "Dwarven Recruiter",
    "Unlucky Cabbage Merchant",
    "Oreskos Explorer",
    "Memory Lapse",
    "Oblation",
    "Elixir of Immortality",
    "Portent",
    "Lim-Dûl's Vault",
];
