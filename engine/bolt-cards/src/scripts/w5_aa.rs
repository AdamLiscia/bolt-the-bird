//! Cards push 5, lane AA: the next most-used Commander cards (pool round 5), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_aa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::game::w3c_g::{Fx, W3cGEffect as G, W3cGPlus};
use bolt_core::{LpPaEffect, LpPbEffect, W3cFEffect};

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn grant(slot: u8, keywords: Keywords) -> Effect {
    Effect::Grant { slot, keywords }
}

/// "Enchant creature" and the Aura's static (as w5_y's).
fn aura_creature(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, power, toughness, keywords);
}

/// A static on `scope`: +`power`/+`toughness` and `keywords`.
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, scope, false, keywords);
    let s = d.statics.last_mut().expect("the static");
    s.power = power;
    s.toughness = toughness;
}

/// A branch's effects, kept for the life of the card pool (as w3_c_b's).
fn fx(v: Vec<Effect>) -> &'static [Effect] {
    v.leak()
}

/// "If <cond>, <then>; otherwise <otherwise>", checked as it resolves (as w3_c_b's `when`).
fn when(c: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(c)),
        then: fx(then),
        otherwise: fx(otherwise),
    })
}

/// "Plot {cost}" (as w3_c_a's).
fn plot(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![]);
    d.activated[n].plot = true;
    d.activated[n].sorcery = true;
}

/// "Target opponent or planeswalker": two modes, as Scuttling Doom Engine's (w3_d3).
fn opponent_or_walker(effects: Vec<Effect>) -> Vec<Ability> {
    let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
    let walker = Filter {
        players: false,
        creatures: false,
        ..Filter::ANY
    };
    vec![
        Ability::new(vec![opponent], effects.clone()),
        Ability::new(vec![walker], effects),
    ]
}

/// A d`sides` roll table (as w5_w's).
fn table(sides: u32, rows: Vec<(u32, Vec<Effect>)>) -> Effect {
    let rows: Vec<(u32, Fx)> = rows
        .into_iter()
        .map(|(n, v)| (n, &*Box::leak(v.into_boxed_slice())))
        .collect();
    Effect::LaneW3cG(G::RollTable {
        sides,
        plus: W3cGPlus::Nothing,
        rows: Box::leak(rows.into_boxed_slice()),
    })
}

