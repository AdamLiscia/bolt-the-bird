//! Cards push 3, core lane C: copy effects with exceptions (game/w3c_c.rs in bolt-core).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_c.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::card::W3cEnter;
use bolt_core::effect::{
    W3cAttack, W3cCEffect, W3cCast, W3cCount, W3cEach, W3cEnterExtra, W3cHaste, W3cIf, W3cKind, W3cObjs,
    W3cOnly, W3cRider, W3cSpell, W3cThen, W3cTimes, W3cTokens, W3cUntil, W3cWhen, W3cWhich, W3cWho,
};
use bolt_core::game::w3c_c::{
    w3c_also, w3c_nonlegendary, w3c_only_color, w3c_only_creature_type, w3c_set_pt,
};
use bolt_core::game::Zone;
use bolt_core::{GrowPdEffect, LpPbEffect, LpPbManaUse};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
const YOUR_TOKEN: Filter = Filter {
    tokens_only: true,
    controller: Controller::You,
    ..PERMANENT
};
const YOUR_ARTIFACT: Filter = Filter {
    controller: Controller::You,
    ..ARTIFACT
};

/// One token that's a copy of the target in `slot`.
const fn of_slot(slot: u8) -> W3cTokens {
    W3cTokens::of(W3cObjs::Slot(slot))
}

const fn of_source() -> W3cTokens {
    W3cTokens::of(W3cObjs::Source)
}

const fn except(f: fn(&mut CardDef)) -> Option<W3cRider> {
    Some(W3cRider(f))
}

/// `who` become a copy of what's in slot `of`.
fn become_copy(who: W3cObjs, of: W3cObjs, rider: Option<W3cRider>, until: W3cUntil) -> Effect {
    Effect::LaneW3cC(W3cCEffect::Become {
        who,
        of,
        rider,
        until,
    })
}

fn exile(what: W3cObjs, stop: bool) -> Effect {
    Effect::LaneW3cC(W3cCEffect::Exile { what, stop })
}

/// Copies of a spell, each with new targets if you like.
fn copy_spell(of: W3cSpell, n: W3cTimes) -> Effect {
    let (rider, gains) = (None, None);
    Effect::LaneW3cC(W3cCEffect::CopySpell { of, n, rider, gains })
}

/// "Whenever you cast [such a spell]": the spell is `W3cSpell::Extra`.
fn cast(which: W3cCast) -> When {
    When::W3cC(W3cWhen::YouCast(which))
}

const INSTANT_SORCERY: W3cCast = W3cCast::of(W3cKind::InstantOrSorcery);
const FIRST_INSTANT_SORCERY: W3cCast = W3cCast {
    first: true,
    ..INSTANT_SORCERY
};

fn cast_copies(of: W3cObjs, caster: bool) -> Effect {
    Effect::LaneW3cC(W3cCEffect::CastCopies { of, caster })
}

fn only_if(c: W3cIf) -> Effect {
    Effect::LaneW3cC(W3cCEffect::OnlyIf(c))
}

/// The copy "gains haste and 'At the beginning of the end step, sacrifice this permanent.'"
fn gains_haste_and_end_step_sacrifice(d: &mut CardDef) {
    haste(d);
    on(
        d,
        When::EndStep {
            your_turn_only: false,
        },
        vec![],
        vec![Effect::SacrificeSource],
    );
}

fn copy_for_each(of: W3cSpell, each: W3cEach) -> Effect {
    Effect::LaneW3cC(W3cCEffect::CopyForEach { of, each })
}

/// Prowess (CR 702.108).
fn prowess(d: &mut CardDef) {
    let pump = Effect::PumpSelf {
        power: 1,
        toughness: 1,
    };
    on(d, When::YouCastNoncreature, vec![], vec![pump]);
}

/// "When you cast this spell, copy it for each time you've cast your commander from the command zone
/// this game. You may choose new targets for the copies."
fn commander_storm(d: &mut CardDef) {
    on(
        d,
        When::YouCastThis,
        vec![],
        vec![copy_spell(W3cSpell::This, W3cTimes::CommanderCasts)],
    );
}

const SPELL_CARD: Filter = Filter {
    spell_instant_or_sorcery: true,
    ..SPELL
};

fn pay(cost: &str) -> Effect {
    Effect::MayPay(ManaCost::parse(cost).expect("cost"))
}

fn haste(d: &mut CardDef) {
    d.keywords = d.keywords.with(Keywords::HASTE);
}

fn flying(d: &mut CardDef) {
    d.keywords = d.keywords.with(Keywords::FLYING);
}

/// "Except it's a 4/4 black Zombie."
fn black_zombie(d: &mut CardDef) {
    w3c_set_pt(d, 4, 4);
    w3c_only_color(d, Color::Black);
    w3c_only_creature_type(d, "Zombie");
}

fn sunfrill(d: &mut CardDef) {
    d.name = "Sunfrill Imitator".to_string();
    let other = Filter {
        other: true,
        subtype: Some("Dinosaur"),
        ..YOUR_CREATURE
    };
    let copy = become_copy(
        W3cObjs::Source,
        W3cObjs::Slot(0),
        except(sunfrill),
        W3cUntil::ForGood,
    );
    may(d, When::Attacks, vec![other], vec![copy]);
}

fn irma(d: &mut CardDef) {
    d.name = "Irma, Part-Time Mutant".to_string();
    let other = Filter {
        other: true,
        ..YOUR_CREATURE
    };
    let copy = become_copy(W3cObjs::Source, W3cObjs::Slot(0), except(irma), W3cUntil::ForGood);
    d.triggers.push(Trigger {
        when: When::BeginCombatYourTurn,
        ability: up_to(vec![other], vec![copy, Effect::CountersSelf { n: 1 }]),
    });
}

fn kimahri(d: &mut CardDef) {
    d.name = "Kimahri, Valiant Guardian".to_string();
    d.keywords = d.keywords.with(Keywords::VIGILANCE);
    let copy = become_copy(
        W3cObjs::Source,
        W3cObjs::Slot(0),
        except(kimahri),
        W3cUntil::ForGood,
    );
    let may = Effect::LaneLpPb(LpPbEffect::YouMay);
    let effects = vec![Effect::CountersSelf { n: 1 }, Effect::Tap(0), may, copy];
    on(d, When::BeginCombatYourTurn, vec![OPP_CREATURE], effects);
}

