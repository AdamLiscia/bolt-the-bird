//! Cards push 4, lane C_ONES1: cards that each need one small piece of their own (bolt-core
//! game/w4c_ones1.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_ones1.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::W4cOnes1Effect as One;

/// One of this lane's effects.
fn one(e: One) -> Effect {
    Effect::LaneW4cOnes1(e)
}

/// "That creature", which the trigger is about; not a target.
const THAT_ONE: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    triggering: true,
    ..Filter::ANY
};

const YOUR_BASIC_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    basic_only: true,
    controller: Controller::You,
    ..Filter::ANY
};

/// "Madness {cost}" (CR 702.35).
fn madness(d: &mut CardDef, cost: &str) {
    d.mana_ext.madness = Some(ManaCost::parse(cost).expect("cost"));
    on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Murasa Rootgrazer" => s(
            &[
                "{T}: You may put a basic land card from your hand onto the battlefield.",
                "{T}: Return target basic land you control to its owner's hand.",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![one(One::MayPutBasicLandFromHand)]);
                activated(d, "", true, vec![YOUR_BASIC_LAND], vec![Effect::Bounce(0)]);
            },
        ),
        "Leadership Vacuum" => s(
            &[
                "Target player returns each commander they control from the battlefield to the command zone.",
                "Draw a card.",
            ],
            |d, _| {
                let home = one(One::CommandersToCommandZone(0));
                spell(d, vec![Filter::PLAYER], vec![home, draw(1)]);
            },
        ),
        "Gorgon Recluse" => s(
            &[
                "Whenever this creature blocks or becomes blocked by a nonblack creature, destroy that creature at end of combat.",
                "Madness {B}{B}",
            ],
            |d, _| {
                // The delayed trigger (CR 603.7), then the one that sets it up.
                on(d, When::Never, vec![THAT_ONE], vec![Effect::Destroy(0)]);
                let later = one(One::AtEndOfCombatThatCreature(d.triggers.len() - 1));
                on(d, When::Never, vec![THAT_ONE], vec![later]);
                d.mana_ext.w4c_ones1.fights_nonblack = Some(d.triggers.len() - 1);
                madness(d, "{B}{B}");
            },
        ),
        "Nightshade Assassin" => s(
            &[
                "When this creature enters, you may reveal X black cards in your hand. If you do, target creature gets -X/-X until end of turn.",
                "Madness {1}{B}",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![one(One::MayRevealBlackCardsMinus(0))]);
                madness(d, "{1}{B}");
            },
        ),
        "Ace's Baseball Bat" => s(
            &[
                "Equipped creature gets +3/+0.",
                "As long as equipped creature is attacking, it has first strike and must be blocked by a Dalek if able.",
                "Equip legendary creature {1}",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 3, 0, Keywords::NONE);
                d.mana_ext.w4c_ones1.blocked_by_a_dalek = true;
                let legendary = Filter { legendary_only: true, ..YOUR_CREATURE };
                let n = activated(d, "{1}", false, vec![legendary], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
                equip(d, "{3}");
            },
        ),
        "Last Night Together" => s(
            &["Choose two target creatures. Untap them. Put two +1/+1 counters on each of them. They gain vigilance, indestructible, and haste until end of turn. After this main phase, there is an additional combat phase. Only the chosen creatures can attack during that combat phase."],
            |d, _| {
                let keywords = Keywords::VIGILANCE.with(Keywords::INDESTRUCTIBLE).with(Keywords::HASTE);
                let mut effects = per_slots(Effect::UntapTarget);
                effects.extend(per_slots(|slot| Effect::Counters { slot, n: 2 }));
                effects.extend(per_slots(|slot| Effect::Grant { slot, keywords }));
                effects.push(one(One::OnlyTargetsAttackInExtraCombat));
                spell(d, vec![CREATURE; 2], effects);
            },
        ),
        "Stitcher Geralf" => s(
            &["{2}{U}, {T}: Each player mills three cards. Exile up to two creature cards put into graveyards this way. Create an X/X blue Zombie creature token, where X is the total power of the cards exiled this way."],
            |d, t| {
                let def = t.grown("zombie_x_blue");
                activated(d, "{2}{U}", true, vec![], vec![one(One::EachMillsExileTwoMakeXx { n: 3, def })]);
            },
        ),
        "Barbflare Gremlin" => s(
            &["Whenever a player taps a land for mana, if this creature is tapped, that player adds one mana of any type that land produced. Then that land deals 1 damage to that player."],
            |d, _| d.mana_ext.w4c_ones1.tapped_lands_add_same_and_burn = true,
        ),
        "Sally Sparrow" => s(
            &[
                "You may cast creature spells as though they had flash.",
                "Whenever one or more other creatures you control leave the battlefield, investigate. This ability triggers only once each turn.",
            ],
            |d, t| {
                d.mana_ext.w4c_ones1.creatures_flash = true;
                on(d, When::Never, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
                d.mana_ext.w4c_ones1.others_leave = Some(d.triggers.len() - 1);
            },
        ),
        "The War Games" => s(
            &[
                "I \u{2014} Each player creates three tapped 1/1 white Warrior creature tokens. The tokens are goaded for as long as this Saga remains on the battlefield.",
                "II, III \u{2014} Put a +1/+1 counter on each Warrior creature.",
                "IV \u{2014} You may exile a nontoken creature you control. When you do, exile all Warriors.",
            ],
            |d, t| {
                let war = one(One::EachCreatesThreeTappedGoaded { def: t.warrior_white });
                chapter(d, 1, Ability::new(vec![], vec![war]));
                for n in [2, 3] {
                    chapter(d, n, Ability::new(vec![], vec![one(One::CounterOnEachWarriorCreature)]));
                }
                on(d, When::Never, vec![], vec![one(One::ExileAllWarriors)]);
                let end = one(One::MayExileOwnNontokenCreatureThen(d.triggers.len() - 1));
                chapter(d, 4, Ability::new(vec![], vec![end]));
            },
        ),
        _ => None,
    }
}

/// `effect` for each of two target slots.
fn per_slots(effect: impl Fn(u8) -> Effect) -> Vec<Effect> {
    (0..2).map(effect).collect()
}

pub const W4_C_ONES1_SCRIPTED: &[&str] = &[
    "Murasa Rootgrazer",
    "Leadership Vacuum",
    "Gorgon Recluse",
    "Nightshade Assassin",
    "Ace's Baseball Bat",
    "Last Night Together",
    "Stitcher Geralf",
    "Barbflare Gremlin",
    "Sally Sparrow",
    "The War Games",
];
