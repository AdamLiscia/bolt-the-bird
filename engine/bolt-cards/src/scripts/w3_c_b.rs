//! Cards push 3, lane C_B: cards unlocked by push 3 core lane B, branches on resolution
//! (`Effect::LaneW3cB`, bolt-core game/w3c_b.rs): "if X, A; otherwise B", "unless <player>
//! pays/does Y", negated conditions, and "if you do" / "if you don't".
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_b.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{LpUEffect, W3cBAct, W3cBCond, W3cBEffect, W3cBWho};

/// A branch's effects, kept for the life of the card pool (`W3cBEffect` is `Copy`).
fn fx(v: Vec<Effect>) -> &'static [Effect] {
    v.leak()
}

fn cond(c: W3cBCond) -> &'static W3cBCond {
    Box::leak(Box::new(c))
}

fn when(c: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: cond(c),
        then: fx(then),
        otherwise: fx(otherwise),
    })
}

fn may(who: W3cBWho, act: W3cBAct, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who,
        act,
        then: fx(then),
        otherwise: fx(otherwise),
    })
}

fn must(who: W3cBWho, act: W3cBAct, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::Must {
        who,
        act,
        then: fx(then),
        otherwise: &[],
    })
}

fn cost(s: &str) -> ManaCost {
    ManaCost::parse(s).expect("a mana cost")
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

/// "Sacrifice it unless {C} was spent to cast it" (WUBRG pips), as an enters trigger.
fn sacrifice_unless_spent(d: &mut CardDef, pips: [u8; 5]) {
    let spent = W3cBCond::Holds(Condition::ManaSpentToCastIncludes(pips));
    let sac = when(W3cBCond::Not(cond(spent)), vec![Effect::SacrificeSource], vec![]);
    on(d, When::Enters, vec![], vec![sac]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- league slots ----
        "Aerith, Last Ancient" => s(
            &["Raise — At the beginning of your end step, if you gained life this turn, return target creature card from your graveyard to your hand. If you gained 7 or more life this turn, return that card to the battlefield instead."],
            |d, _| {
                let seven = W3cBCond::Holds(Condition::LpALifeGainedThisTurnAtLeast(7));
                let back = when(seven, vec![Effect::Reanimate(0)], vec![Effect::Bounce(0)]);
                let mut ability = Ability::new(vec![graveyard_cards(true, Controller::You)], vec![back]);
                ability.condition = Some(Condition::YouGainedLifeThisTurn);
                d.triggers.push(Trigger {
                    when: When::EndStep { your_turn_only: true },
                    ability,
                });
            },
        ),
        "Relentless Dead" => s(
            &[
                "When this creature dies, you may pay {B}. If you do, return it to its owner's hand.",
                "When this creature dies, you may pay {X}. If you do, return another target Zombie creature card with mana value X from your graveyard to the battlefield.",
            ],
            |d, _| {
                on(d, When::Dies, vec![], vec![Effect::MayPay(cost("{B}")), Effect::ReturnSelfToHand]);
                // X is chosen as it resolves; only X equal to the target's mana value returns it,
                // so that's the X offered (any other X pays for nothing).
                let zombie = Filter {
                    subtype: Some("Zombie"),
                    other: true,
                    ..graveyard_cards(true, Controller::You)
                };
                let pay = may(W3cBWho::You, W3cBAct::PayGenericSlotManaValue(0), vec![Effect::Reanimate(0)], vec![]);
                on(d, When::Dies, vec![zombie], vec![pay]);
            },
        ),
        "Archghoul of Thraben" => s(
            &["Whenever this creature or another Zombie you control dies, look at the top card of your library. If it's a Zombie card, you may reveal it and put it into your hand. If you don't put the card into your hand, you may put it into your graveyard."],
            |d, _| {
                let mill = || {
                    let one = Effect::Mill { who: Who::You, n: 1 };
                    may(W3cBWho::You, W3cBAct::Choose, vec![one], vec![])
                };
                let to_hand = Effect::LaneLpU(LpUEffect::TopCardToHand);
                let zombie = may(W3cBWho::You, W3cBAct::Choose, vec![to_hand], vec![mill()]);
                let look = when(W3cBCond::TopOfLibraryHasSubtype("Zombie"), vec![zombie], vec![mill()]);
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Zombie"), vec![], vec![look]);
            },
        ),
        "Repulsive Mutation" => s(
            &["Put X +1/+1 counters on target creature you control. Then counter up to one target spell unless its controller pays mana equal to the greatest power among creatures you control."],
            |d, _| {
                let unless = may(
                    W3cBWho::ControllerOfSlot(1),
                    W3cBAct::PayGenericGreatestPowerYouControl,
                    vec![],
                    vec![Effect::Counter(1)],
                );
                let counters = Effect::LaneW3cB(W3cBEffect::CountersX(0));
                let mut ability = Ability::new(vec![YOUR_CREATURE, SPELL], vec![counters, unless]);
                ability.min_targets = Some(1);
                d.spell = Some(ability);
            },
        ),
        "Accumulate Wisdom" => s(
            &["Look at the top three cards of your library. Put one of those cards into your hand and the rest on the bottom of your library in any order. Put each of those cards into your hand instead if there are three or more Lesson cards in your graveyard."],
            |d, _| {
                let lessons = W3cBCond::GraveyardSubtypeAtLeast { sub: "Lesson", n: 3 };
                let top = Effect::LaneLpU(LpUEffect::TopCardToHand);
                let look = Effect::LookAtTop {
                    n: 3,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomAnyOrderTakeOne,
                };
                spell(d, vec![], vec![when(lessons, vec![top, top, top], vec![look])]);
            },
        ),
        "Withering Curse" => s(
            &[
                "All creatures get -2/-2 until end of turn.",
                "Infusion — If you gained life this turn, destroy all creatures instead.",
            ],
            |d, _| {
                let shrink = vec![
                    Effect::PumpAll { who: Who::You, power: -2, toughness: -2 },
                    Effect::PumpAll { who: Who::EachOpponent, power: -2, toughness: -2 },
                ];
                let gained = W3cBCond::Holds(Condition::YouGainedLifeThisTurn);
                spell(d, vec![], vec![when(gained, vec![Effect::DestroyAllCreatures], shrink)]);
            },
        ),
        // ---- precons and the rest ----
        "Court of Ire" => s(
            &[
                "When this enchantment enters, you become the monarch.",
                "At the beginning of your upkeep, this enchantment deals 2 damage to any target. If you're the monarch, it deals 7 damage instead.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let hit = when(
                    W3cBCond::YouAreMonarch,
                    vec![damage(7, Recipient::Target(0))],
                    vec![damage(2, Recipient::Target(0))],
                );
                on(d, When::Upkeep { your_turn_only: true }, vec![Filter::ANY], vec![hit]);
            },
        ),
        "Grey Knight Paragon" => s(
            &["Rites of Banishment — When this creature enters, destroy target attacking creature. If that creature is a Demon, exile it instead."],
            |d, _| {
                let attacking = Filter { attacking: true, ..CREATURE };
                let demon = W3cBCond::SlotHasSubtype { slot: 0, sub: "Demon" };
                on(d, When::Enters, vec![attacking], vec![when(demon, vec![Effect::Exile(0)], vec![Effect::Destroy(0)])]);
            },
        ),
        "Misfortune Teller" => s(
            &["Whenever this creature enters or deals combat damage to a player, exile target card from a graveyard. If it was a creature card, create a 2/2 black Rogue creature token. If it was a land card, create a Treasure token. Otherwise, you gain 3 life."],
            |d, t| {
                let effects = || {
                    let neither = when(W3cBCond::SlotIsLand(0), vec![], vec![gain(3)]);
                    vec![
                        Effect::Exile(0),
                        when(W3cBCond::SlotIsCreature(0), vec![token(t.rogue_2, 1)], vec![neither]),
                        when(W3cBCond::SlotIsLand(0), vec![token(t.treasure, 1)], vec![]),
                    ]
                };
                let card = graveyard_cards(false, Controller::Any);
                on(d, When::Enters, vec![card], effects());
                on(d, When::DealsCombatDamageToPlayer, vec![card], effects());
            },
        ),
        "Plaxmanta" => s(
            &[
                "When this creature enters, creatures you control gain shroud until end of turn.",
                "When this creature enters, sacrifice it unless {G} was spent to cast it.",
            ],
            |d, _| {
                let shroud = Effect::GrantAll { who: Who::You, keywords: Keywords::SHROUD };
                on(d, When::Enters, vec![], vec![shroud]);
                sacrifice_unless_spent(d, [0, 0, 0, 0, 1]);
            },
        ),
        "Azorius Herald" => s(
            &[
                "This creature can't be blocked.",
                "When this creature enters, you gain 4 life.",
                "When this creature enters, sacrifice it unless {U} was spent to cast it.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                on(d, When::Enters, vec![], vec![gain(4)]);
                sacrifice_unless_spent(d, [0, 1, 0, 0, 0]);
            },
        ),
        "Promise of Bunrei" => s(
            &["When a creature you control dies, sacrifice this enchantment. If you do, create four 1/1 colorless Spirit creature tokens."],
            |d, t| {
                let spirits = must(W3cBWho::You, W3cBAct::SacrificeSource, vec![token(t.spirit_colorless, 4)]);
                on(d, When::CreatureYouControlDies, vec![], vec![spirits]);
            },
        ),
        "Thrilling Discovery" => s(
            &["You gain 2 life. Then you may discard two cards. If you do, draw three cards."],
            |d, _| {
                let loot = may(W3cBWho::You, W3cBAct::Discard(2), vec![draw(3)], vec![]);
                spell(d, vec![], vec![gain(2), loot]);
            },
        ),
        "Sacred Mesa" => s(
            &[
                "At the beginning of your upkeep, sacrifice this enchantment unless you sacrifice a Pegasus.",
                "{1}{W}: Create a 1/1 white Pegasus creature token with flying.",
            ],
            |d, t| {
                let unless = may(
                    W3cBWho::You,
                    W3cBAct::SacrificeCreature(Some("Pegasus")),
                    vec![],
                    vec![Effect::SacrificeSource],
                );
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![unless]);
                activated(d, "{1}{W}", false, vec![], vec![token(t.grown("pegasus_1_1_white_flying"), 1)]);
            },
        ),
        "Stoic Farmer" => s(
            &[
                "When this creature enters, search your library for a basic Plains card and reveal it. If an opponent controls more lands than you, put it onto the battlefield tapped. Otherwise, put it into your hand. Then shuffle.",
                "Foretell {1}{W}",
            ],
            |d, _| {
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: true };
                let more = W3cBCond::Holds(Condition::OpponentControlsMoreLands);
                let fetch = when(
                    more,
                    vec![search(plains, SearchTo::Battlefield { tapped: true })],
                    vec![search(plains, SearchTo::Hand)],
                );
                on(d, When::Enters, vec![], vec![fetch]);
                d.mana_ext.foretell = ManaCost::parse("{1}{W}");
                let n = activated(d, "{2}", false, vec![], vec![]);
                d.activated[n].foretell = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Indulgent Tormentor" => s(
            &["At the beginning of your upkeep, draw a card unless target opponent sacrifices a creature of their choice or pays 3 life."],
            |d, _| {
                let them = W3cBWho::TargetPlayer(0);
                let life = may(them, W3cBAct::PayLife(3), vec![], vec![draw(1)]);
                let sac = may(them, W3cBAct::SacrificeCreature(None), vec![], vec![life]);
                on(d, When::Upkeep { your_turn_only: true }, vec![OPPONENT], vec![sac]);
            },
        ),
        "Unlicensed Disintegration" => s(
            &["Destroy target creature. If you control an artifact, Unlicensed Disintegration deals 3 damage to that creature's controller."],
            |d, _| {
                let artifact = W3cBCond::Holds(Condition::ControlArtifactsAtLeast(1));
                let kill = when(
                    artifact,
                    vec![Effect::DestroyDamageController { slot: 0, n: 3 }],
                    vec![Effect::Destroy(0)],
                );
                spell(d, vec![CREATURE], vec![kill]);
            },
        ),
        "Erratic Portal" => s(
            &["{1}, {T}: Return target creature to its owner's hand unless its controller pays {1}."],
            |d, _| {
                let unless = may(W3cBWho::ControllerOfSlot(0), W3cBAct::PayMana(cost("{1}")), vec![], vec![Effect::Bounce(0)]);
                activated(d, "{1}", true, vec![CREATURE], vec![unless]);
            },
        ),
        _ => None,
    }
}

pub const W3_C_B_SCRIPTED: &[&str] = &[
    "Aerith, Last Ancient",
    "Relentless Dead",
    "Archghoul of Thraben",
    "Repulsive Mutation",
    "Accumulate Wisdom",
    "Withering Curse",
    "Court of Ire",
    "Grey Knight Paragon",
    "Misfortune Teller",
    "Plaxmanta",
    "Azorius Herald",
    "Promise of Bunrei",
    "Thrilling Discovery",
    "Sacred Mesa",
    "Stoic Farmer",
    "Indulgent Tormentor",
    "Unlicensed Disintegration",
    "Erratic Portal",
];
