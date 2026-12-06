//! Playgroup decks, Mac lane D: Faerie Tribal (NL 103, Alela, Artful Provocateur) and Prosper
//! (NL 2346, Prosper, Tome-Bound). Conventions: docs/lane-brief.md. Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_lp_d.rs. Engine pieces: bolt-core/src/game/lp_d.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpDEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- NL 103, Faerie Tribal ----
        "Black Market" => s(
            &[
                "Whenever a creature dies, put a charge counter on this enchantment.",
                "At the beginning of your first main phase, add {B} for each charge counter on this enchantment.",
            ],
            |d, _| {
                // Charge counters are the card's own kind counters (`Object::kind_counters`).
                on(d, When::AnotherCreatureDies, vec![], vec![Effect::KindCounterSelf(1)]);
                let add = LpDEffect::AddManaPerKindCounter(Color::Black);
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![Effect::LaneLpD(add)]);
            },
        ),
        "Ethersworn Adjudicator" => s(
            &["{1}{W}{B}, {T}: Destroy target creature or enchantment.", "{2}{U}: Untap this creature."],
            |d, _| {
                let f = Filter { players: false, planeswalkers: false, enchantments: true, ..Filter::ANY };
                activated(d, "{1}{W}{B}", true, vec![f], vec![Effect::Destroy(0)]);
                activated(d, "{2}{U}", false, vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Filigree Angel" => s(&["When this creature enters, you gain 3 life for each artifact you control."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::LaneLpD(LpDEffect::GainLifePerArtifactYouControl(3))]);
        }),
        "Jubilant Skybonder" => s(
            &["Creatures you control with flying have \"Spells your opponents cast that target this creature cost {2} more to cast.\""],
            |d, _| d.mana_ext.your_fliers_targeted_tax = 2,
        ),
        "Latchkey Faerie" => s(&["Prowl {2}{U}", "When this creature enters, if its prowl cost was paid, draw a card."], |d, _| {
            d.alt_cost = Some((ManaCost::parse("{2}{U}").expect("cost"), 0));
            d.mana_ext.prowl = true;
            on(d, When::Enters, vec![], vec![Effect::LaneLpD(LpDEffect::DrawIfProwled)]);
        }),
        "Magister Sphinx" => s(&["When this creature enters, target player's life total becomes 10."], |d, _| {
            on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::LaneLpD(LpDEffect::TargetPlayerLifeBecomes(10))]);
        }),
        "Platinum Angel" => s(&["You can't lose the game and your opponents can't win the game."], |d, _| {
            d.cant_lose = true;
        }),
        "Render Silent" => s(&["Counter target spell. Its controller can't cast spells this turn."], |d, _| {
            // The controller is read before the spell leaves the stack.
            let silence = Effect::LaneLpD(LpDEffect::SlotSpellControllerCantCastThisTurn(0));
            spell(d, vec![SPELL], vec![silence, Effect::Counter(0)]);
        }),
        "Sharuum the Hegemon" => s(
            &["When Sharuum enters, you may return target artifact card from your graveyard to the battlefield."],
            |d, _| {
                let artifact_card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::Enters, vec![artifact_card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Sphinx Summoner" => s(
            &["When this creature enters, you may search your library for an artifact creature card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::ArtifactCreature, SearchTo::Hand)]),
        ),
        "Steel Hellkite" => s(
            &[
                "{2}: This creature gets +1/+0 until end of turn.",
                "{X}: Destroy each nonland permanent with mana value X whose controller was dealt combat damage by this creature this turn. Activate only once each turn.",
            ],
            |d, _| {
                activated(d, "{2}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                let destroy = Effect::LaneLpD(LpDEffect::DestroyMvXOfPlayersDamagedBySource);
                let n = activated(d, "{X}", false, vec![], vec![destroy]);
                d.activated[n].once_each_turn = true;
            },
        ),
        _ => None,
    }
}

pub const PG_LP_D_SCRIPTED: &[&str] = &[
    "Black Market",
    "Ethersworn Adjudicator",
    "Filigree Angel",
    "Jubilant Skybonder",
    "Latchkey Faerie",
    "Magister Sphinx",
    "Platinum Angel",
    "Render Silent",
    "Sharuum the Hegemon",
    "Sphinx Summoner",
    "Steel Hellkite",
];
