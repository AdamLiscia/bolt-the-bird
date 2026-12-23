//! Part 3, Mac lane PA: library-search families across the playgroup pool (tutors, then ramp
//! sorceries). Card text: assets/CMD_oracle.json. Tests: tests/pg_p3_search.rs. Engine pieces:
//! bolt-core/src/game/lp_pa.rs (`SearchFor::LpPa*`, `SearchTo::LpPa*`, `LpPaEffect`).
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaCount, LpPaEffect};

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

/// Any creature card.
const CREATURE_CARD: SearchFor = SearchFor::CreatureMvAtLeast(0);

/// "Cycling {cost}": discard it from your hand to draw a card.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
    d.activated[n].cycling = true;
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
        // ---- Ramp sorceries (search for land) ----
        "Aang's Journey" => s(
            &[
                "Kicker {2}",
                "Search your library for a basic land card. If this spell was kicked, instead search your library for a basic land card and a Shrine card. Reveal those cards, put them into your hand, then shuffle.",
                "You gain 2 life.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{2}");
                let gain = Effect::GainLife { who: Who::You, n: 2 };
                spell(d, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand), gain]);
                let shrine = search(SearchFor::Subtype("Shrine"), SearchTo::Hand);
                d.kicked_spell = Some(Ability::new(vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand), shrine, gain]));
            },
        ),
        "Attune with Aether" => s(
            &["Search your library for a basic land card, reveal it, put it into your hand, then shuffle. You get {E}{E} ."],
            |d, _| spell(d, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand), Effect::Energy(2)]),
        ),
        "Boundless Realms" => s(
            &["Search your library for up to X basic land cards, where X is the number of lands you control, put them onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![], vec![lane(LpPaEffect::BasicsTappedPerCount(LpPaCount::Lands))]),
        ),
        "Celebrate the Harvest" => s(
            &["Search your library for up to X basic land cards, where X is the number of different powers among creatures you control. Put those cards onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![], vec![lane(LpPaEffect::BasicsTappedPerCount(LpPaCount::DifferentPowers))]),
        ),
        "Cycle of Renewal" => s(
            &["Sacrifice a land. Search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![], vec![Effect::SacrificeLands(1), basics_tapped(2)]),
        ),
        "Deathsprout" => s(
            &["Destroy target creature. Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![CREATURE], vec![Effect::Destroy(0), basics_tapped(1)]),
        ),
        "Environmental Sciences" => s(
            &["Search your library for a basic land card, reveal it, put it into your hand, then shuffle. You gain 2 life."],
            |d, _| spell(d, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand), Effect::GainLife { who: Who::You, n: 2 }]),
        ),
        "Explosive Vegetation" => s(
            &["Search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![], vec![basics_tapped(2)]),
        ),
        "Far Wanderings" => s(
            &[
                "Search your library for a basic land card, put that card onto the battlefield tapped, then shuffle.",
                "Threshold \u{2014} If there are seven or more cards in your graveyard, instead search your library for up to three basic land cards, put them onto the battlefield tapped, then shuffle.",
            ],
            |d, _| spell(d, vec![], vec![lane(LpPaEffect::BasicTappedThresholdThree)]),
        ),
        "Flare of Cultivation" => s(
            &[
                "You may sacrifice a nontoken green creature rather than pay this spell's mana cost.",
                "Search your library for up to two basic land cards, reveal those cards, put one onto the battlefield tapped and the other into your hand, then shuffle.",
            ],
            |d, _| {
                d.mana_ext.alt_sacrifice_nontoken_color = Some(4);
                spell(d, vec![], vec![basics_tapped(1), search(SearchFor::BasicLand, SearchTo::Hand)]);
            },
        ),
        "Fork in the Road" => s(
            &["Search your library for up to two basic land cards and reveal them. Put one into your hand and the other into your graveyard. Then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand), search(SearchFor::BasicLand, SearchTo::Graveyard)]),
        ),
        "Growth Spasm" => s(
            &["Search your library for a basic land card, put it onto the battlefield tapped, then shuffle. Create a 0/1 colorless Eldrazi Spawn creature token. It has \"Sacrifice this token: Add {C}.\""],
            |d, t| spell(d, vec![], vec![basics_tapped(1), Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 }]),
        ),
        "Harvest Season" => s(
            &["Search your library for up to X basic land cards, where X is the number of tapped creatures you control, put those cards onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![], vec![lane(LpPaEffect::BasicsTappedPerCount(LpPaCount::TappedCreatures))]),
        ),
        "Hour of Promise" => s(
            &["Search your library for up to two land cards, put them onto the battlefield tapped, then shuffle. Then if you control three or more Deserts, create two 2/2 black Zombie creature tokens."],
            |d, t| {
                let lands = Effect::Search { what: SearchFor::Land, to: SearchTo::Battlefield { tapped: true }, n: 2, kicked_n: None };
                let zombies = lane(LpPaEffect::TokensIfControlSubtype { sub: "Desert", at_least: 3, def: t.zombie, n: 2 });
                spell(d, vec![], vec![lands, zombies]);
            },
        ),
        "Into the North" => s(
            &["Search your library for a snow land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::LpPaSnowLand, SearchTo::Battlefield { tapped: true })]),
        ),
        "Lay of the Land" => s(
            &["Search your library for a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]),
        ),
        "Many Partings" => s(
            &["Search your library for a basic land card, reveal it, put it into your hand, then shuffle. Create a Food token."],
            |d, t| spell(d, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand), Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]),
        ),
        "Map the Frontier" => s(
            &["Search your library for up to two basic land cards and/or Desert cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| {
                let what = SearchFor::LpPaBasicLandOr("Desert");
                spell(d, vec![], vec![Effect::Search { what, to: SearchTo::Battlefield { tapped: true }, n: 2, kicked_n: None }]);
            },
        ),
        "Natural Connection" => s(
            &["Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![], vec![basics_tapped(1)]),
        ),
        "Nissa's Expedition" => s(
            &["Convoke", "Search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| {
                d.mana_ext.convoke = true;
                spell(d, vec![], vec![basics_tapped(2)]);
            },
        ),
        "Nissa's Renewal" => s(
            &["Search your library for up to three basic land cards, put them onto the battlefield tapped, then shuffle. You gain 7 life."],
            |d, _| spell(d, vec![], vec![basics_tapped(3), Effect::GainLife { who: Who::You, n: 7 }]),
        ),
        "Path to the Festival" => s(
            &[
                "Search your library for a basic land card, put that card onto the battlefield tapped, then shuffle. Then if there are three or more basic land types among lands you control, scry 1.",
                "Flashback {4}{G}",
            ],
            |d, _| {
                let scry = lane(LpPaEffect::ScryIfBasicLandTypes { types: 3, scry: 1 });
                spell(d, vec![], vec![basics_tapped(1), scry]);
                d.flashback = ManaCost::parse("{4}{G}");
            },
        ),
        "Prishe's Wanderings" => s(
            &["Search your library for a basic land card or Town card, put it onto the battlefield tapped, then shuffle. When you search your library this way, put a +1/+1 counter on target creature you control."],
            |d, _| {
                let find = search(SearchFor::LpPaBasicLandOr("Town"), SearchTo::Battlefield { tapped: true });
                let n = d.triggers.len();
                spell(d, vec![], vec![find, lane(LpPaEffect::Reflexive(n))]);
                on(d, When::Never, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Reshape the Earth" => s(
            &["Search your library for up to ten land cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![], vec![Effect::Search { what: SearchFor::Land, to: SearchTo::Battlefield { tapped: true }, n: 10, kicked_n: None }]),
        ),
        "Search for Tomorrow" => s(
            &["Search your library for a basic land card, put it onto the battlefield, then shuffle.", "Suspend 2\u{2014}{G}"],
            |d, _| {
                spell(d, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: false })]);
                // Suspend: from your hand any time you could cast it (a sorcery), exiled as the cost.
                let n = activated(d, "{G}", false, vec![], vec![Effect::SuspendSource(2)]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Secret Salvage" => s(
            &["Exile target nonland card from your graveyard. Search your library for any number of cards with the same name as that card, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                let card = Filter { nonland_cards: true, ..graveyard_cards(false, Controller::You) };
                spell(d, vec![card], vec![lane(LpPaEffect::ExileSlotSearchSameName(0))]);
            },
        ),
        "Seek the Horizon" => s(
            &["Search your library for up to three basic land cards, reveal them, put them into your hand, then shuffle."],
            |d, _| spell(d, vec![], vec![Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Hand, n: 3, kicked_n: None }]),
        ),
        "Shared Roots" => s(
            &["Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![], vec![basics_tapped(1)]),
        ),
        "Tend the Sprigs" => s(
            &["Search your library for a basic land card, put it onto the battlefield tapped, then shuffle. Then if you control seven or more lands and/or Treefolk, create a 3/4 green Treefolk creature token with reach."],
            |d, t| {
                let tree = lane(LpPaEffect::TokenIfLandsOrSubtype { sub: "Treefolk", at_least: 7, def: t.treefolk_reach_3_4 });
                spell(d, vec![], vec![basics_tapped(1), tree]);
            },
        ),
        "Terramorph" => s(
            &["Search your library for a basic land card, put it onto the battlefield, then shuffle.", "Rebound"],
            |d, _| spell(d, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: false }), Effect::Rebound]),
        ),
        "Traverse the Outlands" => s(
            &["Search your library for up to X basic land cards, where X is the greatest power among creatures you control. Put those cards onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![], vec![lane(LpPaEffect::BasicsTappedPerCount(LpPaCount::GreatestPower))]),
        ),
        "Traverse the Ulvenwald" => s(
            &[
                "Search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "Delirium \u{2014} If there are four or more card types among cards in your graveyard, instead search your library for a creature or land card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| spell(d, vec![], vec![lane(LpPaEffect::BasicOrDeliriumCreatureOrLandToHand)]),
        ),
        "Untamed Wilds" => s(
            &["Search your library for a basic land card, put that card onto the battlefield, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: false })]),
        ),
        "Vastwood Surge" => s(
            &[
                "Kicker {4}",
                "Search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle. If this spell was kicked, put two +1/+1 counters on each creature you control.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{4}");
                spell(d, vec![], vec![basics_tapped(2)]);
                d.kicked_spell = Some(Ability::new(vec![], vec![basics_tapped(2), Effect::CountersAll { who: Who::You, n: 2 }]));
            },
        ),
        "Verdant Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "\u{2022} Put two +1/+1 counters on target creature.",
                "\u{2022} Return target permanent card from your graveyard to your hand.",
                "\u{2022} Search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                // Every multiset of three modes is one mode (10), as Rootcast Apprenticeship. A mode
                // chosen twice has two "target" words; neighbouring slots alternate `other`.
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                let mut sets = Vec::new();
                for a in 0..3 {
                    for b in a..3 {
                        for c in b..3 {
                            let (mut targets, mut effects) = (Vec::new(), Vec::new());
                            for i in [a, b, c] {
                                let slot = targets.len() as u8;
                                let other = slot % 2 == 1;
                                match i {
                                    0 => {
                                        targets.push(Filter { other, ..CREATURE });
                                        effects.push(Effect::Counters { slot, n: 2 });
                                    }
                                    1 => {
                                        targets.push(Filter { other, ..card });
                                        effects.push(Effect::Bounce(slot));
                                    }
                                    _ => effects.push(basics_tapped(1)),
                                }
                            }
                            sets.push(Ability::new(targets, effects));
                        }
                    }
                }
                modes(d, sets);
            },
        ),
        "Viewpoint Synchronization" => s(
            &[
                "Freerunning {2}{G}",
                "Search your library for up to three basic land cards and reveal them. Put two of them onto the battlefield tapped and the other into your hand, then shuffle.",
            ],
            |d, _| {
                d.mana_ext.freerunning = ManaCost::parse("{2}{G}");
                spell(d, vec![], vec![basics_tapped(2), search(SearchFor::BasicLand, SearchTo::Hand)]);
            },
        ),
        // ---- Spree and sacrifice-cost tutors (lane PA, phase 2) ----
        "Lively Dirge" => s(
            &[
                "Spree",
                "+ {1} — Search your library for a card, put it into your graveyard, then shuffle.",
                "+ {2} — Return up to two creature cards with total mana value 4 or less from your graveyard to the battlefield.",
            ],
            |d, _| {
                // Spree (CR 702.172): one mode for each combination of the + modes, in printed
                // order, each with its total additional cost.
                let entomb = search(SearchFor::Any, SearchTo::Graveyard);
                let back = lane(LpPaEffect::ReturnUpToCreaturesTotalMv { n: 2, mv: 4 });
                let cost = |c: &str| ManaCost::parse(c).expect("cost");
                d.modes = vec![
                    Ability::new(vec![], vec![entomb]),
                    Ability::new(vec![], vec![back]),
                    Ability::new(vec![], vec![entomb, back]),
                ];
                d.mode_costs = ["{1}", "{2}", "{3}"].map(cost).to_vec();
            },
        ),
        "Reshape" => s(
            &[
                "As an additional cost to cast this spell, sacrifice an artifact.",
                "Search your library for an artifact card with mana value X or less, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::LpPaSacrificeArtifactX);
                spell(d, vec![], vec![search(SearchFor::LpPaArtifactMvAtMostX, SearchTo::Battlefield { tapped: false })]);
            },
        ),
        "Primal Growth" => s(
            &[
                "Kicker—Sacrifice a creature.",
                "Search your library for a basic land card, put that card onto the battlefield, then shuffle. If this spell was kicked, instead search your library for up to two basic land cards, put them onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::LpPaKickerSacrificeCreature);
                let what = SearchFor::BasicLand;
                let to = SearchTo::Battlefield { tapped: false };
                spell(d, vec![], vec![Effect::Search { what, to, n: 1, kicked_n: Some(2) }]);
            },
        ),
        _ => None,
    }
}

/// "Search your library for up to `n` basic land cards, put them onto the battlefield tapped."
fn basics_tapped(n: u8) -> Effect {
    Effect::Search {
        what: SearchFor::BasicLand,
        to: SearchTo::Battlefield { tapped: true },
        n,
        kicked_n: None,
    }
}

/// Every card this module scripts (checked by `tests/pg_p3_search.rs`).
pub const PG_P3_SEARCH_SCRIPTED: &[&str] = &[
    // Tutors (parked: Splinter's Technique, sneak; Bring to Light, converge;
    // Coveted Prize, the party cost reduction and the free cast from hand)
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
    // Ramp sorceries (parked: Emergent Sequence, the found land becomes a Fractal creature with a
    // counter per land that entered this turn; Land Grant, an alternative cost of revealing a hand
    // with no lands; New Generation's Technique, sneak; Path of the Animist, Will of the
    // Planeswalkers, a planechase vote; Reach the
    // Horizon, basics and/or Towns with different names; Thunderherd Migration, reveal a Dinosaur or
    // pay {1}; Verdant Mastery, one land goes to an opponent the caster chooses)
    "Aang's Journey",
    "Attune with Aether",
    "Boundless Realms",
    "Celebrate the Harvest",
    "Cycle of Renewal",
    "Deathsprout",
    "Environmental Sciences",
    "Explosive Vegetation",
    "Far Wanderings",
    "Flare of Cultivation",
    "Fork in the Road",
    "Growth Spasm",
    "Harvest Season",
    "Hour of Promise",
    "Into the North",
    "Lay of the Land",
    "Many Partings",
    "Map the Frontier",
    "Natural Connection",
    "Nissa's Expedition",
    "Nissa's Renewal",
    "Path to the Festival",
    "Prishe's Wanderings",
    "Reshape the Earth",
    "Search for Tomorrow",
    "Secret Salvage",
    "Seek the Horizon",
    "Shared Roots",
    "Tend the Sprigs",
    "Terramorph",
    "Traverse the Outlands",
    "Traverse the Ulvenwald",
    "Untamed Wilds",
    "Vastwood Surge",
    "Verdant Confluence",
    "Viewpoint Synchronization",
    // Spree and sacrifice costs (lane PA, phase 2)
    "Lively Dirge",
    "Reshape",
    "Primal Growth",
];