fn token(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

fn volrath(d: &mut CardDef) {
    w3c_set_pt(d, 7, 5);
    let target = Filter {
        w3cc: W3cOnly::WithACounter,
        ..CREATURE
    };
    let copy = become_copy(
        W3cObjs::Source,
        W3cObjs::Slot(0),
        except(volrath),
        W3cUntil::YourNextTurn,
    );
    activated(d, "{1}", false, vec![target], vec![copy]);
}

fn lazav(d: &mut CardDef) {
    d.name = "Lazav, the Multifarious".to_string();
    d.types.legendary = true;
    let card = Filter {
        mana_value_is_x: true,
        ..graveyard_cards(true, Controller::You)
    };
    let copy = become_copy(
        W3cObjs::Source,
        W3cObjs::Slot(0),
        except(lazav),
        W3cUntil::ForGood,
    );
    activated(d, "{X}", false, vec![card], vec![copy]);
}

fn absorbing_man(d: &mut CardDef) {
    d.name = "Absorbing Man".to_string();
    d.types.legendary = true;
    d.types.creature = true;
    w3c_also(d, &["Human", "Villain"]);
    w3c_set_pt(d, 4, 4);
    d.keywords = d.keywords.with(Keywords::VIGILANCE);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ------------------------------------------------------------------ token copies
        "Endless Evil" => s(
            &[
                "Enchant creature you control",
                "At the beginning of your upkeep, create a token that's a copy of enchanted creature, except the token is 1/1.",
                "When enchanted creature dies, if that creature was a Horror, return this card to its owner's hand.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                let copy = W3cTokens { rider: except(|c| w3c_set_pt(c, 1, 1)), ..W3cTokens::of(W3cObjs::Attached) };
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![copy.effect()]);
                let horror = W3cWhich { subtype: Some("Horror"), ..W3cWhich::CREATURE };
                on(d, When::W3cC(W3cWhen::AttachedDies(horror)), vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Mirrorworks" => s(
            &["Whenever another nontoken artifact you control enters, you may pay {2}. If you do, create a token that's a copy of that artifact."],
            |d, _| {
                let which = W3cWhich { creature: false, artifact: true, ..W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE };
                let copy = W3cTokens::of(W3cObjs::Extra).effect();
                on(d, When::W3cC(W3cWhen::Enters(which)), vec![], vec![pay("{2}"), copy]);
            },
        ),
        "Cleaver Skaab" => s(
            &["{3}, {T}, Sacrifice another Zombie: Create two tokens that are copies of the sacrificed creature."],
            |d, _| {
                let copies = W3cTokens { n: W3cCount::N(2), ..W3cTokens::of(W3cObjs::Extra) }.effect();
                let n = activated(d, "{3}", true, vec![], vec![copies]);
                d.activated[n].sacrifice_subtype = Some("Zombie");
                d.activated[n].sacrifice_another = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        "Fractured Identity" => s(
            &["Exile target nonland permanent. Each player other than its controller creates a token that's a copy of it."],
            |d, _| {
                let any = Filter { controller: Controller::Any, ..OPP_NONLAND };
                let copy = W3cTokens { lki: true, who: W3cWho::NotFoundsController, ..of_slot(0) };
                spell(d, vec![any], vec![exile(W3cObjs::Slot(0), false), copy.effect()]);
            },
        ),
        "Tempt with Reflections" => s(
            &["Tempting offer — Choose target creature you control. Create a token that's a copy of that creature. Each opponent may create a token that's a copy of that creature. For each opponent who does, create a token that's a copy of that creature."],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![of_slot(0).effect(), Effect::LaneW3cC(W3cCEffect::Tempt(0))]);
            },
        ),
        "Skitterbeam Battalion" => s(
            &["Prototype {3}{R}{R} — 2/2", "When this creature enters, if you cast it, create two tokens that are copies of it."],
            |d, _| {
                let cost = ManaCost::parse("{3}{R}{R}").expect("cost");
                d.mana_ext.prototype = Some((cost, 2, 2, [false, false, false, true, false]));
                let copies = W3cTokens { n: W3cCount::N(2), ..of_source() }.effect();
                on_if(d, Condition::CastIt, vec![], vec![copies]);
            },
        ),
        "Devastating Onslaught" => s(
            &["Create X tokens that are copies of target artifact or creature you control. Those tokens gain haste until end of turn. Sacrifice them at the beginning of the next end step."],
            |d, _| {
                let either = Filter { artifacts: true, ..YOUR_CREATURE };
                let copies = W3cTokens {
                    n: W3cCount::X,
                    haste: W3cHaste::UntilEndOfTurn,
                    then: W3cThen::SacrificeAtEnd,
                    ..of_slot(0)
                };
                spell(d, vec![either], vec![copies.effect()]);
            },
        ),
        "Renewed Solidarity" => s(
            &[
                "As this enchantment enters, choose a creature type.",
                "Creatures you control of the chosen type get +1/+0.",
                "At the beginning of your end step, for each token you control of the chosen type that entered this turn, create a token that's a copy of it.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                static_on(d, Scope::YourCreaturesOfChosenType, false, Keywords::NONE);
                d.statics.last_mut().expect("static").power = 1;
                let these = W3cObjs::YourTokensEnteredThisTurn { creature: false, chosen_type: true };
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![W3cTokens::of(these).effect()]);
            },
        ),
        "Loki, the Deceiver" => s(
            &[
                "Whenever Loki attacks, create a tapped and attacking token that's a copy of another target Villain you control, except it isn't legendary and it's an Illusion in addition to its other types. Sacrifice that token at the beginning of the next end step.",
                "Whenever one or more Villains you control deal combat damage to a player, draw a card.",
            ],
            |d, _| {
                let villain = Filter { other: true, subtype: Some("Villain"), controller: Controller::You, ..PERMANENT };
                let copy = W3cTokens {
                    rider: except(|c| {
                        w3c_nonlegendary(c);
                        w3c_also(c, &["Illusion"]);
                    }),
                    attacking: W3cAttack::Choose,
                    then: W3cThen::SacrificeAtEnd,
                    ..of_slot(0)
                };
                on(d, When::Attacks, vec![villain], vec![copy.effect()]);
                on(d, When::YourSubtypeDealCombatDamageToPlayer("Villain"), vec![], vec![draw(1)]);
            },
        ),
        "Astral Dragon" => s(
            &["Project Image — When this creature enters, create two tokens that are copies of target noncreature permanent, except they're 3/3 Dragon creatures in addition to their other types, and they have flying."],
            |d, _| {
                let copies = W3cTokens {
                    n: W3cCount::N(2),
                    rider: except(|c| {
                        c.types.creature = true;
                        w3c_also(c, &["Dragon"]);
                        w3c_set_pt(c, 3, 3);
                        flying(c);
                    }),
                    ..of_slot(0)
                };
                on(d, When::Enters, vec![Filter { noncreature: true, ..PERMANENT }], vec![copies.effect()]);
            },
        ),
        "Jurati, Cordial Queen" => s(
            &["Whenever one or more artifact creatures you control deal combat damage to a player, create a token that's a copy of target artifact token you control."],
            |d, _| {
                let token = Filter { tokens_only: true, ..YOUR_ARTIFACT };
                on(d, When::YourArtifactCreaturesDealCombatDamageToPlayer, vec![token], vec![of_slot(0).effect()]);
            },
        ),
        "Reg Barclay, Fidgety Fantasist" => s(
            &["Seek out — Whenever you draw your second card each turn, create a token that's a copy of another target creature you control, except it isn't legendary, it's an Illusion artifact in addition to its other types, and it has haste. Exile that token at the beginning of the next end step."],
            |d, _| {
                let copy = W3cTokens {
                    rider: except(|c| {
                        w3c_nonlegendary(c);
                        c.types.artifact = true;
                        w3c_also(c, &["Illusion"]);
                        haste(c);
                    }),
                    then: W3cThen::ExileAtEnd,
                    ..of_slot(0)
                };
                on(d, When::YouDrawSecond, vec![Filter { other: true, ..YOUR_CREATURE }], vec![copy.effect()]);
            },
        ),
        "Living Laser" => s(
            &["Whenever Living Laser attacks, for each card you've discarded this turn, create a token that's a copy of Living Laser, except the token isn't legendary. The tokens enter tapped and attacking. Exile the tokens at the beginning of the next end step."],
            |d, _| {
                let copies = W3cTokens {
                    n: W3cCount::DiscardedThisTurn,
                    rider: except(w3c_nonlegendary),
                    attacking: W3cAttack::Choose,
                    then: W3cThen::ExileAtEnd,
                    ..of_source()
                };
                on(d, When::Attacks, vec![], vec![copies.effect()]);
            },
        ),
        "Littjara Mirrorlake" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {U}.",
                "{2}{G}{G}{U}, {T}, Sacrifice this land: Create a token that's a copy of target creature you control, except it enters with an additional +1/+1 counter on it. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                let copy = W3cTokens { counters: 1, ..of_slot(0) }.effect();
                let n = activated(d, "{2}{G}{G}{U}", true, vec![YOUR_CREATURE], vec![copy]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Clone Legion" => s(&["For each creature target player controls, create a token that's a copy of that creature."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![W3cTokens::of(W3cObjs::CreaturesOf(0)).effect()]);
        }),
        "Bloodforged Battle-Axe" => s(
            &["Equipped creature gets +2/+0.", "Whenever equipped creature deals combat damage to a player, create a token that's a copy of this Equipment.", "Equip {2}"],
            |d, _| {
                attached(d, false, 2, 0, Keywords::NONE);
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![of_source().effect()]);
                equip(d, "{2}");
            },
        ),
        "Mishra, Eminent One" => s(
            &["At the beginning of combat on your turn, create a token that's a copy of target noncreature artifact you control, except its name is Mishra's Warform and it's a 4/4 Construct artifact creature in addition to its other types. It gains haste until end of turn. Sacrifice it at the beginning of the next end step."],
            |d, _| {
                let copy = W3cTokens {
                    rider: except(|c| {
                        c.name = "Mishra's Warform".to_string();
                        c.types.artifact = true;
                        c.types.creature = true;
                        w3c_also(c, &["Construct"]);
                        w3c_set_pt(c, 4, 4);
                    }),
                    haste: W3cHaste::UntilEndOfTurn,
                    then: W3cThen::SacrificeAtEnd,
                    ..of_slot(0)
                };
                on(d, When::BeginCombatYourTurn, vec![Filter { noncreature: true, ..YOUR_ARTIFACT }], vec![copy.effect()]);
            },
        ),
        "Hashaton, Scarab's Fist" => s(
            &["Whenever you discard a creature card, you may pay {2}{U}. If you do, create a tapped token that's a copy of that card, except it's a 4/4 black Zombie."],
            |d, _| {
                let copy = W3cTokens { rider: except(black_zombie), tapped: true, ..W3cTokens::of(W3cObjs::Extra) };
                on(d, When::W3cC(W3cWhen::YouDiscard(W3cWhich::CREATURE)), vec![], vec![pay("{2}{U}"), copy.effect()]);
            },
        ),
        "Redoubled Stormsinger" => s(
            &["Whenever this creature attacks, for each creature token you control that entered this turn, create a tapped and attacking token that's a copy of that token. At the beginning of the next end step, sacrifice those tokens."],
            |d, _| {
                let these = W3cObjs::YourTokensEnteredThisTurn { creature: true, chosen_type: false };
                let copies = W3cTokens { attacking: W3cAttack::Choose, then: W3cThen::SacrificeAtEnd, ..W3cTokens::of(these) };
                on(d, When::Attacks, vec![], vec![copies.effect()]);
            },
        ),
        "Nightmare Shepherd" => s(
            &["Whenever another nontoken creature you control dies, you may exile it. If you do, create a token that's a copy of that creature, except it's 1/1 and it's a Nightmare in addition to its other types."],
            |d, _| {
                let copy = W3cTokens {
                    rider: except(|c| {
                        w3c_set_pt(c, 1, 1);
                        w3c_also(c, &["Nightmare"]);
                    }),
                    lki: true,
                    ..W3cTokens::of(W3cObjs::Found)
                };
                let dies = When::W3cC(W3cWhen::Dies(W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE));
                may(d, dies, vec![], vec![exile(W3cObjs::Extra, true), copy.effect()]);
            },
        ),
        "Replicator" => s(
            &["When this artifact enters, create a Food token.", "{2}, {T}: Create a tapped token that's a copy of target token you control."],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                activated(d, "{2}", true, vec![YOUR_TOKEN], vec![W3cTokens { tapped: true, ..of_slot(0) }.effect()]);
            },
        ),
        "Skyclave Relic" => s(
            &["Kicker {3}", "When this artifact enters, if it was kicked, create two tapped tokens that are copies of this artifact.", "{T}: Add one mana of any color."],
            |d, _| {
                d.kicker = ManaCost::parse("{3}");
                let copies = W3cTokens { n: W3cCount::N(2), tapped: true, ..of_source() };
                on_if(d, Condition::Kicked, vec![], vec![copies.effect()]);
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Aggressive Biomancy" => s(
            &["Create X tokens that are copies of target creature you control, except they have \"When this token enters, it fights up to one target creature you don't control.\""],
            |d, _| {
                let copies = W3cTokens {
                    n: W3cCount::X,
                    rider: except(|c| {
                        c.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![OPP_CREATURE], vec![Effect::Fight(0)]) });
                    }),
                    ..of_slot(0)
                };
                spell(d, vec![YOUR_CREATURE], vec![copies.effect()]);
            },
        ),
        "Face Yourself" => s(
            &["For each creature target player controls, create a token that's a copy of that creature, except it has haste and \"At the beginning of the end step, if you don't control a planeswalker, sacrifice this token.\""],
            |d, _| {
                let copies = W3cTokens {
                    rider: except(|c| {
                        haste(c);
                        let none = Condition::W3cC(W3cIf::NoPlaneswalker);
                        conditional(c, When::EndStep { your_turn_only: false }, none, vec![], vec![Effect::SacrificeSource]);
                    }),
                    ..W3cTokens::of(W3cObjs::CreaturesOf(0))
                };
                spell(d, vec![Filter::PLAYER], vec![copies.effect()]);
            },
        ),
        "Sphinx of False Conclusions" => s(
            &["Whenever this creature attacks, draw a card, then discard a card.", "When this creature dies, if it isn't a token, create a token that's a copy of it."],
            |d, _| {
                on(d, When::Attacks, vec![], vec![draw(1), discard(1)]);
                conditional(d, When::Dies, Condition::W3cC(W3cIf::NotAToken), vec![], vec![of_source().effect()]);
            },
        ),
        "Gray and Adira, Forever Joined" => s(
            &["At the beginning of combat on your turn, if you've cast a noncreature spell this turn, create a token that's a copy of target creature you control, except it isn't legendary. It gains haste until end of turn. Sacrifice it at the beginning of the next end step."],
            |d, _| {
                let copy = W3cTokens {
                    rider: except(w3c_nonlegendary),
                    haste: W3cHaste::UntilEndOfTurn,
                    then: W3cThen::SacrificeAtEnd,
                    ..of_slot(0)
                };
                let cast = Condition::W3cC(W3cIf::CastNoncreatureThisTurn);
                conditional(d, When::BeginCombatYourTurn, cast, vec![YOUR_CREATURE], vec![copy.effect()]);
            },
        ),
        // ------------------------------------------------------------------ becoming a copy
        "Mirrorweave" => s(&["Each other creature becomes a copy of target nonlegendary creature until end of turn."], |d, _| {
            let all = W3cObjs::OtherCreatures { yours: false, nontoken: false };
            let copy = become_copy(all, W3cObjs::Slot(0), None, W3cUntil::EndOfTurn);
            spell(d, vec![Filter { nonlegendary: true, ..CREATURE }], vec![copy]);
        }),
        "Nanogene Conversion" => s(
            &["Choose target creature you control. Each other creature becomes a copy of that creature until end of turn, except it isn't legendary."],
            |d, _| {
                let all = W3cObjs::OtherCreatures { yours: false, nontoken: false };
                spell(d, vec![YOUR_CREATURE], vec![become_copy(all, W3cObjs::Slot(0), except(w3c_nonlegendary), W3cUntil::EndOfTurn)]);
            },
        ),
        "Masterful Replication" => s(
            &[
                "Choose one —",
                "• Create two 3/3 colorless Golem artifact creature tokens.",
                "• Choose target artifact you control. Each other artifact you control becomes a copy of that artifact until end of turn.",
            ],
            |d, t| {
                let golems = Effect::CreateToken { who: Who::You, def: t.grown("golem_3_3_artifact"), n: 2 };
                let copy = become_copy(W3cObjs::YourOtherArtifacts, W3cObjs::Slot(0), None, W3cUntil::EndOfTurn);
                modes(d, vec![Ability::new(vec![], vec![golems]), Ability::new(vec![YOUR_ARTIFACT], vec![copy])]);
            },
        ),
        "Shapesharer" => s(
            &["Changeling", "{2}{U}: Target Shapeshifter becomes a copy of target creature until your next turn."],
            |d, _| {
                let shifter = Filter { subtype: Some("Shapeshifter"), ..PERMANENT };
                let copy = become_copy(W3cObjs::Slot(0), W3cObjs::Slot(1), None, W3cUntil::YourNextTurn);
                activated(d, "{2}{U}", false, vec![shifter, CREATURE], vec![copy]);
            },
        ),
        "Shore Leave Planet" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {U}.",
                "{4}{U}: This land becomes a copy of target creature you control until end of turn, except it isn't legendary and it's a Robot artifact in addition to its other types.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                let robot = except(|c| {
                    w3c_nonlegendary(c);
                    c.types.artifact = true;
                    w3c_also(c, &["Robot"]);
                });
                let copy = become_copy(W3cObjs::Source, W3cObjs::Slot(0), robot, W3cUntil::EndOfTurn);
                activated(d, "{4}{U}", false, vec![YOUR_CREATURE], vec![copy]);
            },
        ),
        "Cephalid Facetaker" => s(
            &[
                "This creature can't be blocked.",
                "At the beginning of combat on your turn, you may have this creature become a copy of another target creature until end of turn, except it's 1/4 and has \"This creature can't be blocked.\"",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                let rider = except(|c| {
                    w3c_set_pt(c, 1, 4);
                    static_on(c, Scope::This, false, Keywords::UNBLOCKABLE);
                });
                let copy = become_copy(W3cObjs::Source, W3cObjs::Slot(0), rider, W3cUntil::EndOfTurn);
                may(d, When::BeginCombatYourTurn, vec![Filter { other: true, ..CREATURE }], vec![copy]);
            },
        ),
        "Sunfrill Imitator" => s(
            &["Whenever this creature attacks, you may have it become a copy of another target Dinosaur you control, except its name is Sunfrill Imitator and it has this ability."],
            |d, _| sunfrill(d),
        ),
        "Irma, Part-Time Mutant" => s(
            &["At the beginning of combat on your turn, Irma becomes a copy of up to one other target creature you control, except her name is Irma, Part-Time Mutant and she has this ability. Then put a +1/+1 counter on her."],
            |d, _| irma(d),
        ),
        "Identity Thief" => s(
            &["Whenever this creature attacks, you may exile another target nontoken creature. If you do, this creature becomes a copy of that creature until end of turn. Return the exiled card to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                let other = Filter { other: true, nontoken: true, ..CREATURE };
                let copy = become_copy(W3cObjs::Source, W3cObjs::Found, None, W3cUntil::EndOfTurn);
                may(d, When::Attacks, vec![other], vec![exile(W3cObjs::Slot(0), true), copy, Effect::ReturnSlotAtNextEndStep(0)]);
            },
        ),
        // ------------------------------------------------------------------ entering as a copy
        "Deceptive Frostkite" => s(
            &["You may have this creature enter as a copy of a creature you control with power 4 or greater, except it's a Dragon in addition to its other types and it has flying."],
            |d, _| {
                d.gr_pc.w3c_c.enter = Some(W3cEnter {
                    yours: Some(true),
                    min_power: Some(4),
                    ..W3cEnter::creature(|c| {
                        w3c_also(c, &["Dragon"]);
                        flying(c);
                    })
                });
            },
        ),
        "Malleable Impostor" => s(
            &["You may have this creature enter as a copy of a creature an opponent controls, except it's a Faerie Shapeshifter in addition to its other types and it has flying."],
            |d, _| {
                d.gr_pc.w3c_c.enter = Some(W3cEnter {
                    yours: Some(false),
                    ..W3cEnter::creature(|c| {
                        w3c_also(c, &["Faerie", "Shapeshifter"]);
                        flying(c);
                    })
                });
            },
        ),
        "Synth Infiltrator" => s(
            &["Improvise", "You may have this creature enter as a copy of any creature on the battlefield, except it's a Synth artifact creature in addition to its other types."],
            |d, _| {
                d.mana_ext.improvise = true;
                d.gr_pc.w3c_c.enter = Some(W3cEnter::creature(|c| {
                    c.types.artifact = true;
                    w3c_also(c, &["Synth"]);
                }));
            },
        ),
        "Auton Soldier" => s(
            &["You may have this creature enter as a copy of any creature on the battlefield, except it isn't legendary, is an artifact in addition to its other types, and has myriad."],
            |d, _| {
                d.gr_pc.w3c_c.enter = Some(W3cEnter::creature(|c| {
                    w3c_nonlegendary(c);
                    c.types.artifact = true;
                    c.mana_ext.myriad += 1;
                }));
            },
        ),
        "Copy Land" => s(
            &["You may have this enchantment enter as a copy of any land on the battlefield, except it's an enchantment in addition to its other types."],
            |d, _| {
                d.gr_pc.w3c_c.enter =
                    Some(W3cEnter { creature: false, land: true, ..W3cEnter::creature(|c| c.types.enchantment = true) });
            },
        ),
        "Wall of Stolen Identity" => s(
            &["You may have this creature enter as a copy of any creature on the battlefield, except it's a Wall in addition to its other types and has defender. When you do, tap the copied creature and it doesn't untap during its controller's untap step for as long as you control this creature."],
            |d, _| {
                d.gr_pc.w3c_c.enter = Some(W3cEnter {
                    extra: W3cEnterExtra::TapCopiedHoldsWhileYouControl,
                    ..W3cEnter::creature(|c| {
                        w3c_also(c, &["Wall"]);
                        c.keywords = c.keywords.with(Keywords::DEFENDER);
                    })
                });
            },
        ),
        "Ezri Dax, Newly Joined" => s(
            &["You may have Ezri Dax enter as a copy of any creature card in your graveyard that was put there from the battlefield this turn, except her name is Ezri Dax, Newly Joined and she's a legendary Trill in addition to her other types."],
            |d, _| {
                d.gr_pc.w3c_c.enter = Some(W3cEnter {
                    died_this_turn: true,
                    ..W3cEnter::creature(|c| {
                        c.name = "Ezri Dax, Newly Joined".to_string();
                        c.types.legendary = true;
                        w3c_also(c, &["Trill"]);
                    })
                });
            },
        ),
        // ------------------------------------------------------------------ copies of spells
        "Arcane Bombardment" => s(
            &["Whenever you cast your first instant or sorcery spell each turn, exile an instant or sorcery card at random from your graveyard. Then copy each card exiled with this enchantment. You may cast any number of the copies without paying their mana costs."],
            |d, _| {
                let effects = vec![
                    Effect::LaneW3cC(W3cCEffect::ExileRandomSpell),
                    cast_copies(W3cObjs::Linked, false),
                ];
                on(d, cast(FIRST_INSTANT_SORCERY), vec![], effects);
            },
        ),
        "Double Vision" => s(
            &["Whenever you cast your first instant or sorcery spell each turn, copy that spell. You may choose new targets for the copy."],
            |d, _| {
                let copy = copy_spell(W3cSpell::Extra, W3cTimes::N(1));
                on(d, cast(FIRST_INSTANT_SORCERY), vec![], vec![copy]);
            },
        ),
        "Thunderclap Drake" => s(
            &[
                "Instant and sorcery spells you cast cost {1} less to cast.",
                "{2}{U}, Sacrifice this creature: When you next cast an instant or sorcery spell this turn, copy it for each time you've cast your commander from the command zone this game. You may choose new targets for the copies.",
            ],
            |d, _| {
                d.mana_ext.instant_sorcery_discount = 1;
                // The delayed trigger (Ral, Storm Conduit's).
                on(d, When::Never, vec![], vec![copy_spell(W3cSpell::Extra, W3cTimes::CommanderCasts)]);
                let n = activated(d, "{2}{U}", false, vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Fury Storm" => s(
            &[
                "When you cast this spell, copy it for each time you've cast your commander from the command zone this game. You may choose new targets for the copies.",
                "Copy target instant or sorcery spell. You may choose new targets for the copy.",
            ],
            |d, _| {
                commander_storm(d);
                spell(d, vec![SPELL_CARD], vec![copy_spell(W3cSpell::Slot(0), W3cTimes::N(1))]);
            },
        ),
        "Echo Storm" => s(
            &[
                "When you cast this spell, copy it for each time you've cast your commander from the command zone this game. You may choose new targets for the copies.",
                "Create a token that's a copy of target artifact.",
            ],
            |d, _| {
                commander_storm(d);
                spell(d, vec![ARTIFACT], vec![of_slot(0).effect()]);
            },
        ),
        "Empyrial Storm" => s(
            &[
                "When you cast this spell, copy it for each time you've cast your commander from the command zone this game.",
                "Create a 4/4 white Angel creature token with flying.",
            ],
            |d, t| {
                commander_storm(d);
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.angel_4, n: 1 }]);
            },
        ),
        "Hatut Zeraze Strike Force" => s(
            &[
                "When you cast this spell, copy it for each time you've cast your commander from the command zone this game.",
                "When this creature enters, destroy up to one target artifact or enchantment.",
            ],
            |d, _| {
                commander_storm(d);
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]),
                });
            },
        ),
        "Photon Blast Barrage" => s(
            &[
                "When you cast this spell, copy it X times. You may choose new targets for the copies.",
                "Photon Blast Barrage deals 1 damage to target creature.",
            ],
            |d, _| {
                on(d, When::YouCastThis, vec![], vec![copy_spell(W3cSpell::This, W3cTimes::X)]);
                spell(d, vec![CREATURE], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "Double Down" => s(
            &["Whenever you cast an outlaw spell, copy that spell."],
            |d, _| {
                const OUTLAWS: W3cCast = W3cCast {
                    subtypes: &["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"],
                    ..W3cCast::of(W3cKind::Any)
                };
                on(d, cast(OUTLAWS), vec![], vec![copy_spell(W3cSpell::Extra, W3cTimes::N(1))]);
            },
        ),
        "Owlin Spiralmancer" => s(
            &["Whenever you cast your first spell with {X} in its mana cost each turn, you may copy it. You may choose new targets for the copy."],
            |d, _| {
                let which = W3cCast { has_x: true, first: true, ..W3cCast::of(W3cKind::Any) };
                may(d, cast(which), vec![], vec![copy_spell(W3cSpell::Extra, W3cTimes::N(1))]);
            },
        ),
        "Sevinne, the Chronoclasm" => s(
            &[
                "Prevent all damage that would be dealt to Sevinne.",
                "Whenever you cast your first instant or sorcery spell from your graveyard each turn, copy that spell. You may choose new targets for the copy.",
            ],
            |d, _| {
                d.gr_pd.prevent_all_damage_to_self = true;
                let which = W3cCast { from: Some(Zone::Graveyard), ..FIRST_INSTANT_SORCERY };
                on(d, cast(which), vec![], vec![copy_spell(W3cSpell::Extra, W3cTimes::N(1))]);
            },
        ),
        "Nalfeshnee" => s(
            &["Whenever you cast a spell from exile, copy it. You may choose new targets for the copy. If it's a permanent spell, the copy gains haste and \"At the beginning of the end step, sacrifice this permanent.\""],
            |d, _| {
                let which = W3cCast { from: Some(Zone::Exile), ..W3cCast::of(W3cKind::Any) };
                let copy = W3cCEffect::CopySpell {
                    of: W3cSpell::Extra,
                    n: W3cTimes::N(1),
                    rider: None,
                    gains: except(gains_haste_and_end_step_sacrifice),
                };
                on(d, cast(which), vec![], vec![Effect::LaneW3cC(copy)]);
            },
        ),
        "Zada, Hedron Grinder" => s(
            &["Whenever you cast an instant or sorcery spell that targets only Zada, copy that spell for each other creature you control that the spell could target. Each copy targets a different one of those creatures."],
            |d, _| {
                let which = W3cCast { targets_only_this: true, ..INSTANT_SORCERY };
                on(d, cast(which), vec![], vec![copy_for_each(W3cSpell::Extra, W3cEach::CreatureItsControllerControls)]);
            },
        ),
        "Mirrorwing Dragon" => s(
            &["Whenever a player casts an instant or sorcery spell that targets only this creature, that player copies that spell for each other creature they control that the spell could target. Each copy targets a different one of those creatures."],
            |d, _| {
                let which = W3cCast { targets_only_this: true, anyone: true, ..INSTANT_SORCERY };
                on(d, cast(which), vec![], vec![copy_for_each(W3cSpell::Extra, W3cEach::CreatureItsControllerControls)]);
            },
        ),
        "Radiate" => s(
            &["Choose target instant or sorcery spell that targets only a single permanent or player. Copy that spell for each other permanent or player the spell could target. Each copy targets a different one of those permanents and players."],
            |d, _| {
                let one = Filter { w3cc_one_target: true, ..SPELL_CARD };
                spell(d, vec![one], vec![copy_for_each(W3cSpell::Slot(0), W3cEach::PermanentOrPlayer)]);
            },
        ),
        "Increasing Vengeance" => s(
            &[
                "Copy target instant or sorcery spell you control. If this spell was cast from a graveyard, copy that spell twice instead. You may choose new targets for the copies.",
                "Flashback {3}{R}{R}",
            ],
            |d, _| {
                let yours = Filter { controller: Controller::You, ..SPELL_CARD };
                spell(d, vec![yours], vec![copy_spell(W3cSpell::Slot(0), W3cTimes::TwiceFromGraveyard)]);
                d.flashback = ManaCost::parse("{3}{R}{R}");
            },
        ),
        "Kitsa, Otterball Elite" => s(
            &[
                "Prowess",
                "{T}: Draw a card, then discard a card.",
                "{2}, {T}: Copy target instant or sorcery spell you control. You may choose new targets for the copy. Activate only if Kitsa's power is 3 or greater.",
            ],
            |d, _| {
                prowess(d);
                activated(d, "", true, vec![], vec![draw(1), discard(1)]);
                let yours = Filter { controller: Controller::You, ..SPELL_CARD };
                let n = activated(d, "{2}", true, vec![yours], vec![copy_spell(W3cSpell::Slot(0), W3cTimes::N(1))]);
                d.activated[n].lpa_only_if = Some(Condition::W3cC(W3cIf::PowerAtLeast(3)));
            },
        ),
        "Bygone Marvels" => s(
            &[
                "Descend 8 — When you cast this spell, if there are eight or more permanent cards in your graveyard, copy this spell twice. You may choose new targets for the copies.",
                "Return target permanent card from your graveyard to your hand. Exile Bygone Marvels.",
            ],
            |d, _| {
                let copy = copy_spell(W3cSpell::This, W3cTimes::N(2));
                conditional(d, When::YouCastThis, Condition::W3cC(W3cIf::PermanentCardsInYourGraveyard(8)), vec![], vec![copy]);
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                spell(d, vec![card], vec![Effect::Bounce(0), Effect::ExileSourceSpell]);
            },
        ),
        "Eye of the Storm" => s(
            &["Whenever a player casts an instant or sorcery card, exile it. Then that player copies each instant or sorcery card exiled with this enchantment. For each copy, the player may cast the copy without paying its mana cost."],
            |d, _| {
                let which = W3cCast { anyone: true, card: true, ..INSTANT_SORCERY };
                let effects = vec![Effect::LaneW3cC(W3cCEffect::ExileSpell), cast_copies(W3cObjs::Linked, true)];
                on(d, cast(which), vec![], effects);
            },
        ),
        "Curse of Echoes" => s(
            &["Enchant player", "Whenever enchanted player casts an instant or sorcery spell, each other player may copy that spell and may choose new targets for the copy they control."],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let which = W3cCast { enchanted_player: true, ..INSTANT_SORCERY };
                on(d, cast(which), vec![], vec![Effect::LaneW3cC(W3cCEffect::OthersMayCopy)]);
            },
        ),
        "Jackal, Genius Geneticist" => s(
            &["Whenever you cast a creature spell with mana value equal to Jackal's power, copy that spell, except the copy isn't legendary. Then put a +1/+1 counter on Jackal."],
            |d, _| {
                let which = W3cCast { mana_value_is_power: true, ..W3cCast::of(W3cKind::Creature) };
                let copy = W3cCEffect::CopySpell {
                    of: W3cSpell::Extra,
                    n: W3cTimes::N(1),
                    rider: except(w3c_nonlegendary),
                    gains: None,
                };
                on(d, cast(which), vec![], vec![Effect::LaneW3cC(copy), Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Lumaret's Favor" => s(
            &[
                "Infusion — When you cast this spell, copy it if you gained life this turn. You may choose new targets for the copy.",
                "Target creature gets +2/+4 until end of turn.",
            ],
            |d, _| {
                let copy = copy_spell(W3cSpell::This, W3cTimes::N(1));
                on(d, When::YouCastThis, vec![], vec![only_if(W3cIf::GainedLifeThisTurn), copy]);
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 4 }]);
            },
        ),
        "Choreographed Sparks" => s(
            &[
                "This spell can't be copied.",
                "Choose one or both —",
                "• Copy target instant or sorcery spell you control. You may choose new targets for the copy.",
                "• Copy target creature spell you control. The copy gains haste and \"At the beginning of the end step, sacrifice this token.\"",
            ],
            |d, _| {
                d.zones.cant_be_copied = true;
                let yours = Filter { controller: Controller::You, ..SPELL_CARD };
                let creature = Filter { spell_creature: Some(true), controller: Controller::You, ..SPELL };
                let of_creature = |slot| {
                    Effect::LaneW3cC(W3cCEffect::CopySpell {
                        of: W3cSpell::Slot(slot),
                        n: W3cTimes::N(1),
                        rider: None,
                        gains: except(gains_haste_and_end_step_sacrifice),
                    })
                };
                let first = copy_spell(W3cSpell::Slot(0), W3cTimes::N(1));
                modes(
                    d,
                    vec![
                        Ability::new(vec![yours], vec![first]),
                        Ability::new(vec![creature], vec![of_creature(0)]),
                        Ability::new(vec![yours, creature], vec![first, of_creature(1)]),
                    ],
                );
            },
        ),
        // ------------------------------------------------------------------ more token copies
        "Hour of Eternity" => s(
            &["Exile X target creature cards from your graveyard. For each card exiled this way, create a token that's a copy of that card, except it's a 4/4 black Zombie."],
            |d, _| {
                let tokens = W3cTokens { rider: except(black_zombie), ..W3cTokens::of(W3cObjs::Found) };
                let mut a = Ability::new(
                    vec![graveyard_cards(true, Controller::You); 20], // a slot per possible target
                    vec![exile(W3cObjs::Slots, true), tokens.effect()],
                );
                a.min_targets = Some(0);
                a.targets_exactly_x = true;
                d.spell = Some(a);
            },
        ),
        "Theoretical Duplication" => s(
            &["Whenever a nontoken creature an opponent controls enters this turn, create a token that's a copy of that creature."],
            |d, _| {
                on(d, When::Never, vec![], vec![W3cTokens::of(W3cObjs::Extra).effect()]);
                let theirs = W3cWhich { nontoken: true, yours: Some(false), ..W3cWhich::CREATURE };
                let when = When::W3cC(W3cWhen::Enters(theirs));
                spell(d, vec![], vec![Effect::DelayedThisTurn { when, trigger: 0 }]);
            },
        ),
        "Bramble Sovereign" => s(
            &["Whenever another nontoken creature enters, you may pay {1}{G}. If you do, that creature's controller creates a token that's a copy of that creature."],
            |d, _| {
                let which = W3cWhich { yours: None, ..W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE };
                let copy = W3cTokens { who: W3cWho::ExtrasController, ..W3cTokens::of(W3cObjs::Extra) };
                on(d, When::W3cC(W3cWhen::Enters(which)), vec![], vec![pay("{1}{G}"), copy.effect()]);
            },
        ),
        "Multiversal Incursion" => s(
            &["For each nontoken creature you control, create a token that's a copy of that creature, except it isn't legendary."],
            |d, _| {
                let yours = W3cObjs::OtherCreatures { yours: true, nontoken: true };
                let copies = W3cTokens { rider: except(w3c_nonlegendary), ..W3cTokens::of(yours) };
                spell(d, vec![], vec![copies.effect()]);
            },
        ),
        "Saheeli's Artistry" => s(
            &[
                "Choose one or both —",
                "• Create a token that's a copy of target artifact.",
                "• Create a token that's a copy of target creature, except it's an artifact in addition to its other types.",
            ],
            |d, _| {
                let creature = |slot| W3cTokens { rider: except(|c| c.types.artifact = true), ..of_slot(slot) }.effect();
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![of_slot(0).effect()]),
                        Ability::new(vec![CREATURE], vec![creature(0)]),
                        Ability::new(vec![ARTIFACT, CREATURE], vec![of_slot(0).effect(), creature(1)]),
                    ],
                );
            },
        ),
        "Ember Island Production" => s(
            &[
                "Choose one —",
                "• Create a token that's a copy of target creature you control, except it's not legendary and it's a 4/4 Hero in addition to its other types.",
                "• Create a token that's a copy of target creature an opponent controls, except it's not legendary and it's a 2/2 Coward in addition to its other types.",
            ],
            |d, _| {
                let hero = |c: &mut CardDef| {
                    w3c_nonlegendary(c);
                    w3c_also(c, &["Hero"]);
                    w3c_set_pt(c, 4, 4);
                };
                let coward = |c: &mut CardDef| {
                    w3c_nonlegendary(c);
                    w3c_also(c, &["Coward"]);
                    w3c_set_pt(c, 2, 2);
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![YOUR_CREATURE], vec![W3cTokens { rider: except(hero), ..of_slot(0) }.effect()]),
                        Ability::new(vec![OPP_CREATURE], vec![W3cTokens { rider: except(coward), ..of_slot(0) }.effect()]),
                    ],
                );
            },
        ),
        "Flamerush Rider" => s(
            &[
                "Whenever this creature attacks, create a token that's a copy of another target attacking creature and that's tapped and attacking. Exile the token at end of combat.",
                "Dash {2}{R}{R}",
            ],
            |d, _| {
                let attacker = Filter { other: true, attacking: true, ..CREATURE };
                let copy = W3cTokens { attacking: W3cAttack::Choose, then: W3cThen::ExileAtEndOfCombat, ..of_slot(0) };
                on(d, When::Attacks, vec![attacker], vec![copy.effect()]);
                d.alt_cost = Some((ManaCost::parse("{2}{R}{R}").expect("cost"), 0));
                d.mana_ext.dash = true;
            },
        ),
        "Mirror Universe Intrusion" => s(
            &[
                "Kicker {4}{U}{B}",
                "Create a token that's a copy of target creature an opponent controls, except it has menace. If this spell was kicked, instead for each creature target opponent controls, create a token that's a copy of that creature, except it has menace.",
            ],
            |d, _| {
                let copy = |of| W3cTokens { rider: except(|c| c.keywords = c.keywords.with(Keywords::MENACE)), ..W3cTokens::of(of) }.effect();
                spell(d, vec![OPP_CREATURE], vec![copy(W3cObjs::Slot(0))]);
                d.kicker = ManaCost::parse("{4}{U}{B}");
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                d.kicked_spell = Some(Ability::new(vec![opponent], vec![copy(W3cObjs::CreaturesOf(0))]));
            },
        ),
        // ------------------------------------------------------------------ more copies
        "Waxen Shapethief" => s(
            &["You may have this creature enter as a copy of an artifact or creature you control.", "Cycling {2}"],
            |d, _| {
                d.gr_pc.w3c_c.enter = Some(W3cEnter { artifact: true, yours: Some(true), ..W3cEnter::creature(|_| {}) });
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
            },
        ),
        "Kimahri, Valiant Guardian" => s(
            &["Ronso Rage — At the beginning of combat on your turn, put a +1/+1 counter on Kimahri and tap target creature an opponent controls. Then you may have Kimahri become a copy of that creature, except its name is Kimahri, Valiant Guardian and it has vigilance and this ability."],
            |d, _| kimahri(d),
        ),
        "Ancestral Communion" => s(
            &[
                "When you cast this spell while you control your commander, copy this spell. You may choose a new target for the copy.",
                "Return target permanent card from your graveyard to your hand.",
            ],
            |d, _| {
                let copy = copy_spell(W3cSpell::This, W3cTimes::N(1));
let while_commander = When::W3cC(W3cWhen::YouCastThisWhile(W3cIf::ControlCommander));
                on(d, while_commander, vec![], vec![copy]);
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                spell(d, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Donal, Herald of Wings" => s(
            &["Whenever you cast a nonlegendary creature spell with flying, you may copy it, except the copy is a 1/1 Spirit in addition to its other types. Do this only once each turn."],
            |d, _| {
                let which = W3cCast { nonlegendary: true, flying: true, ..W3cCast::of(W3cKind::Creature) };
                let copy = W3cCEffect::CopySpell {
                    of: W3cSpell::Extra,
                    n: W3cTimes::N(1),
                    rider: except(|c| {
                        w3c_set_pt(c, 1, 1);
                        w3c_also(c, &["Spirit"]);
                    }),
                    gains: None,
                };
                may(d, cast(which), vec![], vec![Effect::OnlyOnceEachTurn, Effect::LaneW3cC(copy)]);
            },
        ),
        "Bloodthirsty Adversary" => s(
            &["When this creature enters, you may pay {2}{R} any number of times. When you pay this cost one or more times, put that many +1/+1 counters on this creature, then exile up to that many target instant and/or sorcery cards with mana value 3 or less from your graveyard and copy them. You may cast any number of the copies without paying their mana costs."],
            |d, _| {
                const MOST: u8 = 12; // 36 mana
                let cost = ManaCost::parse("{2}{R}").expect("cost");
                let pay = W3cCEffect::PayRepeatedly { cost, first: 1, most: MOST };
                on(d, When::Enters, vec![], vec![Effect::LaneW3cC(pay)]);
                let card = Filter { instant_or_sorcery: true, max_mana_value: Some(3), ..graveyard_cards(false, Controller::You) };
                for n in 1..=MOST {
                    let copy = vec![Effect::CountersSelf { n: n as i32 }, exile(W3cObjs::Slots, false), cast_copies(W3cObjs::Found, false)];
                    d.triggers.push(Trigger { when: When::Never, ability: up_to(vec![card; n as usize], copy) });
                }
            },
        ),
        "Sword of Wealth and Power" => s(
            &[
                "Equipped creature gets +2/+2 and has protection from instants and from sorceries.",
                "Whenever equipped creature deals combat damage to a player, create a Treasure token. When you next cast an instant or sorcery spell this turn, copy that spell. You may choose new targets for the copy.",
                "Equip {2}",
            ],
            |d, t| {
                attached(d, false, 2, 2, Keywords::NONE);
                d.gr_pc.w3c_c.equipped_protected_from_spells = true;
                let effects = vec![token(t.treasure), Effect::CopyNextInstantOrSorceryThisTurn(1)];
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], effects);
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
                equip(d, "{2}");
            },
        ),
        "Impostor Syndrome" => s(
            &["Whenever a nontoken creature you control deals combat damage to a player, create a token that's a copy of it, except it isn't legendary."],
            |d, _| {
                let yours = W3cWhich { other: false, ..W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE };
                let copy = W3cTokens { rider: except(w3c_nonlegendary), ..W3cTokens::of(W3cObjs::Extra) };
                on(d, When::W3cC(W3cWhen::HitsAPlayer(yours)), vec![], vec![copy.effect()]);
            },
        ),
        "Phantom Steed" => s(
            &[
                "When this creature enters, exile another target creature you control until this creature leaves the battlefield.",
                "Whenever this creature attacks, create a tapped and attacking token that's a copy of the exiled card, except it's an Illusion in addition to its other types. Sacrifice that token at end of combat.",
            ],
            |d, _| {
                on(d, When::Enters, vec![Filter { other: true, ..YOUR_CREATURE }], vec![Effect::ExileUntilSourceLeaves(0)]);
                let copy = W3cTokens {
                    rider: except(|c| w3c_also(c, &["Illusion"])),
                    attacking: W3cAttack::Choose,
                    then: W3cThen::SacrificeAtEndOfCombat,
                    ..W3cTokens::of(W3cObjs::Linked)
                };
                on(d, When::Attacks, vec![], vec![copy.effect()]);
            },
        ),
        "Applied Geometry" => s(
            &["Create a token that's a copy of target non-Aura permanent you control, except it's a 0/0 Fractal creature in addition to its other types. Put six +1/+1 counters on it."],
            |d, _| {
                let fractal = |c: &mut CardDef| {
                    c.types.creature = true;
                    w3c_also(c, &["Fractal"]);
                    w3c_set_pt(c, 0, 0);
                };
                let target = Filter { controller: Controller::You, w3cc: W3cOnly::NonAura, ..PERMANENT };
                spell(d, vec![target], vec![W3cTokens { rider: except(fractal), then_counters: 6, ..of_slot(0) }.effect()]);
            },
        ),
        "Shredder, Shadow Master" => s(
            &[
                "Whenever Shredder attacks a player, for each other opponent, create a token that's a copy of Shredder tapped and attacking that player, except it isn't legendary. Sacrifice those tokens at end of combat.",
                "Whenever Shredder deals combat damage to a player, that player loses half their life, rounded up.",
            ],
            |d, _| {
                let copies = W3cTokens {
                    rider: except(w3c_nonlegendary),
                    attacking: W3cAttack::EachOtherOpponent,
                    then: W3cThen::SacrificeAtEndOfCombat,
                    ..of_source()
                };
                on(d, When::Attacks, vec![], vec![copies.effect()]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::LaneLpPb(LpPbEffect::GrowLoseHalfLife(Who::OpponentThatPlayer))]);
            },
        ),
        "Volrath, the Shapestealer" => s(
            &[
                "At the beginning of combat on your turn, put a -1/-1 counter on up to one target creature.",
                "{1}: Until your next turn, Volrath becomes a copy of target creature with a counter on it, except it's 7/5 and it has this ability.",
            ],
            |d, _| {
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability: up_to(vec![CREATURE], vec![Effect::MinusCounter(0)]) });
                volrath(d); // 7/5 already
            },
        ),
        "Lazav, the Multifarious" => s(
            &[
                "When Lazav enters, surveil 1.",
                "{X}: Lazav becomes a copy of target creature card in your graveyard with mana value X, except its name is Lazav, the Multifarious, it's legendary in addition to its other types, and it has this ability.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
                lazav(d);
            },
        ),
        "Estrid's Invocation" => s(
            &["You may have this enchantment enter as a copy of an enchantment you control, except it has \"At the beginning of your upkeep, you may exile this enchantment. If you do, return it to the battlefield under its owner's control.\""],
            |d, _| {
                let flickers = |c: &mut CardDef| {
                    may(c, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::LaneW3cC(W3cCEffect::BlinkSource)]);
                };
                d.gr_pc.w3c_c.enter = Some(W3cEnter { creature: false, enchantment: true, yours: Some(true), ..W3cEnter::creature(flickers) });
            },
        ),
        "Osgood, Operation Double" => s(
            &[
                "When you cast this spell, create a token that's a copy of it, except it isn't legendary.",
                "{T}: Add {C}. Spend this mana only to cast an artifact spell or activate an ability of an artifact.",
                "Paradox — Whenever you cast a spell from anywhere other than your hand, investigate.",
            ],
            |d, t| {
                on(d, When::YouCastThis, vec![], vec![W3cTokens { rider: except(w3c_nonlegendary), ..of_source() }.effect()]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.lp_pb.mana_only_for = Some(LpPbManaUse::ArtifactSpellsOrAbilities);
                on(d, When::LpPbYouCastNotFromHand, vec![], vec![token(t.clue)]);
            },
        ),
        "Social Snub" => s(
            &[
                "When you cast this spell while you control a creature, you may copy this spell.",
                "Each player sacrifices a creature of their choice. Each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                let when = When::W3cC(W3cWhen::YouCastThisWhile(W3cIf::ControlCreature));
                may(d, when, vec![], vec![copy_spell(W3cSpell::This, W3cTimes::N(1))]);
                let mut effects = vec![Effect::GrowPd(GrowPdEffect::EachPlayerSacrificesCreatureTogether)];
                effects.push(Effect::LoseLife { who: Who::EachOpponent, n: 1 });
                effects.push(Effect::GainLife { who: Who::You, n: 1 });
                spell(d, vec![], effects);
            },
        ),
        "Shaun, Father of Synths" => s(
            &[
                "Whenever you attack, you may create a tapped and attacking token that's a copy of target attacking legendary creature you control other than Shaun, except it's not legendary and it's a Synth artifact creature in addition to its other types.",
                "When Shaun leaves the battlefield, exile all Synth tokens you control.",
            ],
            |d, _| {
                let synth = |c: &mut CardDef| {
                    w3c_nonlegendary(c);
                    (c.types.artifact, c.types.creature) = (true, true);
                    w3c_also(c, &["Synth"]);
                };
                let attacker = Filter { other: true, attacking: true, legendary_only: true, ..YOUR_CREATURE };
                let copy = W3cTokens { rider: except(synth), attacking: W3cAttack::Choose, ..of_slot(0) };
                may(d, When::YouAttack, vec![attacker], vec![copy.effect()]);
                on(d, When::LeavesBattlefield, vec![], vec![exile(W3cObjs::YourSubtypeTokens("Synth"), false)]);
            },
        ),
        "Muddle, the Ever-Changing" => s(
            &["Whenever you cast an instant or sorcery spell, Muddle becomes a copy of up to one target nonlegendary creature you control until end of turn, except it has myriad."],
            |d, _| {
                let target = Filter { nonlegendary: true, ..YOUR_CREATURE };
                let myriad = except(|c| c.mana_ext.myriad += 1);
                let copy = become_copy(W3cObjs::Source, W3cObjs::Slot(0), myriad, W3cUntil::EndOfTurn);
                d.triggers.push(Trigger { when: cast(INSTANT_SORCERY), ability: up_to(vec![target], vec![copy]) });
            },
        ),
        "Dominion Infiltration" => s(
            &["Choose X target creatures your opponents control. For each of them, create a token that's a copy of that creature, except it has changeling. Those tokens gain haste. Exile those tokens at the beginning of the next end step."],
            |d, _| {
                let copies = W3cTokens {
                    rider: except(|c| c.changeling = true),
                    haste: W3cHaste::Gains,
                    then: W3cThen::ExileAtEnd,
                    ..W3cTokens::of(W3cObjs::Slots)
                };
                let mut a = Ability::new(vec![OPP_CREATURE; 20], vec![copies.effect()]); // a slot per possible target
                a.min_targets = Some(0);
                a.targets_exactly_x = true;
                d.spell = Some(a);
            },
        ),
        "The Notary Hobbits" => s(
            &[
                "When The Notary Hobbits enter, if they're not a token, create two tokens that are copies of them, except the tokens aren't legendary.",
                "{T}: Add {C} for each Halfling you control.",
            ],
            |d, _| {
                let copies = W3cTokens { n: W3cCount::N(2), rider: except(w3c_nonlegendary), ..of_source() };
                conditional(d, When::Enters, Condition::W3cC(W3cIf::NotAToken), vec![], vec![copies.effect()]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_per_subtype = Some("Halfling");
            },
        ),
        "Fin Fang Foom" => s(
            &["Whenever you cast an instant or sorcery spell that targets an artifact or land, copy that spell. You may choose new targets for the copy. Put two +1/+1 counters on Fin Fang Foom."],
            |d, _| {
                let which = W3cCast { targets_artifact_or_land: true, ..INSTANT_SORCERY };
                let effects = vec![copy_spell(W3cSpell::Extra, W3cTimes::N(1)), Effect::CountersSelf { n: 2 }];
                on(d, cast(which), vec![], effects);
            },
        ),
        "The Sixth Doctor" => s(
            &["Time Lord's Prerogative — Whenever you cast a historic spell, copy it, except the copy isn't legendary. This ability triggers only once each turn."],
            |d, _| {
                let copy = W3cCEffect::CopySpell { of: W3cSpell::Extra, n: W3cTimes::N(1), rider: except(w3c_nonlegendary), gains: None };
                let which = W3cCast { historic: true, ..W3cCast::of(W3cKind::Any) };
                on(d, cast(which), vec![], vec![Effect::OnlyOnceEachTurn, Effect::LaneW3cC(copy)]);
            },
        ),
        "Absorbing Man" => s(
            &["At the beginning of your first main phase, until your next turn, Absorbing Man becomes a copy of up to one target artifact, non-Aura enchantment, or land, except his name is Absorbing Man, he's a legendary 4/4 Human Villain creature in addition to his other types, and he has vigilance."],
            |d, _| {
                let target = Filter { players: false, creatures: false, planeswalkers: false, artifacts: true, enchantments: true, lands: true, w3cc: W3cOnly::NonAura, ..Filter::ANY };
                let copy = become_copy(W3cObjs::Source, W3cObjs::Slot(0), except(absorbing_man), W3cUntil::YourNextTurn);
                d.triggers.push(Trigger { when: When::FirstMainPhaseYourTurn, ability: up_to(vec![target], vec![copy]) });
            },
        ),
        "Callidus Assassin" => s(
            &["Polymorphine — You may have this creature enter tapped as a copy of any creature on the battlefield, except it has \"When this creature enters, destroy up to one other target creature with the same name as this creature.\""],
            |d, _| {
                let assassin = |c: &mut CardDef| {
                    let same = Filter { other: true, w3cc: W3cOnly::SameName, ..CREATURE };
                    c.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![same], vec![Effect::Destroy(0)]) });
                };
                d.gr_pc.w3c_c.enter = Some(W3cEnter { extra: W3cEnterExtra::Tapped, ..W3cEnter::creature(assassin) });
            },
        ),
        "Zygon Infiltrator" => s(
            &["Body-print — {2}{U}: Tap another target creature and put a stun counter on it. This creature becomes a copy of that creature for as long as that creature remains tapped. Activate only as a sorcery."],
            |d, _| {
                let copy = become_copy(W3cObjs::Source, W3cObjs::Slot(0), None, W3cUntil::CopiedUntaps);
                let other = Filter { other: true, ..CREATURE };
                let n = activated(d, "{2}{U}", false, vec![other], vec![Effect::TapAndStun(0), copy]);
                d.activated[n].sorcery = true;
            },
        ),
        "Colorstorm Stallion" => s(
            &[
                "Ward {1}, haste",
                "Opus — Whenever you cast an instant or sorcery spell, this creature gets +1/+1 until end of turn. If five or more mana was spent to cast that spell, create a token that's a copy of this creature.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{1}");
                haste(d);
                let pump = Effect::PumpSelf { power: 1, toughness: 1 };
                on(d, cast(INSTANT_SORCERY), vec![], vec![pump, Effect::LaneW3cC(W3cCEffect::OnlyIfSpent(5)), of_source().effect()]);
            },
        ),
        _ => None,
    }
}

