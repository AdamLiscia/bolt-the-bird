//! Cards push 4, core lane C2: copying abilities, "whenever you copy a spell" and more copy cards
//! (game/w4c_c2.rs and game/w3c_c.rs in bolt-core). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_c2.rs.

use super::*;
use bolt_core::card::W3cEnter;
use bolt_core::effect::{
    StaticCondition, W3cCEffect, W3cCount, W3cEnterExtra, W3cHaste, W3cIf, W3cObjs, W3cRider, W3cSpell,
    W3cThen, W3cTimes, W3cTokens, W3cUntil, W3cWhen, W3cWhich, W3cWho, W4cC2Effect, W4cC2Kind, W4cC2Legends,
    W4cC2Only, W4cC2Source, W4cC2Stack, W4cC2Times, W4cC2When,
};
use bolt_core::game::w3c_c::{w3c_also, w3c_nonlegendary};
use bolt_core::{LpPbEffect, Types};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
const ANOTHER_CREATURE_YOU_CONTROL: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};

const fn fx(e: W4cC2Effect) -> Effect {
    Effect::LaneW4cC2(e)
}

const fn on_stack(s: W4cC2Stack) -> Filter {
    Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        w4c_c2: W4cC2Only::Stack(s),
        ..Filter::ANY
    }
}

/// "Target activated or triggered ability you control" from such a source.
const fn your_ability(source: W4cC2Source) -> Filter {
    on_stack(W4cC2Stack {
        source,
        ..W4cC2Stack::YOUR_ABILITY
    })
}

/// "Copy target ability `n` times. You may choose new targets for the copies."
const fn copy_ability(n: W4cC2Times) -> Effect {
    fx(W4cC2Effect::CopyAbility { slot: 0, n })
}

const ONCE: W4cC2Times = W4cC2Times::N(1);

const fn except(f: fn(&mut CardDef)) -> Option<W3cRider> {
    Some(W3cRider(f))
}

/// The source becomes a copy of the target.
fn becomes(rider: fn(&mut CardDef), until: W3cUntil) -> Effect {
    Effect::LaneW3cC(W3cCEffect::Become {
        who: W3cObjs::Source,
        of: W3cObjs::Slot(0),
        rider: except(rider),
        until,
    })
}

fn haste(d: &mut CardDef) {
    d.keywords = d.keywords.with(Keywords::HASTE);
}

fn gogo_mime(d: &mut CardDef) {
    d.name = "Gogo, Mysterious Mime".to_string();
}

/// Aurora Shifter's abilities, which its copies have too.
fn aurora_shifter(d: &mut CardDef) {
    let when_you_do = d.triggers.len();
    let copy = becomes(aurora_shifter, W3cUntil::ForGood);
    on(d, When::Never, vec![ANOTHER_CREATURE_YOU_CONTROL], vec![copy]);
    let pay = fx(W4cC2Effect::MayPayEnergy(2));
    on(
        d,
        When::BeginCombatYourTurn,
        vec![],
        vec![pay, Effect::Reflexive(when_you_do)],
    );
    on(
        d,
        When::DealsCombatDamageToPlayer,
        vec![],
        vec![fx(W4cC2Effect::EnergyAmount)],
    );
}

/// "Except his name is Taskmaster, Mercenary Mimic and he's a legendary Human Mercenary Villain
/// creature": those types and no others.
fn taskmaster(d: &mut CardDef) {
    d.name = "Taskmaster, Mercenary Mimic".to_string();
    d.types = Types {
        creature: true,
        legendary: true,
        snow: d.types.snow,
        ..Types::default()
    };
    d.changeling = false;
    d.subtypes = ["Human", "Mercenary", "Villain"].map(String::from).to_vec();
}

fn crystalline_resonance(d: &mut CardDef) {
    let another = Filter {
        other: true,
        ..PERMANENT
    };
    let copy = becomes(crystalline_resonance, W3cUntil::YourNextTurn);
    may(d, When::W4cC2(W4cC2When::YouCycle), vec![another], vec![copy]);
}

