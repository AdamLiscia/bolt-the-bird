//! Cards push 4 core, lane picks: choices made one at a time as something resolves, and the rarer
//! madness cards (bolt-core game/w4c_picks.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_picks.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAWho};
use bolt_core::game::w4c_picks::{
    W4cPicksBranch, W4cPicksCond, W4cPicksEffect as Op, W4cPicksSameName as Same, W4cPicksWhen as Watch,
    W4C_PICKS_TARGETS,
};

const fn p(e: Op) -> Effect {
    Effect::LaneW4cPicks(e)
}

/// "[...] and all other creatures with the same name as that creature", for one target creature.
fn same_name(d: &mut CardDef, what: Same) {
    spell(d, vec![CREATURE], vec![p(Op::SameName { slot: 0, what })]);
}

/// Madness (CR 702.35), as Dark Withering's (w3_d2).
fn madness(d: &mut CardDef, cost: &str) {
    d.mana_ext.madness = Some(ManaCost::parse(cost).expect("cost"));
    on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
}

/// Turns the lane's madness hooks on.
fn lane(d: &mut CardDef) {
    d.mana_ext.w4c_picks.on = true;
}

/// "If this spell's madness cost was paid, [`paid`] instead."
fn if_madness_paid(paid: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    p(Op::IfMadnessPaid(Box::leak(Box::new(W4cPicksBranch {
        paid: paid.leak(),
        otherwise: otherwise.leak(),
    }))))
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Celestial Judgment" => s(
            &[
                "For each different power among creatures on the battlefield, choose a creature with that power. Destroy each creature not chosen this way.",
            ],
            |d, _| spell(d, vec![], vec![p(Op::KeepOneOfEachPower)]),
        ),
        "Sigarda's Vanguard" => s(
            &[
                "Whenever this creature enters or attacks, choose any number of creatures with different powers. Those creatures gain double strike until end of turn.",
            ],
            |d, _| {
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![p(Op::DifferentPowersGain(Keywords::DOUBLE_STRIKE))]);
                }
            },
        ),
        "Sigardian Zealot" => s(
            &[
                "At the beginning of combat on your turn, choose any number of creatures with different powers. Each of them gets +X/+X and gains vigilance until end of turn, where X is this creature's power.",
            ],
            |d, _| {
                let e = p(Op::DifferentPowersSourcePower(Keywords::VIGILANCE));
                on(d, When::BeginCombatYourTurn, vec![], vec![e]);
            },
        ),
        "Sever the Bloodline" => s(
            &[
                "Exile target creature and all other creatures with the same name as that creature.",
                "Flashback {5}{B}{B}",
            ],
            |d, _| {
                same_name(d, Same::Exile);
                d.flashback = ManaCost::parse("{5}{B}{B}");
            },
        ),
        "Declaration in Stone" => s(
            &[
                "Exile target creature and all other creatures its controller controls with the same name as that creature. That player investigates for each nontoken creature exiled this way.",
            ],
            |d, t| same_name(d, Same::ExileTheirsInvestigate { clue: t.clue as u16 }),
        ),
        "Bile Blight" => s(
            &[
                "Target creature and all other creatures with the same name as that creature get -3/-3 until end of turn.",
            ],
            |d, _| same_name(d, Same::Minus(3)),
        ),
        "First Responder" => s(
            &[
                "At the beginning of your end step, you may return another creature you control to its owner's hand, then put a number of +1/+1 counters equal to that creature's power on this creature.",
            ],
            |d, _| {
                let e = p(Op::MayReturnAnother { creature: true, counters: true });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![e]);
            },
        ),
        "Ambrosia Whiteheart" => s(
            &[
                "When Ambrosia Whiteheart enters, you may return another permanent you control to its owner's hand.",
                "Landfall — Whenever a land you control enters, Ambrosia Whiteheart gets +1/+0 until end of turn.",
            ],
            |d, _| {
                let e = p(Op::MayReturnAnother { creature: false, counters: false });
                on(d, When::Enters, vec![], vec![e]);
                on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
            },
        ),
        "Urge to Feed" => s(
            &[
                "Target creature gets -3/-3 until end of turn. You may tap any number of untapped Vampire creatures you control. If you do, put a +1/+1 counter on each of those Vampires.",
            ],
            |d, _| {
                let shrink = Effect::Pump { slot: 0, power: -3, toughness: -3 };
                spell(d, vec![CREATURE], vec![shrink, p(Op::TapAnyForCounters("Vampire"))]);
            },
        ),
        "Grime Gorger" => s(
            &[
                "Whenever this creature attacks, exile up to one card of each card type from defending player's graveyard. Put a +1/+1 counter on this creature for each card exiled this way.",
            ],
            |d, _| on(d, When::Attacks, vec![], vec![p(Op::ExileOnePerTypeForCounters)]),
        ),
        "Battle for Bretagard" => s(
            &[
                "I — Create a 1/1 white Human Warrior creature token.",
                "II — Create a 1/1 green Elf Warrior creature token.",
                "III — Choose any number of artifact tokens and/or creature tokens you control with different names. For each of them, create a token that's a copy of it.",
            ],
            |d, t| {
                for (n, def) in [(1, t.grown("human_warrior_1_1_white")), (2, t.elf_warrior)] {
                    let warrior = Effect::CreateToken { who: Who::You, def, n: 1 };
                    chapter(d, n, Ability::new(vec![], vec![warrior]));
                }
                chapter(d, 3, Ability::new(vec![], vec![p(Op::CopyDifferentNamedTokens)]));
            },
        ),
        "Shadowgrange Archfiend" => s(
            &[
                "When this creature enters, each opponent sacrifices a creature with the greatest power among creatures they control. You gain life equal to the greatest power among creatures sacrificed this way.",
                "Madness—{2}{B}, Pay 8 life.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![p(Op::SacrificeGreatestPowerGain)]);
                madness(d, "{2}{B}");
                d.mana_ext.w4c_picks.madness_life = 8;
            },
        ),
        // "Any number of targets": a slot per possible target; each needs at least 1 of the damage.
        "Avacyn's Judgment" => s(
            &[
                "Madness {X}{R}",
                "Avacyn's Judgment deals 2 damage divided as you choose among any number of targets. If this spell's madness cost was paid, it deals X damage divided as you choose among those permanents and/or players instead.",
            ],
            |d, _| {
                lane(d);
                d.mana_ext.w4c_picks.divides_madness_x = true;
                let mut a = up_to(vec![Filter::ANY; W4C_PICKS_TARGETS], vec![Effect::DividedDamage]);
                a.divide = 2;
                d.spell = Some(a);
                madness(d, "{X}{R}");
            },
        ),
        "From Under the Floorboards" => s(
            &[
                "Madness {X}{B}{B}",
                "Create three tapped 2/2 black Zombie creature tokens and you gain 3 life. If this spell's madness cost was paid, instead create X of those tokens and you gain X life.",
            ],
            |d, t| {
                lane(d);
                let paid = vec![
                    W3cAEffect::Run(W3cACount::X, W3cADo::TokensTapped { def: t.zombie }).effect(),
                    W3cAEffect::Run(W3cACount::X, W3cADo::GainLife(W3cAWho::You)).effect(),
                ];
                let otherwise = vec![
                    Effect::CreateTokensTapped { def: t.zombie, n: 3 },
                    Effect::GainLife { who: Who::You, n: 3 },
                ];
                spell(d, vec![], vec![if_madness_paid(paid, otherwise)]);
                madness(d, "{X}{B}{B}");
            },
        ),
        "Grave Scrabbler" => s(
            &[
                "Madness {1}{B}",
                "When this creature enters, if its madness cost was paid, you may return target creature card from a graveyard to its owner's hand.",
            ],
            |d, _| {
                lane(d);
                let card = graveyard_cards(true, Controller::Any);
                let mut a = Ability::new(vec![card], vec![Effect::Bounce(0)]).optional();
                a.condition = Some(Condition::W4cPicks(W4cPicksCond::MadnessPaid));
                d.triggers.push(Trigger { when: When::Enters, ability: a });
                madness(d, "{1}{B}");
            },
        ),
        "Falkenrath Gorger" => s(
            &[
                "Each Vampire creature card you own that isn't on the battlefield has madness. The madness cost is equal to its mana cost.",
            ],
            |d, _| {
                lane(d);
                d.mana_ext.w4c_picks.vampires_have_madness = true;
                on(d, When::W4cPicks(Watch::GrantedMadness), vec![], vec![p(Op::GrantedMadnessWindow)]);
            },
        ),
        "Anje Falkenrath" => s(
            &[
                "{T}, Discard a card: Draw a card.",
                "Whenever you discard a card, if it has madness, untap Anje Falkenrath.",
            ],
            |d, _| {
                lane(d);
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].discard_cost = true;
                on(d, When::W4cPicks(Watch::YouDiscardWithMadness), vec![], vec![Effect::UntapSelf]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_PICKS_SCRIPTED: &[&str] = &[
    "Celestial Judgment",
    "Sigarda's Vanguard",
    "Sigardian Zealot",
    "Sever the Bloodline",
    "Declaration in Stone",
    "Bile Blight",
    "First Responder",
    "Ambrosia Whiteheart",
    "Urge to Feed",
    "Grime Gorger",
    "Battle for Bretagard",
    "Shadowgrange Archfiend",
    "Avacyn's Judgment",
    "From Under the Floorboards",
    "Grave Scrabbler",
    "Falkenrath Gorger",
    "Anje Falkenrath",
];
