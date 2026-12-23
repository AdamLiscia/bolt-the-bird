//! Cards push 3, core lane H: cards unlocked by counter operations (bolt-core game/w3c_h.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_h.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPdEffect, LpNEffect, LpPaEffect, LpVEffect, LpWEffect, T8Effect};
use bolt_core::{
    W3cHCount as Count, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W3cHSet, W3cHWhen,
};

const YOURS: Filter = Filter {
    any_permanent: true,
    controller: Controller::You,
    ..Filter::ANY
};
const WALKERS: Filter = Filter {
    creatures: false,
    players: false,
    spells: false,
    controller: Controller::You,
    ..Filter::ANY
};
const OTHER_CREATURE: Filter = Filter {
    other: true,
    ..CREATURE
};
const OTHER_YOURS: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};
const LEGENDS: Filter = Filter {
    legendary_only: true,
    ..YOUR_CREATURE
};
const PLUS_YOURS: Filter = Filter {
    plus_counter: true,
    ..YOUR_CREATURE
};
const THAT_CREATURE: Filter = Filter {
    triggering: true,
    ..CREATURE
};

const ON_YOURS: W3cHSet = W3cHSet::Filter(&YOURS);
const ON_YOUR_CREATURES: W3cHSet = W3cHSet::Filter(&YOUR_CREATURE);

const GAIN: Effect = Effect::GainLife { who: Who::You, n: 1 };
const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };
const GROW: Effect = Effect::CountersSelf { n: 1 };

const fn h(e: Op) -> Effect {
    Effect::LaneW3cH(e)
}

/// `e` with its amount the count.
const fn with(count: Count, e: &'static Effect) -> Effect {
    h(Op::With { count, e })
}

const fn put_self(kind: Kinds) -> Effect {
    h(Op::Put {
        on: At::Source,
        kind,
        n: 1,
    })
}

const fn put_slot(kind: Kinds) -> Effect {
    h(Op::Put {
        on: At::Slot(0),
        kind,
        n: 1,
    })
}

const fn grow_each(set: W3cHSet, n: i32) -> Effect {
    h(Op::PutEach { set, n, untap: false })
}

/// Turns the lane's hooks on: every card here does.
fn lane(d: &mut CardDef) {
    d.lp_pb.w3c_h.on = true;
}

fn enters_plus(d: &mut CardDef, n: i32) {
    d.enters_counters = Some((n, Condition::Always));
}

/// "Remove [n] [kind] counters from this" as (part of) the cost of ability `n`.
fn remove(d: &mut CardDef, ability: usize, kind: Kinds, n: u8) {
    d.activated[ability].w3c_h.remove = Some((kind, n));
}

/// `who` gets `n` rad counters, whose own trigger (`rad_trigger`) is the card's trigger `trigger`.
const fn rad(who: Who, each_player: bool, n: i32, trigger: usize) -> Effect {
    Effect::LaneLpN(LpNEffect::GetRad {
        who,
        each_player,
        n,
        trigger,
    })
}

