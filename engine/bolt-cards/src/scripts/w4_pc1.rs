//! Cards push 4, lane PC1: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc1.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The discount as Dwarven Mauler's.
        "Helitrooper" => s(
            &[
                "Whenever this creature attacks, another target attacking creature gains flying until end of turn.",
                "Equip abilities you activate that target this creature cost {2} less to activate.",
            ],
            |d, _| {
                let other = Filter { attacking: true, other: true, ..CREATURE };
                on(d, When::Attacks, vec![other], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
                d.lp_f.equip_discount_targeting_self = 2;
            },
        ),
        // The look as Satyr Wayfinder's. "X target": a slot per possible target, exactly X of them
        // filled (as Magus of the Candelabra); the channel as Roaring Earth's.
        "Shigeki, Jukai Visionary" => s(
            &[
                "{1}{G}, {T}, Return Shigeki to its owner's hand: Reveal the top four cards of your library. You may put a land card from among them onto the battlefield tapped. Put the rest into your graveyard.",
                "Channel — {X}{X}{G}{G}, Discard this card: Return X target nonlegendary cards from your graveyard to your hand.",
            ],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::Land,
                    chosen_to: LookTo::BattlefieldTapped,
                    rest_to: LookRest::Graveyard,
                };
                let n = activated(d, "{1}{G}", true, vec![], vec![look]);
                d.activated[n].lppb_return_self = true;
                let card = Filter { nonlegendary: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{X}{X}{G}{G}", false, vec![card; 20], (0..20).map(Effect::Bounce).collect());
                d.activated[n].ability.min_targets = Some(0);
                d.activated[n].ability.targets_exactly_x = true;
                d.activated[n].from_hand_discard = true;
            },
        ),
        _ => None,
    }
}

pub const W4_PC1_SCRIPTED: &[&str] = &["Helitrooper", "Shigeki, Jukai Visionary"];
