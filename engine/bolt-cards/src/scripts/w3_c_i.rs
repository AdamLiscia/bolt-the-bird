//! Cards push 3, lane C_I: beam me up (bolt-core's game/w3c_i.rs) and the cards that use it.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_i.rs.
#![allow(unused_imports)]

// Parked, one line per card:
// Adversary by Algorithm: [needs:token=3/3 C Illusion artifact creature] ready once the token lanes are merged (key illusion_3_3_artifact); beam me up {3}{G} exists

use super::*;

/// "Beam me up [cost]" (bolt-core's game/w3c_i.rs).
fn beam(d: &mut CardDef, cost: &str) {
    d.zones.w3c_i.beam = Some(ManaCost::parse(cost).expect("beam me up cost"));
}

const ARTIFACT_OR_CREATURE: Filter = Filter {
    artifacts: true,
    ..Filter::CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Scotty, Miracle Worker" => s(
            &["During your main phase, each card in your graveyard has beam me up. The beam me up cost is equal to that spell's mana cost. Scotty can't be beamed up to cast a spell this way."],
            |d, _| d.zones.w3c_i.grants_beam = true,
        ),
        "Federation Resupply" => s(
            &["Search your library for an Aura, Equipment, or Spacecraft card, reveal it, put it into your hand, then shuffle.", "Beam me up {3}{W}"],
            |d, _| {
                let what = SearchFor::AnySubtype(&["Aura", "Equipment", "Spacecraft"]);
                spell(d, vec![], vec![search(what, SearchTo::Hand)]);
                beam(d, "{3}{W}");
            },
        ),
        "There's Coffee in that Nebula" => s(
            &["Look at the top five cards of your library. You may reveal a Plains card or nonland permanent card with mana value 3 or less from among them and put it into your hand. Put the rest on the bottom in a random order.", "Beam me up {2}{W}"],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 5,
                    pick: Pick::W3cIPlainsOrNonlandPermanentMvAtMost(3),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                spell(d, vec![], vec![look]);
                beam(d, "{2}{W}");
            },
        ),
        "Energize" => s(
            &["Return target creature an opponent controls to its owner's hand.", "Beam me up {3}{U}"],
            |d, _| {
                spell(d, vec![OPP_CREATURE], vec![Effect::Bounce(0)]);
                beam(d, "{3}{U}");
            },
        ),
        "Transporter Malfunction" => s(
            &["Transporter Malfunction deals 3 damage to any target.", "Beam me up {3}{R}{R}{R}"],
            |d, _| {
                spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
                beam(d, "{3}{R}{R}{R}");
            },
        ),
        "Pure Energy" => s(
            &["Distribute two +1/+1 counters among one or two target creatures.", "Beam me up {2}{W}"],
            |d, _| {
                let mut a = up_to(vec![CREATURE; 2], vec![Effect::DividedCounters]);
                a.min_targets = Some(1);
                a.divide = 2;
                d.spell = Some(a);
                beam(d, "{2}{W}");
            },
        ),
        "Marooned" => s(
            &["Enchant artifact or creature", "When this Aura enters, you may pay {3}. If you do, tap enchanted permanent.", "Enchanted permanent doesn't untap during its controller's untap step and can't be beamed up."],
            |d, _| {
                d.aura = true;
                spell(d, vec![ARTIFACT_OR_CREATURE], vec![]);
                let pay = Effect::MayPay(ManaCost::parse("{3}").expect("cost"));
                on(d, When::Enters, vec![], vec![pay, Effect::TapAttached]);
                d.enchanted_doesnt_untap = true;
                d.zones.w3c_i.cant_beam_enchanted = true;
            },
        ),
        "Open Communications" => s(&["Draw a card.", "Beam me up {2}{U}"], |d, _| {
            spell(d, vec![], vec![draw(1)]);
            beam(d, "{2}{U}");
        }),
        "Pattern Buffer Preservation" => s(
            &["Look at the top two cards of your library. Put one of them into your hand and the other into your graveyard.", "Beam me up {1}{B}"],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 2,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::GraveyardTakeOne,
                };
                spell(d, vec![], vec![look]);
                beam(d, "{1}{B}");
            },
        ),
        "Boarding Action" => s(
            &["Create a 2/1 red Klingon Warrior creature token with haste.", "Beam me up {2}{R}"],
            |d, t| {
                let klingon = t.grown("klingon_warrior_2_1_red_haste");
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: klingon, n: 1 }]);
                beam(d, "{2}{R}");
            },
        ),
        "Final Frontier" => s(
            &["Search your library for a basic land card or Planet card, put it onto the battlefield tapped, then shuffle.", "Beam me up {1}{G}"],
            |d, _| {
                let to = SearchTo::Battlefield { tapped: true };
                spell(d, vec![], vec![search(SearchFor::LpPaBasicLandOr("Planet"), to)]);
                beam(d, "{1}{G}");
            },
        ),
        _ => None,
    }
}

pub const W3_C_I_SCRIPTED: &[&str] = &[
    "Scotty, Miracle Worker",
    "Federation Resupply",
    "There's Coffee in that Nebula",
    "Energize",
    "Transporter Malfunction",
    "Pure Energy",
    "Marooned",
    "Open Communications",
    "Pattern Buffer Preservation",
    "Boarding Action",
    "Final Frontier",
];
