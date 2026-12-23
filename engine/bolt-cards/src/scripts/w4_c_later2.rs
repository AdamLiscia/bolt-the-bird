//! Cards push 4, engine lane later2: "this turn, whenever ..." and "at the beginning of the next end
//! step" cards, on lane delay's delayed triggers (bolt-core game/w4c_delay.rs, game/w4c_later2.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_later2.rs.

use super::*;
use bolt_core::{
    LpNEffect, LpPdCheck, LpPdSlot, T8Effect, W4cAtktrigAfter, W4cAtktrigEffect, W4cAtktrigWhen, W4cDelayBy,
    W4cDelayEffect, W4cDelayTo, W4cDelayUntil, W4cDelayWhen, W4cL2Effect, W4cTargetsDivide, W4cTargetsRule,
};

/// A lane delay effect: every card here uses one, which turns the hooks on.
fn lane(d: &mut CardDef, e: W4cDelayEffect) -> Effect {
    d.mana_ext.w4c_delay.card = true;
    Effect::LaneW4cDelay(e)
}

/// This lane's effect, with the hooks turned on.
fn l2(d: &mut CardDef, e: W4cL2Effect) -> Effect {
    d.mana_ext.w4c_delay.card = true;
    Effect::LaneW4cL2(e)
}

/// Adds a trigger only an effect puts on the stack; its number.
fn later(d: &mut CardDef, ability: Ability) -> usize {
    on(d, When::Never, vec![], vec![]);
    let trigger = d.triggers.len() - 1;
    d.triggers[trigger].ability = ability;
    trigger
}

/// The effect that sets up trigger number `trigger` "this turn".
fn this_turn(d: &mut CardDef, when: W4cDelayWhen, trigger: usize) -> Effect {
    let until = W4cDelayUntil::EndOfTurn;
    lane(d, W4cDelayEffect::DelayedTrigger { when, until, trigger })
}

