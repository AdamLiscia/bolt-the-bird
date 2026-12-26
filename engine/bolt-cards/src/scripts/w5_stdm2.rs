//! Cards push 5, round 2 core lane stdm2: parked Standard meta cards (main deck and sideboard) that
//! its pieces (bolt-core game/w5c_stdm2.rs) unlock, with a few that only needed pieces other lanes
//! already built. Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests:
//! tests/w5_stdm2.rs (cards) and tests/w5_core_stdm2.rs (the pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cAWhat, W3cAWho};
use bolt_core::{W3cBCond, W3cBEffect, W3cHCount, W3cHEffect, W3cHFrom};
use bolt_core::{
    W3cDAmount, W3cDCount, W3cHKinds, W4cSmallEffect, W5cM4Count, W5cPost1Cond, W5cSmallKinds,
    W5cStdm2Effect, W5cStdm2If, W5cStdm2Only, W5cStdm2Static, W5cStdm2When,
};

fn lane(e: W5cStdm2Effect) -> Effect {
    Effect::LaneW5cStdm2(e)
}

/// Void: "if a nonland permanent left the battlefield this turn or a spell was warped this turn".
const VOID: Condition = Condition::W5cStdm2(W5cStdm2If::Void);

/// "Max speed" (lane post1's condition).
const MAX: Condition = Condition::W5cPost1(W5cPost1Cond::MaxSpeed);

/// A static on this object with these keywords, while the lane's condition holds.
fn static_while(d: &mut CardDef, keywords: Keywords, c: W5cStdm2Static) {
    static_on(d, Scope::This, false, keywords);
    d.statics.last_mut().expect("just added").condition = Some(StaticCondition::W5cStdm2(c));
}

