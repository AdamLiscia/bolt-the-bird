//! Cards push 4, core lane counters2: whoever puts counters, charge counters by name, and lane H's last
//! cards (bolt-core game/w4c_counters2.rs and game/w3c_h.rs). Card text: assets/CMD_oracle_ext.json.
//! Tests: tests/w4_c_counters2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPdEffect, W3cEFrom, W3cEWay};
use bolt_core::{
    W3cHCount as Count, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W3cHSet, W3cHWhen,
    W4cCounters2Effect as Do, W4cCounters2When as Put, W4C_COUNTERS2_CONTESTED,
};

const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };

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

const fn c2(e: Do) -> Effect {
    Effect::LaneW4cCounters2(e)
}

/// Turns the hooks of game/w4c_counters2.rs on.
fn counters2(d: &mut CardDef) {
    d.lp_pb.w4c_counters2.on = true;
}

/// `n` `def` tokens for you.
fn make(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

const PERMANENT_YOU_CONTROL: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    controller: Controller::You,
    ..Filter::ANY
};

/// "Choose two —": one mode for each pair, in printed order (CR 700.2). `part(m, at)` is mode `m`
/// with its targets starting at slot `at`.
fn choose_two(n: usize, part: impl Fn(usize, u8) -> (Vec<Filter>, Vec<Effect>)) -> Vec<Ability> {
    let mut pairs = Vec::new();
    for a in 0..n {
        for b in a + 1..n {
            let (mut targets, mut effects) = part(a, 0);
            let (t2, e2) = part(b, targets.len() as u8);
            targets.extend(t2);
            effects.extend(e2);
            pairs.push(Ability::new(targets, effects));
        }
    }
    pairs
}

/// Turns the hooks of game/w3c_h.rs on.
fn lane(d: &mut CardDef) {
    d.lp_pb.w3c_h.on = true;
}