const LIFE_YOU: N = N::LifeTotal(W::You);
const LIFE_ABOUT: N = N::LifeTotal(W::About);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- batch 1 ----
        // As Ephemeral Shields (w3_l7) without convoke.
        "Withstand Death" => s(&["Target creature gains indestructible until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![grant(0, Keywords::INDESTRUCTIBLE)]);
        }),
        // Spawn as Skittering Invasion's (w3_l15).
        "Kozilek's Predator" => s(
            &["When this creature enters, create two 0/1 colorless Eldrazi Spawn creature tokens. They have \"Sacrifice this token: Add {C}.\""],
            |d, t| {
                let spawn = Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 2 };
                on(d, When::Enters, vec![], vec![spawn]);
            },
        ),
        // "This creature or another Ally" as Seascape Aerialist (nl_na); the counters as Avenger of Zendikar's.
        "Kazuul Warlord" => s(
            &["Whenever this creature or another Ally you control enters, you may put a +1/+1 counter on each Ally creature you control."],
            |d, _| may(d, When::SubtypeYouControlEnters("Ally"), vec![], vec![Effect::CountersOnYourSubtype("Ally")]),
        ),
        "Spidersilk Armor" => s(&["Creatures you control get +0/+1 and have reach."], |d, _| {
            anthem(d, Scope::YourCreatures, 0, 1, Keywords::REACH);
        }),
        // As Frantic Confrontation (w5_n).
        "Lunar Frenzy" => s(
            &["Target creature you control gets +X/+0 and gains first strike and trample until end of turn."],
            |d, _| {
                let pump = run(N::X, Do::Pump { on: On::Slot(0), power: 1, toughness: 0 });
                spell(d, vec![YOUR_CREATURE], vec![pump, grant(0, Keywords::FIRST_STRIKE.with(Keywords::TRAMPLE))]);
            },
        ),
        // As Darigaaz's Caldera (pg_d2).
        "Treva's Ruins" => s(
            &[
                "When this land enters, sacrifice it unless you return a non-Lair land you control to its owner's hand.",
                "{T}: Add {G}, {W}, or {U}.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ReturnNonSubtypeLandOrSacrificeSelf("Lair")]);
                d.mana = Some(ManaSource::of(&[Color::Green, Color::White, Color::Blue]));
            },
        ),
        "Asha's Favor" => s(
            &["Enchant creature", "Enchanted creature has flying, first strike, and vigilance."],
            |d, _| {
                let k = Keywords::FLYING.with(Keywords::FIRST_STRIKE).with(Keywords::VIGILANCE);
                aura_creature(d, 0, 0, k);
            },
        ),
        "Fear" => s(&["Enchant creature", "Enchanted creature has fear."], |d, _| {
            aura_creature(d, 0, 0, Keywords::FEAR);
        }),
        // As Angelic Gift (week_wa).
        "Grisly Transformation" => s(
            &["Enchant creature", "When this Aura enters, draw a card.", "Enchanted creature has intimidate."],
            |d, _| {
                aura_creature(d, 0, 0, Keywords::INTIMIDATE);
                on(d, When::Enters, vec![], vec![draw(1)]);
            },
        ),
        // As Treachery / Corrupted Conscience (pg_lp_q).
        "Mind Control" => s(&["Enchant creature", "You control enchanted creature."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            d.controls_enchanted = true;
        }),
        // As Elvish Mystic (pg_b).
        "Leaf Gilder" => s(&["{T}: Add {G}."], |d, _| d.mana = Some(ManaSource::of(&[Color::Green]))),
        // ---- batch 2 ----
        // As Drix Fatemaker's static (w3_s11).
        "Crowned Ceratok" => s(&["Each creature you control with a +1/+1 counter on it has trample."], |d, _| {
            static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
        }),
        // Two slots with the same filter can't take the same creature (CR 115.3).
        "Dual Shot" => s(&["Dual Shot deals 1 damage to each of up to two target creatures."], |d, _| {
            let effects = vec![damage(1, Recipient::Target(0)), damage(1, Recipient::Target(1))];
            d.spell = Some(up_to(vec![CREATURE, CREATURE], effects));
        }),
        // Battalion as Frontline Medic's (w3_c_f).
        "Falcon, Joaquin Torres" => s(
            &["Battalion — Whenever Falcon and at least two other creatures attack, put a +1/+1 counter on him and scry 1."],
            |d, _| on(d, When::W3cFBattalion, vec![], vec![Effect::CountersSelf { n: 1 }, Effect::Scry { n: 1 }]),
        ),
        "Urban Daggertooth" => s(
            &["Enrage — Whenever this creature is dealt damage, proliferate."],
            |d, _| on(d, When::DealtDamage, vec![], vec![Effect::Proliferate]),
        ),
        // As Diregraf Colossus's enters-with counters (w3_c_a).
        "Golgari Raiders" => s(
            &["Undergrowth — This creature enters with a +1/+1 counter on it for each creature card in your graveyard."],
            |d, _| d.subsystems.w3c_a.enters_counters = Some(N::Cards(W::You, What::CREATURE)),
        ),
        "Lionheart Glimmer" => s(
            &["Ward {2}", "Whenever you attack, creatures you control get +1/+1 until end of turn."],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                on(d, When::YouAttack, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
            },
        ),
        // As Dirgur Island Dragon's omen (scripts.rs).
        "Plunge into Winter" => s(&["Tap up to one target creature. Scry 1, then draw a card."], |d, _| {
            d.spell = Some(up_to(vec![CREATURE], vec![Effect::Tap(0), Effect::Scry { n: 1 }, draw(1)]));
        }),
        // The Pest as Beledros Witherbloom's (blc_b); the graveyard mode as Unite the Coalition's (w3_d3).
        "Callous Bloodmage" => s(
            &[
                "When this creature enters, choose one —",
                "• Create a 1/1 black and green Pest creature token with \"When this token dies, you gain 1 life.\"",
                "• You draw a card and you lose 1 life.",
                "• Exile target player's graveyard.",
            ],
            |d, t| {
                let pest = Effect::CreateToken { who: Who::You, def: t.pest, n: 1 };
                let lose = Effect::LoseLife { who: Who::You, n: 1 };
                let exile = Effect::ExileGraveyard { who: Who::TargetPlayer(0) };
                let modes = vec![
                    Ability::new(vec![], vec![pest]),
                    Ability::new(vec![], vec![draw(1), lose]),
                    Ability::new(vec![Filter::PLAYER], vec![exile]),
                ];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        // As Gnawing Vermin's (w5_s).
        "Desperate Bloodseeker" => s(&["When this creature enters, target player mills two cards."], |d, _| {
            on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }]);
        }),
        // Foretell as w3_d3's.
        "Dwarven Reinforcements" => s(
            &["Create two 2/1 red Dwarf Berserker creature tokens.", "Foretell {1}{R}"],
            |d, t| {
                let def = t.grown("dwarf_berserker_2_1_red");
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 2 }]);
                d.mana_ext.foretell = ManaCost::parse("{1}{R}");
                let n = activated(d, "{2}", false, vec![], vec![]);
                d.activated[n].foretell = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        // ---- batch 3 ----
        // The exile-then-check as Misfortune Teller's (w3_c_b); t.spirit_wb is Kaya's Guile's white and black flier.
        "Ethereal Absolution" => s(
            &[
                "Creatures you control get +1/+1.",
                "Creatures your opponents control get -1/-1.",
                "{2}{W}{B}: Exile target card from an opponent's graveyard. If it was a creature card, you create a 1/1 white and black Spirit creature token with flying.",
            ],
            |d, t| {
                anthem(d, Scope::YourCreatures, 1, 1, Keywords::NONE);
                anthem(d, Scope::OpponentsCreatures, -1, -1, Keywords::NONE);
                let spirit = Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 1 };
                let card = graveyard_cards(false, Controller::Opponent);
                let effects = vec![Effect::Exile(0), when(W3cBCond::SlotIsCreature(0), vec![spirit], vec![])];
                activated(d, "{2}{W}{B}", false, vec![card], effects);
            },
        ),
        // "if you have no cards in hand" is checked as it resolves (the spell is on the stack).
        "Plan the Heist" => s(
            &["Surveil 3 if you have no cards in hand. Then draw three cards.", "Plot {3}{U}"],
            |d, _| {
                let surveil = when(W3cBCond::Holds(Condition::HandSizeExactly(0)), vec![Effect::Surveil { n: 3 }], vec![]);
                spell(d, vec![], vec![surveil, draw(3)]);
                plot(d, "{3}{U}");
            },
        ),
        // The pump as Eagle of the Great Shelf's (w3_c_a), counted as it resolves.
        "Slumbering Keepguard" => s(
            &[
                "Whenever an enchantment you control enters, scry 1.",
                "{2}{W}: This creature gets +1/+1 until end of turn for each enchantment you control.",
            ],
            |d, _| {
                on(d, When::EnchantmentYouControlEnters, vec![], vec![Effect::Scry { n: 1 }]);
                let n = N::Permanents(W::You, What::ENCHANTMENT);
                activated(d, "{2}{W}", false, vec![], vec![run(n, Do::Pump { on: On::Source, power: 1, toughness: 1 })]);
            },
        ),
        // Morph as Master of Pearls' (w3_d6). "That player" is the player it hit (W3cAWho::About).
        "Ebonblade Reaper" => s(
            &[
                "Whenever this creature attacks, you lose half your life, rounded up.",
                "Whenever this creature deals combat damage to a player, that player loses half their life, rounded up.",
                "Morph {3}{B}{B}",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![run(N::HalfUp(&LIFE_YOU), Do::LoseLife(W::You))]);
                let them = run(N::HalfUp(&LIFE_ABOUT), Do::LoseLife(W::About));
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![them]);
                d.morph = ManaCost::parse("{3}{B}{B}");
            },
        ),
        "Irencrag Pyromancer" => s(
            &["Whenever you draw your second card each turn, this creature deals 3 damage to any target."],
            |d, _| on(d, When::YouDrawSecond, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]),
        ),
        // The artifact card as Sanctum Gargoyle's (pre_sa).
        "Glissa, the Traitor" => s(
            &["Whenever a creature an opponent controls dies, you may return target artifact card from your graveyard to your hand."],
            |d, _| {
                let artifact_card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::OpponentCreatureDies, vec![artifact_card], vec![Effect::Bounce(0)]);
            },
        ),
        // The look as Incubation's (w2_l6).
        "Memorial to Unity" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G}.",
                "{2}{G}, {T}, Sacrifice this land: Look at the top five cards of your library. You may reveal a creature card from among them and put it into your hand. Then put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let creature = Pick::CreatureManaValueAtMost(u32::MAX);
                let look = Effect::LookAtTop { n: 5, pick: creature, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                let n = activated(d, "{2}{G}", true, vec![], vec![look]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Seismic Rupture's damage (scripts.rs).
        "Bloodfire Dwarf" => s(
            &["{R}, Sacrifice this creature: It deals 1 damage to each creature without flying."],
            |d, _| {
                let n = activated(d, "{R}", false, vec![], vec![damage(1, Recipient::EachCreature { without_flying: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Earthquake (pre_qa). No card has horsemanship in the engine.
        "Rolling Earthquake" => s(
            &["Rolling Earthquake deals X damage to each creature without horsemanship and each player."],
            |d, _| {
                let creatures = Effect::DamageX { to: Recipient::EachCreature { without_flying: false } };
                spell(d, vec![], vec![creatures, Effect::DamageX { to: Recipient::EachPlayer }]);
            },
        ),
        // As Boltwave (scripts.rs).
        "Sizzle" => s(&["Sizzle deals 3 damage to each opponent."], |d, _| {
            spell(d, vec![], vec![damage(3, Recipient::EachOpponent)])
        }),
        "Seal of Fire" => s(&["Sacrifice this enchantment: It deals 2 damage to any target."], |d, _| {
            let n = activated(d, "", false, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
            d.activated[n].sacrifice_self = true;
        }),
        // As Whirlpool Rider (pg_grow_r10_pa), also on death.
        "Whirlpool Drake" => s(
            &[
                "When this creature enters, shuffle the cards from your hand into your library, then draw that many cards.",
                "When this creature dies, shuffle the cards from your hand into your library, then draw that many cards.",
            ],
            |d, _| {
                let e = Effect::LaneLpPa(LpPaEffect::HandAwayDrawThatMany { shuffle: true, each: false });
                on(d, When::Enters, vec![], vec![e]);
                on(d, When::Dies, vec![], vec![e]);
            },
        ),
        "Sun-Crowned Hunters" => s(
            &["Enrage — Whenever this creature is dealt damage, it deals 3 damage to target opponent or planeswalker."],
            |d, _| on_modal(d, When::DealtDamage, None, opponent_or_walker(vec![damage(3, Recipient::Target(0))])),
        ),
        "Ulvenwald Bear" => s(
            &["Morbid — When this creature enters, if a creature died this turn, put two +1/+1 counters on target creature."],
            |d, _| conditional(d, When::Enters, Condition::CreatureDiedThisTurn, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]),
        ),
        // As Electrolyze (pg_b) without the draw.
        "Chandra's Pyrohelix" => s(
            &["Chandra's Pyrohelix deals 2 damage divided as you choose among one or two targets."],
            |d, _| {
                let mut a = Ability::new(vec![Filter::ANY, Filter::ANY], vec![Effect::DividedDamage]);
                a.min_targets = Some(1);
                a.divide = 2;
                d.spell = Some(a);
            },
        ),
        // Prototype as pg_d1's.
        "Combat Thresher" => s(
            &["Prototype {2}{W} — 1/1", "When this creature enters, draw a card."],
            |d, _| {
                let cost = ManaCost::parse("{2}{W}").expect("cost");
                d.mana_ext.prototype = Some((cost, 1, 1, [true, false, false, false, false]));
                on(d, When::Enters, vec![], vec![draw(1)]);
            },
        ),
        // ---- batch 4 ----
        // As Duskwatch Recruiter // Krallenhorde Howler's transforms (pg_d2); {G}{G} as Fyndhorn Elder's.
        "Scorned Villager // Moonscarred Werewolf" => s(
            &[
                "{T}: Add {G}.",
                "At the beginning of each upkeep, if no spells were cast last turn, transform this creature.",
                "Back: {T}: Add {G}{G}.",
                "Back: At the beginning of each upkeep, if a player cast two or more spells last turn, transform this creature.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let each_upkeep = When::Upkeep { your_turn_only: false };
                conditional(d, each_upkeep, Condition::NoSpellsCastLastTurn, vec![], vec![Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Moonscarred Werewolf");
                b.mana = Some(ManaSource::of(&[Color::Green]));
                b.mana_amount = 2;
                conditional(b, each_upkeep, Condition::PlayerCastTwoOrMoreSpellsLastTurn, vec![], vec![Effect::TransformSelf]);
            },
        ),
        // Investigate as Gleaming Geardrake's (w5_n).
        "Persuasive Interrogators" => s(
            &[
                "When this creature enters, investigate.",
                "Whenever you sacrifice a Clue, target opponent gets two poison counters.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let poison = Effect::PoisonCounters { who: Who::TargetPlayer(0), n: 2 };
                on(d, When::YouSacrificeSubtype("Clue"), vec![opponent], vec![poison]);
            },
        ),
        // The two slots can't overlap: yours and not yours.
        "Epic Confrontation" => s(
            &["Target creature you control gets +1/+2 until end of turn. It fights target creature you don't control."],
            |d, _| {
                let pump = Effect::Pump { slot: 0, power: 1, toughness: 2 };
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![pump, Effect::FightBetween { a: 0, b: 1 }]);
            },
        ),
        "Izzet Cluestone" => s(&["{T}: Add {U} or {R}.", "{U}{R}, {T}, Sacrifice this artifact: Draw a card."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]));
            let n = activated(d, "{U}{R}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        // As Sigarda, Host of Herons (pg_b).
        "Tajuru Preserver" => s(
            &["Spells and abilities your opponents control can't cause you to sacrifice permanents."],
            |d, _| d.opponents_cant_make_you_sacrifice = true,
        ),
        // As Arrest (w5_s).
        "Lawmage's Binding" => s(
            &["Enchant creature", "Enchanted creature can't attack or block, and its activated abilities can't be activated."],
            |d, _| {
                aura_creature(d, 0, 0, Keywords::NONE);
                d.zones.enchanted_cant_attack_or_block = true;
                d.enchanted_stops_activations = true;
            },
        ),
        // The search as Merrow Harbinger's (w5_w; "reveal" isn't modelled).
        "Forerunner of the Heralds" => s(
            &[
                "When this creature enters, you may search your library for a Merfolk card, reveal it, then shuffle and put that card on top.",
                "Whenever another Merfolk you control enters, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Merfolk"), SearchTo::Top)]);
                on(d, When::AnotherYouControlEntersWithSubtype("Merfolk"), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // The reduction as Rowdy Research's (blc_b).
        "Witchstalker Frenzy" => s(
            &[
                "This spell costs {1} less to cast for each creature that attacked this turn.",
                "Witchstalker Frenzy deals 5 damage to target creature.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerCreatureAttackedThisTurn);
                spell(d, vec![CREATURE], vec![damage(5, Recipient::Target(0))]);
            },
        ),
        // Protection as Chameleon Colossus's (w3_c_a); exalted as Agents of S.H.I.E.L.D.'s (w3_s2).
        "Knight of Glory" => s(&["Protection from black", "Exalted"], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            d.statics.last_mut().expect("just added").protection = [false, false, true, false, false];
            on(d, When::YouAttack, vec![], vec![Effect::Exalted]);
        }),
        "Spined Megalodon" => s(&["Whenever this creature attacks, scry 1."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        // Offspring as Coruscation Mage's (pg_grow_r10_pa); the choice as Tergrid's Lantern's.
        "Thornplate Intimidator" => s(
            &[
                "Offspring {3}",
                "When this creature enters, target opponent loses 3 life unless they sacrifice a nonland permanent of their choice or discard a card.",
            ],
            |d, _| {
                d.offspring = ManaCost::parse("{3}");
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let e = Effect::TargetPlayerLosesUnlessSacrificesOrDiscards { slot: 0, life: 3 };
                on(d, When::Enters, vec![opponent], vec![e]);
            },
        ),
        // As Kodama's Reach (pg_b), then scry 1.
        "Peregrination" => s(
            &["Search your library for up to two basic land cards, reveal those cards, and put one onto the battlefield tapped and the other into your hand. Shuffle, then scry 1."],
            |d, _| {
                let effects = vec![
                    search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true }),
                    search(SearchFor::BasicLand, SearchTo::Hand),
                    Effect::Scry { n: 1 },
                ];
                spell(d, vec![], effects);
            },
        ),
        // Blitz as Jaxis's (pg_c): the granted "when this dies, draw a card" is trigger 1.
        "Night Clubber" => s(
            &[
                "When this creature enters, creatures your opponents control get -1/-1 until end of turn.",
                "Blitz {2}{B}",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::PumpAll { who: Who::EachOpponent, power: -1, toughness: -1 }]);
                on(d, When::Never, vec![], vec![draw(1)]);
                d.alt_cost = Some((ManaCost::parse("{2}{B}").expect("cost"), 0));
                d.blitz = Some(1);
            },
        ),
        "Deathcap Marionette" => s(&["When this creature enters, you may mill two cards."], |d, _| {
            may(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
        }),
        // The cost as Stormclaw Rager's (w5_n), any one of yours.
        "Makeshift Munitions" => s(
            &["{1}, Sacrifice an artifact or creature: This enchantment deals 1 damage to any target."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
                d.activated[n].sacrifice_artifact_or_creature = true;
            },
        ),
        // Madness as Dark Withering's (w3_d2).
        "Reckless Wurm" => s(&["Madness {2}{R}"], |d, _| {
            d.mana_ext.madness = ManaCost::parse("{2}{R}");
            on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
        }),
        // "Whenever a creature dies" as Spoils of Victory's neighbour (w3_l15): it's never this one.
        "Lumberknot" => s(&["Whenever a creature dies, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::AnotherCreatureDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // As Tomb Trawler (w5_x).
        "Epitaph Golem" => s(&["{2}: Put target card from your graveyard on the bottom of your library."], |d, _| {
            activated(d, "{2}", false, vec![graveyard_cards(false, Controller::You)], vec![Effect::ToLibrary(0, false)]);
        }),
        // As Seasoned Dungeoneer's (pg_d2).
        "Goliath Paladin" => s(&["When this creature enters, you take the initiative."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Subsystem(bolt_core::effect::SubsystemEffect::TakeInitiative)]);
        }),
        "Ominous Parcel" => s(
            &[
                "{2}, {T}, Sacrifice this artifact: Search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "{5}, {T}, Sacrifice this artifact: It deals 4 damage to target creature.",
            ],
            |d, _| {
                // "Reveal it" isn't modelled (the searched card isn't shown to opponents).
                let n = activated(d, "{2}", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].sacrifice_self = true;
                let n = activated(d, "{5}", true, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Umaro's mode (w3_c_g).
        "Dangerous Wager" => s(&["Discard your hand, then draw two cards."], |d, _| {
            spell(d, vec![], vec![Effect::YouDiscardHand, draw(2)]);
        }),
        // The Mercenary as Prickly Pair's (w5_t).
        "Mourner's Surprise" => s(
            &["Return up to one target creature card from your graveyard to your hand. Create a 1/1 red Mercenary creature token with \"{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery.\""],
            |d, t| {
                let merc = Effect::CreateToken { who: Who::You, def: t.grown("mercenary_1_1_red_pump"), n: 1 };
                d.spell = Some(up_to(vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0), merc]));
            },
        ),
        "They Went This Way" => s(
            &["Search your library for a basic land card, put it onto the battlefield tapped, then shuffle. Investigate."],
            |d, t| {
                let land = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                spell(d, vec![], vec![land, Effect::Investigate { def: t.clue, n: 1 }]);
            },
        ),
        // As Hopeful Eidolon's static (w5_w); t.vampire_lifelink is the white 1/1 lifelinker.
        "Squire's Devotion" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1 and has lifelink.",
                "When this Aura enters, create a 1/1 white Vampire creature token with lifelink.",
            ],
            |d, t| {
                aura_creature(d, 1, 1, Keywords::LIFELINK);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.vampire_lifelink, n: 1 }]);
            },
        ),
        // ---- batch 5 ----
        // Cipher as Arcane Heist's (w3_l15).
        "Paranoid Delusions" => s(&["Target player mills three cards.", "Cipher"], |d, _| {
            let mill = Effect::Mill { who: Who::TargetPlayer(0), n: 3 };
            spell(d, vec![Filter::PLAYER], vec![mill, Effect::LaneLpPb(LpPbEffect::Cipher)]);
            on(d, When::LpPbEncodedCreatureHit, vec![], vec![Effect::LaneLpPb(LpPbEffect::CastCipherCopy)]);
        }),
        // As Dalek Squadron (w3_l11).
        "Tiamat's Fanatics" => s(&["Myriad"], |d, _| d.mana_ext.myriad = 1),
        "Mischievous Poltergeist" => s(&["Pay 1 life: Regenerate this creature."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::RegenerateSelf]);
            d.activated[n].life = 1;
        }),
        // The d20 table as Swarming Goblins' (w5_w).
        "Farideh's Fireball" => s(
            &[
                "Farideh's Fireball deals 5 damage to target creature or planeswalker. Roll a d20.",
                "1—9 | Farideh's Fireball deals 2 damage to each player.",
                "10—20 | Farideh's Fireball deals 2 damage to each opponent.",
            ],
            |d, _| {
                let rows = vec![(1, vec![damage(2, Recipient::EachPlayer)]), (10, vec![damage(2, Recipient::EachOpponent)])];
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(5, Recipient::Target(0)), table(20, rows)]);
            },
        ),
        "Sarpadian Simulacrum" => s(&["{3}{R}, Sacrifice this creature: It deals 4 damage to target creature."], |d, _| {
            let n = activated(d, "{3}{R}", false, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
            d.activated[n].sacrifice_self = true;
        }),
        "Power Matrix" => s(
            &["{T}: Target creature gets +1/+1 and gains flying, first strike, and trample until end of turn."],
            |d, _| {
                let k = Keywords::FLYING.with(Keywords::FIRST_STRIKE).with(Keywords::TRAMPLE);
                activated(d, "", true, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }, grant(0, k)]);
            },
        ),
        // As Flesh-Eater Imp's (pg_p3_ycomb).
        "Devouring Swarm" => s(&["Sacrifice a creature: This creature gets +1/+1 until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Gaea's Embrace" => s(
            &["Enchant creature", "Enchanted creature gets +3/+3 and has trample.", "{G}: Regenerate enchanted creature."],
            |d, _| {
                aura_creature(d, 3, 3, Keywords::TRAMPLE);
                activated(d, "{G}", false, vec![], vec![Effect::RegenerateAttached]);
            },
        ),
        "Fangren Marauder" => s(
            &["Whenever an artifact is put into a graveyard from the battlefield, you may gain 5 life."],
            |d, _| may(d, When::ArtifactToGraveyardFromBattlefield, vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]),
        ),
        "Basilica Skullbomb" => s(
            &[
                "{1}, Sacrifice this artifact: Draw a card.",
                "{2}{W}, Sacrifice this artifact: Target creature you control gets +2/+2 and gains flying until end of turn. Draw a card. Activate only as a sorcery.",
            ],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
                let effects = vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }, grant(0, Keywords::FLYING), draw(1)];
                let n = activated(d, "{2}{W}", false, vec![YOUR_CREATURE], effects);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Aftershock" => s(
            &["Destroy target artifact, creature, or land. Aftershock deals 3 damage to you."],
            |d, _| {
                let f = Filter { planeswalkers: false, artifacts: true, lands: true, ..CREATURE };
                spell(d, vec![f], vec![Effect::Destroy(0), damage(3, Recipient::You)]);
            },
        ),
        // Kicker counters as Gnarlid Colony's (scripts.rs).
        "Cragplate Baloth" => s(
            &[
                "Kicker {2}{G}",
                "This spell can't be countered.",
                "If this creature was kicked, it enters with four +1/+1 counters on it.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{2}{G}");
                d.uncounterable = true;
                d.enters_counters = Some((4, Condition::Kicked));
            },
        ),
        "Volcanic Geyser" => s(&["Volcanic Geyser deals X damage to any target."], |d, _| {
            spell(d, vec![Filter::ANY], vec![Effect::DamageX { to: Recipient::Target(0) }]);
        }),
        "The Dross Pits" => s(
            &["This land enters tapped.", "{T}: Add {B}.", "{1}{B}, {T}, Sacrifice this land: Draw a card."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let n = activated(d, "{1}{B}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Prowess as Lightshell Duo's (scripts.rs).
        "Bloodwater Entity" => s(
            &["Prowess", "When this creature enters, you may put target instant or sorcery card from your graveyard on top of your library."],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::Enters, vec![card], vec![Effect::ToLibrary(0, true)]);
            },
        ),
        // Per-opponent slots as Blatant Thievery's (pg_d3), each optional as Mass Mutiny's (w3_l16).
        "Tempted by the Oriq" => s(
            &["For each opponent, gain control of up to one target creature or planeswalker that player controls with mana value 3 or less."],
            |d, _| {
                let f = Filter { max_mana_value: Some(3), controller: Controller::Opponent, ..CREATURE_OR_PLANESWALKER };
                let targets = per_player(f, bolt_core::LpPdSlot::EachUpTo);
                d.spell = Some(up_to(targets, per_slot(f, |k| Effect::GainControlBecomesSubtypes(k, &[]))));
            },
        ),
        // The life is gained whether or not it's destroyed.
        "Divine Offering" => s(&["Destroy target artifact. You gain life equal to its mana value."], |d, _| {
            let gain = run(N::Slot(0, Stat::ManaValue), Do::GainLife(W::You));
            spell(d, vec![ARTIFACT], vec![gain, Effect::Destroy(0)]);
        }),
        // The land as Wasteland's (pg_b).
        "Dwarven Miner" => s(&["{2}{R}, {T}: Destroy target nonbasic land."], |d, _| {
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, nonbasic: true, ..Filter::ANY };
            activated(d, "{2}{R}", true, vec![land], vec![Effect::Destroy(0)]);
        }),
        // Coat of Arms' every-creature scope (lane V).
        "Night of Souls' Betrayal" => s(&["All creatures get -1/-1."], |d, _| {
            anthem(d, Scope::LpVEachCreature, -1, -1, Keywords::NONE);
        }),
        "Ruins Recluse" => s(&["{3}{G}: Put a +1/+1 counter on this creature."], |d, _| {
            activated(d, "{3}{G}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Gnaw to the Bone" => s(
            &["You gain 2 life for each creature card in your graveyard.", "Flashback {2}{G}"],
            |d, _| {
                const CARDS: N = N::Cards(W::You, What::CREATURE);
                spell(d, vec![], vec![run(N::Times(2, &CARDS), Do::GainLife(W::You))]);
                d.flashback = ManaCost::parse("{2}{G}");
            },
        ),
        // Bolster as Echoes of the Kin Tree's (w5_x).
        "Map the Wastes" => s(
            &["Search your library for a basic land card, put it onto the battlefield tapped, then shuffle. Bolster 1."],
            |d, _| {
                let land = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                spell(d, vec![], vec![land, Effect::LaneLpU(bolt_core::LpUEffect::Bolster(1))]);
            },
        ),
        // ---- batch 6 ----
        // As Falcon's Wing Harness (w3_s3); "during your turn" as `attached`'s your_turn_only.
        "Hookblade" => s(
            &[
                "When this Equipment enters, attach it to target creature you control.",
                "Equipped creature gets +1/+0.",
                "During your turn, equipped creature has flying.",
                "Equip {2}",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 1, 0, Keywords::NONE);
                attached(d, true, 0, 0, Keywords::FLYING);
                equip(d, "{2}");
            },
        ),
        // Level up as Guul Draz Assassin's (pg_lp_v). The tiers' keyword lines are only theirs.
        "Student of Warfare" => s(&["Level up {W}", "LEVEL 2-6", "3/3", "LEVEL 7+", "4/4"], |d, _| {
            d.keywords = d.keywords.without(Keywords::FIRST_STRIKE.with(Keywords::DOUBLE_STRIKE));
            let n = activated(d, "{W}", false, vec![], vec![Effect::KindCounterSelf(1)]);
            d.activated[n].sorcery = true;
            d.mana_ext.level_pt = [(2, 3, 3), (7, 4, 4)];
            static_on(d, Scope::This, false, Keywords::FIRST_STRIKE);
            d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(2));
            static_on(d, Scope::This, false, Keywords::DOUBLE_STRIKE);
            d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(7));
        }),
        // Coat of Arms' scale (pg_lp_v) on the enchanted creature.
        "Alpha Status" => s(
            &["Enchant creature", "Enchanted creature gets +2/+2 for each other creature on the battlefield that shares a creature type with it."],
            |d, _| {
                aura_creature(d, 2, 2, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::LpVPerOtherCreatureSharingTypeWithIt);
            },
        ),
        "Prodigal Sorcerer" => s(&["{T}: This creature deals 1 damage to any target."], |d, _| {
            activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        // As Eel Umbra (pg_c).
        "Eland Umbra" => s(&["Enchant creature", "Enchanted creature gets +0/+4.", "Umbra armor"], |d, _| {
            aura_creature(d, 0, 4, Keywords::NONE);
            d.umbra_armor = true;
        }),
        // For Mirrodin! as Dragonwing Glider's (w5_x).
        "Hexgold Halberd" => s(
            &["For Mirrodin!", "During your turn, equipped creature has first strike and trample.", "Equip {2}{R}"],
            |d, t| {
                let rebel = Effect::CreateToken { who: Who::You, def: t.rebel, n: 1 };
                on(d, When::Enters, vec![], vec![rebel, Effect::AttachToCreated]);
                attached(d, true, 0, 0, Keywords::FIRST_STRIKE.with(Keywords::TRAMPLE));
                equip(d, "{2}{R}");
            },
        ),
        "Cacophodon" => s(&["Enrage — Whenever this creature is dealt damage, untap target permanent."], |d, _| {
            let permanent = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
            on(d, When::DealtDamage, vec![permanent], vec![Effect::UntapTarget(0)]);
        }),
        // Outlast as pre_qa's.
        "Disowned Ancestor" => s(&["Outlast {1}{B}"], |d, _| {
            let n = activated(d, "{1}{B}", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
            d.activated[n].sorcery = true;
        }),
        // As renew (scripts.rs).
        "Placid Rottentail" => s(
            &["{2}{G}, Exile this card from your graveyard: Put two +1/+1 counters on target creature. Activate only as a sorcery."],
            |d, _| renew(d, "{2}{G}", vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]),
        ),
        "Blighted Fen" => s(
            &["{T}: Add {C}.", "{4}{B}, {T}, Sacrifice this land: Target opponent sacrifices a creature of their choice."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let sac = Effect::SacrificeCreatures { who: Who::TargetPlayer(0), n: 1 };
                let n = activated(d, "{4}{B}", true, vec![opponent], vec![sac]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // The death draw as w2_l5's.
        "Implement of Improvement" => s(
            &["{W}, Sacrifice this artifact: You gain 2 life.", "When this artifact is put into a graveyard from the battlefield, draw a card."],
            |d, _| {
                let n = activated(d, "{W}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                d.activated[n].sacrifice_self = true;
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![draw(1)]);
            },
        ),
        // As Salvation Colossus's pump (w3_d2), +1/+0 and no keywords.
        "Bolt Hound" => s(&["Whenever this creature attacks, other creatures you control get +1/+0 until end of turn."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::PumpOthersAndGrant { power: 1, toughness: 0, keywords: Keywords::NONE }]);
        }),
        // As Karador's reduction (pg_d1).
        "Ghoultree" => s(&["This spell costs {1} less to cast for each creature card in your graveyard."], |d, _| {
            d.reduction = Some(Reduction::PerCreatureCardInYourGraveyard);
        }),
        "Intrepid Rabbit" => s(
            &["Offspring {1}", "When this creature enters, target creature you control gets +1/+1 until end of turn."],
            |d, _| {
                d.offspring = ManaCost::parse("{1}");
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }]);
            },
        ),
        "Flight Spellbomb" => s(
            &[
                "{T}, Sacrifice this artifact: Target creature gains flying until end of turn.",
                "When this artifact is put into a graveyard from the battlefield, you may pay {U}. If you do, draw a card.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![CREATURE], vec![grant(0, Keywords::FLYING)]);
                d.activated[n].sacrifice_self = true;
                let pay = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::PayMana(ManaCost::parse("{U}").expect("cost")),
                    then: fx(vec![draw(1)]),
                    otherwise: &[],
                });
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![pay]);
            },
        ),
        // Ward as Maha's (pg_b); "that many" is the damage dealt (W3cACount::Amount).
        "Westgate Regent" => s(
            &["Ward—Discard a card.", "Whenever this creature deals combat damage to a player, put that many +1/+1 counters on it."],
            |d, _| {
                d.ward_discard = true;
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![run(N::Amount, Do::Counters(On::Source))]);
            },
        ),
        "Memory Drain" => s(&["Counter target spell. Scry 2."], |d, _| {
            spell(d, vec![SPELL], vec![Effect::Counter(0), Effect::Scry { n: 2 }]);
        }),
        // The threaten as Claim the Firstborn's (pg_grow_r6_pc).
        "Eriette's Tempting Apple" => s(
            &[
                "When Eriette's Tempting Apple enters, gain control of target creature until end of turn. Untap that creature. It gains haste until end of turn.",
                "{2}, {T}, Sacrifice Eriette's Tempting Apple: You gain 3 life.",
                "{2}, {T}, Sacrifice Eriette's Tempting Apple: Target opponent loses 3 life.",
            ],
            |d, _| {
                let effects = vec![Effect::GainControlUntilEot(0), Effect::UntapTarget(0), grant(0, Keywords::HASTE)];
                on(d, When::Enters, vec![CREATURE], effects);
                let n = activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                d.activated[n].sacrifice_self = true;
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let n = activated(d, "{2}", true, vec![opponent], vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 3 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Withering Curse's shrink (w3_c_b); madness as Dark Withering's (w3_d2).
        "Biting Rain" => s(&["All creatures get -2/-2 until end of turn.", "Madness {2}{B}"], |d, _| {
            let shrink = vec![
                Effect::PumpAll { who: Who::You, power: -2, toughness: -2 },
                Effect::PumpAll { who: Who::EachOpponent, power: -2, toughness: -2 },
            ];
            spell(d, vec![], shrink);
            d.mana_ext.madness = ManaCost::parse("{2}{B}");
            on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
        }),
        "Firebolt" => s(&["Firebolt deals 2 damage to any target.", "Flashback {4}{R}"], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
            d.flashback = ManaCost::parse("{4}{R}");
        }),
        // Two same-filter slots can't take the same card; landcycling as Fiery Fall's (w3_d2).
        "Infernal Rebirth" => s(
            &["Return one or two target creature cards from your graveyard to your hand.", "Basic landcycling {2}"],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                let mut a = Ability::new(vec![card, card], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                a.min_targets = Some(1);
                d.spell = Some(a);
                let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Dream Twist" => s(&["Target player mills three cards.", "Flashback {1}{U}"], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
            d.flashback = ManaCost::parse("{1}{U}");
        }),
        "Guided Strike" => s(&["Target creature gets +1/+0 and gains first strike until end of turn.", "Draw a card."], |d, _| {
            let effects = vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, grant(0, Keywords::FIRST_STRIKE), draw(1)];
            spell(d, vec![CREATURE], effects);
        }),
        "Battlefield Promotion" => s(
            &["Put a +1/+1 counter on target creature. That creature gains first strike until end of turn. You gain 2 life."],
            |d, _| {
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, grant(0, Keywords::FIRST_STRIKE), Effect::GainLife { who: Who::You, n: 2 }];
                spell(d, vec![CREATURE], effects);
            },
        ),
        // Ninjutsu as w4_c_zonecast2's; "that player" is the player it hit.
        "Okiba-Gang Shinobi" => s(
            &["Ninjutsu {3}{B}", "Whenever this creature deals combat damage to a player, that player discards two cards."],
            |d, _| {
                let n = activated(d, "{3}{B}", false, vec![], vec![Effect::LaneLpCl(bolt_core::LpClEffect::Ninjutsu)]);
                d.activated[n].lpcl_ninjutsu = true;
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![run(N::Fixed(2), Do::Discard(W::About))]);
            },
        ),
        // Swampcycling as Twisted Abomination's (pre_rc); backup as w5_y's.
        "Gloomfang Mauler" => s(&["Swampcycling {2}", "Backup 2"], |d, _| {
            let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::Subtype("Swamp"), SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            let b = Effect::LaneW3cF(W3cFEffect::Backup { slot: 0, n: 2, keywords: Keywords::MENACE });
            on(d, When::Enters, vec![CREATURE], vec![b]);
        }),
        // As the equipment ping of w3_l11, from this Aura.
        "Hermetic Study" => s(
            &["Enchant creature", "Enchanted creature has \"{T}: This creature deals 1 damage to any target.\""],
            |d, _| {
                aura_creature(d, 0, 0, Keywords::NONE);
                let ping = Effect::LaneLpPa(LpPaEffect::ExtraDealsDamageToSlot { slot: 0, n: 1 });
                let n = activated(d, "", false, vec![Filter::ANY], vec![ping]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
            },
        ),
        // "If you control a Rabbit" is checked as it resolves.
        "Rabbit Response" => s(
            &["Creatures you control get +2/+1 until end of turn. If you control a Rabbit, scry 2."],
            |d, _| {
                let rabbit = W3cBCond::Holds(Condition::ControlSubtypeAtLeast("Rabbit", 1));
                let effects = vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 1 }, when(rabbit, vec![Effect::Scry { n: 2 }], vec![])];
                spell(d, vec![], effects);
            },
        ),
        // The d20 table as Swarming Goblins' (w5_w); For Mirrodin!'s attach-to-the-token.
        "Goblin Morningstar" => s(
            &[
                "Equipped creature gets +1/+0 and has trample.",
                "Equip {1}{R}",
                "When this Equipment enters, roll a d20.",
                "1—9 | Create a 1/1 red Goblin creature token.",
                "10—20 | Create a 1/1 red Goblin creature token, then attach this Equipment to it.",
            ],
            |d, t| {
                attached(d, false, 1, 0, Keywords::TRAMPLE);
                equip(d, "{1}{R}");
                let gob = t.grown("goblin_1_1_red");
                let make = Effect::CreateToken { who: Who::You, def: gob, n: 1 };
                let rows = vec![(1, vec![make]), (10, vec![make, Effect::AttachToCreated])];
                on(d, When::Enters, vec![], vec![table(20, rows)]);
            },
        ),
        _ => None,
    }
}

