//! Push 4 core, lane zonecast2: the next spell you cast has cascade, and more ways to cast cards from
//! hand, library, graveyard and exile, on game/w4c_zonecast2.rs and lane E's game/w3c_e.rs.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_zonecast2.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cAEffect, W3cAStat, W3cAWhat, W3cAWho};
use bolt_core::{
    W3cECards, W3cEFrom, W3cEOnce, W3cEWay, W3cEWhile, W4cZonecast2Effect, W4zc2Cards, W4zc2From,
    W4zc2Spells, W4zc2While,
};

fn lane(e: W4cZonecast2Effect) -> Effect {
    Effect::LaneW4cZonecast2(e)
}

/// "The next [such] spell you cast this turn has cascade."
/// `Effect::Cascade` counts {X} as 0 and looks only at the exiled card's own mana value: known
/// faults, for lane bugs. This lane gets the fix with everyone else.
fn next_spell_cascades(d: &mut CardDef, spells: W4zc2Spells) -> Effect {
    let ext = &mut d.mana_ext.w4c_zonecast2;
    ext.on = true;
    ext.cascade = Some(d.triggers.len());
    on(d, When::Never, vec![], vec![Effect::Cascade]);
    lane(W4cZonecast2Effect::NextSpellCascades(spells))
}

/// Ways to cast or play cards, while the permanent is on the battlefield.
fn ways(d: &mut CardDef, ways: Vec<W3cEWay>) {
    d.mana_ext.w4c_zonecast2.on = true;
    d.zones.w3c_e.ways = ways;
}