/// "[cost]: Return this card from your graveyard to the battlefield with a finality counter on it.
/// Activate only as a sorcery." Returns its number.
fn finality_return(d: &mut CardDef, cost: &str) -> usize {
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![lane(W5cStdm2Effect::ReturnSelfFromGraveyardFinality)],
    );
    d.activated[n].from_graveyard = true;
    d.activated[n].sorcery = true;
    n
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- "Damage can't be prevented this turn." / "Players can't gain life this turn." ----
        "Impractical Joke" => s(
            &["Damage can't be prevented this turn. Impractical Joke deals 3 damage to up to one target creature or planeswalker."],
            |d, _| {
                let f = Filter { players: false, ..Filter::ANY };
                d.spell = Some(up_to(
                    vec![f],
                    vec![lane(W5cStdm2Effect::DamageCantBePreventedThisTurn), damage(3, Recipient::Target(0))],
                ));
            },
        ),
        "Skullcrack" => s(
            &["Players can't gain life this turn. Damage can't be prevented this turn. Skullcrack deals 3 damage to target player or planeswalker."],
            |d, _| {
                let f = Filter { creatures: false, ..Filter::ANY };
                spell(
                    d,
                    vec![f],
                    vec![
                        lane(W5cStdm2Effect::PlayersCantGainLifeThisTurn),
                        lane(W5cStdm2Effect::DamageCantBePreventedThisTurn),
                        damage(3, Recipient::Target(0)),
                    ],
                );
            },
        ),
        // ---- return from the graveyard with a finality counter ----
        // The enters animation as Fleetwheel Cruiser's.
        "Gastal Thrillroller" => s(
            &[
                "When this Vehicle enters, it becomes an artifact creature until end of turn.",
                "Crew 2",
                "{2}{R}, Discard a card: Return this card from your graveyard to the battlefield with a finality counter on it. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::CrewedSelf]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
                let n = finality_return(d, "{2}{R}");
                d.activated[n].discard_any_card = true;
            },
        ),
        "Balustrade Wurm" => s(
            &[
                "This spell can't be countered.",
                "Delirium \u{2014} {2}{G}{G}: Return this card from your graveyard to the battlefield with a finality counter on it. Activate only if there are four or more card types among cards in your graveyard and only as a sorcery.",
            ],
            |d, _| {
                d.uncounterable = true;
                let n = finality_return(d, "{2}{G}{G}");
                d.activated[n].needs_delirium = true;
            },
        ),
        // ---- static conditions ----
        "Stoic Sphinx" => s(
            &["This creature has hexproof as long as you haven't cast a spell this turn."],
            |d, _| static_while(d, Keywords::HEXPROOF, W5cStdm2Static::NoSpellCastThisTurn),
        ),
        // Its counters as Host of the Hereafter's (the +1/+1, stun and keyword counters it had).
        "Essence Channeler" => s(
            &[
                "As long as you've lost life this turn, this creature has flying and vigilance.",
                "Whenever you gain life, put a +1/+1 counter on this creature.",
                "When this creature dies, put its counters on target creature you control.",
            ],
            |d, _| {
                static_while(
                    d,
                    Keywords::FLYING.with(Keywords::VIGILANCE),
                    W5cStdm2Static::LostLifeThisTurn,
                );
                on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
                on(d, When::Dies, vec![YOUR_CREATURE], vec![lane(W5cStdm2Effect::PutSourceLastCountersOn(0))]);
            },
        ),
        // ---- enters tapped if it's not your turn ----
        "Eddymurk Crab" => s(
            &[
                "This spell costs {1} less to cast for each instant and sorcery card in your graveyard.",
                "This creature enters tapped if it's not your turn.",
                "When this creature enters, tap up to two target creatures.",
            ],
            |d, _| {
                static SPELLS: W3cACount =
                    W3cACount::Cards(W3cAWho::You, W3cAWhat { instant: true, sorcery: true, ..W3cAWhat::ANY });
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W5cPost1(&SPELLS), 1));
                d.lp_pb.w5c_stdm2.enters_tapped_unless_your_turn = true;
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![CREATURE; 2], vec![Effect::Tap(0), Effect::Tap(1)]),
                });
            },
        ),
        // The adventure's tuck as Effect::Tuck (its owner chooses top or bottom).
        "Horned Loch-Whale // Lagoon Breach" => s(
            &[
                "Ward {2}",
                "This creature enters tapped unless it's your turn.",
                "Omen: The owner of target attacking creature you don't control puts it on their choice of the top or bottom of their library.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                d.lp_pb.w5c_stdm2.enters_tapped_unless_your_turn = true;
                let attacker = Filter { attacking: true, controller: Controller::Opponent, ..CREATURE };
                omen(d, Ability::new(vec![attacker], vec![Effect::Tuck(0)]));
                d.adventure = true;
            },
        ),
        // ---- healing damage ----
        "Wolverine, Fierce Fighter" => s(
            &[
                "When Wolverine enters, he fights up to one other target creature.",
                "If damage would be dealt to Wolverine, instead that damage is dealt, but all other damage already dealt to him is healed.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![other], vec![Effect::Fight(0)]),
                });
                d.lp_pb.w5c_stdm2.damage_heals_other_damage = true;
            },
        ),
        // ---- effects ----
        // The explore as Jenny's (lane small's); then the power check.
        "Amalia Benavides Aguirre" => s(
            &[
                "Ward\u{2014}Pay 3 life.",
                "Whenever you gain life, Amalia Benavides Aguirre explores. Then destroy all other creatures if its power is exactly 20.",
            ],
            |d, _| {
                d.ward_life = Some(3);
                d.lp_pb.w4c_small.on = true; // the revealed card stays known (`Game::determinize`)
                on(
                    d,
                    When::YouGainLife,
                    vec![],
                    vec![
                        Effect::LaneW4cSmall(W4cSmallEffect::SourceExplores),
                        lane(W5cStdm2Effect::DestroyOtherCreaturesIfSourcePowerIs(20)),
                    ],
                );
            },
        ),
        "Floodpits Drowner" => s(
            &[
                "When this creature enters, tap target creature an opponent controls and put a stun counter on it.",
                "{1}{U}, {T}: Shuffle this creature and target creature with a stun counter on it into their owners' libraries.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]);
                let stunned = Filter { w3ch_counter: Some(W3cHKinds::STUN), ..CREATURE };
                activated(d, "{1}{U}", true, vec![stunned], vec![lane(W5cStdm2Effect::ShuffleSourceAndSlotIntoLibraries(0))]);
            },
        ),
        "Settle the Wreckage" => s(
            &["Exile all attacking creatures target player controls. That player may search their library for that many basic land cards, put those cards onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![lane(W5cStdm2Effect::ExileAttackersOfSlotPlayerFetchBasics(0))]),
        ),
        // ---- void ----
        "Tragic Trajectory" => s(
            &[
                "Target creature gets -2/-2 until end of turn.",
                "Void \u{2014} That creature gets -10/-10 until end of turn instead if a nonland permanent left the battlefield this turn or a spell was warped this turn.",
            ],
            |d, _| {
                d.lp_pb.w5c_stdm2.void = true;
                let pick = Effect::LaneW3cB(W3cBEffect::If {
                    cond: Box::leak(Box::new(W3cBCond::Holds(VOID))),
                    then: vec![Effect::Pump { slot: 0, power: -10, toughness: -10 }].leak(),
                    otherwise: vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }].leak(),
                });
                spell(d, vec![CREATURE], vec![pick]);
            },
        ),
        "Elegy Acolyte" => s(
            &[
                "Whenever one or more creatures you control deal combat damage to a player, you draw a card and lose 1 life.",
                "Void \u{2014} At the beginning of your end step, if a nonland permanent left the battlefield this turn or a spell was warped this turn, create a 2/2 colorless Robot artifact creature token.",
            ],
            |d, t| {
                d.lp_pb.w5c_stdm2.void = true;
                let lose = Effect::LoseLife { who: Who::You, n: 1 };
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![draw(1), lose]);
                let robot = Effect::CreateToken { who: Who::You, def: t.grown("robot_2_2_artifact"), n: 1 };
                conditional(d, When::EndStep { your_turn_only: true }, VOID, vec![], vec![robot]);
            },
        ),
        // ---- attack conditions checked as the trigger triggers ----
        "Preacher of the Schism" => s(
            &[
                "Whenever this creature attacks the player with the most life or tied for most life, create a 1/1 white Vampire creature token with lifelink.",
                "Whenever this creature attacks while you have the most life or are tied for most life, you draw a card and you lose 1 life.",
            ],
            |d, t| {
                d.lp_pb.w5c_stdm2.trigger_time_checks = true;
                let vampire = Effect::CreateToken { who: Who::You, def: t.vampire_lifelink, n: 1 };
                let most = Condition::W5cStdm2(W5cStdm2If::AttacksPlayerWithMostLife);
                conditional(d, When::Attacks, most, vec![], vec![vampire]);
                let lose = Effect::LoseLife { who: Who::You, n: 1 };
                let mine = Condition::W5cStdm2(W5cStdm2If::YouHaveMostLife);
                conditional(d, When::Attacks, mine, vec![], vec![draw(1), lose]);
            },
        ),
        // ---- other lanes' pieces only ----
        // Lane H's counters: the hexproof counter it enters with, the removal (any kind, the
        // player's choice, or none), then the reflexive trigger only if one came off. "That
        // player" as the other combat-damage cards' (`Filter::mp_that_player`).
        "Leatherhead, Swamp Stalker" => s(
            &[
                "Leatherhead enters with a hexproof counter on her.",
                "Whenever Leatherhead deals combat damage to a player, you may remove a counter from her. When you do, destroy target artifact or enchantment that player controls.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w3c_h.enters_with = Some((W3cHKinds::Keyword(Keywords::HEXPROOF), 1));
                let theirs = Filter {
                    controller: Controller::Opponent,
                    mp_that_player: true,
                    creatures: false,
                    players: false,
                    planeswalkers: false,
                    artifacts: true,
                    enchantments: true,
                    ..Filter::ANY
                };
                let reflexive = d.triggers.len() + 1;
                let remove = W3cHEffect::Remove { from: W3cHFrom::Source, kinds: W3cHKinds::Any, n: 1, up_to: true };
                let then = W3cHEffect::If {
                    count: W3cHCount::Removed,
                    at_least: 1,
                    then: vec![Effect::Reflexive(reflexive)].leak(),
                    otherwise: &[],
                };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::LaneW3cH(remove), Effect::LaneW3cH(then)]);
                on(d, When::Never, vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        // ---- a graveyard card to play ----
        // "Until the end of your next turn" counted around the table (lane piece; the shared
        // effect counts two seats).
        "Thor, God of Thunder" => s(
            &[
                "When Thor enters, exile target Equipment, instant, or sorcery card from your graveyard. Until the end of your next turn, you may play that card.",
                "Whenever you cast a noncreature spell, Thor deals damage equal to that spell's mana value to any target.",
            ],
            |d, _| {
                let card = Filter { w5c_stdm2: W5cStdm2Only::EquipmentInstantOrSorcery, ..graveyard_cards(false, Controller::You) };
                let play = W5cStdm2Effect::ExileGraveyardCardPlayableThroughYourNextTurn(0);
                on(d, When::Enters, vec![card], vec![lane(play)]);
                on(d, When::YouCastNoncreatureMv, vec![Filter::ANY], vec![Effect::DamageAmountToAny(0)]);
            },
        ),
        // ---- discards counted ----
        // The hand noted before the discard; the reflexive trigger's X is how many nonland cards
        // left it, its two slots "up to X" (two discards at most).
        "Seasoned Cryomancer" => s(
            &[
                "When this creature enters, draw two cards, then discard two cards. When you discard one or more nonland cards this way, tap up to that many target creatures and put a stun counter on each of them.",
                "{3}{U}{U}, Exile this card from your graveyard: Draw two cards.",
            ],
            |d, _| {
                let reflexive = d.triggers.len() + 1;
                let effects = vec![
                    draw(2),
                    lane(W5cStdm2Effect::NoteHand),
                    discard(2),
                    lane(W5cStdm2Effect::ReflexiveNonlandDiscarded(reflexive)),
                ];
                on(d, When::Enters, vec![], effects);
                let up_to_x = Filter { up_to_x: true, ..CREATURE };
                let mut tap = Ability::new(vec![up_to_x; 2], vec![Effect::TapAndStun(0), Effect::TapAndStun(1)]);
                tap.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::Never, ability: tap });
                let n = activated(d, "{3}{U}{U}", false, vec![], vec![draw(2)]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        // ---- granted triggers ----
        // The granted trigger's "that player" is the player the creature damaged (lane flag).
        "Dreadmaw's Ire" => s(
            &["Until end of turn, target attacking creature gets +2/+2 and gains trample and \"Whenever this creature deals combat damage to a player, destroy target artifact that player controls.\""],
            |d, _| {
                d.lp_pb.w5c_stdm2.granted_that_player = true;
                let attacker = Filter { attacking: true, ..CREATURE };
                let effects = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 2 },
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                    Effect::GrantCombatDamageTrigger { slot: 0, trigger: 0 },
                ];
                spell(d, vec![attacker], effects);
                let theirs = Filter { controller: Controller::Opponent, mp_that_player: true, ..ARTIFACT };
                on(d, When::Never, vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        // ---- more lane pieces ----
        "Full Bore" => s(
            &["Target creature you control gets +3/+2 until end of turn. If that creature was cast for its warp cost, it also gains trample and haste until end of turn."],
            |d, _| {
                let warped = W5cStdm2Effect::GrantIfWarped { slot: 0, keywords: Keywords::TRAMPLE.with(Keywords::HASTE) };
                spell(d, vec![YOUR_CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 2 }, lane(warped)]);
            },
        ),
        // Checked as it triggers, as Preacher's.
        "Nighthowl Pursuer" => s(
            &["Ferocious \u{2014} Whenever this creature attacks while you control a creature with power 4 or greater, this creature gets +2/+2 until end of turn."],
            |d, _| {
                d.lp_pb.w5c_stdm2.trigger_time_checks = true;
                let ferocious = Condition::W5cStdm2(W5cStdm2If::YouControlPowerAtLeast(4));
                conditional(d, When::Attacks, ferocious, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
            },
        ),
        "Brightglass Gearhulk" => s(
            &["When this creature enters, you may search your library for up to two artifact, creature, and/or enchantment cards with mana value 1 or less, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                let kinds = W5cSmallKinds { artifact: true, creature: true, enchantment: true, ..W5cSmallKinds::default() };
                let what = SearchFor::W5cStdm2AnyOfMvAtMost(kinds, 1);
                let find = Effect::Search { what, to: SearchTo::Hand, n: 2, kicked_n: None };
                may(d, When::Enters, vec![], vec![find]);
            },
        ),
        "Lightning, Army of One" => s(
            &["Stagger \u{2014} Whenever Lightning deals combat damage to a player, until your next turn, if a source would deal damage to that player or a permanent that player controls, it deals double that damage instead."],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![lane(W5cStdm2Effect::StaggerThatPlayer)]);
            },
        ),
        "Secret Identity" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Conceal \u{2014} Until end of turn, target creature you control becomes a Citizen with base power and toughness 1/1 and gains hexproof.",
                "\u{2022} Reveal \u{2014} Until end of turn, target creature you control becomes a Hero with base power and toughness 3/4 and gains flying and vigilance.",
            ],
            |d, _| {
                let become_ = |subtype, power, toughness, keywords| {
                    let b = W5cStdm2Effect::BecomeTypeBaseEot { slot: 0, subtype, power, toughness };
                    Ability::new(vec![YOUR_CREATURE], vec![lane(b), Effect::Grant { slot: 0, keywords }])
                };
                d.modes = vec![
                    become_("Citizen", 1, 1, Keywords::HEXPROOF),
                    become_("Hero", 3, 4, Keywords::FLYING.with(Keywords::VIGILANCE)),
                ];
            },
        ),
        "Solitary Cell" => s(
            &[
                "When this artifact enters, exile target nonland permanent an opponent controls with mana value 3 or less until this artifact leaves the battlefield.",
                "{1}, {T}, Discard a legendary card: Draw a card.",
            ],
            |d, _| {
                let small = Filter { max_mana_value: Some(3), ..OPP_NONLAND };
                on(d, When::Enters, vec![small], vec![Effect::ExileUntilSourceLeaves(0)]);
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].w5csm2_discard_legendary = true;
            },
        ),
        "Hemosymbic Mite" => s(
            &["Whenever this creature becomes tapped, another target creature you control gets +X/+X until end of turn, where X is this creature's power."],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                on(d, When::BecomesTapped, vec![other], vec![lane(W5cStdm2Effect::PumpBySourcePowerLastKnown(0))]);
            },
        ),
        // X as cast, remembered by the enters trigger (lane cond's flag); exactly X slots.
        "Lost in the Maze" => s(
            &[
                "When this enchantment enters, tap X target creatures. Put a stun counter on each of those creatures you don't control.",
                "Tapped creatures you control have hexproof.",
            ],
            |d, _| {
                d.lp_pb.w5c_cond.enters_x_last_known = true;
                const SLOTS: u8 = 20;
                let effects = (0..SLOTS).map(|i| lane(W5cStdm2Effect::TapStunUnlessYours(i))).collect();
                let mut a = Ability::new(vec![CREATURE; SLOTS as usize], effects);
                a.targets_exactly_x = true;
                d.triggers.push(Trigger { when: When::Enters, ability: a });
                static_on(d, Scope::YourTappedCreatures, false, Keywords::HEXPROOF);
            },
        ),
        "Moonshadow" => s(
            &[
                "This creature enters with six -1/-1 counters on it.",
                "Whenever one or more permanent cards are put into your graveyard from anywhere while this creature has a -1/-1 counter on it, remove a -1/-1 counter from this creature.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 6;
                d.lp_pb.w5c_stdm2.trigger_time_checks = true;
                let when = When::LaneW5cStdm2(W5cStdm2When::PermanentCardsToYourGraveyard);
                let has = Condition::W5cStdm2(W5cStdm2If::HasMinusCounter);
                conditional(d, when, has, vec![], vec![lane(W5cStdm2Effect::RemoveMinusCounterFromSelf)]);
            },
        ),
        // The granted attack trigger as an Equipment trigger; the equipped creature deals the damage.
        "Sunfire Torch" => s(
            &[
                "Equipped creature gets +1/+0 and has \"Whenever this creature attacks, you may sacrifice Sunfire Torch. When you do, this creature deals 2 damage to any target.\"",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 1, 0, Keywords::NONE);
                let reflexive = d.triggers.len() + 1;
                may(d, When::EquippedAttacks, vec![], vec![lane(W5cStdm2Effect::SacrificeSourceReflexiveWithAttached(reflexive))]);
                let deal = lane(W5cStdm2Effect::ExtraDealsDamageToSlot { slot: 0, n: 2 });
                on(d, When::Never, vec![Filter::ANY], vec![deal]);
                equip(d, "{1}");
            },
        ),
        // ---- printed web-slinging ----
        "Scarlet Spider, Ben Reilly" => s(
            &[
                "Web-slinging {R}{G}",
                "Sensational Save \u{2014} If Scarlet Spider was cast using web-slinging, he enters with X +1/+1 counters on him, where X is the mana value of the returned creature.",
            ],
            |d, _| {
                d.lp_pb.w5c_stdm2.web_slinging = ManaCost::parse("{R}{G}");
                d.lp_pb.w5c_stdm2.web_counters = true;
            },
        ),
        "Spider-Sense" => s(
            &["Web-slinging {U}", "Counter target instant spell, sorcery spell, or triggered ability."],
            |d, _| {
                d.lp_pb.w5c_stdm2.web_slinging = ManaCost::parse("{U}");
                let f = Filter {
                    abilities: true,
                    spell_instant_or_sorcery: true,
                    w5c_stdm2: W5cStdm2Only::AbilityIsTriggered,
                    ..SPELL
                };
                spell(d, vec![f], vec![Effect::CounterSpellOrAbility(0)]);
            },
        ),
        // Speed (lane post1); the exile as Web Up's.
        "Perilous Snare" => s(
            &[
                "Start your engines!",
                "When this artifact enters, exile target nonland permanent an opponent controls until this artifact leaves the battlefield.",
                "Max speed \u{2014} {T}: Put a +1/+1 counter on target creature or Vehicle you control. Activate only as a sorcery.",
            ],
            |d, _| {
                d.lp_pb.w5c_post1.start_engines = true;
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
                let f = Filter { artifacts: true, grpc_creature_or_vehicle: true, controller: Controller::You, ..CREATURE };
                let n = activated(d, "", true, vec![f], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].lpa_only_if = Some(MAX);
                d.activated[n].sorcery = true;
            },
        ),
        // The reduction is lane meta4's; the bounce The Great Synthesis's.
        "Sunderflock" => s(
            &[
                "This spell costs {X} less to cast, where X is the greatest mana value among Elementals you control.",
                "When this creature enters, if you cast it, return all non-Elemental creatures to their owners' hands.",
            ],
            |d, _| {
                let x = W5cM4Count::GreatestManaValueAmongYour("Elemental");
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W5cMeta4(x), 1));
                on_if(d, Condition::CastIt, vec![], vec![Effect::BounceAllCreaturesExceptSubtype("Elemental")]);
            },
        ),
        _ => None,
    }
}

pub const W5_STDM2_SCRIPTED: &[&str] = &[
    "Impractical Joke",
    "Skullcrack",
    "Gastal Thrillroller",
    "Balustrade Wurm",
    "Stoic Sphinx",
    "Essence Channeler",
    "Eddymurk Crab",
    "Horned Loch-Whale // Lagoon Breach",
    "Wolverine, Fierce Fighter",
    "Amalia Benavides Aguirre",
    "Floodpits Drowner",
    "Settle the Wreckage",
    "Perilous Snare",
    "Sunderflock",
    "Tragic Trajectory",
    "Elegy Acolyte",
    "Preacher of the Schism",
    "Leatherhead, Swamp Stalker",
    "Spider-Sense",
    "Thor, God of Thunder",
    "Seasoned Cryomancer",
    "Dreadmaw's Ire",
    "Full Bore",
    "Nighthowl Pursuer",
    "Brightglass Gearhulk",
    "Lightning, Army of One",
    "Secret Identity",
    "Solitary Cell",
    "Hemosymbic Mite",
    "Lost in the Maze",
    "Scarlet Spider, Ben Reilly",
    "Moonshadow",
    "Sunfire Torch",
];