pub const W5_AA_SCRIPTED: &[&str] = &[
    "Withstand Death",
    "Kozilek's Predator",
    "Kazuul Warlord",
    "Spidersilk Armor",
    "Lunar Frenzy",
    "Treva's Ruins",
    "Asha's Favor",
    "Fear",
    "Grisly Transformation",
    "Mind Control",
    "Leaf Gilder",
    "Crowned Ceratok",
    "Dual Shot",
    "Falcon, Joaquin Torres",
    "Urban Daggertooth",
    "Golgari Raiders",
    "Lionheart Glimmer",
    "Plunge into Winter",
    "Callous Bloodmage",
    "Desperate Bloodseeker",
    "Dwarven Reinforcements",
    "Ethereal Absolution",
    "Plan the Heist",
    "Slumbering Keepguard",
    "Ebonblade Reaper",
    "Irencrag Pyromancer",
    "Glissa, the Traitor",
    "Memorial to Unity",
    "Bloodfire Dwarf",
    "Rolling Earthquake",
    "Sizzle",
    "Seal of Fire",
    "Whirlpool Drake",
    "Sun-Crowned Hunters",
    "Ulvenwald Bear",
    "Chandra's Pyrohelix",
    "Combat Thresher",
    "Scorned Villager // Moonscarred Werewolf",
    "Persuasive Interrogators",
    "Epic Confrontation",
    "Izzet Cluestone",
    "Tajuru Preserver",
    "Lawmage's Binding",
    "Forerunner of the Heralds",
    "Witchstalker Frenzy",
    "Knight of Glory",
    "Spined Megalodon",
    "Thornplate Intimidator",
    "Peregrination",
    "Night Clubber",
    "Deathcap Marionette",
    "Makeshift Munitions",
    "Reckless Wurm",
    "Lumberknot",
    "Epitaph Golem",
    "Goliath Paladin",
    "Ominous Parcel",
    "Dangerous Wager",
    "Mourner's Surprise",
    "They Went This Way",
    "Squire's Devotion",
    "Paranoid Delusions",
    "Tiamat's Fanatics",
    "Mischievous Poltergeist",
    "Farideh's Fireball",
    "Sarpadian Simulacrum",
    "Power Matrix",
    "Devouring Swarm",
    "Gaea's Embrace",
    "Fangren Marauder",
    "Basilica Skullbomb",
    "Aftershock",
    "Cragplate Baloth",
    "Volcanic Geyser",
    "The Dross Pits",
    "Bloodwater Entity",
    "Tempted by the Oriq",
    "Divine Offering",
    "Dwarven Miner",
    "Night of Souls' Betrayal",
    "Ruins Recluse",
    "Gnaw to the Bone",
    "Map the Wastes",
    "Hookblade",
    "Student of Warfare",
    "Alpha Status",
    "Prodigal Sorcerer",
    "Eland Umbra",
    "Hexgold Halberd",
    "Cacophodon",
    "Disowned Ancestor",
    "Placid Rottentail",
    "Blighted Fen",
    "Implement of Improvement",
    "Bolt Hound",
    "Ghoultree",
    "Intrepid Rabbit",
    "Flight Spellbomb",
    "Westgate Regent",
    "Memory Drain",
    "Eriette's Tempting Apple",
    "Biting Rain",
    "Firebolt",
    "Infernal Rebirth",
    "Dream Twist",
    "Guided Strike",
    "Battlefield Promotion",
    "Okiba-Gang Shinobi",
    "Gloomfang Mauler",
    "Hermetic Study",
    "Rabbit Response",
    "Goblin Morningstar",
];
