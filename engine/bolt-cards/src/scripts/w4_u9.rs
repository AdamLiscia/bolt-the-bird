//! Cards push 4, lane U9: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u9.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpNEffect, LpNsEffect, LpPbEffect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Spore Frog's.
        "Fog" => s(&["Prevent all combat damage that would be dealt this turn."], |d, _| {
            spell(d, vec![], vec![Effect::PreventAllCombatDamageThisTurn]);
        }),
        // As Urza's Bauble: the look is information only, and the delayed draw has no spell in slot 1.
        "Mishra's Bauble" => s(
            &["{T}, Sacrifice this artifact: Look at the top card of target player's library. Draw a card at the beginning of the next turn's upkeep."],
            |d, _| {
                let draw_later = Effect::NextUpkeepDraws { slot: 1, theirs: 0, yours: 1 };
                let n = activated(d, "", true, vec![Filter::PLAYER], vec![draw_later]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "World Shaper" => s(
            &[
                "Whenever this creature attacks, you may mill three cards.",
                "When this creature dies, return all land cards from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                may(d, When::Attacks, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                on(d, When::Dies, vec![], vec![Effect::ReturnLandsFromGraveyardTapped]);
            },
        ),
        // As Cryptic Caves.
        "Sea Gate Wreckage" => s(
            &["{T}: Add {C}.", "{2}{C}, {T}: Draw a card. Activate only if you have no cards in hand."],
            |d, _| {
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
                let n = activated(d, "{2}{C}", true, vec![], vec![draw(1)]);
                d.activated[n].lpa_only_if = Some(Condition::HandSizeExactly(0));
            },
        ),
        // Miracle as Reforge the Soul's; the counter goes on as it returns, before anything can respond.
        "Metamorphosis Fanatic" => s(
            &[
                "When this creature enters, return up to one target creature card from your graveyard to the battlefield with a lifelink counter on it.",
                "Miracle {1}{B}",
            ],
            |d, _| {
                let counter = Effect::KeywordCounter { slot: 0, keywords: Keywords::LIFELINK };
                let back = vec![Effect::Reanimate(0), counter];
                let ability = up_to(vec![graveyard_cards(true, Controller::You)], back);
                d.triggers.push(Trigger { when: When::Enters, ability });
                d.lp_ns.miracle = ManaCost::parse("{1}{B}");
                on(d, When::LpNsMiracle, vec![], vec![Effect::LaneLpNs(LpNsEffect::MiracleCastWindow)]);
            },
        ),
        // The free cast as Memory Plunder's. No land card is an Elemental, so "play" is always a cast.
        "Horde of Notions" => s(
            &["{W}{U}{B}{R}{G}: You may play target Elemental card from your graveyard without paying its mana cost."],
            |d, _| {
                let card = Filter {
                    subtype: Some("Elemental"),
                    ..graveyard_cards(false, Controller::You)
                };
                activated(d, "{W}{U}{B}{R}{G}", false, vec![card], vec![Effect::LaneLpN(LpNEffect::CastSlotFree(0))]);
            },
        ),
        "Soulbright Flamekin" => s(
            &["{2}: Target creature gains trample until end of turn. If this is the third time this ability has resolved this turn, you may add {R}{R}{R}{R}{R}{R}{R}{R}."],
            |d, _| {
                let effects = vec![
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                    Effect::StopUnlessNthResolutionThisTurn(3),
                    Effect::LaneLpPb(LpPbEffect::YouMay),
                    Effect::AddMana { color: Color::Red, n: 8 },
                ];
                activated(d, "{2}", false, vec![CREATURE], effects);
            },
        ),
        // One card looked at: put onto the battlefield if it qualifies and you want to, else into your hand.
        "Matter Reshaper" => s(
            &["When this creature dies, reveal the top card of your library. You may put that card onto the battlefield if it's a permanent card with mana value 3 or less. Otherwise, put that card into your hand."],
            |d, _| {
                let reveal = Effect::TopCardsOntoBattlefield {
                    n: 1,
                    up_to: 1,
                    noncreature_nonland: false,
                    max_mv: Some(3),
                    rest_to_hand: true,
                };
                on(d, When::Dies, vec![], vec![reveal]);
            },
        ),
        // For Mirrodin! as Kemba's Banner; the second attacker as Stormbeacon Blade's count.
        "Glimmer Lens" => s(
            &["For Mirrodin!", "Whenever equipped creature and at least one other creature attack, draw a card.", "Equip {1}{W}"],
            |d, t| {
                let rebel = Effect::CreateToken { who: Who::You, def: t.rebel, n: 1 };
                on(d, When::Enters, vec![], vec![rebel, Effect::AttachToCreated]);
                on(d, When::EquippedAttacks, vec![], vec![Effect::GateAttackingAtLeast(2), draw(1)]);
                equip(d, "{1}{W}");
            },
        ),
        _ => None,
    }
}

pub const W4_U9_SCRIPTED: &[&str] = &[
    "Fog",
    "Mishra's Bauble",
    "World Shaper",
    "Sea Gate Wreckage",
    "Metamorphosis Fanatic",
    "Horde of Notions",
    "Soulbright Flamekin",
    "Matter Reshaper",
    "Glimmer Lens",
];
