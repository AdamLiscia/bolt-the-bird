//! Cards push 4, lane U10: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u10.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{GrowPdEffect, LpPaEffect};
use bolt_core::LpBEffect;

/// "Up to twelve" for "any number of target", as Klauth's Will.
const ANY_NUMBER: u8 = 12;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Two searches, as Fork in the Road: the player still picks which card goes where.
        "Final Parting" => s(
            &["Search your library for two cards. Put one into your hand and the other into your graveyard. Then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Hand), search(SearchFor::Any, SearchTo::Graveyard)]),
        ),
        // As Wrathful Red Dragon.
        "Wrathful Raptors" => s(
            &["Whenever a Dinosaur you control is dealt damage, it deals that much damage to any target that isn't a Dinosaur."],
            |d, _| {
                d.lp_pa.subtype_dealt_damage_trigger = Some(("Dinosaur", d.triggers.len()));
                let target = Filter { not_subtype: Some("Dinosaur"), ..Filter::ANY };
                on(d, When::Never, vec![target], vec![Effect::LaneLpPa(LpPaEffect::ExtraDealsAmountToSlot(0))]);
            },
        ),
        "Deekah, Fractal Theorist" => s(
            &[
                "Magecraft — Whenever you cast or copy an instant or sorcery spell, create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it, where X is that spell's mana value.",
                "{3}{U}: Target creature token can't be blocked this turn.",
            ],
            |d, t| {
                let fractal = Effect::LaneLpB(LpBEffect::IncubateSpellManaValue(t.grown("fractal")));
                on(d, When::YouCastOrCopyInstantOrSorcery, vec![], vec![fractal]);
                let token = Filter { tokens_only: true, ..CREATURE };
                activated(d, "{3}{U}", false, vec![token], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        // The sacrifice as Innocent Blood's. "Another" loses nothing: sacrificed itself, the
        // Merchant is gone before it could get the counter.
        "Merchant of Venom" => s(
            &[
                "When this creature enters, each player sacrifices a creature of their choice.",
                "Whenever a player sacrifices a permanent, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GrowPd(GrowPdEffect::EachPlayerSacrificesCreatureTogether)]);
                on(d, When::PlayerSacrificesAnother, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Invisible Force Field" => s(
            &["Up to four target permanents you control gain indestructible until end of turn.", "Rebound"],
            |d, _| {
                let yours = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let mut effects: Vec<Effect> =
                    (0..4).map(|slot| Effect::Grant { slot, keywords: Keywords::INDESTRUCTIBLE }).collect();
                effects.push(Effect::Rebound);
                d.spell = Some(up_to(vec![yours; 4], effects));
            },
        ),
        // The targets go on top one at a time, so the last one chosen is the top card.
        "Footbottom Feast" => s(
            &["Put any number of target creature cards from your graveyard on top of your library.", "Draw a card."],
            |d, _| {
                let mut effects: Vec<Effect> = (0..ANY_NUMBER).map(|k| Effect::ToLibrary(k, true)).collect();
                effects.push(draw(1));
                d.spell = Some(up_to(vec![graveyard_cards(true, Controller::You); ANY_NUMBER as usize], effects));
            },
        ),
        // The damage as Cavalcade of Calamity's: none if the attacker has left combat as it resolves.
        "Hellrider" => s(
            &["Whenever a creature you control attacks, this creature deals 1 damage to the player or planeswalker it's attacking."],
            |d, _| {
                on(d, When::LpClCreatureYouControlAttacksExtra, vec![], vec![Effect::LaneLpPa(LpPaEffect::DamageWhatExtraAttacks(1))]);
            },
        ),
        // Combat damage to a planeswalker isn't seen (as Grateful Apparition): players only.
        "Psychic Frog" => s(
            &[
                "Whenever this creature deals combat damage to a player or planeswalker, draw a card.",
                "Discard a card: Put a +1/+1 counter on this creature.",
                "Exile three cards from your graveyard: This creature gains flying until end of turn.",
            ],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].discard_any_card = true;
                // The player names the three cards, as Mines of Moria.
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FLYING }]);
                d.activated[n].forage = true;
                d.lp_hz.forage_named = true;
                d.lp_pd.forage_cards_only = true;
            },
        ),
        _ => None,
    }
}

pub const W4_U10_SCRIPTED: &[&str] = &[
    "Final Parting",
    "Wrathful Raptors",
    "Deekah, Fractal Theorist",
    "Merchant of Venom",
    "Invisible Force Field",
    "Footbottom Feast",
    "Hellrider",
    "Psychic Frog",
];
