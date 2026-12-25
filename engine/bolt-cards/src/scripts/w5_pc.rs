//! Cards push 5, lane PC: Commander precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_pc.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    LpPaEffect, W3cBCond, W3cBEffect, W3cEEffect, W3cEFrom, W3cEN, W3cEPlay, W3cEUntil, W3cEWay, W3cEWho,
    W3cHCount, W3cHEffect, W4cMassAct, W4cMassEffect, W4cMassKind, W4cMassNum, W4cMassTest, W4cMassWho,
};

/// "If `cond`, `then`; otherwise `otherwise`", checked as it resolves (w3_c_b's `when`).
fn branch(cond: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// The source deals `n` damage to each creature and each player.
fn each_creature_and_player(n: i32) -> Vec<Effect> {
    vec![
        damage(
            n,
            Recipient::EachCreature {
                without_flying: false,
            },
        ),
        damage(n, Recipient::EachPlayer),
    ]
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The flashback as Devil's Play's (a way to cast this card from the graveyard), with the life
        // as Demonic Embrace's.
        "Deep Analysis" => s(&["Target player draws two cards.", "Flashback\u{2014}{1}{U}, Pay 3 life."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 2 }]);
            let flashback = W3cEWay::flashback(ManaCost::parse("{1}{U}"));
            d.zones.w3c_e.ways = vec![W3cEWay { from: W3cEFrom::ThisCard, life: 3, ..flashback }];
        }),
        // "That player" as Scion of Calamity's (`mp_that_player`).
        "Trygon Predator" => s(
            &["Whenever this creature deals combat damage to a player, you may destroy target artifact or enchantment that player controls."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, mp_that_player: true, ..ARTIFACT_OR_ENCHANTMENT };
                may(d, When::DealsCombatDamageToPlayer, vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        // "That many": the damage dealt (the trigger's amount, as X for the exile).
        "Dream Pillager" => s(
            &["Whenever this creature deals combat damage to a player, exile that many cards from the top of your library. Until end of turn, you may cast spells from among those exiled cards."],
            |d, _| {
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::X,
                    play: Some(W3cEPlay::cast(W3cEUntil::EndOfTurn)),
                    link: false,
                    face_down: false,
                });
                let that_many = W3cHEffect::With { count: W3cHCount::EventAmount, e: Box::leak(Box::new(exile)) };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::LaneW3cH(that_many)]);
            },
        ),
        // Every player's Saprolings, as the Sliver lords' (printed types only).
        "Thelonite Hermit" => s(
            &[
                "All Saprolings get +1/+1.",
                "Morph {3}{G}{G}",
                "When this creature is turned face up, create four 1/1 green Saproling creature tokens.",
            ],
            |d, t| {
                static_on(d, Scope::LpJSubtypeCreatures("Saproling"), false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                d.morph = ManaCost::parse("{3}{G}{G}");
                let saprolings = Effect::CreateToken { who: Who::You, def: t.saproling, n: 4 };
                on(d, When::TurnedFaceUp, vec![], vec![saprolings]);
            },
        ),
        // Every nonempty set of the five modes is one mode (bit i: mode i), as Casualties of War,
        // done in printed order. The two permanent words have different filters, so one creature
        // may be both bounced and copied (the copy reads the card, CR 707.2).
        "Sublime Epiphany" => s(
            &[
                "Choose one or more \u{2014}",
                "\u{2022} Counter target spell.",
                "\u{2022} Counter target activated or triggered ability.",
                "\u{2022} Return target nonland permanent to its owner's hand.",
                "\u{2022} Create a token that's a copy of target creature you control.",
                "\u{2022} Target player draws a card.",
            ],
            |d, _| {
                let ability = Filter { abilities: true, spells: false, ..SPELL };
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                let kinds = [SPELL, ability, nonland, YOUR_CREATURE, Filter::PLAYER];
                let effect = |mode: usize, k: u8| match mode {
                    0 => Effect::Counter(k),
                    1 => Effect::CounterSpellOrAbility(k),
                    2 => Effect::Bounce(k),
                    3 => Effect::CopyToken { slot: Some(k), haste_and_sacrifice: false, extra_subtype: None },
                    _ => Effect::Draw { who: Who::TargetPlayer(k), n: 1 },
                };
                let sets = (1u32..32).map(|m| {
                    let chosen: Vec<usize> = (0..5).filter(|i| m & (1 << i) != 0).collect();
                    let effects = chosen.iter().enumerate().map(|(k, &i)| effect(i, k as u8)).collect();
                    Ability::new(chosen.iter().map(|&i| kinds[i]).collect(), effects)
                });
                modes(d, sets.collect());
            },
        ),
        // Not an intervening "if": the greatest power is read as it resolves. The creature for the
        // counter is chosen then by its controller (not targeted), as lane T's "put a +1/+1 counter
        // on a creature you control" (`PlusCounterOnACreatureYouControl`).
        "Primal Empathy" => s(
            &["At the beginning of your upkeep, draw a card if you control a creature with the greatest power among creatures on the battlefield. Otherwise, put a +1/+1 counter on a creature you control."],
            |d, _| {
                let greatest = W3cBCond::Holds(Condition::ControlGreatestPower);
                let e = branch(greatest, vec![draw(1)], vec![Effect::PlusCounterOnACreatureYouControl]);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![e]);
            },
        ),
        // An instant cast in your main phase resolves in it, so the phase is checked as it resolves
        // (as Unbreakable Formation's addendum).
        "Sulfurous Blast" => s(
            &["Sulfurous Blast deals 2 damage to each creature and each player. If you cast this spell during your main phase, Sulfurous Blast deals 3 damage to each creature and each player instead."],
            |d, _| {
                let main = W3cBCond::Holds(Condition::YourMainPhase);
                spell(d, vec![], vec![branch(main, each_creature_and_player(3), each_creature_and_player(2))]);
            },
        ),
        // The payment as Mind's Eye's; "each nonwhite creature" as lane mass's tests.
        "Oros, the Avenger" => s(
            &["Whenever Oros deals combat damage to a player, you may pay {2}{W}. If you do, Oros deals 3 damage to each nonwhite creature."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}{W}").expect("cost"));
                let hit = Effect::LaneW4cMass(W4cMassEffect::All {
                    who: W4cMassWho::Everyone,
                    tests: &[W4cMassTest::OneOf(&[W4cMassKind::Creature]), W4cMassTest::NoneOf(&[W4cMassKind::Color(0)])],
                    acts: &[W4cMassAct::Damage(W4cMassNum::N(3))],
                });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![pay, hit]);
            },
        ),
        // ---- Round 2 ----
        // "Another creature" is any player's (as Essence Warden). "That creature's controller": you
        // for one entering under your control, the opponent the trigger is about for theirs.
        "Rampaging Ferocidon" => s(
            &["Players can't gain life.", "Whenever another creature enters, this creature deals 1 damage to that creature's controller."],
            |d, _| {
                d.lp_pb.players_cant_gain_life = true;
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![damage(1, Recipient::You)]);
                on(d, When::CreatureOpponentControlsEnters, vec![], vec![damage(1, Recipient::OpponentThatPlayer)]);
            },
        ),
        // Echo as Bone Shredder's; "each other creature" as lane mass's tests.
        "Crater Hellion" => s(
            &["Echo {4}{R}{R}", "When this creature enters, it deals 4 damage to each other creature."],
            |d, _| {
                let echo = ManaCost::parse("{4}{R}{R}").expect("cost");
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Echo(echo)]);
                let hit = Effect::LaneW4cMass(W4cMassEffect::All {
                    who: W4cMassWho::Everyone,
                    tests: &[W4cMassTest::OneOf(&[W4cMassKind::Creature]), W4cMassTest::NotSource],
                    acts: &[W4cMassAct::Damage(W4cMassNum::N(4))],
                });
                on(d, When::Enters, vec![], vec![hit]);
            },
        ),
        // An opponent's upkeep is one that isn't yours; "they" is the active player, and "a creature
        // they control" as Citadel Siege's (`mppb_active_player`). Persist as Puppeteer Clique's.
        "Persistent Constrictor" => s(
            &[
                "At the beginning of each opponent's upkeep, they lose 1 life and you put a -1/-1 counter on up to one target creature they control.",
                "Persist",
            ],
            |d, _| {
                let theirs = Filter { mppb_active_player: true, ..Filter::CREATURE.controlled_by(Controller::Opponent) };
                let effects = vec![
                    Effect::LoseLife { who: Who::ActivePlayer, n: 1 },
                    Effect::LaneLpPa(LpPaEffect::MinusCounters { slot: 0, n: 1 }),
                ];
                let mut a = up_to(vec![theirs], effects);
                a.condition = Some(Condition::NotYourTurn);
                d.triggers.push(Trigger { when: When::Upkeep { your_turn_only: false }, ability: a });
                on(d, When::Dies, vec![], vec![Effect::Persist]);
            },
        ),
        // The look as Impulse-style lane PA's; the sacrifice as w3_c_b's `sacrifice_unless_spent`
        // (not cast: no {W} was spent).
        "Court Hussar" => s(
            &[
                "When this creature enters, look at the top three cards of your library, then put one of them into your hand and the rest on the bottom of your library in any order.",
                "When this creature enters, sacrifice it unless {W} was spent to cast it.",
            ],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomAnyOrderTakeOne };
                on(d, When::Enters, vec![], vec![look]);
                let spent = W3cBCond::Holds(Condition::ManaSpentToCastIncludes([1, 0, 0, 0, 0]));
                let sac = branch(W3cBCond::Not(Box::leak(Box::new(spent))), vec![Effect::SacrificeSource], vec![]);
                on(d, When::Enters, vec![], vec![sac]);
            },
        ),
        // ---- Round 3 ----
        // "Reveal" isn't modelled; the land is optional (as lane S's Pick::Land looks).
        "Nessian Wanderer" => s(
            &["Constellation \u{2014} Whenever an enchantment you control enters, look at the top three cards of your library. You may reveal a land card from among them and put that card into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::Land, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                on(d, When::EnchantmentYouControlEnters, vec![], vec![look]);
            },
        ),
        // `EquippedDealsCombatDamageToPlayer` fires for anything attached (an Aura too), with the
        // damage as the amount ("that many", as The Reaver Cleaver).
        "Pollenbright Wings" => s(
            &[
                "Enchant creature",
                "Enchanted creature has flying.",
                "Whenever enchanted creature deals combat damage to a player, create that many 1/1 green Saproling creature tokens.",
            ],
            |d, t| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::FLYING);
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![Effect::CreateTokensAmount { def: t.saproling }]);
            },
        ),
        // The graveyard ability as Theoretical Necromancer's.
        "Spectral Steel" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +2/+2.",
                "{1}{W}, Exile this card from your graveyard: Return another target Aura or Equipment card from your graveyard to your hand.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 2, 2, Keywords::NONE);
                let card = Filter { other: true, subtypes_any: &["Aura", "Equipment"], ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{1}{W}", false, vec![card], vec![Effect::Bounce(0)]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        // ---- Round 4 ----
        // Jump-start as Chemister's Insight's.
        "Radical Idea" => s(&["Draw a card.", "Jump-start"], |d, _| {
            spell(d, vec![], vec![draw(1)]);
            d.zones.w3c_e.ways = vec![W3cEWay::JUMP_START];
        }),
        // Evoke by pitching a red card as Endurance's. "Any number": up to four targets, each dealt
        // at least 1 (as Violent Eruption's).
        "Fury" => s(
            &[
                "When this creature enters, it deals 4 damage divided as you choose among any number of target creatures and/or planeswalkers.",
                "Evoke\u{2014}Exile a red card from your hand.",
            ],
            |d, _| {
                let mut divided = up_to(vec![CREATURE_OR_PLANESWALKER; 4], vec![Effect::DividedDamage]);
                divided.divide = 4;
                d.triggers.push(Trigger { when: When::Enters, ability: divided });
                d.mana_ext.pitch_with_life = Some((3, 0)); // a red card, no life
                d.mana_ext.evoke = true;
                d.mana_ext.evoke_by_pitch = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
            },
        ),
        _ => None,
    }
}

pub const W5_PC_SCRIPTED: &[&str] = &[
    "Deep Analysis",
    "Trygon Predator",
    "Dream Pillager",
    "Thelonite Hermit",
    "Sublime Epiphany",
    "Primal Empathy",
    "Sulfurous Blast",
    "Oros, the Avenger",
    "Rampaging Ferocidon",
    "Crater Hellion",
    "Persistent Constrictor",
    "Court Hussar",
    "Nessian Wanderer",
    "Pollenbright Wings",
    "Spectral Steel",
    "Radical Idea",
    "Fury",
];