// Cadric, Soul Kindler: [needs:other] "the legend rule doesn't apply to tokens you control".
// Brenard, Ginger Sculptor: [needs:other] a static for "each creature you control that's a Food or a Golem".
// Storm of Forms: [needs:counters] counting the kinds of counters among several permanents.
// Skull Storm: [needs:branch] each opponent who can't sacrifice loses half their life.
// Moritte of the Frost: [needs:copy] entering as a copy of an Aura asks what to enchant.
pub const W3_C_C_SCRIPTED: &[&str] = &[
    "Endless Evil",
    "Mirrorworks",
    "Cleaver Skaab",
    "Fractured Identity",
    "Tempt with Reflections",
    "Skitterbeam Battalion",
    "Devastating Onslaught",
    "Renewed Solidarity",
    "Loki, the Deceiver",
    "Astral Dragon",
    "Jurati, Cordial Queen",
    "Reg Barclay, Fidgety Fantasist",
    "Living Laser",
    "Littjara Mirrorlake",
    "Clone Legion",
    "Bloodforged Battle-Axe",
    "Mishra, Eminent One",
    "Hashaton, Scarab's Fist",
    "Redoubled Stormsinger",
    "Nightmare Shepherd",
    "Replicator",
    "Skyclave Relic",
    "Aggressive Biomancy",
    "Face Yourself",
    "Sphinx of False Conclusions",
    "Gray and Adira, Forever Joined",
    "Mirrorweave",
    "Nanogene Conversion",
    "Masterful Replication",
    "Shapesharer",
    "Shore Leave Planet",
    "Cephalid Facetaker",
    "Sunfrill Imitator",
    "Irma, Part-Time Mutant",
    "Identity Thief",
    "Deceptive Frostkite",
    "Malleable Impostor",
    "Synth Infiltrator",
    "Auton Soldier",
    "Copy Land",
    "Wall of Stolen Identity",
    "Ezri Dax, Newly Joined",
    "Arcane Bombardment",
    "Double Vision",
    "Thunderclap Drake",
    "Fury Storm",
    "Echo Storm",
    "Empyrial Storm",
    "Hatut Zeraze Strike Force",
    "Photon Blast Barrage",
    "Double Down",
    "Owlin Spiralmancer",
    "Sevinne, the Chronoclasm",
    "Nalfeshnee",
    "Zada, Hedron Grinder",
    "Mirrorwing Dragon",
    "Radiate",
    "Increasing Vengeance",
    "Kitsa, Otterball Elite",
    "Bygone Marvels",
    "Eye of the Storm",
    "Curse of Echoes",
    "Jackal, Genius Geneticist",
    "Lumaret's Favor",
    "Choreographed Sparks",
    "Hour of Eternity",
    "Theoretical Duplication",
    "Bramble Sovereign",
    "Multiversal Incursion",
    "Saheeli's Artistry",
    "Ember Island Production",
    "Flamerush Rider",
    "Mirror Universe Intrusion",
    "Waxen Shapethief",
    "Kimahri, Valiant Guardian",
    "Ancestral Communion",
    "Donal, Herald of Wings",
    "Bloodthirsty Adversary",
    "Sword of Wealth and Power",
    "Impostor Syndrome",
    "Phantom Steed",
    "Applied Geometry",
    "Shredder, Shadow Master",
    "Volrath, the Shapestealer",
    "Lazav, the Multifarious",
    "Estrid's Invocation",
    "Osgood, Operation Double",
    "Social Snub",
    "Shaun, Father of Synths",
    "Muddle, the Ever-Changing",
    "Dominion Infiltration",
    "The Notary Hobbits",
    "Fin Fang Foom",
    "The Sixth Doctor",
    "Absorbing Man",
    "Callidus Assassin",
    "Zygon Infiltrator",
    "Colorstorm Stallion",
];
