//! Cards push 5, lane A: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_a.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::W4cMassAct as Act;
use bolt_core::W4cMassEffect as Mass;
use bolt_core::W4cMassKind::{Color as OfColor, Creature};
use bolt_core::W4cMassTest::{NoneOf, OneOf};
use bolt_core::W4cMassWho::Everyone;

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Contemplation" => s(&["Whenever you cast a spell, you gain 1 life."], |d, _| {
            on(d, When::YouCast, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        // As Undermine: the controller is read before the spell leaves the stack.
        "Didn't Say Please" => s(&["Counter target spell. Its controller mills three cards."], |d, _| {
            let mill = Effect::Mill { who: Who::ControllerOf(0), n: 3 };
            spell(d, vec![SPELL], vec![mill, Effect::Counter(0)]);
        }),
        "Icy Manipulator" => s(&["{1}, {T}: Tap target artifact, creature, or land."], |d, _| {
            let f = Filter { artifacts: true, lands: true, ..CREATURE };
            activated(d, "{1}", true, vec![f], vec![Effect::Tap(0)]);
        }),
        // As w4_c_mass's sweeps.
        "Inundate" => s(&["Return all nonblue creatures to their owners' hands."], |d, _| {
            let tests = &[OneOf(&[Creature]), NoneOf(&[OfColor(1)])];
            let bounce = Effect::LaneW4cMass(Mass::All { who: Everyone, tests, acts: &[Act::ReturnToHand] });
            spell(d, vec![], vec![bounce]);
        }),
        "Champion of the Parish" => s(
            &["Whenever another Human you control enters, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::AnotherYouControlEntersWithSubtype("Human"), vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Tidespout Tyrant" => s(&["Whenever you cast a spell, return target permanent to its owner's hand."], |d, _| {
            on(d, When::YouCast, vec![PERMANENT], vec![Effect::Bounce(0)]);
        }),
        "Union of the Third Path" => s(
            &["Draw a card, then you gain life equal to the number of cards in your hand."],
            |d, _| spell(d, vec![], vec![draw(1), Effect::GainLifePerCardInHand]),
        ),
        "Dream Trawler" => s(
            &[
                "Whenever you draw a card, this creature gets +1/+0 until end of turn.",
                "Whenever this creature attacks, draw a card.",
                "Discard a card: This creature gains hexproof until end of turn. Tap it.",
            ],
            |d, _| {
                on(d, When::YouDraw, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                on(d, When::Attacks, vec![], vec![draw(1)]);
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::HEXPROOF }, Effect::TapSelf]);
                d.activated[n].discard_any_card = true;
            },
        ),
        "Moment's Peace" => s(&["Prevent all combat damage that would be dealt this turn.", "Flashback {2}{G}"], |d, _| {
            d.flashback = ManaCost::parse("{2}{G}");
            spell(d, vec![], vec![Effect::PreventAllCombatDamageThisTurn]);
        }),
        "Cadaver Imp" => s(
            &["When this creature enters, you may return target creature card from your graveyard to your hand."],
            |d, _| may(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]),
        ),
        "Tomebound Lich" => s(
            &["Whenever this creature enters or deals combat damage to a player, draw a card, then discard a card."],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1), discard(1)]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1), discard(1)]);
            },
        ),
        "Promising Vein" => s(
            &["{T}: Add {C}.", "{1}, {T}, Sacrifice this land: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{1}", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        _ => None,
    }
}

pub const W5_A_SCRIPTED: &[&str] = &[
    "Contemplation",
    "Didn't Say Please",
    "Icy Manipulator",
    "Inundate",
    "Champion of the Parish",
    "Tidespout Tyrant",
    "Union of the Third Path",
    "Dream Trawler",
    "Moment's Peace",
    "Cadaver Imp",
    "Tomebound Lich",
    "Promising Vein",
];
