//! Cards push 4, lane PC3: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc3.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho, W3cKEffect};
use bolt_core::effect::{W3cCEffect, W3cCast, W3cHaste, W3cKind, W3cObjs, W3cRider, W3cTokens, W3cWhen};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAStat, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::game::w3c_c::{w3c_also, w3c_only_color, w3c_only_creature_type, w3c_set_pt};
use bolt_core::game::w3c_e::{W3cEAfter, W3cECards, W3cEMv, W3cEPool, W3cEThen};
use bolt_core::game::w3c_g::{W3cGCard, W3cGEffect, W3cGModes, W3cGPool};
use bolt_core::{LpHEffect, MpPdEffect, S13Effect, W3cHCount, W3cHEffect, W3cHSet};
use bolt_core::{W3cEEffect, W3cEGrant, W3cEN, W3cEPlay, W3cEUntil, W3cEWay, W3cEWho};

const OTHER_YOURS: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};

fn investigate(clue: usize) -> Effect {
    Effect::Investigate { def: clue, n: 1 }
}

/// A lane B branch: "if `cond`, `then`; otherwise, `otherwise`".
fn branch(cond: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// "You may cast a spell from among these without paying its mana cost."
fn cast_one_free(pool: W3cEPool, cards: W3cECards, mv: W3cEMv, after: W3cEAfter) -> Effect {
    Effect::LaneW3cE(W3cEEffect::CastNow {
        pool,
        cards,
        mv,
        one: true,
        free: true,
        any_type: false,
        after,
        rest_to_bottom: false,
        then: W3cEThen::Nothing,
    })
}

/// This power and toughness, instead of any the copied card counts for itself (CR 707.9d).
fn set_pt(d: &mut CardDef, power: i32, toughness: i32) {
    w3c_set_pt(d, power, toughness);
    d.subsystems.w3c_a.cda = None;
}

/// "Except it's a 4/4 black Zombie."
fn black_zombie(d: &mut CardDef) {
    set_pt(d, 4, 4);
    w3c_only_color(d, Color::Black);
    w3c_only_creature_type(d, "Zombie");
}

/// "Except it's a 4/4 Dragon creature with flying in addition to its other types."
fn dragon_too(d: &mut CardDef) {
    d.types.creature = true;
    set_pt(d, 4, 4);
    w3c_also(d, &["Dragon"]);
    d.keywords = d.keywords.with(Keywords::FLYING);
}

/// Embalm's exceptions (CR 702.128a): no mana cost, white, and a Zombie in addition.
fn embalmed(d: &mut CardDef) {
    d.cost = ManaCost::default();
    w3c_only_color(d, Color::White);
    w3c_also(d, &["Zombie"]);
}

fn embalm(d: &mut CardDef, cost: &str) {
    let copy = W3cTokens {
        rider: Some(W3cRider(embalmed)),
        ..W3cTokens::of(W3cObjs::Source)
    };
    renew(d, cost, vec![], vec![copy.effect()]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Graft as Vigean Graftmage's (pg_s13), on a land.
        "Llanowar Reborn" => s(&["This land enters tapped.", "{T}: Add {G}.", "Graft 1"], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green]));
            d.enters_counters = Some((1, Condition::Always));
            let it = Filter { triggering: true, ..CREATURE };
            for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                let give = Effect::LaneS13(S13Effect::MoveOnePlusCounterFromSourceTo(0));
                let mut ability = Ability::new(vec![it], vec![give]).optional();
                ability.condition = Some(Condition::SourceHasCounters);
                d.triggers.push(Trigger { when, ability });
            }
        }),
        "Nymris, Oona's Trickster" => s(
            &["Whenever you cast your first spell during each opponent's turn, look at the top two cards of your library. Put one of those cards into your hand and the other into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 2,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::GraveyardTakeOne,
                };
                conditional(d, When::LpPbYouCastFirstSpellEachTurn, Condition::NotYourTurn, vec![], vec![look]);
            },
        ),
        "Bellowing Aegisaur" => s(
            &["Enrage — Whenever this creature is dealt damage, put a +1/+1 counter on each other creature you control."],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let grow = W3cHEffect::PutEach { set: W3cHSet::Filter(&OTHER_YOURS), n: 1, untap: false };
                on(d, When::DealtDamage, vec![], vec![Effect::LaneW3cH(grow)]);
            },
        ),
        // Level counters are its kind counters, as Guul Draz Assassin's; lane H's flag takes them off
        // it as it leaves the battlefield (CR 122.2).
        "Coralhelm Commander" => s(
            &[
                "Level up {1}",
                "LEVEL 2-3",
                "3/3",
                "LEVEL 4+",
                "4/4",
                "Other Merfolk creatures you control get +1/+1.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let n = activated(d, "{1}", false, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].sorcery = true;
                d.mana_ext.level_pt = [(2, 3, 3), (4, 4, 4)];
                static_on(d, Scope::This, false, Keywords::FLYING);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(2));
                lord(d, "Merfolk");
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(4));
            },
        ),
        "Deathgorge Scavenger" => s(
            &["Whenever this creature enters or attacks, you may exile target card from a graveyard. If a creature card is exiled this way, you gain 2 life. If a noncreature card is exiled this way, this creature gets +1/+1 until end of turn."],
            |d, _| {
                for when in [When::Enters, When::Attacks] {
                    let life = Effect::GainLife { who: Who::You, n: 2 };
                    let pump = Effect::PumpSelf { power: 1, toughness: 1 };
                    let which = branch(W3cBCond::SlotIsCreature(0), vec![life], vec![pump]);
                    let card = graveyard_cards(false, Controller::Any);
                    may(d, when, vec![card], vec![Effect::Exile(0), which]);
                }
            },
        ),
        "Ramirez DePietro, Pillager" => s(
            &[
                "When Ramirez DePietro enters, you lose 2 life and create two Treasure tokens.",
                "Whenever one or more Pirates you control deal combat damage to a player, exile the top card of that player's library. You may cast that card for as long as it remains exiled.",
            ],
            |d, t| {
                let life = Effect::LoseLife { who: Who::You, n: 2 };
                on(d, When::Enters, vec![], vec![life, Effect::CreateToken { who: Who::You, def: t.treasure, n: 2 }]);
                let exile = W3cEEffect::ExileTop {
                    who: W3cEWho::DamagedPlayer,
                    n: W3cEN::Fixed(1),
                    play: Some(W3cEPlay::cast(W3cEUntil::WhileExiled)),
                    link: false,
                    face_down: false,
                };
                on(d, When::YourSubtypeDealCombatDamageToPlayer("Pirate"), vec![], vec![Effect::LaneW3cE(exile)]);
            },
        ),
        "Confession Dial" => s(
            &[
                "When this artifact enters, surveil 3.",
                "{T}: Target legendary creature card in your graveyard gains escape until end of turn. The escape cost is equal to its mana cost plus exile three other cards from your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 3 }]);
                let legend = Filter { legendary_only: true, ..graveyard_cards(true, Controller::You) };
                let grant = W3cEGrant::Way(W3cEWay::escape(3));
                activated(d, "", true, vec![legend], vec![Effect::LaneW3cE(W3cEEffect::GrantSlot { slot: 0, grant })]);
            },
        ),
        "Duggan, Private Detective" => s(
            &[
                "Duggan's power and toughness are each equal to the number of cards in your hand.",
                "Whenever Duggan enters or attacks, investigate.",
                "The Most Important Punch in History — {1}{G}, {T}: Duggan deals damage equal to twice its power to another target creature. Activate only once.",
            ],
            |d, t| {
                d.pt_hand_size = true;
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![investigate(t.clue)]);
                }
                let twice = W3cACount::Times(2, &W3cACount::Source(W3cAStat::Power));
                let punch = W3cAEffect::Run(twice, W3cADo::Damage(W3cATo::Slot(0))).effect();
                let n = activated(d, "{1}{G}", true, vec![Filter { other: true, ..CREATURE }], vec![punch]);
                d.activated[n].once = true;
            },
        ),
        // "You may planeswalk": outside a Planechase game (CR 901) there is no planar deck, so it does
        // nothing, as Path of the Ghosthunter's.
        "Start the TARDIS" => s(&["Surveil 2, then draw a card. You may planeswalk.", "Jump-start"], |d, _| {
            spell(d, vec![], vec![Effect::Surveil { n: 2 }, draw(1)]);
            d.zones.w3c_e.ways = vec![W3cEWay::JUMP_START];
        }),
        "The Fugitive Doctor" => s(
            &[
                "When The Fugitive Doctor enters, investigate.",
                "Whenever The Fugitive Doctor attacks, you may sacrifice a Clue. When you do, target instant or sorcery card in your graveyard gains flashback {2}{R}{G} until end of turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![investigate(t.clue)]);
                // Asked only with a Clue; then which one. Cap: if none of them can be sacrificed,
                // "when you do" still triggers.
                let ask = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::Choose,
                    then: vec![Effect::SacrificeYourSubtype("Clue"), Effect::Reflexive(2)].leak(),
                    otherwise: &[],
                });
                let clue = W3cBCond::Holds(Condition::ControlSubtypeAtLeast("Clue", 1));
                on(d, When::Attacks, vec![], vec![branch(clue, vec![ask], vec![])]);
                // Trigger 2: "when you do".
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                let grant = W3cEGrant::Way(W3cEWay::flashback(ManaCost::parse("{2}{R}{G}")));
                on(d, When::Never, vec![card], vec![Effect::LaneW3cE(W3cEEffect::GrantSlot { slot: 0, grant })]);
            },
        ),
        "Alela, Cunning Conqueror" => s(
            &[
                "Whenever you cast your first spell during each opponent's turn, create a 1/1 black Faerie Rogue creature token with flying.",
                "Whenever one or more Faeries you control deal combat damage to a player, goad target creature that player controls.",
            ],
            |d, t| {
                let rogue = Effect::CreateToken { who: Who::You, def: t.faerie_rogue, n: 1 };
                conditional(d, When::LpPbYouCastFirstSpellEachTurn, Condition::NotYourTurn, vec![], vec![rogue]);
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                on(d, When::YourSubtypeDealCombatDamageToPlayer("Faerie"), vec![theirs], vec![Effect::Goad(0)]);
            },
        ),
        "Summoner's Sending" => s(
            &["At the beginning of your end step, you may exile target creature card from a graveyard. If you do, create a 1/1 white Spirit creature token with flying. Put a +1/+1 counter on it if the exiled card's mana value is 4 or greater."],
            |d, t| {
                let plain = Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 };
                // Slot 0 is a creature card, so this is one counter, put on after it's created.
                let grown = Effect::LaneW3cG(W3cGEffect::TokenWithCounterPerCreatureSlot { def: t.spirit, n: 1 });
                let token = Effect::LaneW3cH(W3cHEffect::If {
                    count: W3cHCount::ManaValueOfSlot(0),
                    at_least: 4,
                    then: vec![grown].leak(),
                    otherwise: vec![plain].leak(),
                });
                let card = graveyard_cards(true, Controller::Any);
                may(d, When::EndStep { your_turn_only: true }, vec![card], vec![Effect::Exile(0), token]);
            },
        ),
        "Summon: Magus Sisters" => s(
            &[
                "I, II, III — Choose one at random —",
                "• Combine Powers! — Put three +1/+1 counters on target creature.",
                "• Defense! — Put a shield counter on target creature. You gain 3 life.",
                "• Fight! — This creature fights up to one target creature an opponent controls.",
            ],
            |d, _| {
                for n in [1, 2, 3] {
                    let shield = Effect::LaneW3cK(W3cKEffect::ShieldCounterOnSlot(0));
                    let life = Effect::GainLife { who: Who::You, n: 3 };
                    let modes = vec![
                        Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 3 }]),
                        Ability::new(vec![CREATURE], vec![shield, life]),
                        up_to(vec![OPP_CREATURE], vec![Effect::Fight(0)]),
                    ];
                    on_modal(d, When::Chapter(n), None, modes);
                }
                d.lp_pb.w3c_g.modes = W3cGModes::Random;
            },
        ),
        "Vincent, Vengeful Atoner" => s(
            &[
                "Whenever one or more creatures you control deal combat damage to a player, put a +1/+1 counter on Vincent.",
                "Chaos — Whenever Vincent deals combat damage to an opponent, it deals that much damage to each other opponent if Vincent's power is 7 or greater.",
            ],
            |d, _| {
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![Effect::CountersSelf { n: 1 }]);
                // As Hydra Omnivore's; the power is read as it resolves (its last if it's gone).
                let rest = Effect::LaneMpPd(MpPdEffect::ThatMuchToEachOtherOpponent);
                let chaos = Effect::LaneW3cH(W3cHEffect::If {
                    count: W3cHCount::SourcePower,
                    at_least: 7,
                    then: vec![rest].leak(),
                    otherwise: &[],
                });
                on(d, When::MpPdDealsCombatDamageToOpponent, vec![], vec![chaos]);
            },
        ),
        "Diviner of Mist" => s(
            &["Whenever this creature attacks, mill four cards. You may cast an instant or sorcery spell from your graveyard with mana value 4 or less without paying its mana cost. If that spell would be put into your graveyard, exile it instead."],
            |d, _| {
                let cards = W3cECards::InstantOrSorcery;
                let cast = cast_one_free(W3cEPool::YourGraveyard, cards, W3cEMv::AtMostX, W3cEAfter::Exile);
                let cast = Effect::LaneW3cH(W3cHEffect::With { count: W3cHCount::Fixed(4), e: Box::leak(Box::new(cast)) });
                on(d, When::Attacks, vec![], vec![Effect::Mill { who: Who::You, n: 4 }, cast]);
            },
        ),
        "Tasigur, the Golden Fang" => s(
            &["Delve", "{2}{G/U}{G/U}: Mill two cards, then return a nonland card of an opponent's choice from your graveyard to your hand."],
            |d, _| {
                d.mana_ext.delve = true;
                // With more than one opponent, you say which one chooses.
                let who = W3cGEffect::Choose { pool: W3cGPool::Opponents, at: 0, optional: false };
                let pool = W3cGPool::YourGraveyard(W3cGCard::Nonland);
                let card = W3cGEffect::SlotPlayerChooses { slot: 0, pool, at: 1 };
                let mill = Effect::Mill { who: Who::You, n: 2 };
                let effects = vec![mill, Effect::LaneW3cG(who), Effect::LaneW3cG(card), Effect::Bounce(1)];
                activated(d, "{2}{G/U}{G/U}", false, vec![], effects);
            },
        ),
        "Transcendent Dragon" => s(
            &["When this creature enters, if you cast it, counter target spell. If that spell is countered this way, exile it instead of putting it into its owner's graveyard, then you may cast it without paying its mana cost."],
            |d, _| {
                // Not countered, it's still on the stack, where the second effect finds nothing.
                let cast = cast_one_free(W3cEPool::Slot(0), W3cECards::Any, W3cEMv::Any, W3cEAfter::Graveyard);
                conditional(d, When::Enters, Condition::CastIt, vec![SPELL], vec![Effect::CounterExile(0), cast]);
            },
        ),
        "Velomachus Lorehold" => s(
            &["Whenever Velomachus Lorehold attacks, look at the top seven cards of your library. You may cast an instant or sorcery spell with mana value less than or equal to Velomachus Lorehold's power from among them without paying its mana cost. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let cards = W3cECards::InstantOrSorcery;
                let cast = cast_one_free(W3cEPool::TopOfLibrary(7), cards, W3cEMv::AtMostX, W3cEAfter::Graveyard);
                // With power 0 or less the trigger's own X, 0, is the most.
                let by_power = Effect::LaneW3cH(W3cHEffect::With { count: W3cHCount::SourcePower, e: Box::leak(Box::new(cast)) });
                let look = Effect::LaneW3cH(W3cHEffect::If {
                    count: W3cHCount::SourcePower,
                    at_least: 1,
                    then: vec![by_power].leak(),
                    otherwise: vec![cast].leak(),
                });
                on(d, When::Attacks, vec![], vec![look]);
            },
        ),
        "Will of the Sultai" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "• Target player mills three cards. Return all land cards from your graveyard to the battlefield tapped.",
                "• Put X +1/+1 counters on target creature, where X is the number of lands you control. It gains trample until end of turn.",
            ],
            |d, _| {
                let lands = W3cACount::Permanents(W3cAWho::You, W3cAWhat::LAND);
                let grow = |slot| {
                    let counters = W3cAEffect::Run(lands, W3cADo::Counters(W3cAOn::Slot(slot))).effect();
                    vec![counters, Effect::Grant { slot, keywords: Keywords::TRAMPLE }]
                };
                let mill = vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }, Effect::ReturnLandsFromGraveyardTapped];
                let both = [mill.clone(), grow(1)].concat();
                d.modes = vec![
                    Ability::new(vec![Filter::PLAYER], mill),
                    Ability::new(vec![CREATURE], grow(0)),
                    Ability::new(vec![Filter::PLAYER, CREATURE], both),
                ];
                d.last_mode_needs_commander = true;
            },
        ),
        "Will of the Temur" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "• Create a token that's a copy of target permanent, except it's a 4/4 Dragon creature with flying in addition to its other types.",
                "• Target player draws cards equal to the greatest mana value among permanents you control.",
            ],
            |d, _| {
                let copy = W3cTokens { rider: Some(W3cRider(dragon_too)), ..W3cTokens::of(W3cObjs::Slot(0)) }.effect();
                let greatest = W3cACount::Greatest(W3cAStat::ManaValue, W3cAWho::You, W3cAWhat::ANY);
                let draws = |slot| W3cAEffect::Run(greatest, W3cADo::Draw(W3cAWho::Slot(slot))).effect();
                d.modes = vec![
                    Ability::new(vec![PERMANENT], vec![copy]),
                    Ability::new(vec![Filter::PLAYER], vec![draws(0)]),
                    Ability::new(vec![PERMANENT, Filter::PLAYER], vec![copy, draws(1)]),
                ];
                d.last_mode_needs_commander = true;
            },
        ),
        "Aetherflux Conduit" => s(
            &[
                "Whenever you cast a spell, you get an amount of {E}  equal to the amount of mana spent to cast that spell.",
                "{T}, Pay fifty {E}: Draw seven cards. You may cast any number of spells from your hand without paying their mana costs.",
            ],
            |d, _| {
                // The trigger's amount is the mana spent on the spell.
                let get = W3cAEffect::Run(W3cACount::Amount, W3cADo::Energy).effect();
                on(d, When::W3cC(W3cWhen::YouCast(W3cCast::of(W3cKind::Any))), vec![], vec![get]);
                let n = activated(d, "", true, vec![], vec![draw(7), Effect::MayCastAnyFromHandFree]);
                d.activated[n].lppa_energy = 50;
            },
        ),
        "Angel of Sanctions" => s(
            &[
                "When this creature enters, you may exile target nonland permanent an opponent controls until this creature leaves the battlefield.",
                "Embalm {5}{W}",
            ],
            |d, _| {
                may(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
                embalm(d, "{5}{W}");
            },
        ),
        "Dread Summons" => s(
            &["Each player mills X cards. For each creature card put into a graveyard this way, you create a tapped 2/2 black Zombie creature token."],
            |d, t| {
                let mill = W3cAEffect::Run(W3cACount::X, W3cADo::Mill(W3cAWho::Everyone)).effect();
                let milled = W3cACount::ThisWay(W3cAWho::Everyone, W3cAWhat::CREATURE);
                let zombies = W3cAEffect::Run(milled, W3cADo::TokensTapped { def: t.zombie }).effect();
                spell(d, vec![], vec![mill, zombies]);
            },
        ),
        "God-Pharaoh's Gift" => s(
            &["At the beginning of combat on your turn, you may exile a creature card from your graveyard. If you do, create a token that's a copy of that card, except it's a 4/4 black Zombie. It gains haste until end of turn."],
            |d, _| {
                let pool = W3cGPool::YourGraveyard(W3cGCard::Creature);
                let choose = Effect::LaneW3cG(W3cGEffect::Choose { pool, at: 0, optional: true });
                let exile = Effect::LaneW3cC(W3cCEffect::Exile { what: W3cObjs::Slot(0), stop: true });
                let copy = W3cTokens {
                    rider: Some(W3cRider(black_zombie)),
                    haste: W3cHaste::UntilEndOfTurn,
                    ..W3cTokens::of(W3cObjs::Found)
                };
                on(d, When::BeginCombatYourTurn, vec![], vec![choose, exile, copy.effect()]);
            },
        ),
        "Cemetery Recruitment" => s(
            &["Return target creature card from your graveyard to your hand. If it's a Zombie card, draw a card."],
            |d, _| {
                // What the card is doesn't change on the way, so it's read first.
                let zombie = W3cBCond::SlotHasSubtype { slot: 0, sub: "Zombie" };
                let back = branch(zombie, vec![Effect::Bounce(0), draw(1)], vec![Effect::Bounce(0)]);
                spell(d, vec![graveyard_cards(true, Controller::You)], vec![back]);
            },
        ),
        // Monstrosity 3 is lane H's Monstrosity X with X = 3. The second target pairs with the first:
        // controlled by a different player.
        "Protector of the Wastes" => s(
            &[
                "When this creature enters or becomes monstrous, exile up to two target artifacts and/or enchantments controlled by different players.",
                "{4}{W}: Monstrosity 3.",
            ],
            |d, _| {
                let second = Filter { lp_pd_pair: 3, ..ARTIFACT_OR_ENCHANTMENT };
                for when in [When::Enters, When::LpHBecomesMonstrous] {
                    let exile = vec![Effect::Exile(0), Effect::Exile(1)];
                    d.triggers.push(Trigger { when, ability: up_to(vec![ARTIFACT_OR_ENCHANTMENT, second], exile) });
                }
                let grow = Effect::LaneW3cH(W3cHEffect::With {
                    count: W3cHCount::Fixed(3),
                    e: &Effect::LaneLpH(LpHEffect::MonstrosityX),
                });
                activated(d, "{4}{W}", false, vec![], vec![grow]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC3_SCRIPTED: &[&str] = &[
    "Llanowar Reborn",
    "Nymris, Oona's Trickster",
    "Bellowing Aegisaur",
    "Coralhelm Commander",
    "Deathgorge Scavenger",
    "Ramirez DePietro, Pillager",
    "Confession Dial",
    "Duggan, Private Detective",
    "Start the TARDIS",
    "The Fugitive Doctor",
    "Alela, Cunning Conqueror",
    "Summoner's Sending",
    "Summon: Magus Sisters",
    "Vincent, Vengeful Atoner",
    "Diviner of Mist",
    "Tasigur, the Golden Fang",
    "Transcendent Dragon",
    "Velomachus Lorehold",
    "Will of the Sultai",
    "Will of the Temur",
    "Aetherflux Conduit",
    "Angel of Sanctions",
    "Dread Summons",
    "God-Pharaoh's Gift",
    "Cemetery Recruitment",
    "Protector of the Wastes",
];