fn mutant(d: &mut CardDef) {
    w3c_nonlegendary(d);
    w3c_also(d, &["Mutant"]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // --------------------------------------------------------------- copies of permanents
        "Romana II" => s(
            &["{1}, {T}: Create a tapped token that's a copy of target token that entered this turn.", "Doctor's companion"],
            |d, _| {
                let token = Filter { tokens_only: true, w4c_c2: W4cC2Only::EnteredThisTurn, ..PERMANENT };
                let copy = W3cTokens { tapped: true, ..W3cTokens::of(W3cObjs::Slot(0)) };
                activated(d, "{1}", true, vec![token], vec![copy.effect()]);
            },
        ),
        "Renegade Bull" => s(
            &[
                "Whenever you cast an instant or sorcery spell, this creature gets +X/+0 until end of turn, where X is that spell's mana value.",
                "Whenever this creature attacks, exile up to one target instant or sorcery card from your graveyard and copy it. You may cast the copy without paying its mana cost.",
            ],
            |d, _| {
                let pump = fx(W4cC2Effect::PumpSourceByThatSpell);
                on(d, When::W4cC2(W4cC2When::YouCastInstantOrSorcery), vec![], vec![pump]);
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                let exile = W3cCEffect::Exile { what: W3cObjs::Slot(0), stop: true };
                let cast = W3cCEffect::CastCopies { of: W3cObjs::Found, caster: false };
                let ability = up_to(vec![card], vec![Effect::LaneW3cC(exile), Effect::LaneW3cC(cast)]);
                d.triggers.push(Trigger { when: When::Attacks, ability });
            },
        ),
        "Brass Knuckles" => s(
            &[
                "When you cast this spell, copy it.",
                "Equipped creature has double strike as long as two or more Equipment are attached to it.",
                "Equip {1}",
            ],
            |d, _| {
                let copy = W3cCEffect::CopySpell { of: W3cSpell::This, n: W3cTimes::N(1), rider: None, gains: None };
                on(d, When::YouCastThis, vec![], vec![Effect::LaneW3cC(copy)]);
                attached(d, false, 0, 0, Keywords::DOUBLE_STRIKE);
                if let Some(double_strike) = d.statics.last_mut() {
                    double_strike.condition = Some(StaticCondition::W4cC2AttachedHasEquipment(2));
                }
                equip(d, "{1}");
            },
        ),
        "Dominion Saboteur" => s(
            &["You may have this creature enter as a copy of any artifact or creature on the battlefield, except it isn't legendary. If you do, it enters with additional counters on it equal to the same number and kinds of counters the copied permanent has on it."],
            |d, _| {
                d.gr_pc.w3c_c.enter = Some(W3cEnter {
                    creature: true,
                    artifact: true,
                    land: false,
                    enchantment: false,
                    any: false,
                    yours: None,
                    min_power: None,
                    died_this_turn: false,
                    rider: W3cRider(w3c_nonlegendary),
                    extra: W3cEnterExtra::None,
                });
                d.gr_pc.w4c_c2.enters_with_copied_counters = true;
            },
        ),
        "Life of the Party" => s(
            &[
                "Whenever this creature attacks, it gets +X/+0 until end of turn, where X is the number of creatures you control.",
                "When this creature enters, if it's not a token, each opponent creates a token that's a copy of it. The tokens are goaded for the rest of the game.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![fx(W4cC2Effect::PumpSourcePerCreature)]);
                let copies = W3cTokens { who: W3cWho::These(Who::EachOpponent), ..W3cTokens::of(W3cObjs::Source) };
                let effects = vec![copies.effect(), fx(W4cC2Effect::GoadCreatedForever)];
                on_if(d, Condition::W3cC(W3cIf::NotAToken), vec![], effects);
            },
        ),
        "Gogo, Mysterious Mime" => s(
            &["At the beginning of combat on your turn, you may have Gogo become a copy of another target creature you control until end of turn, except its name is Gogo, Mysterious Mime. If you do, Gogo and that creature each get +2/+0 and gain haste until end of turn and attack this turn if able."],
            |d, _| {
                let pump = W3cCEffect::PumpBoth { slot: 0, power: 2, keywords: Keywords::HASTE };
                let effects = vec![
                    becomes(gogo_mime, W3cUntil::EndOfTurn),
                    fx(W4cC2Effect::BothAttackIfAble(0)),
                    Effect::LaneW3cC(pump),
                ];
                may(d, When::BeginCombatYourTurn, vec![ANOTHER_CREATURE_YOU_CONTROL], effects);
            },
        ),
        "Aurora Shifter" => s(
            &[
                "Whenever this creature deals combat damage to a player, you get that many {E}.",
                "At the beginning of combat on your turn, you may pay {E}{E}. When you do, this creature becomes a copy of another target creature you control, except it has this ability and \"Whenever this creature deals combat damage to a player, you get that many {E}.\"",
            ],
            |d, _| aurora_shifter(d),
        ),
        "Gruff Triplets" => s(
            &[
                "When this creature enters, if it isn't a token, create two tokens that are copies of it.",
                "When this creature dies, put a number of +1/+1 counters equal to its power on each creature you control named Gruff Triplets.",
            ],
            |d, _| {
                let copies = W3cTokens { n: W3cCount::N(2), ..W3cTokens::of(W3cObjs::Source) };
                on_if(d, Condition::W3cC(W3cIf::NotAToken), vec![], vec![copies.effect()]);
                let counters = W4cC2Effect::CountersEqualPowerOnNamed("Gruff Triplets");
                on(d, When::Dies, vec![], vec![fx(counters)]);
            },
        ),
        "Taskmaster, Mercenary Mimic" => s(
            &["Photographic Reflexes — At the beginning of your first main phase, until your next turn, Taskmaster becomes a copy of up to one target creature on the battlefield or creature card in a graveyard, except his name is Taskmaster, Mercenary Mimic and he's a legendary Human Mercenary Villain creature."],
            |d, _| {
                let creature = Filter { creatures: true, lpa_or_battlefield_creature: true, ..graveyard_cards(true, Controller::Any) };
                let copy = becomes(taskmaster, W3cUntil::YourNextTurn);
                let ability = up_to(vec![creature], vec![copy]);
                d.triggers.push(Trigger { when: When::FirstMainPhaseYourTurn, ability });
            },
        ),
        "Crystalline Resonance" => s(
            &["Whenever you cycle a card, you may have this enchantment become a copy of another target permanent until your next turn, except it has this ability."],
            |d, _| crystalline_resonance(d),
        ),
        "The Cloning of Shredder" => s(
            &[
                "I — Exile target creature card from your graveyard. Create a token that's a copy of it, except it isn't legendary and is a Mutant in addition to its other types.",
                "II, III — Create a token that's a copy of a card exiled with this Saga, except it isn't legendary and is a Mutant in addition to its other types.",
            ],
            |d, _| {
                let copy = W3cTokens { rider: except(mutant), ..W3cTokens::of(W3cObjs::Slot(0)) };
                let first = vec![fx(W4cC2Effect::ExileWithSource(0)), copy.effect()];
                chapter(d, 1, Ability::new(vec![graveyard_cards(true, Controller::You)], first));
                for n in [2, 3] {
                    let again = vec![fx(W4cC2Effect::CopyExiledWithSource(except(mutant)))];
                    chapter(d, n, Ability::new(vec![], again));
                }
            },
        ),
        // ---------------------------------------------------------------------- copies of spells
        "Mica, Reader of Ruins" => s(
            &[
                "Ward—Pay 3 life.",
                "Whenever you cast an instant or sorcery spell, you may sacrifice an artifact. If you do, copy that spell and you may choose new targets for the copy.",
            ],
            |d, _| {
                d.ward_life = Some(3);
                let effects = vec![fx(W4cC2Effect::MaySacrificeArtifact), fx(W4cC2Effect::CopyThatSpell { gains: None })];
                on(d, When::W4cC2(W4cC2When::YouCastInstantOrSorcery), vec![], effects);
            },
        ),
        "Tempt with Mayhem" => s(
            &["Tempting offer — Choose target instant or sorcery spell. Each opponent may copy that spell and may choose new targets for the copy they control. You copy that spell once plus an additional time for each opponent who copied the spell this way. You may choose new targets for the copies you control."],
            |d, _| {
                let target = on_stack(W4cC2Stack {
                    kind: W4cC2Kind::InstantOrSorcerySpell,
                    yours: false,
                    source: W4cC2Source::Any,
                    one_target: false,
                });
                spell(d, vec![target], vec![fx(W4cC2Effect::TemptCopy(0))]);
            },
        ),
        "Kalamax, the Stormsire" => s(
            &[
                "Whenever you cast your first instant spell each turn, if Kalamax is tapped, copy that spell. You may choose new targets for the copy.",
                "Whenever you copy an instant spell, put a +1/+1 counter on Kalamax.",
            ],
            |d, _| {
                let copy = fx(W4cC2Effect::CopyThatSpell { gains: None });
                let first = When::W4cC2(W4cC2When::YouCastFirstInstant);
                conditional(d, first, Condition::W4cC2SourceWasTapped, vec![], vec![copy]);
                let copied = When::W4cC2(W4cC2When::YouCopySpell { instant: true });
                on(d, copied, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Parnesse, the Subtle Brush" => s(
            &[
                "Whenever you or a permanent you control becomes the target of a spell or ability an opponent controls, counter that spell or ability unless that player pays 4 life.",
                "Whenever you copy a spell, up to one target opponent may also copy that spell. They may choose new targets for that copy.",
            ],
            |d, _| {
                d.gr_pc.w4c_c2.targeting_yours_costs_life = 4;
                let opponent = Filter { controller: Controller::Opponent, ..Filter::PLAYER };
                let ability = up_to(vec![opponent], vec![fx(W4cC2Effect::PlayerMayCopy(0))]);
                d.triggers.push(Trigger { when: When::W4cC2(W4cC2When::YouCopySpell { instant: false }), ability });
            },
        ),
        // ------------------------------------------------------------------- copies of abilities
        "Radiant Performer" => s(
            &["When this creature enters, if you cast it from your hand, choose target spell or ability that targets only a single permanent or player. Copy that spell or ability for each other permanent or player the spell or ability could target. Each copy targets a different one of those permanents and players."],
            |d, _| {
                let target = on_stack(W4cC2Stack {
                    kind: W4cC2Kind::SpellOrAbility,
                    yours: false,
                    source: W4cC2Source::Any,
                    one_target: true,
                });
                on_if(d, Condition::CastFromHand, vec![target], vec![fx(W4cC2Effect::CopyForEachOther(0))]);
            },
        ),
        "The Peregrine Dynamo" => s(
            &["{1}, {T}: Copy target activated or triggered ability you control from another legendary source that's not a commander. You may choose new targets for the copy."],
            |d, _| {
                let target = your_ability(W4cC2Source::OtherLegendaryNotCommander);
                activated(d, "{1}", true, vec![target], vec![copy_ability(ONCE)]);
            },
        ),
        "Tawnos, Urza's Apprentice" => s(
            &["{U}{R}, {T}: Copy target activated or triggered ability you control from an artifact source. You may choose new targets for the copy."],
            |d, _| {
                activated(d, "{U}{R}", true, vec![your_ability(W4cC2Source::Artifact)], vec![copy_ability(ONCE)]);
            },
        ),
        "Echo, Perceptive Prodigy" => s(
            &["{1}, {T}: Copy target activated or triggered ability you control from a creature source. You may choose new targets for the copy."],
            |d, _| {
                activated(d, "{1}", true, vec![your_ability(W4cC2Source::Creature)], vec![copy_ability(ONCE)]);
            },
        ),
        "Gogo, Master of Mimicry" => s(
            &["{X}{X}, {T}: Copy target activated or triggered ability you control X times. You may choose new targets for the copies. This ability can't be copied and X can't be 0."],
            |d, _| {
                activated(d, "{X}{X}", true, vec![your_ability(W4cC2Source::Any)], vec![copy_ability(W4cC2Times::X)]);
            },
        ),
        "Scientist Supreme of A.I.M." => s(
            &["Pay 2 life: Copy target activated or triggered ability you control from an artifact source. You may choose new targets for the copy. Activate only during your turn and only once each turn."],
            |d, _| {
                let n = activated(d, "", false, vec![your_ability(W4cC2Source::Artifact)], vec![copy_ability(ONCE)]);
                d.activated[n].life = 2;
                d.activated[n].once_each_turn = true;
                d.activated[n].lpa_only_if = Some(Condition::YourTurn);
            },
        ),
        "Mister Fantastic" => s(
            &[
                "At the beginning of combat on your turn, if you've cast a noncreature spell this turn, draw a card.",
                "{R}{G}{W}{U}, {T}: Copy target triggered ability you control twice. You may choose new targets for the copies.",
            ],
            |d, _| {
                let cast = Condition::W3cC(W3cIf::CastNoncreatureThisTurn);
                conditional(d, When::BeginCombatYourTurn, cast, vec![], vec![draw(1)]);
                let triggered = on_stack(W4cC2Stack { kind: W4cC2Kind::TriggeredAbility, ..W4cC2Stack::YOUR_ABILITY });
                activated(d, "{R}{G}{W}{U}", true, vec![triggered], vec![copy_ability(W4cC2Times::N(2))]);
            },
        ),
        "Ashnod the Uncaring" => s(
            &["Whenever you activate an ability of an artifact or creature that isn't a mana ability, if one or more permanents were sacrificed to activate it, you may copy that ability. You may choose new targets for the copy."],
            |d, _| {
                let sacrificed = When::W4cC2(W4cC2When::YouActivateBySacrificing);
                may(d, sacrificed, vec![], vec![fx(W4cC2Effect::CopyThatAbility)]);
            },
        ),
        "Verrak, Warped Sengir" => s(
            &["Whenever you activate an ability that isn't a mana ability, if life was paid to activate it, you may pay that much life again. If you do, copy that ability. You may choose new targets for the copy."],
            |d, _| {
                let effects = vec![fx(W4cC2Effect::MayPayLifeAgain), fx(W4cC2Effect::CopyThatAbility)];
                on(d, When::W4cC2(W4cC2When::YouActivateByPayingLife), vec![], effects);
            },
        ),
        // -------------------------------------------------------------------- no legend rule
        "Cadric, Soul Kindler" => s(
            &[
                "The \"legend rule\" doesn't apply to tokens you control.",
                "Whenever another nontoken legendary permanent you control enters, you may pay {1}. If you do, create a token that's a copy of it. That token gains haste. Sacrifice it at the beginning of the next end step.",
            ],
            |d, _| {
                d.gr_pc.w4c_c2.no_legend_rule = Some(W4cC2Legends::Tokens);
                let which = W3cWhich { creature: false, legendary: true, ..W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE };
                let copy = W3cTokens {
                    haste: W3cHaste::Gains,
                    then: W3cThen::SacrificeAtEnd,
                    ..W3cTokens::of(W3cObjs::Extra)
                };
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                on(d, When::W3cC(W3cWhen::Enters(which)), vec![], vec![pay, copy.effect()]);
            },
        ),
        "Spider-Verse" => s(
            &[
                "The \"legend rule\" doesn't apply to Spiders you control.",
                "Whenever you cast a spell from anywhere other than your hand, you may copy it. If you do, you may choose new targets for the copy. If the copy is a permanent spell, it gains haste. Do this only once each turn.",
            ],
            |d, _| {
                d.gr_pc.w4c_c2.no_legend_rule = Some(W4cC2Legends::Subtype("Spider"));
                let effects = vec![
                    Effect::StopIfDoneThisTurn,
                    Effect::LaneLpPb(LpPbEffect::YouMay),
                    Effect::MarkDoneThisTurn,
                    fx(W4cC2Effect::CopyThatSpell { gains: except(haste) }),
                ];
                on(d, When::W4cC2(W4cC2When::YouCastNotFromHand), vec![], effects);
            },
        ),
        // Firebender Ascension: [needs:token=2/2 red Soldier with firebending 1][needs:keyword-trigger] the
        // token, firebending mana that lasts until end of combat (lane Q), and a trigger on a creature's
        // attacking causing one of its own triggered abilities to trigger; W4cC2Effect::CopyThatAbility
        // then copies it.
        _ => None,
    }
}

/// Every card scripted here.
pub const W4_C_C2_SCRIPTED: &[&str] = &[
    "Romana II",
    "Renegade Bull",
    "Brass Knuckles",
    "Dominion Saboteur",
    "Life of the Party",
    "Gogo, Mysterious Mime",
    "Aurora Shifter",
    "Gruff Triplets",
    "Taskmaster, Mercenary Mimic",
    "Crystalline Resonance",
    "The Cloning of Shredder",
    "Mica, Reader of Ruins",
    "Tempt with Mayhem",
    "Kalamax, the Stormsire",
    "Parnesse, the Subtle Brush",
    "Radiant Performer",
    "The Peregrine Dynamo",
    "Tawnos, Urza's Apprentice",
    "Echo, Perceptive Prodigy",
    "Gogo, Master of Mimicry",
    "Scientist Supreme of A.I.M.",
    "Mister Fantastic",
    "Ashnod the Uncaring",
    "Verrak, Warped Sengir",
    "Cadric, Soul Kindler",
    "Spider-Verse",
];
