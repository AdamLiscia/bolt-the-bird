//! Push 4 core, lane facex: cards exiled face down and played later, and spells cast as though they
//! had flash (bolt-core game/w4c_facex.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_facex.rs.
use super::*;
use bolt_core::W4cFacexEffect as Fx;
use bolt_core::{LpPaEffect, W3cEEffect, W3cEFrom, W3cEMana, W3cEPlay, W3cEUntil, W3cEWay};

fn lane(e: Fx) -> Effect {
    Effect::LaneW4cFacex(e)
}

#[rustfmt::skip]
pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Intet, the Dreamer" => s(
            &["Whenever Intet deals combat damage to a player, you may pay {2}{U}. If you do, exile the top card of your library face down. You may look at that card for as long as it remains exiled. You may play that card without paying its mana cost for as long as Intet remains on the battlefield."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}{U}").expect("cost"));
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![pay, lane(Fx::ExileTopFreeWhileThere)]);
            },
        ),
        "Lobelia, Defender of Bag End" => s(
            &[
                "When Lobelia enters, look at the top card of each opponent's library and exile those cards face down.",
                "{T}, Sacrifice an artifact: Choose one —",
                "• Until end of turn, you may play a card exiled with Lobelia without paying its mana cost.",
                "• Each opponent loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![lane(Fx::ExileOpponentsTops)]);
                // One ability per mode, with the same cost.
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn).mana(W3cEMana::Free).one();
                let play = Effect::LaneW3cE(W3cEEffect::PlayExiledWithSource { play, yours: false });
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }];
                for effects in [vec![play], drain] {
                    let n = activated(d, "", true, vec![], effects);
                    d.activated[n].sacrifice_artifact = true;
                }
            },
        ),
        "Smuggler's Buggy" => s(
            &[
                "Hideaway 4",
                "Whenever this Vehicle deals combat damage to a player, you may cast the exiled card without paying its mana cost. If you do, return this Vehicle to its owner's hand.",
                "Crew 2",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![lane(Fx::Hideaway(4))]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![lane(Fx::CastHiddenThenReturn)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Progenitor's Icon" => s(
            &[
                "As this artifact enters, choose a creature type.",
                "{T}: Add one mana of any color.",
                "{T}: The next spell of the chosen type you cast this turn can be cast as though it had flash.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                d.mana = Some(ManaSource::of(&Color::ALL));
                activated(d, "", true, vec![], vec![lane(Fx::NextOfTypeHasFlash)]);
            },
        ),
        // Its keywords come from the card data.
        "Kheru Mind-Eater" => s(
            &[
                "Whenever this creature deals combat damage to a player, that player exiles a card from their hand face down.",
                "You may look at cards exiled with this creature, and you may play lands and cast spells from among those cards.",
            ],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![lane(Fx::DamagedPlayerHidesCard)]);
                d.zones.w3c_e.ways = vec![W3cEWay { from: W3cEFrom::ExiledWith, lands: true, ..W3cEWay::NONE }];
            },
        ),
        "Vivien, Champion of the Wilds" => s(
            &[
                "You may cast creature spells as though they had flash.",
                "+1: Until your next turn, up to one target creature gains reach and vigilance.",
                "\u{2212}2: Look at the top three cards of your library. Exile one face down and put the rest on the bottom of your library in any order. For as long as it remains exiled, you may cast it if it's a creature spell.",
            ],
            |d, _| {
                d.mana_ext.w4c_facex.creature_flash = true;
                let keywords = Keywords::REACH.with(Keywords::VIGILANCE);
                loyalty(d, 1, up_to(vec![CREATURE], vec![lane(Fx::SlotUntilYourNextTurn { slot: 0, keywords })]));
                loyalty(d, -2, Ability::new(vec![], vec![lane(Fx::ExileOneOfTop(3))]));
            },
        ),
        "Ethereal Valkyrie" => s(
            &["Whenever this creature enters or attacks, draw a card, then exile a card from your hand face down. It becomes foretold. Its foretell cost is its mana cost reduced by {2}."],
            |d, _| {
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![draw(1), lane(Fx::ForetellFromHand)]);
                }
            },
        ),
        "Yuna's Decision" => s(
            &[
                "Choose one —",
                "• Continue the Pilgrimage — Sacrifice a creature. If you do, draw a card, then you may put a creature card and/or a land card from your hand onto the battlefield.",
                "• Find Another Way — Return one or two target permanent cards from your graveyard to your hand.",
            ],
            |d, _| {
                let sacrifice = Effect::LaneLpPa(LpPaEffect::SacrificeCreatureIfYouDo);
                let pilgrimage = Ability::new(vec![], vec![sacrifice, draw(1), lane(Fx::CreatureAndLandFromHand)]);
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                let mut another_way = Ability::new(vec![card, card], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                another_way.min_targets = Some(1);
                modes(d, vec![pilgrimage, another_way]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_FACEX_SCRIPTED: &[&str] = &[
    "Intet, the Dreamer",
    "Lobelia, Defender of Bag End",
    "Smuggler's Buggy",
    "Progenitor's Icon",
    "Kheru Mind-Eater",
    "Vivien, Champion of the Wilds",
    "Ethereal Valkyrie",
    "Yuna's Decision",
];
