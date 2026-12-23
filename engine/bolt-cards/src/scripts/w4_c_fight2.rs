//! Cards push 4, engine lane fight2: precon cards with attack and block rules
//! (bolt-core/src/game/w4c_fight2.rs, w4c_restrict.rs, w4c_restrict2.rs). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_fight2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    LpPEffect, W4cFight2Effect as Fight, W4cRestrictBlockers as By, W4cRestrictEffect,
    W4cRestrictGoal as Goal, W4cRestrictRule as Rule, W4cRestrictWhen as RuleWhen, W4cRestrictWhich as Which,
    W4cRestrictWho as These, W4cRestrictWhose as Whose,
};

/// A static ability: the rule holds while the permanent is on the battlefield.
fn rule(d: &mut CardDef, r: Rule) {
    d.mana_ext.w4c_restrict.rules.push((RuleWhen::Always, r));
}

fn fight(e: Fight) -> Effect {
    Effect::LaneW4cRestrict(W4cRestrictEffect::Fight2(e))
}

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Shielding Plax" => s(
            &[
                "Enchant creature",
                "When this Aura enters, draw a card.",
                "Enchanted creature can't be the target of spells or abilities your opponents control.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                on(d, When::Enters, vec![], vec![draw(1)]);
                rule(d, Rule::CantBeYourOpponentsTarget(These::all(Whose::Attached)));
            },
        ),
        "Angler Turtle" => s(&["Creatures your opponents control attack each combat if able."], |d, _| {
            rule(d, Rule::MustAttack(These::OPPONENTS, Goal::Any));
        }),
        "Shifting Sliver" => s(&["Slivers can't be blocked except by Slivers."], |d, _| {
            let slivers = These::that(Whose::Anyone, Which::Subtype("Sliver"));
            rule(d, Rule::CantBeBlockedBy(slivers, By::NotSubtype("Sliver")));
        }),
        "Deluxe Dragster" => s(
            &[
                "This Vehicle can't be blocked except by Vehicles.",
                "Whenever this Vehicle deals combat damage to a player, you may cast target instant or sorcery card from that player's graveyard without paying its mana cost. If that spell would be put into a graveyard, exile it instead.",
                "Crew 2",
            ],
            |d, _| {
                rule(d, Rule::CantBeBlockedBy(These::THIS, By::NotSubtype("Vehicle")));
                let card = Filter {
                    instant_or_sorcery: true,
                    mp_that_player: true,
                    ..graveyard_cards(false, Controller::Opponent)
                };
                let cast = Effect::LaneLpP(LpPEffect::MayCastSlotFreeExiledAfter(0));
                on(d, When::DealsCombatDamageToPlayer, vec![card], vec![cast]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Willie Lumpkin, Postman" => s(
            &[
                "Willie Lumpkin can't be blocked.",
                "Whenever Willie Lumpkin deals combat damage to an opponent, you draw a card and that player may draw a card. If they do, that player can't attack you or permanents you control during their next turn.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                let mail = vec![draw(1), fight(Fight::ThatPlayerMayDraw), fight(Fight::CantAttackYouIfDrew)];
                on(d, When::DealsCombatDamageToPlayer, vec![], mail);
            },
        ),
        "Trench Behemoth" => s(
            &[
                "Return a land you control to its owner's hand: Untap this creature. It gains hexproof until end of turn.",
                "Landfall — Whenever a land you control enters, target creature an opponent controls attacks during its controller's next combat phase if able.",
            ],
            |d, _| {
                let hide = vec![Effect::UntapSelf, Effect::GrantSelf { keywords: Keywords::HEXPROOF }];
                let n = activated(d, "", false, vec![], hide);
                d.activated[n].return_land = true;
                on(d, When::LandYouControlEnters, vec![OPP_CREATURE], vec![fight(Fight::AttacksNextCombat(0))]);
            },
        ),
        "Call for Aid" => s(
            &["Gain control of all creatures target opponent controls until end of turn. Untap those creatures. They gain haste until end of turn. You can't attack that player this turn. You can't sacrifice those creatures this turn."],
            |d, _| spell(d, vec![OPPONENT], vec![fight(Fight::BorrowTheirCreatures(0))]),
        ),
        _ => None,
    }
}

/// Every card this module scripts, for the reports and the load check.
pub const W4_C_FIGHT2_SCRIPTED: &[&str] = &[
    "Shielding Plax",
    "Angler Turtle",
    "Shifting Sliver",
    "Deluxe Dragster",
    "Willie Lumpkin, Postman",
    "Trench Behemoth",
    "Call for Aid",
];
