//! Cards push 4, lane PC4: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc4.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{
    LpClEffect, W3cBAct, W3cBCond, W3cBEffect, W3cBWho, W3cCEffect, W3cCast, W3cIf, W3cKind, W3cObjs,
    W3cWhen, W3cWhich,
};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAStat, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::game::w3c_g::{W3cGCard, W3cGEffect, W3cGPool};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    GrowPcEffect, LpBEffect, LpPdSlot, LpVEffect, W3cEAfter, W3cECards, W3cEEffect, W3cEMana, W3cEMv, W3cEN,
    W3cEPlay, W3cEPool, W3cEThen, W3cEUntil, W3cEWho, W3cFEffect, W3cHCount, W3cHEffect, W3cHFrom, W3cHKinds,
    W3cHSet,
};

/// "target nonland permanent": anyone's.
const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

/// "attacking creatures": anyone's.
const ATTACKING: Filter = Filter {
    attacking: true,
    ..CREATURE
};

/// Permanents of one card type you control.
const YOUR_ARTIFACT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    controller: Controller::You,
    ..Filter::ANY
};
const YOUR_ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    controller: Controller::You,
    ..Filter::ANY
};

/// "target legendary permanent": anyone's.
const LEGENDARY: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    legendary_only: true,
    ..Filter::ANY
};

/// Turns lane H's hooks on (every card using its effects or counts does).
fn lane_h(d: &mut CardDef) {
    d.lp_pb.w3c_h.on = true;
}

fn h(e: W3cHEffect) -> Effect {
    Effect::LaneW3cH(e)
}

