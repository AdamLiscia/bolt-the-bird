//! Part 3, Mac lane PA: library-search families across the playgroup pool (tutors, then ramp
//! sorceries). Card text: assets/CMD_oracle.json. Tests: tests/pg_p3_search.rs. Engine pieces:
//! bolt-core/src/game/lp_pa.rs (`SearchFor::LpPa*`, `SearchTo::LpPa*`, `LpPaEffect`).
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

/// Any creature card.
const CREATURE_CARD: SearchFor = SearchFor::CreatureMvAtLeast(0);

/// "Cycling {cost}": discard it from your hand to draw a card.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Tutors ----
        "Altar of Bone" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature.",
                "Search your library for a creature card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![], vec![search(CREATURE_CARD, SearchTo::Hand)]);
            },
        ),
        "Cruel Tutor" => s(
            &["Search your library for a card, then shuffle and put that card on top. You lose 2 life."],
            |d, _| spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Top), Effect::LoseLife { who: Who::You, n: 2 }]),
        ),
        "Dark Petition" => s(
            &[
                "Search your library for a card, put that card into your hand, then shuffle.",
                "Spell mastery \u{2014} If there are two or more instant and/or sorcery cards in your graveyard, add {B}{B}{B}.",
            ],
            |d, _| {
                let mastery = lane(LpPaEffect::AddManaIfSpellMastery(Color::Black, 3));
                spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Hand), mastery]);
            },
        ),
        "Dina's Guidance" => s(
            &["Search your library for a creature card, reveal it, put it into your hand or graveyard, then shuffle."],
            |d, _| spell(d, vec![], vec![search(CREATURE_CARD, SearchTo::LpPaHold), lane(LpPaEffect::FoundToHandOrGraveyard)]),
        ),
        "Firemind's Foresight" => s(
            &["Search your library for an instant card with mana value 3, reveal it, and put it into your hand. Then repeat this process for instant cards with mana values 2 and 1. Then shuffle."],
            |d, _| {
                let each = [3, 2, 1].map(|mv| search(SearchFor::LpPaInstantMv(mv), SearchTo::Hand));
                spell(d, vec![], each.to_vec());
            },
        ),
        "Illicit Shipment" => s(
            &["Casualty 3", "Search your library for a card, put it into your hand, then shuffle."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::Casualty(3));
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellIfCasualty]);
                spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
            },
        ),
        "Increasing Ambition" => s(
            &[
                "Search your library for a card and put that card into your hand. If this spell was cast from a graveyard, instead search your library for two cards and put those cards into your hand. Then shuffle.",
                "Flashback {7}{B}",
            ],
            |d, _| {
                spell(d, vec![], vec![lane(LpPaEffect::SearchAnyToHandTwoIfFlashback)]);
                d.flashback = ManaCost::parse("{7}{B}");
            },
        ),
        "Insatiable Avarice" => s(
            &[
                "Spree",
                "+ {2} \u{2014} Search your library for a card, then shuffle and put that card on top.",
                "+ {B}{B} \u{2014} Target player draws three cards and loses 3 life.",
            ],
            |d, _| {
                // Spree: one mode for each combination of the + modes, each with their total cost.
                let tutor = search(SearchFor::Any, SearchTo::Top);
                let they = [Effect::Draw { who: Who::TargetPlayer(0), n: 3 }, Effect::LoseLife { who: Who::TargetPlayer(0), n: 3 }];
                d.modes = vec![
                    Ability::new(vec![], vec![tutor]),
                    Ability::new(vec![Filter::PLAYER], they.to_vec()),
                    Ability::new(vec![Filter::PLAYER], vec![tutor, they[0], they[1]]),
                ];
                d.mode_costs = ["{2}", "{B}{B}", "{2}{B}{B}"].map(|c| ManaCost::parse(c).expect("cost")).to_vec();
            },
        ),
        "Long-Term Plans" => s(
            &["Search your library for a card, then shuffle and put that card third from the top."],
            |d, _| spell(d, vec![], vec![search(SearchFor::Any, SearchTo::LpPaThirdFromTop)]),
        ),
        "Personal Tutor" => s(
            &["Search your library for a sorcery card, reveal it, then shuffle and put that card on top."],
            |d, _| spell(d, vec![], vec![search(SearchFor::LpPaSorcery, SearchTo::Top)]),
        ),
        "Profane Tutor" => s(
            &["Suspend 2\u{2014}{1}{B}", "Search your library for a card, put that card into your hand, then shuffle."],
            |d, _| {
                d.zones.no_mana_cost = true;
                spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
                // Suspend: from your hand any time you could cast it (a sorcery), exiled as the cost.
                let n = activated(d, "{1}{B}", false, vec![], vec![Effect::SuspendSource(2)]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Razaketh's Rite" => s(
            &["Search your library for a card, put that card into your hand, then shuffle.", "Cycling {B}"],
            |d, _| {
                spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
                cycling(d, "{B}");
            },
        ),
        "Ringsight" => s(
            &["The Ring tempts you. Search your library for a card that shares a color with a legendary creature you control, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                let tempts = Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts);
                let find = search(SearchFor::LpPaSharesColorWithYourLegendaryCreature, SearchTo::Hand);
                spell(d, vec![], vec![tempts, find]);
            },
        ),
        "Solve the Equation" => s(
            &["Search your library for an instant or sorcery card, reveal it, put it into your hand, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::InstantOrSorcery, SearchTo::Hand)]),
        ),
        "Sylvan Tutor" => s(
            &["Search your library for a creature card, reveal it, then shuffle and put that card on top."],
            |d, _| spell(d, vec![], vec![search(CREATURE_CARD, SearchTo::Top)]),
        ),
        "Whir of Invention" => s(
            &[
                "Improvise",
                "Search your library for an artifact card with mana value X or less, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.mana_ext.improvise = true;
                spell(d, vec![], vec![search(SearchFor::LpPaArtifactMvAtMostX, SearchTo::Battlefield { tapped: false })]);
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (checked by `tests/pg_p3_search.rs`).
pub const PG_P3_SEARCH_SCRIPTED: &[&str] = &[
    // Tutors (parked: Lively Dirge, a two-card total-mana-value return from your graveyard;
    // Beseech the Mirror, bargain; Splinter's Technique, sneak; Bring to Light, converge;
    // Coveted Prize, the party cost reduction and the free cast from hand; Reshape, an X spell
    // with a sacrifice as an additional cost: X spells are cast with `CastX`, which has no
    // sacrifice choice yet)
    "Altar of Bone",
    "Cruel Tutor",
    "Dark Petition",
    "Dina's Guidance",
    "Firemind's Foresight",
    "Illicit Shipment",
    "Increasing Ambition",
    "Insatiable Avarice",
    "Long-Term Plans",
    "Personal Tutor",
    "Profane Tutor",
    "Razaketh's Rite",
    "Ringsight",
    "Solve the Equation",
    "Sylvan Tutor",
    "Whir of Invention",
];
