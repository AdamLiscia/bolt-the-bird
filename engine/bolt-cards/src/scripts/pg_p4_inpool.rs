//! Part 4 (lane PD): the last in-pool cards still unsupported on p2-r4 that the 973 NL and precon
//! decks use (f3's round-5 list, 2026-12-08). Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_p4_inpool.rs. Engine pieces: bolt-core/src/game/lp_pd.rs.

use super::*;
use bolt_core::{LpPbEffect, LpPdEffect, Reduction};

fn lane(e: LpPdEffect) -> Effect {
    Effect::LaneLpPd(e)
}

fn pb(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

const YOUR_CREATURE_CARD: Filter = graveyard_cards(true, Controller::You);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- lands ----
        "Mines of Moria" => s(
            &[
                "Mines of Moria enters tapped unless you control a legendary creature.",
                "{T}: Add {R}.",
                "{3}{R}, {T}, Exile three cards from your graveyard: Create two Treasure tokens.",
            ],
            |d, t| {
                d.mana_ext.enters_tapped_unless_legendary_creature = true;
                d.mana = Some(ManaSource::of(&[Color::Red]));
                let treasures = Effect::CreateToken { who: Who::You, def: t.treasure, n: 2 };
                let n = activated(d, "{3}{R}", true, vec![], vec![treasures]);
                // The player names the three cards: forage's machinery without the Food (lp_hz.rs).
                d.activated[n].forage = true;
                d.lp_hz.forage_named = true;
                d.lp_pd.forage_cards_only = true;
            },
        ),
        "Temple of the Dragon Queen" => s(
            &[
                "As this land enters, you may reveal a Dragon card from your hand. This land enters tapped unless you revealed a Dragon card this way or you control a Dragon.",
                "As this land enters, choose a color.",
                "{T}: Add one mana of the chosen color.",
            ],
            |d, _| {
                d.lp_pd.enters_tapped_unless_reveal_or_control = Some("Dragon");
                d.choose_color = true;
                d.lp_pd.as_enters_any_way = true; // CR 614.12: however it enters
                d.mana_of_chosen_color = true;
            },
        ),
        "Realm of Koh" => s(
            &[
                "This land enters tapped unless you control a basic land.",
                "{T}: Add {B}.",
                "{3}{B}, {T}: Create a 1/1 colorless Spirit creature token with \"This token can't block or be blocked by non-Spirit creatures.\"",
            ],
            |d, t| {
                d.enters_tapped_unless_basics = 1;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                activated(d, "{3}{B}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit_koh, n: 1 }]);
            },
        ),
        "The Lonely Mountain" => s(
            &[
                "This land enters tapped unless you control an Equipment.",
                "{4}{R}, {T}: Create a 2/2 red Dwarf creature token. This ability costs {1} less to activate for each Equipment you control. Activate only as a sorcery.",
            ],
            |d, t| {
                d.enters_tapped_unless = Some(["Equipment", "Equipment"]);
                d.mana = Some(ManaSource::of(&[Color::Red])); // its Mountain type (CR 305.6)
                let n = activated(d, "{4}{R}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.dwarf_red, n: 1 }]);
                d.activated[n].lppb_less_per_subtype = Some("Equipment");
                d.activated[n].sorcery = true;
            },
        ),
        // ---- artifacts ----
        "The Mind Stone" => s(
            &[
                "{T}: Add {W}.",
                "{5}{W}, {T}: Harness The Mind Stone.",
                "\u{221e} \u{2014} At the beginning of your end step, exile up to one other target nonland permanent you control, then return that card to the battlefield under its owner's control.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::White]));
                activated(d, "{5}{W}", true, vec![], vec![pb(LpPbEffect::Harness)]);
                let other = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    controller: Controller::You,
                    other: true,
                    ..Filter::ANY
                };
                let mut ability = Ability::new(vec![other], vec![Effect::BlinkSlot(0)]);
                ability.condition = Some(Condition::LpPbHarnessed);
                ability.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
            },
        ),
        "Chromatic Sphere" => s(
            &["{1}, {T}, Sacrifice this artifact: Add one mana of any color. Draw a card."],
            |d, _| {
                // As Lotus-style abilities that also draw: an activated ability (docs/tdm-lane-b.md).
                let n = activated(d, "{1}", true, vec![], vec![Effect::AddManaAnyColor, draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- spells ----
        "Thunderherd Migration" => s(
            &[
                "As an additional cost to cast this spell, reveal a Dinosaur card from your hand or pay {1}.",
                "Search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.behold = Behold::OrPay(ManaCost { generic: 1, ..ManaCost::default() });
                d.mana_ext.behold_subtype = Some("Dinosaur");
                d.lp_pd.behold_reveal_only = true;
                spell(d, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
            },
        ),
        "Heroic Return" => s(
            &[
                "This spell costs {2} less to cast if a creature is attacking you.",
                "Return target creature card from your graveyard to the battlefield. If a Hero enters this way, it enters with two additional +1/+1 counters on it.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::LpPdIfCreatureAttackingYou(2));
                let back = lane(LpPdEffect::ReanimateWithCounters { slot: 0, n: 2, only_subtype: Some("Hero") });
                spell(d, vec![YOUR_CREATURE_CARD], vec![back]);
            },
        ),
        "Prison Break" => s(
            &[
                "Return target creature card from your graveyard to the battlefield with an additional +1/+1 counter on it.",
                "Mayhem {3}{B}",
            ],
            |d, _| {
                let back = lane(LpPdEffect::ReanimateWithCounters { slot: 0, n: 1, only_subtype: None });
                spell(d, vec![YOUR_CREATURE_CARD], vec![back]);
                d.lp_pb.mayhem = ManaCost::parse("{3}{B}");
            },
        ),
        "Writ of Return" => s(
            &["Return target creature card from your graveyard to the battlefield tapped.", "Cipher"],
            |d, _| {
                spell(d, vec![YOUR_CREATURE_CARD], vec![Effect::ReanimateTapped(0), pb(LpPbEffect::Cipher)]);
                // CR 702.99a: the encoded creature's "may cast a copy" ability, fired by game/lp_pb.rs.
                on(d, When::LpPbEncodedCreatureHit, vec![], vec![pb(LpPbEffect::CastCipherCopy)]);
            },
        ),
        // ---- batch B ----
        "Coiling Rebirth" => s(
            &[
                "Gift a card",
                "Return target creature card from your graveyard to the battlefield. Then if the gift was promised and that creature isn't legendary, create a token that's a copy of that creature, except it's 1/1.",
            ],
            |d, _| {
                d.mp_pc.role = bolt_core::MpPcRole::GiftOpponent; // multiplayer: game/mp_pc.rs
                // Gift: an optional free additional cost, cast with `Action::CastKicked` (CR 702.174).
                d.kicker = ManaCost::parse("{0}");
                spell(d, vec![YOUR_CREATURE_CARD], vec![Effect::Reanimate(0)]);
                d.kicked_spell = Some(Ability::new(
                    vec![YOUR_CREATURE_CARD],
                    vec![
                        Effect::Draw { who: Who::EachOpponent, n: 1 },
                        lane(LpPdEffect::ReanimateThenOneOneCopyIfNonlegendary(0)),
                    ],
                ));
            },
        ),
        "Graveyard Shift" => s(
            &[
                "This spell has flash as long as there are five or more mana values among cards in your graveyard.",
                "Return target creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.lp_pd.flash_if_graveyard_mana_values = 5;
                spell(d, vec![YOUR_CREATURE_CARD], vec![Effect::Reanimate(0)]);
            },
        ),
        "Thwart the Grave" => s(
            &[
                "This spell costs {1} less to cast for each creature in your party.",
                "Return target creature card and up to one target Cleric, Rogue, Warrior, or Wizard creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::LpPdPerPartyMember);
                let party = Filter { subtypes_any: &["Cleric", "Rogue", "Warrior", "Wizard"], ..YOUR_CREATURE_CARD };
                spell(d, vec![YOUR_CREATURE_CARD, party], vec![Effect::Reanimate(0), Effect::Reanimate(1)]);
                d.spell.as_mut().expect("just set").min_targets = Some(1); // "up to one" (CR 115.1)
            },
        ),
        "Coveted Prize" => s(
            &[
                "This spell costs {1} less to cast for each creature in your party.",
                "Search your library for a card, put it into your hand, then shuffle. If you have a full party, you may cast a spell with mana value 4 or less from your hand without paying its mana cost.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::LpPdPerPartyMember);
                spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Hand), lane(LpPdEffect::MayCastFromHandFreeIfFullParty(4))]);
            },
        ),
        "Land Grant" => s(
            &[
                "If you have no land cards in hand, you may reveal your hand rather than pay this spell's mana cost.",
                "Search your library for a Forest card, reveal that card, put it into your hand, then shuffle.",
            ],
            |d, _| {
                // Revealing hides nothing here: every hand is already the engine's.
                d.mana_ext.alt_cost_ext =
                    Some(bolt_core::card::AltCostExt { no_land_cards_in_hand: true, ..Default::default() });
                let forest = SearchFor::LandTypes { types: [false, false, false, false, true], basic: false };
                spell(d, vec![], vec![search(forest, SearchTo::Hand)]);
            },
        ),
        "Reach the Horizon" => s(
            &["Search your library for up to two basic land cards and/or Town cards with different names, put them onto the battlefield tapped, then shuffle."],
            |d, _| {
                let what = SearchFor::LpPdBasicOrTownNot(None);
                let two = Effect::Search { what, to: SearchTo::Battlefield { tapped: true }, n: 2, kicked_n: None };
                spell(d, vec![], vec![two]);
            },
        ),
        "Magewright's Stone" => s(
            &["{1}, {T}: Untap target creature that has an activated ability with {T} in its cost."],
            |d, _| {
                let it = Filter { lp_pd_check: bolt_core::LpPdCheck::HasTapActivatedAbility, ..CREATURE };
                activated(d, "{1}", true, vec![it], vec![Effect::UntapTarget(0)]);
            },
        ),
        "Cauldron Dance" => s(
            &[
                "Cast this spell only during combat.",
                "Return target creature card from your graveyard to the battlefield. That creature gains haste. Return it to your hand at the beginning of the next end step.",
                "You may put a creature card from your hand onto the battlefield. That creature gains haste. Its controller sacrifices it at the beginning of the next end step.",
            ],
            |d, _| {
                d.lp_pd.cast_only_during_combat = true;
                let back = lane(LpPdEffect::ReanimateHasteReturnAtEnd(0));
                let theirs = Effect::LaneW4cLast3(bolt_core::W4cLast3Effect::DoomedByTheirController);
                spell(d, vec![YOUR_CREATURE_CARD], vec![back, Effect::SneakAttack, theirs]);
            },
        ),
        // ---- batch C ----
        "Teysa Karlov" => s(
            &[
                "If a creature dying causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time.",
                "Creature tokens you control have vigilance and lifelink.",
            ],
            |d, _| {
                d.lp_pd.teysa = true; // game/lp_pd.rs, behind SEEN2_TEYSA
                static_on(d, Scope::YourCreatureTokens, false, Keywords::VIGILANCE.with(Keywords::LIFELINK));
            },
        ),
        "Alena, Kessig Trapper" => s(
            &[
                "{T}: Add an amount of {R} equal to the greatest power among creatures you control that entered this turn.",
                "Partner",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Red]));
                d.lp_pd.mana_greatest_power_entered_this_turn = true;
                // "Partner" is deck building only (CR 702.124).
            },
        ),
        "Orochi Merge-Keeper" => s(
            &[
                "{T}: Add {G}.",
                "As long as this creature is modified, it has \"{T}: Add {G}{G}.\"",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Green]));
                d.lp_pd.mana_two_if_modified = true;
            },
        ),
        "Catalyst Stone" => s(
            &["Flashback costs you pay cost {2} less.", "Flashback costs your opponents pay cost {2} more."],
            |d, _| d.lp_pd.catalyst_stone = true, // game/lp_pd.rs, behind SEEN2_CATALYST
        ),
        "Bring to Light" => s(
            &["Converge \u{2014} Search your library for a creature, instant, or sorcery card with mana value less than or equal to the number of colors of mana spent to cast this spell, exile that card, then shuffle. You may cast that card without paying its mana cost."],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![lane(LpPdEffect::ConvergeSearchCreatureInstantSorcery), lane(LpPdEffect::ExileFoundMayCastFree)],
                );
            },
        ),
        "Emergent Sequence" => s(
            &["Search your library for a basic land card, put it onto the battlefield tapped, then shuffle. That land becomes a 0/0 green and blue Fractal creature that's still a land. Put a +1/+1 counter on it for each land you had enter the battlefield under your control this turn."],
            |d, _| {
                let find = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::LpPaHold, n: 1, kicked_n: None };
                spell(d, vec![], vec![find, lane(LpPdEffect::FoundLandBecomesFractal)]);
            },
        ),
        // ---- round 6 ----
        "Verdant Mastery" => s(
            &[
                "You may pay {3}{G} rather than pay this spell's mana cost.",
                "Search your library for up to four basic land cards and reveal them. Put one of them onto the battlefield tapped under an opponent's control if the {3}{G} cost was paid. Put two of them onto the battlefield tapped under your control and the rest into your hand. Then shuffle.",
            ],
            |d, _| {
                d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
                    mana: ManaCost::parse("{3}{G}").expect("cost"),
                    ..Default::default()
                });
                let four = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::LpPdHold, n: 4, kicked_n: None };
                // The player places each card (`Decision::LpPdVerdantPlace`, game/lp_pd.rs).
                spell(d, vec![], vec![four, lane(LpPdEffect::VerdantPlace)]);
            },
        ),
        "Scuttlemutt" => s(
            &["{T}: Add one mana of any color.", "{T}: Target creature becomes the color or colors of your choice until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                activated(d, "", true, vec![CREATURE], vec![lane(LpPdEffect::ColorsOfChoiceEot(0))]);
            },
        ),
        "Dark Sphere" => s(
            &["{T}, Sacrifice this artifact: The next time a source of your choice would deal damage to you this turn, prevent half that damage, rounded down."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![lane(LpPdEffect::PreventHalfNextFromChosenSource)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Toxicrene" => s(
            &["Hypertoxic Miasma \u{2014} All lands have \"{T}: Add one mana of any color\" and lose all other abilities."],
            |d, _| d.lp_pd.toxicrene = true, // game/lp_pd.rs, behind SEEN2_TOXICRENE
        ),
        _ => None,
    }
}

pub const PG_P4_INPOOL_SCRIPTED: &[&str] = &[
    "Mines of Moria",
    "Temple of the Dragon Queen",
    "Realm of Koh",
    "The Lonely Mountain",
    "The Mind Stone",
    "Chromatic Sphere",
    "Thunderherd Migration",
    "Heroic Return",
    "Prison Break",
    "Writ of Return",
    "Coiling Rebirth",
    "Graveyard Shift",
    "Thwart the Grave",
    "Coveted Prize",
    "Land Grant",
    "Reach the Horizon",
    "Magewright's Stone",
    "Cauldron Dance",
    "Teysa Karlov",
    "Alena, Kessig Trapper",
    "Orochi Merge-Keeper",
    "Catalyst Stone",
    "Bring to Light",
    "Emergent Sequence",
    "Verdant Mastery",
    "Scuttlemutt",
    "Dark Sphere",
    "Toxicrene",
];