/// "If [count] is at least `at_least`, `then`. Otherwise, `otherwise`."
fn if_count(count: W3cHCount, at_least: i32, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    h(W3cHEffect::If {
        count,
        at_least,
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// "If [condition], `then`. Otherwise, `otherwise`."
fn if_holds(c: Condition, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(W3cBCond::Holds(c))),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// "Ninjutsu {cost}" (CR 702.49), as pre_sb's.
fn ninjutsu(d: &mut CardDef, cost: &str) {
    let effects = vec![Effect::LaneLpCl(LpClEffect::Ninjutsu)];
    let n = activated(d, cost, false, vec![], effects);
    d.activated[n].lpcl_ninjutsu = true;
}

/// "If the card in target slot `slot` is a creature card, `then`. Otherwise, `otherwise`."
fn if_creature_card(slot: u8, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(W3cBCond::SlotIsCreature(slot))),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Realm Seekers" => s(
            &[
                "This creature enters with X +1/+1 counters on it, where X is the total number of cards in all players' hands.",
                "{2}{G}, Remove a +1/+1 counter from this creature: Search your library for a land card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                d.subsystems.w3c_a.enters_counters = Some(W3cACount::Hand(W3cAWho::Everyone));
                let n = activated(d, "{2}{G}", false, vec![], vec![search(SearchFor::Land, SearchTo::Hand)]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        // The granted trigger as Sunbond's: it's the creature's controller's, about that creature.
        "Field-Tested Frying Pan" => s(
            &[
                "When this Equipment enters, create a Food token, then create a 1/1 white Halfling creature token and attach this Equipment to it.",
                "Equipped creature has \"Whenever you gain life, this creature gets +X/+X until end of turn, where X is the amount of life you gained.\"",
                "Equip {2}",
            ],
            |d, t| {
                let make = |def| Effect::CreateToken { who: Who::You, def, n: 1 };
                on(d, When::Enters, vec![], vec![make(t.food), make(t.halfling), Effect::AttachToCreated]);
                let pump = W3cADo::Pump { on: W3cAOn::Extra, power: 1, toughness: 1 };
                on(d, When::EnchantedControllerGainsLife, vec![], vec![W3cAEffect::Run(W3cACount::Amount, pump).effect()]);
                equip(d, "{2}");
            },
        ),
        // `With` does nothing at zero: with no attacking creature left, a spell with mana value 0.
        "Epistolary Librarian" => s(
            &["Veil of Time — Whenever this creature attacks, you may cast a spell with mana value X or less from your hand without paying its mana cost, where X is the number of attacking creatures."],
            |d, _| {
                lane_h(d);
                let count = W3cHCount::Size(W3cHSet::Filter(&ATTACKING));
                let cast = Effect::LaneW3cH(W3cHEffect::With { count, e: &Effect::MayCastFromHandFreeMvAtMostX });
                let zero = Effect::MayCastFromHandFree { max_mv: 0 };
                let either = W3cHEffect::If { count, at_least: 1, then: vec![cast].leak(), otherwise: vec![zero].leak() };
                on(d, When::Attacks, vec![], vec![Effect::LaneW3cH(either)]);
            },
        ),
        // Lane C's trigger doesn't see its own source die, so that is a second trigger (one or the other
        // happens, never both).
        "Locthwain Lancer" => s(
            &["Whenever a nontoken Knight you control dies, each opponent loses 1 life and you draw a card."],
            |d, _| {
                let effects = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, draw(1)];
                let knight = W3cWhich { subtype: Some("Knight"), ..W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE };
                on(d, When::W3cC(W3cWhen::Dies(knight)), vec![], effects.clone());
                on(d, When::Dies, vec![], effects);
                d.triggers.last_mut().expect("just added").ability.condition = Some(Condition::W3cC(W3cIf::NotAToken));
            },
        ),
        "Temporal Cleansing" => s(
            &["Convoke", "The owner of target nonland permanent puts it into their library second from the top or on the bottom."],
            |d, _| {
                d.mana_ext.convoke = true;
                spell(d, vec![NONLAND_PERMANENT], vec![Effect::LaneW3cF(W3cFEffect::OwnerPutsSecondOrBottom { slot: 0 })]);
            },
        ),
        "Gargoyle Flock" => s(
            &["Skyswarm — At the beginning of your end step, if a creature entered the battlefield under your control this turn, create a 1/1 blue Tyranid Gargoyle creature token with flying."],
            |d, t| {
                lane_h(d);
                let def = t.grown("tyranid_gargoyle_1_1_blue_flying");
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
                let entered = Condition::W3cHAtLeast(W3cHCount::CreaturesEnteredUnderYouThisTurn, 1);
                d.triggers.last_mut().expect("just added").ability.condition = Some(entered);
            },
        ),
        // Exiled first, then counted: a card is still a creature card in exile. One life gain, not two.
        "The Binding of the Titans" => s(
            &[
                "I — Each player mills three cards.",
                "II — Exile up to two target cards from graveyards. For each creature card exiled this way, you gain 1 life.",
                "III — Return target creature or land card from your graveyard to your hand.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![], vec![Effect::Mill { who: Who::EachPlayer, n: 3 }]));
                let card = graveyard_cards(false, Controller::Any);
                let both = if_creature_card(1, vec![gain(2)], vec![gain(1)]);
                let second = if_creature_card(1, vec![gain(1)], vec![]);
                let count = if_creature_card(0, vec![both], vec![second]);
                chapter(d, 2, up_to(vec![card; 2], vec![Effect::Exile(0), Effect::Exile(1), count]));
                let mine = Filter { creature_or_land: true, ..graveyard_cards(false, Controller::You) };
                chapter(d, 3, Ability::new(vec![mine], vec![Effect::Bounce(0)]));
            },
        ),
        "Enter the God-Eternals" => s(
            &["Enter the God-Eternals deals 4 damage to target creature and you gain life equal to the damage dealt this way. Target player mills four cards. Amass Zombies 4."],
            |d, t| {
                let hit = W3cAEffect::Run(W3cACount::Fixed(4), W3cADo::Damage(W3cATo::Slot(0))).effect();
                let life = W3cAEffect::Run(W3cACount::DamageDealtThisWay, W3cADo::GainLife(W3cAWho::You)).effect();
                let mill = Effect::Mill { who: Who::TargetPlayer(1), n: 4 };
                let amass = Effect::Amass { subtype: "Zombie", n: 4, def: t.grown("zombie_army") };
                spell(d, vec![CREATURE, Filter::PLAYER], vec![hit, life, mill, amass]);
            },
        ),
        "Fallen Shinobi" => s(
            &[
                "Ninjutsu {2}{U}{B}",
                "Whenever this creature deals combat damage to a player, that player exiles the top two cards of their library. Until end of turn, you may play those cards without paying their mana costs.",
            ],
            |d, _| {
                ninjutsu(d, "{2}{U}{B}");
                let exile = W3cEEffect::ExileTop {
                    who: W3cEWho::DamagedPlayer,
                    n: W3cEN::Fixed(2),
                    play: Some(W3cEPlay::play(W3cEUntil::EndOfTurn).mana(W3cEMana::Free)),
                    link: false,
                    face_down: false,
                };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::LaneW3cE(exile)]);
            },
        ),
        // 2 damage, and 4 more with delirium: half of half of the card types, rounded down, is 1 or 2
        // from four on (there are never twelve), and half of that rounded up is 1.
        "Unholy Heat" => s(
            &[
                "Unholy Heat deals 2 damage to target creature or planeswalker.",
                "Delirium — Unholy Heat deals 6 damage instead if there are four or more card types among cards in your graveyard.",
            ],
            |d, _| {
                const TYPES: W3cACount = W3cACount::CardTypesInGraveyards(W3cAWho::You);
                const QUARTER: W3cACount = W3cACount::HalfDown(&W3cACount::HalfDown(&TYPES));
                const DELIRIUM: W3cACount = W3cACount::HalfUp(&QUARTER);
                const AMOUNT: W3cACount = W3cACount::Sum(&[W3cACount::Fixed(2), W3cACount::Times(4, &DELIRIUM)]);
                let hit = W3cAEffect::Run(AMOUNT, W3cADo::Damage(W3cATo::Slot(0)));
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![hit.effect()]);
            },
        ),
        "Battle of Hoover Dam" => s(
            &[
                "As this enchantment enters, choose NCR or Legion.",
                "• NCR — At the beginning of your end step, return target creature card with mana value 3 or less from your graveyard to the battlefield with a finality counter on it.",
                "• Legion — Whenever a creature you control dies, put two +1/+1 counters on target creature you control.",
            ],
            |d, _| {
                lane_h(d);
                d.enter_modes = true;
                let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                // Kind 20 is finality (lane H's numbering).
                let finality = W3cHEffect::Put { on: W3cHFrom::Slot(0), kind: W3cHKinds::One(20), n: 1 };
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::ChosenMode(0), vec![card], vec![Effect::Reanimate(0), h(finality)]);
                let grow = vec![Effect::Counters { slot: 0, n: 2 }];
                let dies = When::AnotherCreatureYouControlDies;
                conditional(d, dies, Condition::ChosenMode(1), vec![YOUR_CREATURE], grow);
            },
        ),
        "Butch DeLoria, Tunnel Snake" => s(
            &[
                "Tunnel Snakes Rule! — Whenever Butch DeLoria attacks, it gets +1/+1 until end of turn for each other Rogue and/or Snake you control.",
                "{1}{B}: Put a menace counter on another target creature. It becomes a Rogue in addition to its other types.",
            ],
            |d, _| {
                lane_h(d);
                let others = W3cACount::Permanents(W3cAWho::You, W3cAWhat::sub(&["Rogue", "Snake"]).other());
                let pump = W3cADo::Pump { on: W3cAOn::Source, power: 1, toughness: 1 };
                on(d, When::Attacks, vec![], vec![W3cAEffect::Run(others, pump).effect()]);
                let menace = W3cHEffect::Put {
                    on: W3cHFrom::Slot(0),
                    kind: W3cHKinds::Keyword(Keywords::MENACE),
                    n: 1,
                };
                let rogue = Effect::LaneLpV(LpVEffect::SlotBecomesSubtypes(0, &["Rogue"]));
                activated(d, "{1}{B}", false, vec![Filter { other: true, ..CREATURE }], vec![h(menace), rogue]);
            },
        ),
        // Lane A remembers who controlled what it destroys (`Who::ControllerOf` gives the owner then).
        "Commander Sofia Daguerre" => s(
            &["Crash Landing — When Commander Sofia Daguerre enters, destroy up to one target legendary permanent. That permanent's controller creates a Junk token."],
            |d, t| {
                let junk = W3cADo::Tokens { who: W3cAWho::Slot(0), def: t.grown("junk") };
                let effects = vec![
                    W3cAEffect::Destroy(W3cAOn::Slot(0)).effect(),
                    W3cAEffect::Run(W3cACount::Fixed(1), junk).effect(),
                ];
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![LEGENDARY], effects) });
            },
        ),
        // "When you do" only if the counters were put on it: it has none once it has left.
        "Craig Boone, Novac Guard" => s(
            &["One for My Baby — Whenever you attack with two or more creatures, put two quest counters on Craig Boone. When you do, Craig Boone deals damage equal to the number of quest counters on it to up to one target creature unless that creature's controller has Craig Boone deal that much damage to them."],
            |d, _| {
                let when_you_do = if_holds(Condition::SourceQuestCountersAtLeast(1), vec![Effect::Reflexive(1)], vec![]);
                let effects = vec![Effect::QuestCounterSelf, Effect::QuestCounterSelf, when_you_do];
                on(d, When::YouAttackWithAtLeast(2), vec![], effects);
                let hit = |to| W3cAEffect::Run(W3cACount::Source(W3cAStat::QuestCounters), W3cADo::Damage(to)).effect();
                let unless = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::ControllerOfSlot(0),
                    act: W3cBAct::Choose,
                    then: vec![hit(W3cATo::Players(W3cAWho::Slot(0)))].leak(),
                    otherwise: vec![hit(W3cATo::Slot(0))].leak(),
                });
                d.triggers.push(Trigger { when: When::Never, ability: up_to(vec![CREATURE], vec![unless]) });
            },
        ),
        // Declining leaves nothing paid (`Removed`), and with less than {E}{E} there's nothing to ask.
        "Liberty Prime, Recharged" => s(
            &[
                "Whenever Liberty Prime attacks or blocks, sacrifice it unless you pay {E}{E} .",
                "{2}, {T}, Sacrifice an artifact: You get {E}{E} and draw a card.",
            ],
            |d, _| {
                lane_h(d);
                let sacrifice = Effect::LaneW3cB(W3cBEffect::Must {
                    who: W3cBWho::You,
                    act: W3cBAct::SacrificeSource,
                    then: &[],
                    otherwise: &[],
                });
                let pay = h(W3cHEffect::MayPayEnergy { n: W3cHCount::Fixed(2), then: &[] });
                let paid = if_count(W3cHCount::Removed, 2, vec![], vec![sacrifice]);
                let unless = if_count(W3cHCount::Energy, 2, vec![pay, paid], vec![sacrifice]);
                for when in [When::Attacks, When::Blocks] {
                    on(d, when, vec![], vec![unless]);
                }
                let n = activated(d, "{2}", true, vec![], vec![Effect::Energy(2), draw(1)]);
                d.activated[n].sacrifice_artifact = true;
            },
        ),
        "Mister Gutsy" => s(
            &[
                "Whenever you cast an Aura or Equipment spell, put a +1/+1 counter on this creature.",
                "When this creature dies, create X Junk tokens, where X is the number of +1/+1 counters on it.",
            ],
            |d, t| {
                let spell = W3cCast { subtypes: &["Aura", "Equipment"], ..W3cCast::of(W3cKind::Any) };
                on(d, When::W3cC(W3cWhen::YouCast(spell)), vec![], vec![Effect::CountersSelf { n: 1 }]);
                let junk = W3cADo::Tokens { who: W3cAWho::You, def: t.grown("junk") };
                let x = W3cACount::Source(W3cAStat::PlusCounters);
                on(d, When::Dies, vec![], vec![W3cAEffect::Run(x, junk).effect()]);
            },
        ),
        // Two of the exiled cards at random, in random order: the second is there only if two or more
        // were exiled, and is each of them equally often.
        "Mysterious Stranger" => s(
            &["When this creature enters, for each graveyard with an instant or sorcery card in it, exile target instant or sorcery card from that graveyard. If two or more cards are exiled this way, choose one of them at random and copy it. You may cast the copy without paying its mana cost."],
            |d, _| {
                const SEATS: u8 = MAX_SEATS as u8;
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::Any) };
                let mut effects: Vec<Effect> = (0..SEATS).map(Effect::Exile).collect();
                let pool = W3cGPool::ExiledSlots(SEATS, W3cGCard::Any);
                effects.push(Effect::LaneW3cG(W3cGEffect::PickRandom { pool, n: 2, at: SEATS }));
                let of = W3cObjs::Slot(SEATS + 1);
                effects.push(Effect::LaneW3cC(W3cCEffect::CastCopies { of, caster: false }));
                let ability = up_to(per_player(card, LpPdSlot::Each), effects);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Paladin Danse, Steel Maverick" => s(
            &["Exile Paladin Danse: Each creature you control that's an artifact or Human gains indestructible until end of turn."],
            |d, _| {
                let artifacts = W3cAWhat { artifact_creature: true, ..W3cAWhat::ANY };
                let humans = W3cAWhat { creature: true, ..W3cAWhat::sub(&["Human"]) };
                let grant = |what| W3cAEffect::Grant(W3cAOn::Each(W3cAWho::You, what), Keywords::INDESTRUCTIBLE).effect();
                let n = activated(d, "", false, vec![], vec![grant(artifacts), grant(humans)]);
                d.activated[n].exile_self = true;
            },
        ),
        // The top X cards, one branch per X (`TopOfLibrary` takes a fixed number). `With` makes 3 the
        // X that `AtMostX` reads.
        "Perception Bobblehead" => s(
            &[
                "{T}: Add one mana of any color.",
                "{3}, {T}: Look at the top X cards of your library, where X is the number of Bobbleheads you control. You may cast a spell with mana value 3 or less from among them without paying its mana cost. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                lane_h(d);
                d.mana = Some(ManaSource::of(&Color::ALL));
                // Built from the inside out: "if you control at least x, the top x, otherwise [fewer]".
                let mut look: Vec<Effect> = Vec::new();
                for x in 1..=60u8 {
                    let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                        pool: W3cEPool::TopOfLibrary(x),
                        cards: W3cECards::Any,
                        mv: W3cEMv::AtMostX,
                        one: true,
                        free: true,
                        any_type: false,
                        after: W3cEAfter::Graveyard,
                        rest_to_bottom: false,
                        then: W3cEThen::Nothing,
                    });
                    let cast = h(W3cHEffect::With { count: W3cHCount::Fixed(3), e: Box::leak(Box::new(cast)) });
                    let enough = Condition::ControlSubtypeAtLeast("Bobblehead", x.into());
                    look = vec![if_holds(enough, vec![cast], look)];
                }
                activated(d, "{3}", true, vec![], look);
            },
        ),
        "Recon Craft Theta" => s(
            &[
                "When this Vehicle enters, create a 0/0 blue Alien creature token. Put a +1/+1 counter on it.",
                "Whenever this Vehicle attacks, proliferate.",
                "Crew 2",
            ],
            |d, t| {
                let alien = GrowPcEffect::TokenWithCounters { def: t.grown("alien_0_0_blue"), n: 1 };
                on(d, When::Enters, vec![], vec![Effect::GrowPc(alien)]);
                on(d, When::Attacks, vec![], vec![Effect::Proliferate]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Roadside Reliquary" => s(
            &[
                "{T}: Add {C}.",
                "{2}, {T}, Sacrifice this land: Draw a card if you control an artifact. Draw a card if you control an enchantment.",
            ],
            |d, _| {
                lane_h(d);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let one = |f| if_count(W3cHCount::Size(W3cHSet::Filter(f)), 1, vec![draw(1)], vec![]);
                let n = activated(d, "{2}", true, vec![], vec![one(&YOUR_ARTIFACT), one(&YOUR_ENCHANTMENT)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Robobrain War Mind" => s(
            &[
                "Robobrain War Mind's power is equal to the number of cards in your hand.",
                "When this creature enters, you get an amount of {E}  equal to the number of artifact creatures you control.",
                "Whenever this creature attacks, you may pay {E}{E}{E}. If you do, draw a card.",
            ],
            |d, _| {
                lane_h(d);
                d.subsystems.w3c_a.cda = Some((Some(W3cACount::Hand(W3cAWho::You)), None));
                let what = W3cAWhat { artifact_creature: true, ..W3cAWhat::ANY };
                let count = W3cACount::Permanents(W3cAWho::You, what);
                on(d, When::Enters, vec![], vec![W3cAEffect::Run(count, W3cADo::Energy).effect()]);
                let pay = W3cHEffect::MayPayEnergy { n: W3cHCount::Fixed(3), then: vec![draw(1)].leak() };
                on(d, When::Attacks, vec![], vec![h(pay)]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC4_SCRIPTED: &[&str] = &[
    "Realm Seekers",
    "Field-Tested Frying Pan",
    "Epistolary Librarian",
    "Locthwain Lancer",
    "Temporal Cleansing",
    "Gargoyle Flock",
    "The Binding of the Titans",
    "Enter the God-Eternals",
    "Fallen Shinobi",
    "Unholy Heat",
    "Battle of Hoover Dam",
    "Butch DeLoria, Tunnel Snake",
    "Commander Sofia Daguerre",
    "Craig Boone, Novac Guard",
    "Liberty Prime, Recharged",
    "Mister Gutsy",
    "Mysterious Stranger",
    "Paladin Danse, Steel Maverick",
    "Perception Bobblehead",
    "Recon Craft Theta",
    "Roadside Reliquary",
    "Robobrain War Mind",
];
