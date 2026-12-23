//! Cards push 3, core lane C: copy effects with exceptions (game/w3c_c.rs in bolt-core).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_c.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::card::W3cEnter;
use bolt_core::effect::{
    W3cAttack, W3cCEffect, W3cCount, W3cEnterExtra, W3cHaste, W3cIf, W3cObjs, W3cRider, W3cSpell, W3cThen,
    W3cTimes, W3cTokens, W3cUntil, W3cWhen, W3cWhich, W3cWho,
};
use bolt_core::game::w3c_c::{
    w3c_also, w3c_nonlegendary, w3c_only_color, w3c_only_creature_type, w3c_set_pt,
};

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
    Effect::LaneW3cC(W3cCEffect::CopySpell { of, n })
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
        "Improvised Arsenal" => s(
            &["Equipped creature gets +1/+0 for each artifact you control.", "{4}{R}: Create a token that's a copy of this Equipment.", "Equip {R}"],
            |d, _| {
                attached(d, false, 1, 0, Keywords::NONE);
                d.statics.last_mut().expect("static").scale = Some(Scale::PerArtifactYouControl);
                activated(d, "{4}{R}", false, vec![], vec![of_source().effect()]);
                equip(d, "{R}");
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
                    Effect::LaneW3cC(W3cCEffect::CastCopies(W3cObjs::Linked)),
                ];
                on(d, When::W3cC(W3cWhen::YouCastFirstInstantOrSorcery), vec![], effects);
            },
        ),
        "Double Vision" => s(
            &["Whenever you cast your first instant or sorcery spell each turn, copy that spell. You may choose new targets for the copy."],
            |d, _| {
                let copy = copy_spell(W3cSpell::Extra, W3cTimes::N(1));
                on(d, When::W3cC(W3cWhen::YouCastFirstInstantOrSorcery), vec![], vec![copy]);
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
    "Improvised Arsenal",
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
];