/// "When this creature enters, target player may put [the partner] into their hand from their
/// library, then shuffle."
fn partner_with(d: &mut CardDef, names: &'static [&'static str]) {
    let find = Effect::SlotPlayerSearches {
        slot: 0,
        what: SearchFor::Named(names),
        to: SearchTo::Hand,
    };
    on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ----- The next spell you cast -----
        // Planeswalking does nothing outside a Planechase game (its rulings).
        "TARDIS" => s(
            &["Whenever this Vehicle attacks, if you control a Time Lord, the next spell you cast this turn has cascade and you may planeswalk.", "Crew 2"],
            |d, _| {
                let next = next_spell_cascades(d, W4zc2Spells::Any);
                // "Lord", because the loader splits the creature type "Time Lord" into two words (no other
                // type has either). Make it "Time Lord" once the loader is fixed.
                conditional(d, When::Attacks, Condition::ControlSubtypeAtLeast("Lord", 1), vec![], vec![next]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Dark Apostle" => s(&["Gift of Chaos — {3}, {T}: The next noncreature spell you cast this turn has cascade."], |d, _| {
            let next = next_spell_cascades(d, W4zc2Spells::Noncreature);
            activated(d, "{3}", true, vec![], vec![next]);
        }),
        "Sloppity Bilepiper" => s(
            &["Jolly Gutpipes — {2}, {T}, Sacrifice a creature: The next creature spell you cast this turn has cascade."],
            |d, _| {
                let next = next_spell_cascades(d, W4zc2Spells::Creature);
                let n = activated(d, "{2}", true, vec![], vec![next]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        // ----- Ways -----
        "One with the Multiverse" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may play lands and cast spells from the top of your library.",
                "Once during each of your turns, you may cast a spell from your hand or the top of your library without paying its mana cost.",
            ],
            |d, _| {
                d.lands_from_top = true; // looking at the top card is information only
                d.top_spells_min_mana_value = Some(0);
                let free = W3cEWay {
                    from: W3cEFrom::W4zc2(W4zc2From::HandOrTop),
                    once: W3cEOnce::EachYourTurn,
                    alternative: true,
                    free: true,
                    ..W3cEWay::NONE
                };
                ways(d, vec![free]);
            },
        ),
        "Exploration Broodship" => s(
            &[
                "Station",
                "3+ | You may play an additional land on each of your turns.",
                "8+ | Flying",
                "Once during each of your turns, you may cast a permanent spell from your graveyard by sacrificing a land in addition to paying its other costs.",
            ],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                // 8+: an artifact creature; flying is printed, and only matters while it's one.
                d.station_creature_at = 8;
                d.keywords = d.keywords.with(Keywords::FLYING);
                let way = W3cEWay {
                    cards: W3cECards::Permanent,
                    once: W3cEOnce::EachYourTurn,
                    while_: W3cEWhile::W4zc2(W4zc2While::SourceKindCounters(8)),
                    sacrifice_land: true,
                    ..W3cEWay::NONE
                };
                ways(d, vec![way]);
                d.mana_ext.w4c_zonecast2.extra_land_at = Some(3);
            },
        ),
        "Coram, the Undertaker" => s(
            &[
                "Coram gets +X/+0, where X is the greatest power among creature cards in all graveyards.",
                "Whenever Coram attacks, each player mills a card.",
                "During each of your turns, you may play a land and cast a spell from among cards in graveyards that were put there from libraries this turn.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.scale = Some(N::GreatestCard(W3cAStat::Power, W3cAWho::Everyone, W3cAWhat::CREATURE).scale());
                let mill = W3cAEffect::Run(N::Fixed(1), bolt_core::game::w3c_a::W3cADo::Mill(W3cAWho::Everyone));
                on(d, When::Attacks, vec![], vec![mill.effect()]);
                let any_graveyard = W3cEWay {
                    from: W3cEFrom::AnyGraveyard,
                    once: W3cEOnce::EachYourTurn,
                    ..W3cEWay::NONE
                };
                let land = W3cEWay {
                    cards: W3cECards::W4zc2(W4zc2Cards::LandMilledThisTurn),
                    lands: true,
                    ..any_graveyard
                };
                let spell = W3cEWay {
                    cards: W3cECards::MilledThisTurn,
                    ..any_graveyard
                };
                ways(d, vec![land, spell]);
            },
        ),
        "Eye of Duskmantle" => s(
            &["You may play lands and cast spells from among cards in your graveyard you've surveilled this turn. If you cast a spell this way, you pay life equal to its mana value rather than paying its mana cost."],
            |d, _| {
                let way = W3cEWay {
                    cards: W3cECards::W4zc2(W4zc2Cards::SurveilledThisTurn),
                    lands: true,
                    alternative: true,
                    life_for_mana: true,
                    ..W3cEWay::NONE
                };
                ways(d, vec![way]);
            },
        ),
        "Whispersteel Dagger" => s(
            &[
                "Equipped creature gets +2/+0.",
                "Whenever equipped creature deals combat damage to a player, you may cast a creature spell from that player's graveyard this turn, and you may spend mana as though it were mana of any color to cast that spell.",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 2, 0, Keywords::NONE);
                let cast = W4cZonecast2Effect::CreatureSpellFromDamagedPlayersGraveyard;
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![lane(cast)]);
                equip(d, "{3}");
            },
        ),
        "Haldan, Avid Arcanist" => s(
            &[
                "Partner with Pako, Arcane Retriever",
                "You may play lands and cast noncreature spells from among cards you exiled that have fetch counters on them, and you may spend mana as though it were mana of any color to cast those spells.",
            ],
            |d, _| {
                partner_with(d, &["Pako, Arcane Retriever"]);
                let way = W3cEWay {
                    from: W3cEFrom::W4zc2(W4zc2From::Fetched),
                    cards: W3cECards::W4zc2(W4zc2Cards::LandOrNoncreature),
                    lands: true,
                    any_color: true,
                    ..W3cEWay::NONE
                };
                ways(d, vec![way]);
            },
        ),
        "Pako, Arcane Retriever" => s(
            &[
                "Partner with Haldan, Avid Arcanist",
                "Whenever Pako attacks, exile the top card of each player's library and put a fetch counter on each of them. Put a +1/+1 counter on Pako for each noncreature card exiled this way.",
            ],
            |d, _| {
                partner_with(d, &["Haldan, Avid Arcanist"]);
                on(d, When::Attacks, vec![], vec![lane(W4cZonecast2Effect::FetchTopOfEachLibrary)]);
            },
        ),
        "Xander's Pact" => s(
            &[
                "Casualty 2",
                "Each opponent exiles the top card of their library. You may cast spells from among those cards this turn. If you cast a spell this way, pay life equal to that spell's mana value rather than pay its mana cost.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::Casualty(2));
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellIfCasualty]);
                spell(d, vec![], vec![lane(W4cZonecast2Effect::CastOpponentsTopsForLife)]);
            },
        ),
        _ => None,
    }
}

/// The cards this module scripts.
pub const W4_C_ZONECAST2_SCRIPTED: &[&str] = &[
    "TARDIS",
    "Dark Apostle",
    "Sloppity Bilepiper",
    "One with the Multiverse",
    "Exploration Broodship",
    "Coram, the Undertaker",
    "Eye of Duskmantle",
    "Whispersteel Dagger",
    "Haldan, Avid Arcanist",
    "Pako, Arcane Retriever",
    "Xander's Pact",
];
