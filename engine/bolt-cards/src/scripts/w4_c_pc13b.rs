//! Cards push 4, lane pc13b: six precon cards that waited for lanes cond, restrict, p4 and targets.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_pc13b.rs.

use super::*;
use bolt_core::{
    W4cCond, W4cCondCount, W4cCondWho, W4cP4Count, W4cP4Effect, W4cP4From, W4cP4How, W4cP4HowMany, W4cP4Look,
    W4cP4Match, W4cP4Rest, W4cP4Take, W4cP4To, W4cP4Who, W4cRestrictRule, W4cRestrictWhen, W4cRestrictWho,
    W4cTargetsEffect,
};

/// "Look at the top `n` cards of your library", take these, and the rest go there.
const fn look(n: u8, takes: &'static [W4cP4Take], rest: W4cP4Rest) -> W4cP4Look {
    W4cP4Look {
        who: W4cP4Who::You,
        from: W4cP4From::Top(W4cP4Count::Fixed(n)),
        how: W4cP4How::Look,
        takes,
        rest,
    }
}

const ARTIFACT_OR_ENCHANTMENT: W4cP4Match =
    W4cP4Match::AnyOf(&[W4cP4Match::Artifact, W4cP4Match::Enchantment]);

const OWL_TAKES: &[W4cP4Take] = &[W4cP4Take::new(
    W4cP4HowMany::UpTo(1),
    ARTIFACT_OR_ENCHANTMENT,
    W4cP4To::Hand,
)];
const OWL: &W4cP4Look = &look(4, OWL_TAKES, W4cP4Rest::BottomRandom);

const DREAMS_TAKES: &[W4cP4Take] = &[W4cP4Take::new(
    W4cP4HowMany::Exactly(2),
    W4cP4Match::Any,
    W4cP4To::Hand,
)];
const DREAMS: &W4cP4Look = &look(7, DREAMS_TAKES, W4cP4Rest::BottomRandom);

const KARVE_TAKES: &[W4cP4Take] = &[W4cP4Take::new(
    W4cP4HowMany::UpTo(1),
    W4cP4Match::Land,
    W4cP4To::BattlefieldTapped,
)];
const KARVE: &W4cP4Look = &look(1, KARVE_TAKES, W4cP4Rest::Stay);

const fn looks(at: &'static W4cP4Look) -> Effect {
    Effect::LaneW4cP4(W4cP4Effect::Look(at))
}

fn crew(d: &mut CardDef, n: u8) {
    let k = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[k].crew = n;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Shacklegeist" => s(
            &[
                "This creature can block only creatures with flying.",
                "Tap two untapped Spirits you control: Tap target creature you don't control.",
            ],
            |d, _| {
                let fliers = W4cRestrictRule::BlocksOnlyFliers(W4cRestrictWho::THIS);
                d.mana_ext.w4c_restrict.rules.push((W4cRestrictWhen::Always, fliers));
                let n = activated(d, "", false, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
                d.activated[n].tap_named_permanent = Some(Filter { subtype: Some("Spirit"), ..YOUR_PERMANENT });
                d.activated[n].tap_named_count = 2;
                d.activated[n].tap_named_includes_source = true; // it's a Spirit too
            },
        ),
        "Arcanist's Owl" => s(
            &["When this creature enters, look at the top four cards of your library. You may reveal an artifact or enchantment card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| on(d, When::Enters, vec![], vec![looks(OWL)]),
        ),
        "Raiders' Karve" => s(
            &[
                "Whenever this Vehicle attacks, look at the top card of your library. If it's a land card, you may put it onto the battlefield tapped.",
                "Crew 3",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![looks(KARVE)]);
                crew(d, 3);
            },
        ),
        "Drawn from Dreams" => s(
            &["Look at the top seven cards of your library. Put two of them into your hand and the rest on the bottom of your library in a random order."],
            |d, _| spell(d, vec![], vec![looks(DREAMS)]),
        ),
        "Peacewalker Colossus" => s(
            &[
                "{1}{W}: Another target Vehicle you control becomes an artifact creature until end of turn.",
                "Crew 4",
            ],
            |d, _| {
                let vehicle = Filter { subtype: Some("Vehicle"), other: true, ..YOUR_PERMANENT };
                let animate = Effect::LaneW4cTargets(W4cTargetsEffect::BecomesArtifactCreature(0));
                activated(d, "{1}{W}", false, vec![vehicle], vec![animate]);
                crew(d, 4);
            },
        ),
        "Stalwart Pathlighter" => s(
            &["Coven — At the beginning of combat on your turn, if you control three or more creatures with different powers, creatures you control gain indestructible until end of turn."],
            |d, _| {
                let safe = Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE };
                on(d, When::BeginCombatYourTurn, vec![], vec![safe]);
                let coven = W4cCond::AtLeast(W4cCondWho::You, W4cCondCount::DifferentPowers, 3);
                let trigger = d.triggers.last_mut().expect("just added");
                trigger.ability.condition = Some(Condition::W4cCond(Box::leak(Box::new(coven))));
            },
        ),
        _ => None,
    }
}

const YOUR_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    controller: Controller::You,
    ..Filter::ANY
};

/// Every card scripted here.
pub const W4_C_PC13B_SCRIPTED: &[&str] = &[
    "Shacklegeist",
    "Arcanist's Owl",
    "Raiders' Karve",
    "Drawn from Dreams",
    "Peacewalker Colossus",
    "Stalwart Pathlighter",
];
