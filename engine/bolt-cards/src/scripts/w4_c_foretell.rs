//! Push 4 core, lane foretell: precon cards on face-down exile and foretell (bolt-core
//! game/w4c_foretell.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_foretell.rs.
use super::*;
use bolt_core::W4cForetellEffect as Fx;
use bolt_core::{W3cEMana, W3cEPlay, W3cEUntil};

/// Foretell (CR 702.143), as pg_d1's.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

fn lane(e: Fx) -> Effect {
    Effect::LaneW4cForetell(e)
}

#[rustfmt::skip]
pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Ultimate Magic: Holy" => s(
            &[
                "Permanents you control gain indestructible until end of turn. If this spell was cast from exile, prevent all damage that would be dealt to you this turn.",
                "Foretell {2}{W}",
            ],
            |d, _| {
                let keep = Effect::GrantAllPermanentsYouControl(Keywords::INDESTRUCTIBLE);
                spell(d, vec![], vec![keep, lane(Fx::StopUnlessCastFromExile), Effect::PreventAllDamageToYouThisTurn]);
                foretell(d, "{2}{W}");
            },
        ),
        "Ultimate Magic: Meteor" => s(
            &[
                "Ultimate Magic: Meteor deals 7 damage to each creature. If this spell was cast from exile, for each opponent, choose an artifact or land that player controls. Destroy the chosen permanents.",
                "Foretell {5}{R}",
            ],
            |d, _| {
                let hit = damage(7, Recipient::EachCreature { without_flying: false });
                let destroy = lane(Fx::DestroyArtifactOrLandOfEachOpponent { done: 0 });
                spell(d, vec![], vec![hit, lane(Fx::StopUnlessCastFromExile), destroy]);
                foretell(d, "{5}{R}");
            },
        ),
        "Thief of Sanity" => s(
            &["Whenever this creature deals combat damage to a player, look at the top three cards of that player's library, exile one of them face down, then put the rest into their graveyard. You may cast that card for as long as it remains exiled, and mana of any type can be spent to cast that spell."],
            |d, _| {
                let play = W3cEPlay::cast(W3cEUntil::WhileExiled).mana(W3cEMana::AnyType).face_down().rest_to_graveyard();
                let look = lane(Fx::LookAtDamagedPlayersTop { n: 3, play });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![look]);
            },
        ),
        "The Foretold Soldier" => s(
            &[
                "This creature must be blocked if able.",
                "This creature can't be blocked by more than one creature.",
                "Whenever this creature deals damage, exile it face down. It becomes foretold.",
                "Foretell {1}{G}",
            ],
            |d, _| {
                // "Must be blocked if able" matters only while it's attacking: set as it attacks.
                on(d, When::Attacks, vec![], vec![Effect::MustBeBlockedThisTurnSelf]);
                d.zones.lph_max_one_blocker = true;
                on(d, When::DealsDamageAmount, vec![], vec![lane(Fx::SourceBecomesForetold)]);
                foretell(d, "{1}{G}");
            },
        ),
        _ => None,
    }
}

pub const W4_C_FORETELL_SCRIPTED: &[&str] = &[
    "Ultimate Magic: Holy",
    "Ultimate Magic: Meteor",
    "Thief of Sanity",
    "The Foretold Soldier",
];