fn rad_trigger(d: &mut CardDef) {
    on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Guide of Souls" => s(
            &[
                "Whenever another creature you control enters, you gain 1 life and get {E} .",
                "Whenever you attack, you may pay {E}{E}{E}. When you do, put two +1/+1 counters and a flying counter on target attacking creature. It becomes an Angel in addition to its other types.",
            ],
            |d, _| {
                lane(d);
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![GAIN, Effect::Energy(1)]);
                let pay = h(Op::MayPayEnergy { n: Count::Fixed(3), then: &[Effect::Reflexive(2)] });
                on(d, When::YouAttack, vec![], vec![pay]);
                let attacker = Filter { attacking: true, ..CREATURE };
                let gifts = vec![
                    Effect::Counters { slot: 0, n: 2 },
                    put_slot(Kinds::Keyword(Keywords::FLYING)),
                    Effect::LaneLpV(LpVEffect::SlotBecomesSubtypes(0, &["Angel"])),
                ];
                on(d, When::Never, vec![attacker], gifts); // trigger 2: "when you do"
            },
        ),
        "Terrasymbiosis" => s(
            &[
                "Whenever you put one or more +1/+1 counters on a creature you control, you may draw that many cards. Do this only once each turn.",
            ],
            |d, _| {
                lane(d);
                const THEN: &[Effect] = &[Effect::MarkDoneThisTurn, with(Count::EventAmount, &DRAW)];
                let ask = h(Op::May { count: Count::EventAmount, at_least: 1, then: THEN });
                on(d, When::W3cH(W3cHWhen::YouPutPlusCountersOnYourCreature), vec![], vec![Effect::StopIfDoneThisTurn, ask]);
            },
        ),
        "Runaway Steam-Kin" => s(
            &[
                "Whenever you cast a red spell, if this creature has fewer than three +1/+1 counters on it, put a +1/+1 counter on this creature.",
                "Remove three +1/+1 counters from this creature: Add {R}{R}{R}.",
            ],
            |d, _| {
                lane(d);
                let few = Condition::W3cHLessThan(Count::OnSource(Kinds::PLUS), 3);
                conditional(d, When::YouCastColor(3), few, vec![], vec![GROW]);
                let n = activated(d, "", false, vec![], vec![Effect::AddMana { color: Color::Red, n: 3 }]);
                remove(d, n, Kinds::PLUS, 3);
            },
        ),
        "Myojin of Towering Might" => s(
            &[
                "Myojin of Towering Might enters with an indestructible counter on it if you cast it from your hand.",
                "Remove an indestructible counter from Myojin of Towering Might: Distribute eight +1/+1 counters among any number of target creatures you control. They gain trample until end of turn.",
            ],
            |d, _| {
                lane(d);
                d.lp_pb.w3c_h.enters_with_if_cast_from_hand = Some(Kinds::Keyword(Keywords::INDESTRUCTIBLE));
                let mut effects = vec![Effect::DividedCounters];
                effects.extend((0..8).map(|slot| Effect::Grant { slot, keywords: Keywords::TRAMPLE }));
                let n = activated(d, "", false, vec![], vec![]);
                d.activated[n].ability = up_to(vec![YOUR_CREATURE; 8], effects);
                d.activated[n].ability.divide = 8;
                remove(d, n, Kinds::Keyword(Keywords::INDESTRUCTIBLE), 1);
            },
        ),
        "Myojin of Blooming Dawn" => s(
            &[
                "Myojin of Blooming Dawn enters with an indestructible counter on it if you cast it from your hand.",
                "Remove an indestructible counter from Myojin of Blooming Dawn: Create a 1/1 colorless Spirit creature token for each permanent you control.",
            ],
            |d, t| {
                lane(d);
                d.lp_pb.w3c_h.enters_with_if_cast_from_hand = Some(Kinds::Keyword(Keywords::INDESTRUCTIBLE));
                let spirits = h(Op::Tokens { count: Count::Size(ON_YOURS), def: t.spirit_colorless, attacking: false });
                let n = activated(d, "", false, vec![], vec![spirits]);
                remove(d, n, Kinds::Keyword(Keywords::INDESTRUCTIBLE), 1);
            },
        ),
        "Glint-Sleeve Siphoner" => s(
            &[
                "Whenever this creature enters or attacks, you get {E} .",
                "At the beginning of your upkeep, you may pay {E}{E}. If you do, you draw a card and you lose 1 life.",
            ],
            |d, _| {
                lane(d);
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![Effect::Energy(1)]);
                }
                const THEN: &[Effect] = &[DRAW, Effect::LoseLife { who: Who::You, n: 1 }];
                let pay = h(Op::MayPayEnergy { n: Count::Fixed(2), then: THEN });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![pay]);
            },
        ),
        "Ezuri, Claw of Progress" => s(
            &[
                "Whenever a creature you control with power 2 or less enters, you get an experience counter.",
                "At the beginning of combat on your turn, put X +1/+1 counters on another target creature you control, where X is the number of experience counters you have.",
            ],
            |d, _| {
                lane(d);
                const PUT: Effect = Effect::Counters { slot: 0, n: 1 };
                let small = When::W3cH(W3cHWhen::YourCreatureEntersWithPowerAtMost(2));
                on(d, small, vec![], vec![Effect::GrowPd(GrowPdEffect::ExperienceCounter)]);
                on(d, When::BeginCombatYourTurn, vec![OTHER_YOURS], vec![with(Count::Experience, &PUT)]);
            },
        ),
        "Contaminated Drink" => s(
            &[
                "Draw X cards, then you get half X rad counters, rounded up.",
            ],
            |d, _| {
                lane(d);
                const RAD: Effect = rad(Who::You, false, 1, 0);
                rad_trigger(d);
                spell(d, vec![], vec![Effect::DrawX, with(Count::HalfXRoundedUp, &RAD)]);
            },
        ),
        "Otharri, Suns' Glory" => s(
            &[
                "Whenever Otharri attacks, you get an experience counter. Then create a 2/2 red Rebel creature token that's tapped and attacking for each experience counter you have.",
                "{2}{R}{W}, Tap an untapped Rebel you control: Return this card from your graveyard to the battlefield tapped.",
            ],
            |d, t| {
                lane(d);
                let rebels = h(Op::Tokens { count: Count::Experience, def: t.rebel, attacking: true });
                on(d, When::Attacks, vec![], vec![Effect::GrowPd(GrowPdEffect::ExperienceCounter), rebels]);
                let n = activated(d, "{2}{R}{W}", false, vec![], vec![Effect::ReturnSelfTapped]);
                d.activated[n].from_graveyard = true;
                d.activated[n].tap_untapped = Some(("Rebel", 1));
            },
        ),
        "Vexing Radgull" => s(
            &[
                "Whenever this creature deals combat damage to a player, that player gets two rad counters if they don't have any rad counters. Otherwise, proliferate.",
            ],
            |d, _| {
                lane(d);
                rad_trigger(d);
                const FIRST: &[Effect] = &[rad(Who::DefendingPlayer, false, 2, 0)];
                let hit = h(Op::If { count: Count::RadOfThatPlayer, at_least: 1, then: &[Effect::Proliferate], otherwise: FIRST });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![hit]);
            },
        ),
        "Nightkin Ambusher" => s(
            &[
                "Ward {2}",
                "When this creature enters, target player gets four rad counters.",
                "This creature can't be blocked as long as defending player has a rad counter.",
            ],
            |d, _| {
                lane(d);
                d.ward = ManaCost::parse("{2}");
                rad_trigger(d);
                on(d, When::Enters, vec![Filter::PLAYER], vec![rad(Who::TargetPlayer(0), false, 4, 0)]);
                d.lp_pb.w3c_h.unblockable_if_defender_has_rad = true;
            },
        ),
        "Glissa Sunslayer" => s(
            &[
                "Whenever Glissa Sunslayer deals combat damage to a player, choose one —",
                "• You draw a card and lose 1 life.",
                "• Destroy target enchantment.",
                "• Remove up to three counters from target permanent.",
            ],
            |d, _| {
                lane(d);
                let enchantment = Filter { creatures: false, players: false, planeswalkers: false, spells: false, enchantments: true, ..Filter::ANY };
                let permanent = Filter { any_permanent: true, ..Filter::ANY };
                let strip = h(Op::Remove { from: At::Slot(0), kinds: Kinds::Any, n: 3, up_to: true });
                on_modal(
                    d,
                    When::DealsCombatDamageToPlayer,
                    None,
                    vec![
                        Ability::new(vec![], vec![DRAW, Effect::LoseLife { who: Who::You, n: 1 }]),
                        Ability::new(vec![enchantment], vec![Effect::Destroy(0)]),
                        Ability::new(vec![permanent], vec![strip]),
                    ],
                );
            },
        ),
        "Grim Poppet" => s(
            &[
                "This creature enters with three -1/-1 counters on it.",
                "Remove a -1/-1 counter from this creature: Put a -1/-1 counter on another target creature.",
            ],
            |d, _| {
                lane(d);
                d.mana_ext.enters_with_minus_counters = 3;
                let n = activated(d, "", false, vec![OTHER_CREATURE], vec![put_slot(Kinds::MINUS)]);
                remove(d, n, Kinds::MINUS, 1);
            },
        ),
        "Channeler Initiate" => s(
            &[
                "When this creature enters, put three -1/-1 counters on target creature you control.",
                "{T}, Remove a -1/-1 counter from this creature: Add one mana of any color.",
            ],
            |d, _| {
                lane(d);
                let three = h(Op::Put { on: At::Slot(0), kind: Kinds::MINUS, n: 3 });
                on(d, When::Enters, vec![YOUR_CREATURE], vec![three]);
                let n = activated(d, "", true, vec![], vec![Effect::AddManaAnyColor]);
                remove(d, n, Kinds::MINUS, 1);
            },
        ),
        "Purestrain Genestealer" => s(
            &[
                "This creature enters with two +1/+1 counters on it.",
                "Vanguard Species — Whenever this creature attacks, you may remove a +1/+1 counter from it. If you do, search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                lane(d);
                enters_plus(d, 2);
                const THEN: &[Effect] = &[
                    h(Op::Remove { from: At::Source, kinds: Kinds::PLUS, n: 1, up_to: false }),
                    Effect::Search {
                        what: SearchFor::BasicLand,
                        to: SearchTo::Battlefield { tapped: true },
                        n: 1,
                        kicked_n: None,
                    },
                ];
                let ask = h(Op::May { count: Count::OnSource(Kinds::PLUS), at_least: 1, then: THEN });
                on(d, When::Attacks, vec![], vec![ask]);
            },
        ),
        "Mikaeus, the Lunarch" => s(
            &[
                "Mikaeus enters with X +1/+1 counters on it.",
                "{T}: Put a +1/+1 counter on Mikaeus.",
                "{T}, Remove a +1/+1 counter from Mikaeus: Put a +1/+1 counter on each other creature you control.",
            ],
            |d, _| {
                lane(d);
                d.enters_with_x_counters = true;
                activated(d, "", true, vec![], vec![GROW]);
                let n = activated(d, "", true, vec![], vec![grow_each(W3cHSet::Filter(&OTHER_YOURS), 1)]);
                remove(d, n, Kinds::PLUS, 1);
            },
        ),
        "Hexavus" => s(
            &[
                "This creature enters with six +1/+1 counters on it.",
                "{1}, Remove a +1/+1 counter from this creature: Put a flying counter on another target creature.",
                "{1}, Remove a counter from another creature you control: Put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                lane(d);
                enters_plus(d, 6);
                let n = activated(d, "{1}", false, vec![OTHER_CREATURE], vec![put_slot(Kinds::Keyword(Keywords::FLYING))]);
                remove(d, n, Kinds::PLUS, 1);
                let n = activated(d, "{1}", false, vec![], vec![GROW]);
                d.activated[n].w3c_h.from_another_creature = true;
            },
        ),
        "Aetherborn Marauder" => s(
            &[
                "When this creature enters, move any number of +1/+1 counters from other permanents you control onto this creature.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![h(Op::MoveAnyOntoSource { set: ON_YOURS, kind: Kinds::PLUS })]);
            },
        ),
        "Thief of Blood" => s(
            &[
                "As this creature enters, remove all counters from all permanents. This creature enters with a +1/+1 counter on it for each counter removed this way.",
            ],
            |d, _| {
                lane(d);
                d.lp_pb.w3c_h.enters_taking_all_counters = true;
            },
        ),
        "Chandra, Legacy of Fire" => s(
            &[
                "At the beginning of your end step, Chandra deals X damage to each opponent, where X is the number of planeswalkers you control.",
                "+1: Add {R} for each planeswalker you control.",
                "0: Remove a loyalty counter from each of any number of permanents you control. Exile that many cards from the top of your library. You may play them this turn.",
            ],
            |d, _| {
                lane(d);
                const COUNT: Count = Count::Size(W3cHSet::Filter(&WALKERS));
                const BURN: Effect = Effect::Damage { amount: 1, kicked: None, to: Recipient::EachOpponent };
                const RED: Effect = Effect::AddMana { color: Color::Red, n: 1 };
                const EXILE: Effect = Effect::ExileTopToPlayThisTurn(1);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![with(COUNT, &BURN)]);
                loyalty(d, 1, Ability::new(vec![], vec![with(COUNT, &RED)]));
                let take = h(Op::RemoveOneFromEachOfAny { set: ON_YOURS, kinds: Kinds::LOYALTY });
                loyalty(d, 0, Ability::new(vec![], vec![take, with(Count::Removed, &EXILE)]));
            },
        ),
        "Overseer of Vault 76" => s(
            &[
                "First Contact — Whenever Overseer of Vault 76 or another creature you control with power 3 or less enters, put a quest counter on Overseer of Vault 76.",
                "At the beginning of combat on your turn, you may remove three quest counters from among permanents you control. When you do, put a +1/+1 counter on each creature you control and they gain vigilance until end of turn.",
            ],
            |d, _| {
                lane(d);
                on(d, When::W3cH(W3cHWhen::YourCreatureEntersWithPowerAtMost(3)), vec![], vec![put_self(Kinds::QUEST)]);
                const THEN: &[Effect] = &[
                    h(Op::Remove { from: At::Among(ON_YOURS), kinds: Kinds::QUEST, n: 3, up_to: false }),
                    Effect::Reflexive(2),
                ];
                let ask = h(Op::May { count: Count::CountersAmong(ON_YOURS, Kinds::QUEST), at_least: 3, then: THEN });
                on(d, When::BeginCombatYourTurn, vec![], vec![ask]);
                let vigilance = h(Op::PumpEach { set: ON_YOUR_CREATURES, power: 0, toughness: 0, keywords: Keywords::VIGILANCE });
                on(d, When::Never, vec![], vec![grow_each(ON_YOUR_CREATURES, 1), vigilance]); // trigger 2: "when you do"
            },
        ),
        "Aetheric Amplifier" => s(
            &[
                "{T}: Add one mana of any color.",
                "{4}, {T}: Choose one. Activate only as a sorcery.",
                "• Double the number of each kind of counter on target permanent.",
                "• Double the number of each kind of counter you have.",
            ],
            |d, _| {
                lane(d);
                d.mana = Some(ManaSource::of(&Color::ALL));
                let permanent = Filter { any_permanent: true, ..Filter::ANY };
                // Its two modes, each with the cost (CR 602.2b: the mode is chosen as it's activated).
                let each = h(Op::DoubleEachKind { on: At::Slot(0) });
                for (targets, effect) in [(vec![permanent], each), (vec![], h(Op::DoubleYourOwn))] {
                    let n = activated(d, "{4}", true, targets, vec![effect]);
                    d.activated[n].sorcery = true;
                }
            },
        ),
        "Fungal Reaches" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Put a storage counter on this land.",
                "{1}, Remove X storage counters from this land: Add X mana in any combination of {R} and/or {G}.",
            ],
            |d, _| {
                lane(d);
                const EITHER: Effect = Effect::AddManaEither(Color::Red, Color::Green);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{1}", true, vec![], vec![put_self(Kinds::OWN)]);
                let n = activated(d, "{1}", false, vec![], vec![h(Op::Repeat { count: Count::X, e: &EITHER })]);
                d.activated[n].w3c_h.remove_x = Some(Kinds::OWN);
            },
        ),
        "Prize Pig" => s(
            &[
                "Whenever you gain life, put that many ribbon counters on this creature. Then if there are three or more ribbon counters on this creature, remove those counters and untap it.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                lane(d);
                const RIBBON: Effect = put_self(Kinds::OWN);
                const THEN: &[Effect] = &[h(Op::RemoveAll { from: At::Source, kinds: Kinds::OWN }), Effect::UntapSelf];
                let check = h(Op::If { count: Count::OnSource(Kinds::OWN), at_least: 3, then: THEN, otherwise: &[] });
                on(d, When::YouGainLife, vec![], vec![with(Count::EventAmount, &RIBBON), check]);
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Bounty of the Luxa" => s(
            &[
                "At the beginning of your first main phase, remove all flood counters from this enchantment. If no counters were removed this way, put a flood counter on this enchantment and draw a card. Otherwise, add {C}{G}{U}.",
            ],
            |d, _| {
                lane(d);
                const MANA: &[Effect] = &[
                    Effect::AddColorless(1),
                    Effect::AddMana { color: Color::Green, n: 1 },
                    Effect::AddMana { color: Color::Blue, n: 1 },
                ];
                const FLOOD: &[Effect] = &[put_self(Kinds::OWN), DRAW];
                let drain = h(Op::RemoveAll { from: At::Source, kinds: Kinds::OWN });
                let then = h(Op::If { count: Count::Removed, at_least: 1, then: MANA, otherwise: FLOOD });
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![drain, then]);
            },
        ),
        "Phantom Nishoba" => s(
            &[
                "This creature enters with seven +1/+1 counters on it.",
                "Whenever this creature deals damage, you gain that much life.",
                "If damage would be dealt to this creature, prevent that damage. Remove a +1/+1 counter from this creature.",
            ],
            |d, _| {
                lane(d);
                enters_plus(d, 7);
                on(d, When::DealsDamageAmount, vec![], vec![with(Count::EventAmount, &GAIN)]);
                d.lp_pb.w3c_h.phantom = true;
            },
        ),
        "Diamond City" => s(
            &[
                "This land enters with a shield counter on it.",
                "{T}: Add {C}.",
                "{T}: Move a shield counter from this land onto target creature. Activate only if two or more creatures entered the battlefield under your control this turn.",
            ],
            |d, _| {
                lane(d);
                d.lp_pb.w3c_h.enters_with = Some((Kinds::SHIELD, 1));
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let shift = h(Op::MoveOneFromSource { kind: Kinds::SHIELD, to: 0, becomes: Kinds::SHIELD });
                let n = activated(d, "", true, vec![CREATURE], vec![shift]);
                d.activated[n].lpa_only_if = Some(Condition::W3cHAtLeast(Count::CreaturesEnteredUnderYouThisTurn, 2));
            },
        ),
        "Necroskitter" => s(
            &[
                "Wither",
                "Whenever a creature an opponent controls with a -1/-1 counter on it dies, you may return that card to the battlefield under your control.",
            ],
            |d, _| {
                lane(d);
                d.lp_r.wither = true;
                let theirs = W3cHWhen::CreatureDiesWith { whose: Controller::Opponent, nontoken: false, kinds: Kinds::MINUS };
                let that_card = Filter { triggering: true, ..graveyard_cards(true, Controller::Any) };
                may(d, When::W3cH(theirs), vec![that_card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Blowfly Infestation" => s(
            &[
                "Whenever a creature dies, if it had a -1/-1 counter on it, put a -1/-1 counter on target creature.",
            ],
            |d, _| {
                lane(d);
                let any = W3cHWhen::CreatureDiesWith { whose: Controller::Any, nontoken: false, kinds: Kinds::MINUS };
                on(d, When::W3cH(any), vec![CREATURE], vec![put_slot(Kinds::MINUS)]);
            },
        ),
        "Slurrk, All-Ingesting" => s(
            &[
                "Slurrk enters with five +1/+1 counters on it.",
                "Whenever Slurrk or another creature you control dies, if it had a +1/+1 counter on it, put a +1/+1 counter on each creature you control that has a +1/+1 counter on it.",
                "Partner",
            ],
            |d, _| {
                lane(d);
                enters_plus(d, 5);
                let yours = W3cHWhen::CreatureDiesWith { whose: Controller::You, nontoken: false, kinds: Kinds::PLUS };
                on(d, When::W3cH(yours), vec![], vec![grow_each(W3cHSet::Filter(&PLUS_YOURS), 1)]);
            },
        ),
        "Angelic Sleuth" => s(
            &[
                "Whenever another permanent you control leaves the battlefield, if it had counters on it, investigate.",
            ],
            |d, t| {
                lane(d);
                let left = When::W3cH(W3cHWhen::AnotherPermanentYouControlLeavesWithCounters);
                on(d, left, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
            },
        ),
        "Titans' Vanguard" => s(
            &[
                "Devoid",
                "When you cast this spell and whenever this creature attacks, put a +1/+1 counter on each colorless creature you control.",
            ],
            |d, _| {
                lane(d);
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                for when in [When::YouCastThis, When::Attacks] {
                    on(d, when, vec![], vec![grow_each(W3cHSet::YourColorlessCreatures, 1)]);
                }
            },
        ),
        "Tenured Inkcaster" => s(
            &[
                "When this creature enters, put a +1/+1 counter on target creature.",
                "Whenever a creature you control with a +1/+1 counter on it attacks, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, GAIN];
                on(d, When::W3cH(W3cHWhen::YourCreatureWithAttacks(Kinds::PLUS)), vec![], drain);
            },
        ),
        "Winged Hive Tyrant" => s(
            &[
                "The Will of the Hive Mind — Other creatures you control with counters on them have flying and haste.",
            ],
            |d, _| {
                lane(d);
                static_on(d, Scope::W3cHOtherYourCreaturesWithCounters, false, Keywords::FLYING.with(Keywords::HASTE));
            },
        ),
        "Liliana, Death Wielder" => s(
            &[
                "+2: Put a -1/-1 counter on up to one target creature.",
                "−3: Destroy target creature with a -1/-1 counter on it.",
                "−10: Return all creature cards from your graveyard to the battlefield.",
            ],
            |d, _| {
                lane(d);
                let withered = Filter { w3ch_counter: Some(Kinds::MINUS), ..CREATURE };
                loyalty(d, 2, up_to(vec![CREATURE], vec![put_slot(Kinds::MINUS)]));
                loyalty(d, -3, Ability::new(vec![withered], vec![Effect::Destroy(0)]));
                let all = Effect::ReanimateAll { all_graveyards: false, max_mana_value: None };
                loyalty(d, -10, Ability::new(vec![], vec![all]));
            },
        ),
        "Assaultron Dominator" => s(
            &[
                "When this creature enters, you get {E}{E} .",
                "Whenever an artifact creature you control attacks, you may pay {E}. If you do, put your choice of a +1/+1, first strike, or trample counter on that creature.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![Effect::Energy(2)]);
                const CHOICE: &[Kinds] = &[Kinds::PLUS, Kinds::Keyword(Keywords::FIRST_STRIKE), Kinds::Keyword(Keywords::TRAMPLE)];
                const THEN: &[Effect] = &[h(Op::PutChoice { on: At::Slot(0), kinds: CHOICE })];
                let pay = h(Op::MayPayEnergy { n: Count::Fixed(1), then: THEN });
                on(d, When::W3cH(W3cHWhen::YourArtifactCreatureAttacks), vec![THAT_CREATURE], vec![pay]);
            },
        ),
        "Lightning Runner" => s(
            &[
                "Whenever this creature attacks, you get {E}{E} , then you may pay eight {E}. If you pay, untap all creatures you control, and after this phase, there is an additional combat phase.",
            ],
            |d, _| {
                lane(d);
                const THEN: &[Effect] = &[Effect::UntapCreaturesYouControl, Effect::AdditionalCombatAfterThisPhase];
                let pay = h(Op::MayPayEnergy { n: Count::Fixed(8), then: THEN });
                on(d, When::Attacks, vec![], vec![Effect::Energy(2), pay]);
            },
        ),
        "Rampaging Aetherhood" => s(
            &[
                "Trample, ward {2}",
                "At the beginning of your upkeep, you get an amount of {E}  equal to this creature's power. Then you may pay one or more {E}. If you do, put that many +1/+1 counters on this creature.",
            ],
            |d, _| {
                lane(d);
                const ENERGY: Effect = Effect::Energy(1);
                const THEN: &[Effect] = &[with(Count::Removed, &GROW)];
                d.ward = ManaCost::parse("{2}");
                let effects = vec![with(Count::SourcePower, &ENERGY), h(Op::MayPayAnyEnergy { then: THEN })];
                on(d, When::Upkeep { your_turn_only: true }, vec![], effects);
            },
        ),
        "Confiscation Coup" => s(
            &[
                "Choose target artifact or creature. You get {E}{E}{E}{E} , then you may pay an amount of {E} equal to that permanent's mana value. If you do, gain control of it.",
            ],
            |d, _| {
                lane(d);
                let target = Filter { creatures: true, artifacts: true, players: false, planeswalkers: false, spells: false, ..Filter::ANY };
                let pay = h(Op::MayPayEnergy { n: Count::ManaValueOfSlot(0), then: &[Effect::LaneLpPa(LpPaEffect::GainControl(0))] });
                spell(d, vec![target], vec![Effect::Energy(4), pay]);
            },
        ),
        "Ardbert, Warrior of Darkness" => s(
            &[
                "Whenever you cast a white spell, put a +1/+1 counter on each legendary creature you control. They gain vigilance until end of turn.",
                "Whenever you cast a black spell, put a +1/+1 counter on each legendary creature you control. They gain menace until end of turn.",
            ],
            |d, _| {
                lane(d);
                const SET: W3cHSet = W3cHSet::Filter(&LEGENDS);
                for (color, keywords) in [(0, Keywords::VIGILANCE), (2, Keywords::MENACE)] {
                    let grant = h(Op::PumpEach { set: SET, power: 0, toughness: 0, keywords });
                    on(d, When::YouCastColor(color), vec![], vec![grow_each(SET, 1), grant]);
                }
            },
        ),
        "Lily Bowen, Raging Grandma" => s(
            &[
                "Lily Bowen enters with two +1/+1 counters on it.",
                "At the beginning of your upkeep, double the number of +1/+1 counters on Lily Bowen if its power is 16 or less. Otherwise, remove all but one +1/+1 counter from it, then you gain 1 life for each +1/+1 counter removed this way.",
            ],
            |d, _| {
                lane(d);
                enters_plus(d, 2);
                const SHRINK: &[Effect] = &[h(Op::RemoveAllBut { kinds: Kinds::PLUS, keep: 1 }), with(Count::Removed, &GAIN)];
                const DOUBLE: &[Effect] = &[with(Count::OnSource(Kinds::PLUS), &GROW)];
                let check = h(Op::If { count: Count::SourcePower, at_least: 17, then: SHRINK, otherwise: DOUBLE });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![check]);
            },
        ),
        "Strixhaven Stadium" => s(
            &[
                "{T}: Add {C}. Put a point counter on this artifact.",
                "Whenever a creature deals combat damage to you, remove a point counter from this artifact.",
                "Whenever a creature you control deals combat damage to an opponent, put a point counter on this artifact. Then if it has ten or more point counters on it, remove them all and that player loses the game.",
            ],
            |d, _| {
                lane(d);
                d.lp_pb.on_creature_hits_player = true;
                const SCORE: &[Effect] = &[h(Op::RemoveAll { from: At::Source, kinds: Kinds::OWN }), h(Op::ThatPlayerLoses)];
                let lose = h(Op::Remove { from: At::Source, kinds: Kinds::OWN, n: 1, up_to: false });
                let check = h(Op::If { count: Count::OnSource(Kinds::OWN), at_least: 10, then: SCORE, otherwise: &[] });
                activated(d, "", true, vec![], vec![Effect::AddColorless(1), put_self(Kinds::OWN)]);
                on(d, When::CreatureDealsCombatDamageToYou, vec![], vec![lose]);
                on(d, When::LpPbYourCreatureHitsPlayer, vec![], vec![put_self(Kinds::OWN), check]);
            },
        ),
        "Midnight Clock" => s(
            &[
                "{T}: Add {U}.",
                "{2}{U}: Put an hour counter on this artifact.",
                "At the beginning of each upkeep, put an hour counter on this artifact.",
                "When the twelfth hour counter is put on this artifact, shuffle your hand and graveyard into your library, then draw seven cards. Exile this artifact.",
            ],
            |d, _| {
                lane(d);
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                activated(d, "{2}{U}", false, vec![], vec![put_self(Kinds::OWN)]);
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![put_self(Kinds::OWN)]);
                let strike = vec![h(Op::ShuffleHandAndGraveyardThenDraw(7)), Effect::LaneLpW(LpWEffect::ExileSource)];
                on(d, When::KindCountersReachOnThis(12), vec![], strike);
            },
        ),
        "Clockwork Dragon" => s(
            &[
                "This creature enters with six +1/+1 counters on it.",
                "Whenever this creature attacks or blocks, remove a +1/+1 counter from it at end of combat.",
                "{3}: Put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                lane(d);
                enters_plus(d, 6);
                let wind_down = h(Op::Remove { from: At::Source, kinds: Kinds::PLUS, n: 1, up_to: false });
                on(d, When::Never, vec![], vec![wind_down]); // trigger 0: at end of combat
                for when in [When::Attacks, When::Blocks] {
                    on(d, when, vec![], vec![h(Op::AtEndOfCombat(0))]);
                }
                activated(d, "{3}", false, vec![], vec![GROW]);
            },
        ),
        "Exploding Barrel" => s(
            &[
                "{T}: Add one mana of any color. Put a pressure counter on this artifact.",
                "{8}, {T}, Sacrifice this artifact: It deals 20 damage to target creature. This ability costs {1} less to activate for each pressure counter on this artifact. Activate only as a sorcery.",
            ],
            |d, _| {
                lane(d);
                activated(d, "", true, vec![], vec![Effect::AddManaAnyColor, put_self(Kinds::OWN)]);
                let n = activated(d, "{8}", true, vec![CREATURE], vec![damage(20, Recipient::Target(0))]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
                d.activated[n].w3c_h.less_per = Some(Kinds::OWN);
            },
        ),
        "Astarion's Thirst" => s(
            &[
                "Exile target creature. Put X +1/+1 counters on a commander creature you control, where X is the power of the creature exiled this way.",
            ],
            |d, _| {
                lane(d);
                let grow = h(Op::PutOnChosen { set: W3cHSet::YourCommanderCreatures, count: Count::PowerOfSlot(0) });
                spell(d, vec![CREATURE], vec![Effect::Exile(0), grow]);
            },
        ),
        "Enchanted River's Grasp" => s(
            &[
                "Enchant creature",
                "When this Aura enters, tap enchanted creature and remove all counters from it.",
                "Enchanted creature loses all abilities and doesn't untap during its controller's untap step.",
            ],
            |d, _| {
                lane(d);
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                let strip = h(Op::RemoveAll { from: At::Attached, kinds: Kinds::Any });
                on(d, When::Enters, vec![], vec![Effect::TapAttached, strip]);
                attached(d, false, 0, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").lose_abilities = true;
                d.enchanted_doesnt_untap = true;
            },
        ),
        "Divine Intervention" => s(
            &[
                "This enchantment enters with two intervention counters on it.",
                "At the beginning of your upkeep, remove an intervention counter from this enchantment.",
                "When you remove the last intervention counter from this enchantment, the game is a draw.",
            ],
            |d, _| {
                lane(d);
                d.zones.enters_with_kind_counters = 2;
                let tick = h(Op::Remove { from: At::Source, kinds: Kinds::OWN, n: 1, up_to: false });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![tick]);
                on(d, When::W3cH(W3cHWhen::YouRemoveLastOwnCounter), vec![], vec![h(Op::GameIsDraw)]);
            },
        ),
        "Little Bear" => s(
            &[
                "When this creature enters, untap another target creature you control. If that creature is a Bear, put a +1/+1 counter on it.",
            ],
            |d, _| {
                lane(d);
                const GROW_IT: &[Effect] = &[Effect::Counters { slot: 0, n: 1 }];
                let bear = h(Op::If { count: Count::SlotHasSubtype(0, "Bear"), at_least: 1, then: GROW_IT, otherwise: &[] });
                on(d, When::Enters, vec![OTHER_YOURS], vec![Effect::UntapTarget(0), bear]);
            },
        ),
        "Mikey & Leo, Chaos & Order" => s(
            &[
                "Whenever you put a counter on a creature you control, draw a card. This ability triggers only once each turn.",
            ],
            |d, _| {
                lane(d);
                on(d, When::W3cH(W3cHWhen::YouPutCounterOnYourCreatureOnceEachTurn), vec![], vec![DRAW]);
            },
        ),
        "Lasting Tarfire" => s(
            &[
                "At the beginning of each end step, if you put a counter on a creature this turn, this enchantment deals 2 damage to each opponent.",
            ],
            |d, _| {
                lane(d);
                let burn = Effect::Damage { amount: 2, kicked: None, to: Recipient::EachOpponent };
                let put = Condition::W3cHAtLeast(Count::YouPutCounterOnCreatureThisTurn, 1);
                conditional(d, When::EndStep { your_turn_only: false }, put, vec![], vec![burn]);
            },
        ),
        "ED-E, Lonesome Eyebot" => s(
            &[
                "ED-E My Love — Whenever you attack, if the number of attacking creatures is greater than the number of quest counters on ED-E, put a quest counter on it.",
                "{2}, Sacrifice ED-E: Draw a card, then draw an additional card for each quest counter on ED-E.",
            ],
            |d, _| {
                lane(d);
                let more = Condition::W3cHAtLeast(Count::AttackersPastQuestCounters, 1);
                conditional(d, When::YouAttack, more, vec![], vec![put_self(Kinds::QUEST)]);
                let n = activated(d, "{2}", false, vec![], vec![DRAW, with(Count::OnSource(Kinds::QUEST), &DRAW)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Feral Ghoul" => s(
            &[
                "Whenever another creature you control dies, put a +1/+1 counter on this creature.",
                "When this creature dies, each opponent gets a number of rad counters equal to its power.",
            ],
            |d, _| {
                lane(d);
                const RAD: Effect = rad(Who::EachOpponent, false, 1, 0);
                rad_trigger(d);
                on(d, When::AnotherCreatureYouControlDies, vec![], vec![GROW]);
                on(d, When::Dies, vec![], vec![with(Count::SourcePower, &RAD)]);
            },
        ),
        "Aether Snap" => s(
            &[
                "Remove all counters from all permanents and exile all tokens.",
            ],
            |d, _| {
                lane(d);
                const EVERYTHING: Filter = Filter { any_permanent: true, ..Filter::ANY };
                let strip = h(Op::RemoveAll { from: At::Among(W3cHSet::Filter(&EVERYTHING)), kinds: Kinds::Any });
                spell(d, vec![], vec![strip, h(Op::ExileAllTokens)]);
            },
        ),
        "Alharu, Solemn Ritualist" => s(
            &[
                "When Alharu enters, put a +1/+1 counter on each of up to two other target creatures.",
                "Whenever a nontoken creature you control with a +1/+1 counter on it dies, create a 1/1 white Spirit creature token with flying.",
                "Partner",
            ],
            |d, t| {
                lane(d);
                let grow = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![OTHER_CREATURE; 2], grow) });
                let yours = W3cHWhen::CreatureDiesWith { whose: Controller::You, nontoken: true, kinds: Kinds::PLUS };
                on(d, When::W3cH(yours), vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 }]);
            },
        ),
        "Victory's Envoy" => s(
            &[
                "At the beginning of your upkeep, put a +1/+1 counter on each other creature you control.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![grow_each(W3cHSet::Filter(&OTHER_YOURS), 1)]);
            },
        ),
        "The Fifth Doctor" => s(
            &[
                "Peaceful Coexistence — At the beginning of your end step, put a +1/+1 counter on each creature you control that didn't attack or enter this turn. Untap those creatures.",
            ],
            |d, _| {
                lane(d);
                let grow = h(Op::PutEach { set: W3cHSet::YourCreaturesThatStayedBack, n: 1, untap: true });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![grow]);
            },
        ),
        "Lord Jyscal Guado" => s(
            &[
                "At the beginning of each end step, if you put a counter on a creature this turn, investigate.",
            ],
            |d, t| {
                lane(d);
                let put = Condition::W3cHAtLeast(Count::YouPutCounterOnCreatureThisTurn, 1);
                let clue = Effect::Investigate { def: t.clue, n: 1 };
                conditional(d, When::EndStep { your_turn_only: false }, put, vec![], vec![clue]);
            },
        ),
        "Sphinx of the Revelation" => s(
            &[
                "Whenever you gain life, you get that many {E} .",
                "{W}{U}{U}, {T}, Pay X {E}: Draw X cards.",
            ],
            |d, _| {
                lane(d);
                const ENERGY: Effect = Effect::Energy(1);
                on(d, When::YouGainLife, vec![], vec![with(Count::EventAmount, &ENERGY)]);
                let n = activated(d, "{W}{U}{U}", true, vec![], vec![with(Count::X, &DRAW)]);
                d.activated[n].w3c_h.energy_x = true;
            },
        ),
        "HELIOS One" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: You get {E} .",
                "{3}, {T}, Pay X {E}, Sacrifice this land: Destroy target nonland permanent with mana value X. Activate only as a sorcery.",
            ],
            |d, _| {
                lane(d);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{1}", true, vec![], vec![Effect::Energy(1)]);
                let nonland = Filter { creatures: false, players: false, planeswalkers: false, spells: false, nonland_permanents: true, mana_value_is_x: true, ..Filter::ANY };
                let n = activated(d, "{3}", true, vec![nonland], vec![Effect::Destroy(0)]);
                d.activated[n].sorcery = true;
                d.activated[n].sacrifice_self = true;
                d.activated[n].w3c_h.energy_x = true;
            },
        ),
        "Rose Tyler" => s(
            &[
                "Rose Tyler gets +1/+1 for each time counter on it.",
                "Bad Wolf — Whenever Rose Tyler attacks, put a time counter on it for each suspended card you own and each other permanent you control with a time counter on it.",
                "Doctor's companion",
            ],
            |d, _| {
                lane(d);
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 1, Some(Scale::W3cHPerCounterOnSource(Kinds::TIME)));
                const TIME: Effect = put_self(Kinds::TIME);
                on(d, When::Attacks, vec![], vec![with(Count::SuspendedAndOtherTimed, &TIME)]);
                // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
            },
        ),
        "Nexus Mentality" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "• Move all counters from target nonland permanent you control onto another target nonland permanent you control.",
                "• Remove all counters from target nonland permanent you control. Draw a card for each counter removed this way.",
            ],
            |d, _| {
                lane(d);
                let from = Filter { controller: Controller::You, ..OPP_NONLAND };
                let again = Filter { other: true, ..from }; // its own "target", so it may be one of the first two
                let shift = h(Op::MoveAll { from: 0, to: 1 });
                let strip = |slot| vec![h(Op::RemoveAll { from: At::Slot(slot), kinds: Kinds::Any }), with(Count::Removed, &DRAW)];
                let both = [vec![shift], strip(2)].concat();
                d.modes = vec![
                    Ability::new(vec![from, from], vec![shift]),
                    Ability::new(vec![from], strip(0)),
                    Ability::new(vec![from, from, again], both),
                ];
                d.last_mode_needs_commander = true;
            },
        ),
        "Wakka, Devoted Guardian" => s(
            &[
                "Whenever Wakka deals combat damage to a player, destroy up to one target artifact that player controls and put a +1/+1 counter on Wakka.",
                "Blitzball Captain — At the beginning of your end step, if a counter was put on Wakka this turn, put a +1/+1 counter on each other creature you control.",
            ],
            |d, _| {
                lane(d);
                let theirs = Filter { controller: Controller::Opponent, mp_that_player: true, ..ARTIFACT };
                let hit = up_to(vec![theirs], vec![Effect::Destroy(0), GROW]);
                d.triggers.push(Trigger { when: When::DealsCombatDamageToPlayer, ability: hit });
                let put = Condition::W3cHAtLeast(Count::CounterPutOnSourceThisTurn, 1);
                let grow = grow_each(W3cHSet::Filter(&OTHER_YOURS), 1);
                conditional(d, When::EndStep { your_turn_only: true }, put, vec![], vec![grow]);
            },
        ),
        "Scholar of New Horizons" => s(
            &[
                "This creature enters with a +1/+1 counter on it.",
                "{T}, Remove a counter from a permanent you control: Search your library for a Plains card and reveal it. If an opponent controls more lands than you, you may put that card onto the battlefield tapped. If you don't put the card onto the battlefield, put it into your hand. Then shuffle.",
            ],
            |d, _| {
                lane(d);
                enters_plus(d, 1);
                const HAND: Effect = h(Op::PutFound { battlefield: false });
                const OUT: &[Effect] = &[h(Op::PutFound { battlefield: true })];
                let plains = SearchFor::LandTypes { types: [true, false, false, false, false], basic: false };
                let may = h(Op::May { count: Count::FoundAndOpponentHasMoreLands, at_least: 1, then: OUT });
                // Put onto the battlefield, the card is no longer held for the hand.
                let n = activated(d, "", true, vec![], vec![search(plains, SearchTo::LpPaHold), may, HAND]);
                d.activated[n].w3c_h.from_any_permanent = true;
            },
        ),
        "Vampire Socialite" => s(
            &[
                "When this creature enters, if an opponent lost life this turn, put a +1/+1 counter on each other Vampire you control.",
                "As long as an opponent lost life this turn, each other Vampire you control enters with an additional +1/+1 counter on it.",
            ],
            |d, _| {
                lane(d);
                const VAMPIRES: Filter = Filter { subtype: Some("Vampire"), ..OTHER_YOURS };
                let grow = grow_each(W3cHSet::Filter(&VAMPIRES), 1);
                conditional(d, When::Enters, Condition::OpponentLostLifeThisTurn, vec![], vec![grow]);
                d.lp_pb.w3c_h.others_enter_plus_if_opponent_lost_life = Some("Vampire");
            },
        ),
        "Aetherstorm Roc" => s(
            &[
                "Whenever this creature or another creature you control enters, you get {E} .",
                "Whenever this creature attacks, you may pay {E}{E}. If you do, put a +1/+1 counter on it and tap up to one target creature defending player controls.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![Effect::Energy(1)]);
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::Energy(1)]);
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE }; // the defending player's
                const THEN: &[Effect] = &[GROW, Effect::Tap(0)];
                let pay = h(Op::MayPayEnergy { n: Count::Fixed(2), then: THEN });
                d.triggers.push(Trigger { when: When::Attacks, ability: up_to(vec![theirs], vec![pay]) });
            },
        ),
        "Localized Destruction" => s(
            &[
                "You get {E} , then you may pay one or more {E}. If you do, each creature you control with power equal to the amount of {E} paid this way gains indestructible until end of turn.",
                "Destroy all creatures.",
            ],
            |d, _| {
                lane(d);
                const SAVE: &[Effect] = &[h(Op::PumpEach {
                    set: W3cHSet::YourCreaturesWithPowerPaid,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::INDESTRUCTIBLE,
                })];
                spell(d, vec![], vec![Effect::Energy(1), h(Op::MayPayAnyEnergy { then: SAVE }), Effect::DestroyAllCreatures]);
            },
        ),
        "Arcbound Ravager" => s(
            &[
                "Sacrifice an artifact: Put a +1/+1 counter on this creature.",
                "Modular 1",
            ],
            |d, _| {
                lane(d);
                let n = activated(d, "", false, vec![], vec![GROW]);
                d.activated[n].sacrifice_artifact = true;
                enters_plus(d, 1); // modular 1 (CR 702.43a)
                const SHARE: Effect = Effect::Counters { slot: 0, n: 1 };
                let machine = Filter { artifact_cards: true, ..CREATURE };
                may(d, When::Dies, vec![machine], vec![with(Count::OnSource(Kinds::PLUS), &SHARE)]);
            },
        ),
        "Epochrasite" => s(
            &[
                "This creature enters with three +1/+1 counters on it if you didn't cast it from your hand.",
                "When this creature dies, exile it with three time counters on it and it gains suspend.",
            ],
            |d, _| {
                lane(d);
                d.lp_pb.w3c_h.enters_plus_unless_cast_from_hand = 3;
                on(d, When::Dies, vec![], vec![h(Op::ExileSourceSuspended(3))]);
            },
        ),
        "Village Pillagers" => s(
            &[
                "Wither",
                "When this creature enters, it deals 1 damage to each creature your opponents control.",
                "Whenever a creature an opponent controls with a counter on it dies, you create a tapped Treasure token.",
            ],
            |d, t| {
                lane(d);
                d.lp_r.wither = true;
                let sweep = Effect::DamageEachOpponentAndTheirs { amount: 1, player: false, planeswalkers: false };
                on(d, When::Enters, vec![], vec![sweep]);
                let theirs = W3cHWhen::CreatureDiesWith { whose: Controller::Opponent, nontoken: false, kinds: Kinds::Any };
                on(d, When::W3cH(theirs), vec![], vec![Effect::CreateTokensTapped { def: t.treasure, n: 1 }]);
            },
        ),
        _ => None,
    }
}

