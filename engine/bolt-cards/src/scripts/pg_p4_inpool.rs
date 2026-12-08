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
];
