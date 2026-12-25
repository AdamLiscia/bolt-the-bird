//! Cards push 5, lane H: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_h.rs.
#![allow(unused_imports)]

use super::*;

/// "Target nonland permanent" (anyone's).
const NONLAND: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Cleave as Wash Away's (pg_d1): the cleave cast is the alternative cast, whose spell is
        // `overload_spell` (the bracketed words removed).
        "Alchemist's Retrieval" => s(
            &["Cleave {1}{U}", "Return target nonland permanent [you control] to its owner's hand."],
            |d, _| {
                d.mana_ext.cleave = ManaCost::parse("{1}{U}");
                let yours = Filter { controller: Controller::You, ..NONLAND };
                spell(d, vec![yours], vec![Effect::Bounce(0)]);
                d.overload_spell = Some(Ability::new(vec![NONLAND], vec![Effect::Bounce(0)]));
            },
        ),
        "Tinker's Tote" => s(
            &["When this artifact enters, create two 1/1 colorless Gnome artifact creature tokens.", "{W}, Sacrifice this artifact: You gain 3 life."],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.gnome, n: 2 }]);
                let n = activated(d, "{W}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Spore Frog (blc_b).
        "Kami of False Hope" => s(&["Sacrifice this creature: Prevent all combat damage that would be dealt this turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PreventAllCombatDamageThisTurn]);
            d.activated[n].sacrifice_self = true;
        }),
        "Ransack the Lab" => s(
            &["Look at the top three cards of your library. Put one of them into your hand and the rest into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeOne };
                spell(d, vec![], vec![look]);
            },
        ),
        "Jori En, Ruin Diver" => s(&["Whenever you cast your second spell each turn, draw a card."], |d, _| {
            flurry(d, vec![], vec![draw(1)]);
        }),
        // Plot as pg_c's.
        "Slickshot Show-Off" => s(
            &["Whenever you cast a noncreature spell, this creature gets +2/+0 until end of turn.", "Plot {1}{R}"],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
                let n = activated(d, "{1}{R}", false, vec![], vec![]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        // As Magus of the Candelabra (pg_grow_r9_pb): a slot per possible target, exactly X filled.
        "Candelabra of Tawnos" => s(&["{X}, {T}: Untap X target lands."], |d, _| {
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
            let n = activated(d, "{X}", true, vec![land; 20], (0..20).map(Effect::UntapTarget).collect());
            d.activated[n].ability.targets_exactly_x = true;
        }),
        // The Lairs, as Crosis's Catacombs (pg_d2).
        "Dromar's Cavern" => s(
            &["When this land enters, sacrifice it unless you return a non-Lair land you control to its owner's hand.", "{T}: Add {W}, {U}, or {B}."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ReturnNonSubtypeLandOrSacrificeSelf("Lair")]);
                d.mana = Some(ManaSource::of(&[Color::White, Color::Blue, Color::Black]));
            },
        ),
        _ => None,
    }
}

pub const W5_H_SCRIPTED: &[&str] = &[
    "Alchemist's Retrieval",
    "Tinker's Tote",
    "Kami of False Hope",
    "Ransack the Lab",
    "Jori En, Ruin Diver",
    "Slickshot Show-Off",
    "Candelabra of Tawnos",
    "Dromar's Cavern",
];