pub const W3_C_H_SCRIPTED: &[&str] = &[
    "Guide of Souls",
    "Terrasymbiosis",
    "Runaway Steam-Kin",
    "Myojin of Towering Might",
    "Myojin of Blooming Dawn",
    "Glint-Sleeve Siphoner",
    "Ezuri, Claw of Progress",
    "Contaminated Drink",
    "Otharri, Suns' Glory",
    "Vexing Radgull",
    "Nightkin Ambusher",
    "Glissa Sunslayer",
    "Grim Poppet",
    "Channeler Initiate",
    "Purestrain Genestealer",
    "Mikaeus, the Lunarch",
    "Hexavus",
    "Aetherborn Marauder",
    "Thief of Blood",
    "Chandra, Legacy of Fire",
    "Overseer of Vault 76",
    "Aetheric Amplifier",
    "Fungal Reaches",
    "Prize Pig",
    "Bounty of the Luxa",
    "Phantom Nishoba",
    "Diamond City",
    "Necroskitter",
    "Blowfly Infestation",
    "Slurrk, All-Ingesting",
    "Angelic Sleuth",
    "Titans' Vanguard",
    "Tenured Inkcaster",
    "Winged Hive Tyrant",
    "Liliana, Death Wielder",
    "Assaultron Dominator",
    "Lightning Runner",
    "Rampaging Aetherhood",
    "Confiscation Coup",
    "Ardbert, Warrior of Darkness",
    "Lily Bowen, Raging Grandma",
    "Strixhaven Stadium",
    "Midnight Clock",
    "Clockwork Dragon",
    "Exploding Barrel",
    "Astarion's Thirst",
    "Enchanted River's Grasp",
    "Divine Intervention",
    "Little Bear",
    "Mikey & Leo, Chaos & Order",
    "Lasting Tarfire",
    "ED-E, Lonesome Eyebot",
    "Feral Ghoul",
    "Aether Snap",
    "Alharu, Solemn Ritualist",
    "Victory's Envoy",
    "The Fifth Doctor",
    "Lord Jyscal Guado",
    "Sphinx of the Revelation",
    "HELIOS One",
    "Rose Tyler",
    "Nexus Mentality",
    "Wakka, Devoted Guardian",
    "Scholar of New Horizons",
    "Vampire Socialite",
    "Aetherstorm Roc",
    "Localized Destruction",
    "Arcbound Ravager",
    "Epochrasite",
    "Village Pillagers",
];
