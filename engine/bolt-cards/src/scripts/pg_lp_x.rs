//! Playgroup decks, Mac lane X: meld. Gisela, the Broken Blade (Sythis, NL 2293) melds with Bruna,
//! the Fading Light into Brisela, Voice of Nightmares; Titania, Voice of Gaea (Gitrog, NL 305) melds
//! with Argoth, Sanctum of Nature into Titania, Gaea Incarnate. Bruna and Argoth keep their own
//! scripts (lanes B and D1): the meld is the trigger on Gisela and Titania. Conventions:
//! docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_x.rs. Engine pieces:
//! bolt-core/src/game/lp_x.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpXEffect;

fn lane(e: LpXEffect) -> Effect {
    Effect::LaneLpX(e)
}

/// A land you control (Titania, Gaea Incarnate's target).
const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Gisela, the Broken Blade" => s(
            &["At the beginning of your end step, if you both own and control Gisela and a creature named Bruna, the Fading Light, exile them, then meld them into Brisela, Voice of Nightmares."],
            |d, _| {
                let (partner, into) = ("Bruna, the Fading Light", "Brisela, Voice of Nightmares");
                let ready = Condition::LpXMeldReady { partner, partner_land: false, graveyard_lands: 0 };
                let meld = lane(LpXEffect::Meld { partner, partner_land: false, into });
                conditional(d, When::EndStep { your_turn_only: true }, ready, vec![], vec![meld]);
            },
        ),
        "Titania, Voice of Gaea" => s(
            &[
                "Whenever one or more land cards are put into your graveyard from anywhere, you gain 2 life.",
                "At the beginning of your upkeep, if there are four or more land cards in your graveyard and you both own and control Titania, Voice of Gaea and a land named Argoth, Sanctum of Nature, exile them, then meld them into Titania, Gaea Incarnate.",
            ],
            |d, _| {
                on(d, When::LandCardsToYourGraveyard, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                let (partner, into) = ("Argoth, Sanctum of Nature", "Titania, Gaea Incarnate");
                let ready = Condition::LpXMeldReady { partner, partner_land: true, graveyard_lands: 4 };
                let meld = lane(LpXEffect::Meld { partner, partner_land: true, into });
                conditional(d, When::Upkeep { your_turn_only: true }, ready, vec![], vec![meld]);
            },
        ),
        "Brisela, Voice of Nightmares" => s(&["Your opponents can't cast spells with mana value 3 or less."], |d, _| {
            // A melded permanent's mana value is its halves' total (CR 712.8g): Gisela 4 + Bruna 7.
            d.cost = ManaCost { generic: 11, ..ManaCost::default() };
            d.lp_x.meld_result = true;
            d.lp_x.opponents_cant_cast_mv_at_most = Some(3);
        }),
        "Titania, Gaea Incarnate" => s(
            &[
                "Titania's power and toughness are each equal to the number of lands you control.",
                "When Titania enters, return all land cards from your graveyard to the battlefield tapped.",
                "{3}{G}: Put four +1/+1 counters on target land you control. It becomes a 0/0 Elemental creature with haste. It's still a land.",
            ],
            |d, _| {
                // Mana value: Titania, Voice of Gaea 3 + Argoth 0 (CR 712.8g).
                d.cost = ManaCost { generic: 3, ..ManaCost::default() };
                d.lp_x.meld_result = true;
                d.pt_lands = true;
                on(d, When::Enters, vec![], vec![Effect::ReturnLandsFromGraveyardTapped]);
                let awaken = lane(LpXEffect::AwakenLandHaste { slot: 0, counters: 4 });
                activated(d, "{3}{G}", false, vec![YOUR_LAND], vec![awaken]);
            },
        ),
        _ => None,
    }
}

pub const PG_LP_X_SCRIPTED: &[&str] = &[
    "Gisela, the Broken Blade",
    "Titania, Voice of Gaea",
    "Brisela, Voice of Nightmares",
    "Titania, Gaea Incarnate",
];