const PLANESWALKER: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- "Until ..., whenever ..." ----
        "Kang Dynasty" => s(
            &[
                "I, II \u{2014} For each opponent, tap up to one target creature that player controls. Goad those creatures. Until your next turn, whenever any of those creatures deals combat damage to a player, draw a card.",
                "III \u{2014} Target creature you control gets +1/+1 until end of turn for each card in your hand and can't be blocked this turn.",
            ],
            |d, _| {
                let trigger = later(d, Ability::new(vec![], vec![draw(1)]));
                let mut effects = per_slot(OPP_CREATURE, Effect::Tap);
                effects.extend(per_slot(OPP_CREATURE, Effect::Goad));
                effects.extend(per_slot(OPP_CREATURE, |k| {
                    let (when, until) = (W4cDelayWhen::SlotDealsCombatDamageToPlayer(k), W4cDelayUntil::YourNextTurn);
                    Effect::LaneW4cDelay(W4cDelayEffect::DelayedTrigger { when, until, trigger })
                }));
                for n in [1, 2] {
                    chapter(d, n, up_to(per_player(OPP_CREATURE, LpPdSlot::EachUpTo), effects.clone()));
                }
                let pump = Effect::LaneW4cL2(W4cL2Effect::PumpPerCardInYourHand(0));
                let unblocked = Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE };
                chapter(d, 3, Ability::new(vec![YOUR_CREATURE], vec![pump, unblocked]));
                d.mana_ext.w4c_delay.card = true;
            },
        ),
        "Summon: Good King Mog XII" => s(
            &[
                "I \u{2014} Create two 1/2 white Moogle creature tokens with lifelink.",
                "II, III \u{2014} Whenever you cast a noncreature spell this turn, create a token that's a copy of a non-Saga token you control.",
                "IV \u{2014} Put two +1/+1 counters on each other Moogle you control.",
            ],
            |d, t| {
                let moogles = Effect::CreateToken { who: Who::You, def: t.grown("moogle_1_2_white_lifelink"), n: 2 };
                chapter(d, 1, Ability::new(vec![], vec![moogles]));
                let copy = later(d, Ability::new(vec![], vec![Effect::LaneW4cL2(W4cL2Effect::CopyANonSagaToken)]));
                let casts = this_turn(d, W4cDelayWhen::YouCastNoncreature, copy);
                for n in [2, 3] {
                    chapter(d, n, Ability::new(vec![], vec![casts]));
                }
                let counters = Effect::LaneW4cL2(W4cL2Effect::CountersOnOthersOfYours { subtype: "Moogle", n: 2 });
                chapter(d, 4, Ability::new(vec![], vec![counters]));
            },
        ),
        "Nuka-Nuke Launcher" => s(
            &[
                "Equipped creature gets +3/+0 and has intimidate.",
                "Whenever equipped creature attacks, until the end of defending player's next turn, that player gets two rad counters whenever they cast a spell.",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 3, 0, Keywords::INTIMIDATE);
                // The rad trigger, as Nuclear Fallout's.
                let mill = later(d, Ability::new(vec![], vec![Effect::LaneT8(T8Effect::RadMill)]));
                let rad = LpNEffect::GetRad { who: Who::ThatPlayer, each_player: false, n: 2, trigger: mill };
                let trigger = later(d, Ability::new(vec![], vec![Effect::LaneLpN(rad)]));
                let (when, until) = (W4cDelayWhen::ThatPlayerCasts, W4cDelayUntil::EndOfThatPlayersNextTurn);
                let e = lane(d, W4cDelayEffect::DelayedTrigger { when, until, trigger });
                on(d, When::EquippedAttacks, vec![], vec![e]);
                equip(d, "{3}");
            },
        ),
        "Electric Seaweed" => s(
            &[
                "When this creature enters, until end of turn, whenever another creature dies, this creature deals 1 damage to each non-Wall creature.",
                "{T}: This creature deals 1 damage to any target.",
            ],
            |d, _| {
                let sting = W4cL2Effect::DamageEachCreatureWithout { subtype: "Wall", amount: 1 };
                let trigger = later(d, Ability::new(vec![], vec![Effect::LaneW4cL2(sting)]));
                let e = this_turn(d, W4cDelayWhen::AnotherCreatureDies, trigger);
                on(d, When::Enters, vec![], vec![e]);
                activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "Infested Thrinax" => s(
            &["When this creature enters, until end of turn, whenever a nontoken creature you control dies, create a number of 1/1 green Saproling creature tokens equal to that creature's power."],
            |d, t| {
                let saprolings = Effect::CreateTokensAmount { def: t.grown("saproling_1_1_green") };
                let trigger = later(d, Ability::new(vec![], vec![saprolings]));
                let e = this_turn(d, W4cDelayWhen::YourNontokenCreatureDies, trigger);
                on(d, When::Enters, vec![], vec![e]);
            },
        ),
        "Vivien's Stampede" => s(
            &[
                "Each creature you control gains vigilance, trample, and melee until end of turn.",
                "At the beginning of the next main phase this turn, draw a card for each player who was dealt combat damage this turn.",
            ],
            |d, _| {
                let keywords = Keywords::VIGILANCE.with(Keywords::TRAMPLE);
                let grant = Effect::GrantAll { who: Who::You, keywords };
                let it = Filter { triggering: true, ..CREATURE };
                let trigger = later(d, Ability::new(vec![it], vec![Effect::LaneW4cL2(W4cL2Effect::MeleeOfSlot(0))]));
                let melee = lane(d, W4cDelayEffect::DelayedGrantAttackToYourCreatures { trigger });
                let draws = vec![Effect::LaneW4cL2(W4cL2Effect::DrawPerPlayerDealtCombatDamage)];
                let trigger = later(d, Ability::new(vec![], draws));
                let next_main = this_turn(d, W4cDelayWhen::NextMainPhase, trigger);
                spell(d, vec![], vec![grant, melee, next_main]);
            },
        ),
        "Ghired's Belligerence" => s(
            &["Ghired's Belligerence deals X damage divided as you choose among any number of target creatures. Whenever a creature dealt damage this way dies this turn, populate."],
            |d, _| {
                let trigger = later(d, Ability::new(vec![], vec![Effect::Populate]));
                let w4c = W4cTargetsRule { divide: W4cTargetsDivide::X, ..W4cTargetsRule::NONE };
                let creature = Filter { w4c, ..CREATURE };
                let damage = Effect::LaneW4cL2(W4cL2Effect::DividedDamageThenAsEachDies { trigger });
                // "Any number": as Fire Covenant's.
                d.spell = Some(up_to(vec![creature; 30], vec![damage]));
                d.mana_ext.w4c_delay.card = true;
            },
        ),
        "Great Train Heist" => s(
            &[
                "Spree",
                "+ {2}{R} \u{2014} Untap all creatures you control. If it's your combat phase, there is an additional combat phase after this phase.",
                "+ {2} \u{2014} Creatures you control get +1/+0 and gain first strike until end of turn.",
                "+ {R} \u{2014} Choose target opponent. Whenever a creature you control deals combat damage to that player this turn, create a tapped Treasure token.",
            ],
            |d, t| {
                let treasure = Effect::CreateTokensTapped { def: t.treasure, n: 1 };
                let trigger = later(d, Ability::new(vec![], vec![treasure]));
                let again = Effect::LaneW4cL2(W4cL2Effect::AdditionalCombatIfYourCombat);
                let untap = vec![Effect::UntapCreaturesYouControl, again];
                // Every creature: no power is too low.
                let first_strike = Keywords::FIRST_STRIKE;
                let pump = vec![Effect::PumpYoursPowerAtLeastAndGrant { min: i32::MIN, power: 1, toughness: 0, keywords: first_strike }];
                let when = W4cDelayWhen::CombatDamage { by: W4cDelayBy::YourCreature, to: W4cDelayTo::SlotPlayer(0) };
                let loot = vec![this_turn(d, when, trigger)];
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                // Spree: one mode for each combination of the + modes, each with their total cost.
                let parts = [(untap, vec![]), (pump, vec![]), (loot, vec![opponent])];
                let sets: [&[usize]; 7] = [&[0], &[1], &[2], &[0, 1], &[0, 2], &[1, 2], &[0, 1, 2]];
                d.modes = sets
                    .iter()
                    .map(|set| {
                        let targets = set.iter().flat_map(|&k| parts[k].1.clone()).collect();
                        let effects = set.iter().flat_map(|&k| parts[k].0.clone()).collect();
                        Ability::new(targets, effects)
                    })
                    .collect();
                let cost = |c: &str| ManaCost::parse(c).expect("cost");
                d.mode_costs = ["{2}{R}", "{2}", "{R}", "{4}{R}", "{2}{R}{R}", "{2}{R}", "{4}{R}{R}"].map(cost).to_vec();
            },
        ),
        // ---- "At the beginning of the next end step" ----
        "Nahiri, the Harbinger" => s(
            &[
                "+2: You may discard a card. If you do, draw a card.",
                "\u{2212}2: Exile target enchantment, tapped artifact, or tapped creature.",
                "\u{2212}8: Search your library for an artifact or creature card, put it onto the battlefield, then shuffle. It gains haste. Return it to your hand at the beginning of the next end step.",
            ],
            |d, _| {
                loyalty(d, 2, Ability::new(vec![], vec![Effect::MayDiscardToDraw]));
                let target = Filter { lp_pd_check: LpPdCheck::W4cL2TappedUnlessEnchantment, ..ART_ENCH };
                loyalty(d, -2, Ability::new(vec![target], vec![Effect::Exile(0)]));
                let it = Filter { triggering: true, any_permanent: true, ..ART_ENCH };
                let trigger = later(d, Ability::new(vec![it], vec![Effect::Bounce(0)]));
                let find = Effect::Search {
                    what: SearchFor::W4cL2ArtifactOrCreature,
                    to: SearchTo::LpPaHold,
                    n: 1,
                    kicked_n: None,
                };
                let enters = Effect::LaneW4cL2(W4cL2Effect::FoundEntersWithHasteUntilEndStep { trigger });
                loyalty(d, -8, Ability::new(vec![], vec![find, enters]));
                d.mana_ext.w4c_delay.card = true;
            },
        ),
        "Vronos, Masked Inquisitor" => s(
            &[
                "+1: Up to two other target planeswalkers you control phase out at the beginning of the next end step.",
                "\u{2212}2: For each opponent, return up to one target nonland permanent that player controls to its owner's hand.",
                "\u{2212}7: Target artifact you control becomes a 9/9 Construct artifact creature and gains vigilance, indestructible, and \"This creature can't be blocked.\"",
            ],
            |d, _| {
                let those = Filter { triggering: true, any_permanent: true, ..ART_ENCH };
                let phase = vec![Effect::PhaseOutSlot(0), Effect::PhaseOutSlot(1)];
                let trigger = later(d, up_to(vec![those; 2], phase));
                let e = lane(d, W4cDelayEffect::DelayedNextEndStepAll { trigger });
                let other = Filter { other: true, controller: Controller::You, ..PLANESWALKER };
                loyalty(d, 1, up_to(vec![other; 2], vec![e]));
                let bounce = per_slot(OPP_NONLAND, Effect::Bounce);
                loyalty(d, -2, up_to(per_player(OPP_NONLAND, LpPdSlot::EachUpTo), bounce));
                let yours = Filter { controller: Controller::You, ..ARTIFACT };
                let construct = Effect::LaneW4cL2(W4cL2Effect::BecomesConstruct(0));
                loyalty(d, -7, Ability::new(vec![yours], vec![construct]));
            },
        ),
        "Gilraen, D\u{fa}nedain Protector" => s(
            &["{2}, {T}: Exile another target creature you control. You may return that card to the battlefield under its owner's control. If you don't, at the beginning of the next end step, return that card to the battlefield under its owner's control with a vigilance counter and a lifelink counter on it."],
            |d, _| {
                let back = W4cL2Effect::ReturnThatWithKeywordCounters(&[Keywords::VIGILANCE, Keywords::LIFELINK]);
                let trigger = later(d, Ability::new(vec![], vec![Effect::LaneW4cL2(back)]));
                let other = Filter { other: true, ..YOUR_CREATURE };
                let may = Effect::LaneW4cL2(W4cL2Effect::MayReturnElseAtEndStep { slot: 0, trigger });
                activated(d, "{2}", true, vec![other], vec![Effect::Exile(0), may]);
                d.mana_ext.w4c_delay.card = true;
            },
        ),
        "Jailbreak" => s(
            &["Return target permanent card in an opponent's graveyard to the battlefield under their control. When that permanent enters, return up to one target permanent card with equal or lesser mana value from your graveyard to the battlefield."],
            |d, _| {
                let card = |controller| Filter { permanent_cards: true, ..graveyard_cards(false, controller) };
                // Its X is that permanent's mana value.
                let yours = Filter { mana_value_at_most_x: true, ..card(Controller::You) };
                let back = Effect::LaneW4cL2(W4cL2Effect::ReturnToOwner(0));
                let trigger = later(d, up_to(vec![yours], vec![back]));
                let enters = Effect::LaneW4cL2(W4cL2Effect::WhenThatEnters { trigger });
                spell(d, vec![card(Controller::Opponent)], vec![back, enters]);
                d.mana_ext.w4c_delay.card = true;
            },
        ),
        "Tiana, Ship's Caretaker" => s(
            &["Whenever an Aura or Equipment you control is put into a graveyard from the battlefield, you may return that card to its owner's hand at the beginning of the next end step."],
            |d, _| {
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
                let trigger = later(d, Ability::new(vec![that], vec![Effect::Bounce(0)]).optional());
                let e = lane(d, W4cDelayEffect::DelayedNextEndStep { slot: 0, trigger });
                on(d, When::W4cL2AuraOrEquipmentYouControlDies, vec![that], vec![e]);
            },
        ),
        // ---- Tokens created attacking or blocking ----
        "Kessig Cagebreakers" => s(
            &["Whenever this creature attacks, create a 2/2 green Wolf creature token that's tapped and attacking for each creature card in your graveyard."],
            |d, t| {
                let e = W4cL2Effect::TokensAttackingPerCreatureCardInYourGraveyard { def: t.wolf_green };
                let e = l2(d, e);
                on(d, When::Attacks, vec![], vec![e]);
            },
        ),
        "Rite of Ascension" => s(
            &["Battlefront \u{2014} Whenever you attack, for each opponent you attacked this turn, create a tapped and attacking 2/1 red Klingon Warrior creature token with haste."],
            |d, t| {
                let def = t.grown("klingon_warrior_2_1_red_haste");
                let e = W4cL2Effect::TokenAttackingPerOpponentYouAttacked { def };
                let e = l2(d, e);
                on(d, When::YouAttack, vec![], vec![e]);
            },
        ),
        "Sigiled Sword of Valeron" => s(
            &[
                "Equipped creature gets +2/+0, has vigilance, and is a Knight in addition to its other types.",
                "Whenever equipped creature attacks, create a 2/2 white Knight creature token with vigilance that's attacking.",
                "Equip {3}",
            ],
            |d, t| {
                attached(d, false, 2, 0, Keywords::VIGILANCE);
                d.lp_b.equipped_subtype = Some("Knight");
                let when = W4cAtktrigWhen::AttachedAttacks { granted: false, alone: false };
                let def = t.grown("knight_2_2_white_vigilance");
                let e = W4cAtktrigEffect::TokensAttackingUntapped { def, n: 1 };
                on(d, When::W4cAtktrig(when), vec![], vec![Effect::LaneW4cAtktrig(e)]);
                equip(d, "{3}");
            },
        ),
        "Combat Calligrapher" => s(
            &[
                "Inklings can't attack you or planeswalkers you control.",
                "Whenever a player attacks one of your opponents, that attacking player creates a tapped 2/1 white and black Inkling creature token with flying that's attacking that opponent.",
            ],
            |d, t| {
                d.lp_o.subtype_cant_attack_you = Some("Inkling");
                let e = W4cL2Effect::AttackerCreatesTokenAttackingThem { def: t.inkling };
                let e = l2(d, e);
                on(d, When::W4cL2PlayerAttacksYourOpponent, vec![], vec![e]);
            },
        ),
        "Brimaz, King of Oreskos" => s(
            &[
                "Whenever Brimaz attacks, create a 1/1 white Cat Soldier creature token with vigilance that's attacking.",
                "Whenever Brimaz blocks a creature, create a 1/1 white Cat Soldier creature token with vigilance that's blocking that creature.",
            ],
            |d, t| {
                let def = t.grown("cat_soldier_1_1_white_vigilance");
                let attacking = W4cAtktrigEffect::TokensAttackingUntapped { def, n: 1 };
                on(d, When::Attacks, vec![], vec![Effect::LaneW4cAtktrig(attacking)]);
                let blocking = W4cL2Effect::TokenBlockingThat { def };
                let e = l2(d, blocking);
                on(d, When::W4cL2BlocksACreature, vec![], vec![e]);
            },
        ),
        "Ghalta and Mavren" => s(
            &[
                "Whenever you attack, choose one \u{2014}",
                "\u{2022} Create a tapped and attacking X/X green Dinosaur creature token with trample, where X is the greatest power among other attacking creatures.",
                "\u{2022} Create X 1/1 white Vampire creature tokens with lifelink, where X is the number of other attacking creatures.",
            ],
            |d, t| {
                // The effect sets the Dinosaur's base power and toughness as it's created.
                let def = t.grown("dinosaur_3_3_green_trample");
                let dinosaur = l2(d, W4cL2Effect::XxTokenAttackingGreatestOtherAttacker { def });
                let vampires = l2(d, W4cL2Effect::TokensPerOtherAttacker { def: t.vampire_lifelink });
                let modes = [dinosaur, vampires].map(|e| Ability::new(vec![], vec![e]));
                on_modal(d, When::YouAttack, None, modes.to_vec());
            },
        ),
        _ => None,
    }
}

pub const W4_C_LATER2_SCRIPTED: &[&str] = &[
    "Kang Dynasty",
    "Summon: Good King Mog XII",
    "Nuka-Nuke Launcher",
    "Electric Seaweed",
    "Infested Thrinax",
    "Vivien's Stampede",
    "Ghired's Belligerence",
    "Great Train Heist",
    "Nahiri, the Harbinger",
    "Vronos, Masked Inquisitor",
    "Gilraen, D\u{fa}nedain Protector",
    "Jailbreak",
    "Tiana, Ship's Caretaker",
    "Kessig Cagebreakers",
    "Rite of Ascension",
    "Sigiled Sword of Valeron",
    "Combat Calligrapher",
    "Brimaz, King of Oreskos",
    "Ghalta and Mavren",
];