/// "Remove [n] [kind] counters from this" as (part of) the cost of ability `n`.
fn remove(d: &mut CardDef, ability: usize, kind: Kinds, n: u8) {
    d.activated[ability].w3c_h.remove = Some((kind, n));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Marcus, Mutant Mayor" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, draw a card if that creature has a +1/+1 counter on it. If it doesn't, put a +1/+1 counter on it.",
            ],
            |d, _| {
                lane(d);
                const GROW_IT: &[Effect] = &[h(Op::Put { on: At::EventObject, kind: Kinds::PLUS, n: 1 })];
                let hit = Op::If { count: Count::OnEventObject(Kinds::PLUS), at_least: 1, then: &[DRAW], otherwise: GROW_IT };
                on(d, When::W3cH(W3cHWhen::YourCreatureHitsPlayer), vec![], vec![h(hit)]);
            },
        ),
        "Geometric Nexus" => s(
            &[
                "Whenever a player casts an instant or sorcery spell, put a number of charge counters on this artifact equal to that spell's mana value.",
                "{6}, {T}, Remove all charge counters from this artifact: Create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it, where X is the number of charge counters removed this way.",
            ],
            |d, t| {
                lane(d);
                const CHARGE: Effect = put_self(Kinds::OWN);
                on(d, When::W3cH(W3cHWhen::PlayerCastsInstantOrSorcery), vec![], vec![with(Count::EventAmount, &CHARGE)]);
                let fractal = h(Op::TokenWithCounters { def: t.grown("fractal"), count: Count::X });
                let n = activated(d, "{6}", true, vec![], vec![fractal]);
                d.activated[n].w3c_h.remove_all = Some(Kinds::OWN);
            },
        ),
        "Trenzalore Clocktower" => s(
            &[
                "{T}: Add {U}. Put a time counter on Trenzalore Clocktower.",
                "{1}{U}, {T}, Remove twelve time counters from Trenzalore Clocktower and exile it: Shuffle your graveyard and hand into your library, then draw seven cards. Activate only if you control a Time Lord.",
            ],
            |d, _| {
                lane(d);
                activated(d, "", true, vec![], vec![Effect::AddMana { color: Color::Blue, n: 1 }, put_self(Kinds::TIME)]);
                let n = activated(d, "{1}{U}", true, vec![], vec![h(Op::ShuffleHandAndGraveyardThenDraw(7))]);
                remove(d, n, Kinds::TIME, 12);
                d.activated[n].exile_self = true;
                // The type line is split at spaces, so the creature type "Time Lord" is held as "Time" and "Lord".
                d.activated[n].lpa_only_if = Some(Condition::ControlSubtypeAtLeast("Time", 1));
            },
        ),
        "Lavabrink Floodgates" => s(
            &[
                "{T}: Add {R}{R}.",
                "At the beginning of each player's upkeep, that player may put a doom counter on this artifact or remove a doom counter from it. Then if it has three or more doom counters on it, sacrifice this artifact. When you do, it deals 6 damage to each creature.",
            ],
            |d, _| {
                lane(d);
                d.mana = Some(ManaSource::of(&[Color::Red]));
                d.mana_amount = 2;
                const BREAK: &[Effect] = &[h(Op::SacrificeSourceThen(1))];
                let check = h(Op::If { count: Count::OnSource(Kinds::OWN), at_least: 3, then: BREAK, otherwise: &[] });
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![h(Op::ActiveMayPutOrRemoveOwn), check]);
                on(d, When::Never, vec![], vec![damage(6, Recipient::EachCreature { without_flying: false })]); // trigger 1: "when you do"
            },
        ),
        "Puca's Covenant" => s(
            &[
                "Whenever a creature you control with a counter on it dies, you may return another target permanent card with mana value less than or equal to the number of counters on that creature from your graveyard to your hand. Do this only once each turn.",
            ],
            |d, _| {
                lane(d);
                let died = W3cHWhen::CreatureDiesWith { whose: Controller::You, nontoken: false, kinds: Kinds::Any };
                let card = Filter {
                    permanent_cards: true,
                    mana_value_at_most_x: true,
                    w3ch_not_event: true,
                    ..graveyard_cards(false, Controller::You)
                };
                const THEN: &[Effect] = &[Effect::MarkDoneThisTurn, Effect::Bounce(0)];
                let ask = h(Op::May { count: Count::Fixed(1), at_least: 1, then: THEN });
                on(d, When::W3cH(died), vec![card], vec![Effect::StopIfDoneThisTurn, ask]);
            },
        ),
        "Era of Innovation" => s(
            &[
                "Whenever an artifact or Artificer you control enters, you may pay {1}. If you do, you get {E}{E} .",
                "Pay six {E}, Sacrifice this enchantment: Draw three cards.",
            ],
            |d, _| {
                lane(d);
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                on(d, When::W3cH(W3cHWhen::ArtifactOrArtificerYouControlEnters), vec![], vec![pay, Effect::Energy(2)]);
                let n = activated(d, "", false, vec![], vec![Effect::Draw { who: Who::You, n: 3 }]);
                d.activated[n].lppa_energy = 6;
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Mizzix of the Izmagnus" => s(
            &[
                "Whenever you cast an instant or sorcery spell with mana value greater than the number of experience counters you have, you get an experience counter.",
                "Instant and sorcery spells you cast cost {1} less to cast for each experience counter you have.",
            ],
            |d, _| {
                lane(d);
                on(d, When::W3cH(W3cHWhen::YouCastInstantOrSorceryPastExperience), vec![], vec![Effect::GrowPd(GrowPdEffect::ExperienceCounter)]);
                d.lp_pb.w3c_h.instant_sorcery_less_per_experience = true;
            },
        ),
        "Behemoth of Vault 0" => s(
            &[
                "When this creature enters, you get {E}{E}{E}{E} .",
                "When this creature dies, you may pay an amount of {E} equal to target nonland permanent's mana value. When you do, destroy that permanent.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![Effect::Energy(4)]);
                const WHEN_YOU_DO: &[Effect] = &[h(Op::ReflexiveAbout { slot: 0, trigger: 2 })];
                let pay = h(Op::MayPayEnergy { n: Count::ManaValueOfSlot(0), then: WHEN_YOU_DO });
                on(d, When::Dies, vec![Filter { controller: Controller::Any, ..OPP_NONLAND }], vec![pay]);
                on(d, When::Never, vec![], vec![h(Op::DestroyEventObject)]); // trigger 2
            },
        ),
        "Gatewatch Beacon" => s(
            &[
                "This artifact enters with three loyalty counters on it.",
                "{T}: Add {W}.",
                "Whenever a planeswalker you control enters, if this artifact has loyalty counters on it, you may move a loyalty counter from this artifact onto that planeswalker.",
            ],
            |d, _| {
                lane(d);
                d.mana = Some(ManaSource::of(&[Color::White]));
                d.zones.enters_with_kind_counters = 3;
                let walker = Filter { any_permanent: true, triggering: true, ..Filter::ANY };
                const MOVE: &[Effect] = &[h(Op::MoveOneFromSource { kind: Kinds::OWN, to: 0, becomes: Kinds::LOYALTY })];
                let ask = h(Op::May { count: Count::OnSource(Kinds::OWN), at_least: 1, then: MOVE });
                let loaded = Condition::W3cHAtLeast(Count::OnSource(Kinds::OWN), 1);
                conditional(d, When::W3cH(W3cHWhen::PlaneswalkerYouControlEnters), loaded, vec![walker], vec![ask]);
            },
        ),
        "Captain Marvel, Apex Avenger" => s(
            &["Whenever you put one or more counters on another creature, if it's not a Kree, you may put the same number and kind of counters on Captain Marvel."],
            |d, _| {
                let unless = Some("Kree");
                on(d, When::W4cCounters2(Put::YouPutOnAnotherCreature { unless }), vec![], vec![c2(Do::MayPutSameOnSource { unless })]);
            },
        ),
        "The Thing" => s(
            &[
                "At the beginning of combat on your turn, if you've cast a noncreature spell this turn, put four +1/+1 counters on The Thing.",
                "Whenever The Thing attacks, you may pay {R}{G}{W}{U}. When you do, double the number of each kind of counter on any number of target permanents you control.",
            ],
            |d, _| {
                lane(d);
                let cast = Condition::W3cC(bolt_core::effect::W3cIf::CastNoncreatureThisTurn);
                conditional(d, When::BeginCombatYourTurn, cast, vec![], vec![Effect::CountersSelf { n: 4 }]);
                let four = ManaCost::parse("{R}{G}{W}{U}").expect("cost");
                on(d, When::Attacks, vec![], vec![Effect::MayPay(four), Effect::Reflexive(2)]);
                // Trigger 2, "when you do": twenty targets at most.
                let double = (0..20).map(|k| h(Op::DoubleEachKind { on: At::Slot(k) })).collect();
                d.triggers.push(Trigger { when: When::Never, ability: up_to(vec![PERMANENT_YOU_CONTROL; 20], double) });
            },
        ),
        "Bold Plagiarist" => s(
            &["Whenever an opponent puts one or more counters on a creature they control, they put the same number and kind of counters on this creature."],
            |d, _| on(d, When::W4cCounters2(Put::OpponentPutsOnTheirCreature), vec![], vec![c2(Do::TheyPutSameOnSource)]),
        ),
        "Kros, Defense Contractor" => s(
            &[
                "At the beginning of your upkeep, put a shield counter on target creature an opponent controls.",
                "Whenever you put one or more counters on a creature you don't control, tap that creature and goad it. It gains trample until your next turn.",
            ],
            |d, _| {
                let shield = h(Op::Put { on: At::Slot(0), kind: Kinds::SHIELD, n: 1 });
                on(d, When::Upkeep { your_turn_only: true }, vec![OPP_CREATURE], vec![shield]);
                on(d, When::W4cCounters2(Put::YouPutOnCreatureYouDontControl), vec![], vec![c2(Do::TapGoadTrampleThatCreature)]);
            },
        ),
        "Blood Curdle" => s(
            &["Destroy target creature. Put a menace counter on a creature you control."],
            |d, _| {
                counters2(d);
                let menace = Kinds::Keyword(Keywords::MENACE);
                spell(d, vec![CREATURE], vec![Effect::Destroy(0), c2(Do::PutOnYourCreature(menace))]);
            },
        ),
        "The Caves of Androzani" => s(
            &[
                "I — Put two stun counters on each of up to two target tapped creatures.",
                "II, III — For each non-Saga permanent, choose a counter on it. You may put an additional counter of that kind on that permanent.",
                "IV — Search your library for a Doctor card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                counters2(d);
                let tapped = Filter { tapped_only: true, ..CREATURE };
                let stun = (0..2).map(|k| h(Op::Put { on: At::Slot(k), kind: Kinds::STUN, n: 2 })).collect();
                chapter(d, 1, up_to(vec![tapped; 2], stun));
                for n in [2, 3] {
                    chapter(d, n, Ability::new(vec![], vec![c2(Do::MayPutAnotherOnEachNonSaga)]));
                }
                chapter(d, 4, Ability::new(vec![], vec![search(SearchFor::Subtype("Doctor"), SearchTo::Hand)]));
            },
        ),
        "Enduring Scalelord" => s(
            &["Whenever one or more +1/+1 counters are put on another creature you control, you may put a +1/+1 counter on this creature."],
            |d, _| may(d, When::W4cCounters2(Put::PlusPutOnYourOtherCreature), vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Venerated Loxodon" => s(
            &["Convoke", "When this creature enters, put a +1/+1 counter on each creature that convoked it."],
            |d, _| {
                counters2(d);
                d.mana_ext.convoke = true;
                d.gr_pc.remembers_convokers = true;
                on(d, When::Enters, vec![], vec![c2(Do::PlusOnEachConvoker)]);
            },
        ),
        "Family's Favor" => s(
            &["Whenever you attack, put a shield counter on target attacking creature. Until end of turn, it gains \"Whenever this creature deals combat damage to a player, remove a shield counter from it. If you do, draw a card.\""],
            |d, _| {
                counters2(d);
                let attacker = Filter { attacking: true, ..CREATURE };
                let shield = h(Op::Put { on: At::Slot(0), kind: Kinds::SHIELD, n: 1 });
                on(d, When::YouAttack, vec![attacker], vec![shield, c2(Do::GrantHitTrigger { slot: 0, trigger: 1 })]);
                let cash_in = Do::RemoveFromThatCreatureThen { kind: Kinds::SHIELD, then: &[DRAW] };
                on(d, When::Never, vec![], vec![c2(cash_in)]); // trigger 1: what it gains
            },
        ),
        "Me, the Immortal" => s(
            &[
                "At the beginning of combat on your turn, put your choice of a +1/+1, first strike, vigilance, or menace counter on Me.",
                "Counters remain on Me as it moves to any zone other than a player's hand or library.",
                "You may cast this card from your graveyard by discarding two cards in addition to paying its other costs.",
            ],
            |d, _| {
                counters2(d);
                const CHOICE: &[Kinds] = &[
                    Kinds::PLUS,
                    Kinds::Keyword(Keywords::FIRST_STRIKE),
                    Kinds::Keyword(Keywords::VIGILANCE),
                    Kinds::Keyword(Keywords::MENACE),
                ];
                on(d, When::BeginCombatYourTurn, vec![], vec![h(Op::PutChoice { on: At::Source, kinds: CHOICE })]);
                d.lp_pb.w4c_counters2.counters_remain = true;
                d.zones.w3c_e.ways = vec![W3cEWay { from: W3cEFrom::ThisCard, discard: 2, ..W3cEWay::NONE }];
            },
        ),
        "Fleecemane Lion" => s(
            &["{3}{G}{W}: Monstrosity 1.", "As long as this creature is monstrous, it has hexproof and indestructible."],
            |d, _| {
                counters2(d);
                activated(d, "{3}{G}{W}", false, vec![], vec![c2(Do::Monstrosity(1))]);
                d.lp_pb.w4c_counters2.while_monstrous = Some(Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE));
            },
        ),
        "Stormbreath Dragon" => s(
            &[
                "Flying, haste, protection from white",
                "{5}{R}{R}: Monstrosity 3.",
                "When this creature becomes monstrous, it deals damage to each opponent equal to the number of cards in that player's hand.",
            ],
            |d, _| {
                counters2(d);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::HASTE);
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [true, false, false, false, false];
                activated(d, "{5}{R}{R}", false, vec![], vec![c2(Do::Monstrosity(3))]);
                on(d, When::LpHBecomesMonstrous, vec![], vec![c2(Do::DamageOpponentsPerCardInHand)]);
            },
        ),
        "Optimization Annex" => s(
            &["If one or more charge counters would be put on an artifact you control, that many plus one charge counters are put on it instead."],
            |d, _| {
                counters2(d);
                d.lp_pb.w4c_counters2.charge_plus_one = true;
            },
        ),
        "Flourishing Defenses" => s(
            &["Whenever a -1/-1 counter is put on a creature, you may create a 1/1 green Elf Warrior creature token."],
            |d, t| {
                let when = Put::KindPutOnCreature { kind: 1, by_you: false, for_each: true };
                may(d, When::W4cCounters2(when), vec![], vec![make(t.elf_warrior, 1)]);
            },
        ),
        "Hapatra, Vizier of Poisons" => s(
            &[
                "Whenever Hapatra deals combat damage to a player, you may put a -1/-1 counter on target creature.",
                "Whenever you put one or more -1/-1 counters on a creature, create a 1/1 green Snake creature token with deathtouch.",
            ],
            |d, t| {
                let minus = h(Op::Put { on: At::Slot(0), kind: Kinds::MINUS, n: 1 });
                may(d, When::DealsCombatDamageToPlayer, vec![CREATURE], vec![minus]);
                let when = Put::KindPutOnCreature { kind: 1, by_you: true, for_each: false };
                on(d, When::W4cCounters2(when), vec![], vec![make(t.grown("snake_1_1_green_deathtouch"), 1)]);
            },
        ),
        "Wickersmith's Tools" => s(
            &[
                "Whenever one or more -1/-1 counters are put on a creature, put a charge counter on this artifact.",
                "{T}: Add one mana of any color.",
                "{5}, {T}, Sacrifice this artifact: Create X tapped 2/2 colorless Scarecrow artifact creature tokens, where X is the number of charge counters on this artifact.",
            ],
            |d, t| {
                lane(d);
                let when = Put::KindPutOnCreature { kind: 1, by_you: false, for_each: false };
                on(d, When::W4cCounters2(when), vec![], vec![put_self(Kinds::OWN)]);
                d.mana = Some(ManaSource::of(&Color::ALL));
                // The number it had as it last existed on the battlefield (CR 608.2h).
                let count = Count::OnSource(Kinds::OWN);
                let crows = Do::TokensTapped { def: t.grown("scarecrow_2_2_artifact"), count };
                let n = activated(d, "{5}", true, vec![], vec![c2(crows)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Titan of Industry" => s(
            &[
                "When this creature enters, choose two —",
                "• Destroy target artifact or enchantment.",
                "• Target player gains 5 life.",
                "• Create a 4/4 green Rhino Warrior creature token.",
                "• Put a shield counter on a creature you control.",
            ],
            |d, t| {
                counters2(d);
                let rhino = t.grown("rhino_warrior_4_4_green");
                let mut a = Ability::new(vec![], vec![]);
                a.modes = choose_two(4, |m, at| match m {
                    0 => (vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(at)]),
                    1 => (vec![Filter::PLAYER], vec![Effect::GainLife { who: Who::TargetPlayer(at), n: 5 }]),
                    2 => (vec![], vec![make(rhino, 1)]),
                    _ => (vec![], vec![c2(Do::PutOnYourCreature(Kinds::SHIELD))]),
                });
                d.triggers.push(Trigger { when: When::Enters, ability: a });
            },
        ),
        "Sinister Gnarlbark" => s(
            &["At the beginning of your end step, draw a card and blight 1."],
            |d, _| {
                counters2(d);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![DRAW, c2(Do::PutOnYourCreature(Kinds::MINUS))]);
            },
        ),
        "Aven Mimeomancer" => s(
            &["At the beginning of your upkeep, you may put a feather counter on target creature. If you do, that creature has base power and toughness 3/1 and has flying for as long as it has a feather counter on it."],
            |d, _| {
                counters2(d);
                may(d, When::Upkeep { your_turn_only: true }, vec![CREATURE], vec![c2(Do::Feather { slot: 0 })]);
            },
        ),
        "Turf War" => s(
            &[
                "When this enchantment enters, for each player, put a contested counter on target land that player controls.",
                "Whenever a creature deals combat damage to a player, if that player controls one or more lands with contested counters on them, that creature's controller gains control of one of those lands of their choice and untaps it.",
            ],
            |d, _| {
                counters2(d);
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                let kind = Kinds::One(W4C_COUNTERS2_CONTESTED);
                let contest = per_slot(land, |k| h(Op::Put { on: At::Slot(k), kind, n: 1 }));
                let mut ability = Ability::new(per_player(land, bolt_core::LpPdSlot::Each), contest);
                ability.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::Enters, ability });
                let hit = Put::CreatureHitsPlayerWithMarkedLand(W4C_COUNTERS2_CONTESTED);
                on(d, When::W4cCounters2(hit), vec![], vec![c2(Do::TakeMarkedLand(W4C_COUNTERS2_CONTESTED))]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_COUNTERS2_SCRIPTED: &[&str] = &[
    "Marcus, Mutant Mayor",
    "Geometric Nexus",
    "Trenzalore Clocktower",
    "Lavabrink Floodgates",
    "Puca's Covenant",
    "Era of Innovation",
    "Mizzix of the Izmagnus",
    "Behemoth of Vault 0",
    "Gatewatch Beacon",
    "Captain Marvel, Apex Avenger",
    "The Thing",
    "Bold Plagiarist",
    "Kros, Defense Contractor",
    "Blood Curdle",
    "The Caves of Androzani",
    "Enduring Scalelord",
    "Venerated Loxodon",
    "Family's Favor",
    "Me, the Immortal",
    "Fleecemane Lion",
    "Stormbreath Dragon",
    "Optimization Annex",
    "Flourishing Defenses",
    "Hapatra, Vizier of Poisons",
    "Wickersmith's Tools",
    "Titan of Industry",
    "Sinister Gnarlbark",
    "Aven Mimeomancer",
    "Turf War",
];
