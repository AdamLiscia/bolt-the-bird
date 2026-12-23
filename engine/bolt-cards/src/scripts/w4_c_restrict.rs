//! Cards push 4, engine lane restrict: rules on attacking, blocking, casting and drawing
//! (bolt-core/src/game/w4c_restrict.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_restrict.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    LpPaEffect, LpPbEffect, W4cRestrictBlockers as By, W4cRestrictEffect, W4cRestrictGoal as Goal,
    W4cRestrictHolds as Holds, W4cRestrictOn as OnWhat, W4cRestrictPlayers as Players,
    W4cRestrictRule as Rule, W4cRestrictSpells as Spells, W4cRestrictUntil as Until,
    W4cRestrictWhen as RuleWhen, W4cRestrictWhich as Which, W4cRestrictWho as These, W4cRestrictWhom as Whom,
    W4cRestrictWhose as Whose,
};

/// A static ability: the rule holds while the permanent is on the battlefield.
fn rule(d: &mut CardDef, r: Rule) {
    d.mana_ext.w4c_restrict.rules.push((RuleWhen::Always, r));
}

/// "[This] can't attack or block unless ..."
fn cant_fight_unless(d: &mut CardDef, holds: Holds) {
    for r in [
        Rule::CantAttack(These::THIS, Whom::Anyone),
        Rule::CantBlock(These::THIS, Whom::Anyone),
    ] {
        d.mana_ext.w4c_restrict.rules.push((RuleWhen::Unless(holds), r));
    }
}

/// An effect that makes the rule for a while.
fn makes(rule: Rule, on: OnWhat, until: Until) -> Effect {
    Effect::LaneW4cRestrict(W4cRestrictEffect::Rule { rule, on, until })
}

/// "Can't be blocked by more than one creature."
fn one_blocker(whose: Whose, which: Which) -> Rule {
    Rule::BlockersAtMost(These::that(whose, which), 1)
}

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- attacking ----
        "Ensnaring Bridge" => s(&["Creatures with power greater than the number of cards in your hand can't attack."], |d, _| {
            rule(d, Rule::CantAttack(These::that(Whose::Anyone, Which::PowerAboveYourHand), Whom::Anyone));
        }),
        "Kulrath Knight" => s(&["Wither", "Creatures your opponents control with counters on them can't attack or block."], |d, _| {
            d.lp_r.wither = true;
            let theirs = These::that(Whose::Opponents, Which::WithCounter);
            rule(d, Rule::CantAttack(theirs, Whom::Anyone));
            rule(d, Rule::CantBlock(theirs, Whom::Anyone));
        }),
        "Eriette of the Charmed Apple" => s(
            &[
                "Each creature that's enchanted by an Aura you control can't attack you or planeswalkers you control.",
                "At the beginning of your end step, each opponent loses X life and you gain X life, where X is the number of Auras you control.",
            ],
            |d, _| {
                rule(d, Rule::CantAttack(These::all(Whose::EnchantedByYourAura), Whom::You));
                const DRAIN: &Effect = &Effect::LaneLpPb(LpPbEffect::EachOpponentLosesXYouGainX);
                let auras = LpPbEffect::PerSubtypeYouControl { sub: "Aura", mult: 1, e: DRAIN };
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::LaneLpPb(auras)]);
            },
        ),
        "Rhonas the Indomitable" => s(
            &[
                "Rhonas can't attack or block unless you control another creature with power 4 or greater.",
                "{2}{G}: Another target creature gets +2/+0 and gains trample until end of turn.",
            ],
            |d, _| {
                cant_fight_unless(d, Holds::AnotherWithPower(4));
                let another = Filter { other: true, ..CREATURE };
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 0 };
                activated(d, "{2}{G}", false, vec![another], vec![pump, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }]);
            },
        ),
        "Tiger-Dillo" => s(&["This creature can't attack or block unless you control another creature with power 4 or greater."], |d, _| {
            cant_fight_unless(d, Holds::AnotherWithPower(4));
        }),
        "Technodrome" => s(
            &[
                "This creature can't attack or block unless its power is 6 or greater.",
                "{T}, Sacrifice another artifact: Draw a card. Put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                cant_fight_unless(d, Holds::PowerAtLeast(6));
                let n = activated(d, "", true, vec![], vec![draw(1), Effect::CountersSelf { n: 1 }]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].sacrifice_another = true;
            },
        ),
        "The Lion-Turtle" => s(
            &[
                "When The Lion-Turtle enters, you gain 3 life.",
                "The Lion-Turtle can't attack or block unless there are three or more Lesson cards in your graveyard.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                cant_fight_unless(d, Holds::InYourGraveyard("Lesson", 3));
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Pet Sehlat" => s(&["This creature can't attack alone."], |d, _| rule(d, Rule::CantAttackAlone(These::THIS))),
        "Weathered Sentinels" => s(
            &[
                "This creature can attack players who attacked you during their last turn as though it didn't have defender.",
                "Whenever this creature attacks, it gets +3/+3 and gains indestructible until end of turn.",
            ],
            |d, _| {
                rule(d, Rule::AttacksPastDefenderWhoAttackedYou);
                let grant = Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE };
                on(d, When::Attacks, vec![], vec![Effect::PumpSelf { power: 3, toughness: 3 }, grant]);
            },
        ),
        "Avatar of Slaughter" => s(&["All creatures have double strike and attack each combat if able."], |d, _| {
            static_on(d, Scope::LpVEachCreature, false, Keywords::DOUBLE_STRIKE);
            rule(d, Rule::MustAttack(These::ANYONES, Goal::Any));
        }),
        "Galactus, Devourer of Worlds" => s(
            &[
                "When Galactus enters, exile target permanent.",
                "Insatiable Hunger — Galactus attacks an opponent with the most life among your opponents each combat if able unless you control a creature named Silver Surfer, Galactus's Herald.",
            ],
            |d, _| {
                on(d, When::Enters, vec![PERMANENT], vec![Effect::Exile(0)]);
                let hunger = Rule::MustAttack(These::THIS, Goal::MostLifeOpponent);
                let herald = Holds::ControlNamed("Silver Surfer, Galactus's Herald");
                d.mana_ext.w4c_restrict.rules.push((RuleWhen::Unless(herald), hunger));
            },
        ),
        "Gideon Jura" => s(
            &[
                "+2: During target opponent's next turn, creatures that player controls attack Gideon Jura if able.",
                "\u{2212}2: Destroy target tapped creature.",
                "0: Until end of turn, Gideon Jura becomes a 6/6 Human Soldier creature that's still a planeswalker. Prevent all damage that would be dealt to him this turn.",
            ],
            |d, _| {
                // On that player's turn, only creatures they control can attack (CR 506.2, 508.1a).
                let attack = Rule::MustAttack(These::ANYONES, Goal::Source);
                loyalty(d, 2, Ability::new(vec![OPPONENT], vec![makes(attack, OnWhat::Nothing, Until::TargetsNextTurn(0))]));
                loyalty(d, -2, Ability::new(vec![Filter { tapped_only: true, ..CREATURE }], vec![Effect::Destroy(0)]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 6,
                    toughness: 6,
                    subtypes: &["Human", "Soldier"],
                    keywords: Keywords::NONE,
                    colors: None,
                    artifact: false,
                    all_creature_types: false,
                };
                let shield = Effect::LaneW4cRestrict(W4cRestrictEffect::PreventDamageToSource);
                loyalty(d, 0, Ability::new(vec![], vec![animate, shield]));
            },
        ),
        "Kardur, Doomscourge" => s(
            &[
                "When Kardur enters, until your next turn, creatures your opponents control attack each combat if able and attack a player other than you if able.",
                "Whenever an attacking creature dies, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                let must = |goal| makes(Rule::MustAttack(These::OPPONENTS, goal), OnWhat::Nothing, Until::YourNextTurn);
                on(d, When::Enters, vec![], vec![must(Goal::Any), must(Goal::NotYou)]);
                d.mana_ext.w4c_restrict.effects = true;
                let lose = Effect::LoseLife { who: Who::EachOpponent, n: 1 };
                on(d, When::W4cRestrictAttackingCreatureDies, vec![], vec![lose, Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        "Maximum Carnage" => s(
            &[
                "I — Until your next turn, each creature attacks each combat if able and attacks a player other than you if able.",
                "II — Add {R}{R}{R}.",
                "III — This Saga deals 5 damage to each opponent.",
            ],
            |d, _| {
                let must = |goal| makes(Rule::MustAttack(These::ANYONES, goal), OnWhat::Nothing, Until::YourNextTurn);
                chapter(d, 1, Ability::new(vec![], vec![must(Goal::Any), must(Goal::NotYou)]));
                chapter(d, 2, Ability::new(vec![], vec![Effect::AddMana { color: Color::Red, n: 3 }]));
                chapter(d, 3, Ability::new(vec![], vec![damage(5, Recipient::EachOpponent)]));
            },
        ),
        "Possession Engine" => s(
            &[
                "When this Vehicle enters, gain control of target creature an opponent controls for as long as you control this Vehicle. That creature can't attack or block for as long as you control this Vehicle.",
                "Crew 3",
            ],
            |d, _| {
                let held = |r| makes(r, OnWhat::Slot(0), Until::YouControlSource);
                let effects = vec![
                    Effect::GainControlWhileSource(0),
                    held(Rule::CantAttack(These::THIS, Whom::Anyone)),
                    held(Rule::CantBlock(These::THIS, Whom::Anyone)),
                ];
                on(d, When::Enters, vec![OPP_CREATURE], effects);
                let k = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[k].crew = 3;
            },
        ),
        "Endbringer" => s(
            &[
                "Untap this creature during each other player's untap step.",
                "{T}: This creature deals 1 damage to any target.",
                "{C}, {T}: Target creature can't attack or block this turn.",
                "{C}{C}, {T}: Draw a card.",
            ],
            |d, _| {
                d.gr_pc.untaps_self_on_others_untap = true;
                activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
                let held = |r| makes(r, OnWhat::Slot(0), Until::EndOfTurn);
                let effects = vec![
                    held(Rule::CantAttack(These::THIS, Whom::Anyone)),
                    held(Rule::CantBlock(These::THIS, Whom::Anyone)),
                ];
                activated(d, "{C}", true, vec![CREATURE], effects);
                activated(d, "{C}{C}", true, vec![], vec![draw(1)]);
            },
        ),
        // ---- blocking ----
        "Brave the Sands" => s(
            &["Creatures you control have vigilance.", "Each creature you control can block an additional creature each combat."],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::VIGILANCE);
                rule(d, Rule::BlocksExtra(These::YOURS, 1));
            },
        ),
        "Brutal Hordechief" => s(
            &[
                "Whenever a creature you control attacks, defending player loses 1 life and you gain 1 life.",
                "{3}{R/W}{R/W}: Creatures your opponents control block this turn if able, and you choose how those creatures block.",
            ],
            |d, _| {
                let lose = Effect::LaneW4cRestrict(W4cRestrictEffect::DefenderOfExtraLoses(1));
                on(
                    d,
                    When::LpClCreatureYouControlAttacksExtra,
                    vec![],
                    vec![lose, Effect::GainLife { who: Who::You, n: 1 }],
                );
                let this_turn = |r| makes(r, OnWhat::Nothing, Until::EndOfTurn);
                let effects = vec![this_turn(Rule::MustBlock(These::OPPONENTS)), this_turn(Rule::YouChooseOpponentsBlocks)];
                activated(d, "{3}{R/W}{R/W}", false, vec![], effects);
            },
        ),
        "Treeshaker Chimera" => s(
            &["All creatures able to block this creature do so.", "When this creature dies, draw three cards."],
            |d, _| {
                rule(d, Rule::AllMustBlock(These::THIS));
                on(d, When::Dies, vec![], vec![draw(3)]);
            },
        ),
        "Tromokratis" => s(
            &[
                "Tromokratis has hexproof unless it's attacking or blocking.",
                "Tromokratis can't be blocked unless all creatures defending player controls block it.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::HEXPROOF);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::W4cRestrictNotInCombat);
                rule(d, Rule::BlockedByAllOrNone(These::THIS));
            },
        ),
        "Forgotten Creation" => s(
            &["Skulk", "At the beginning of your upkeep, you may discard all the cards in your hand. If you do, draw that many cards."],
            |d, _| {
                rule(d, Rule::Skulk(These::THIS));
                let away = Effect::LaneLpPa(LpPaEffect::HandAwayDrawThatMany { shuffle: false, each: false });
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![away]);
            },
        ),
        "Behind the Scenes" => s(
            &["Creatures you control have skulk.", "{4}{W}: Creatures you control get +1/+1 until end of turn."],
            |d, _| {
                rule(d, Rule::Skulk(These::YOURS));
                activated(d, "{4}{W}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
            },
        ),
        "Herald of Hoofbeats" => s(&["Horsemanship", "Other Knights you control have horsemanship."], |d, _| {
            rule(d, Rule::Horsemanship(These::THIS));
            rule(d, Rule::Horsemanship(These::that(Whose::OtherYours, Which::Subtype("Knight"))));
        }),
        "Challenger Troll" => s(
            &["Each creature you control with power 4 or greater can't be blocked by more than one creature."],
            |d, _| rule(d, one_blocker(Whose::Yours, Which::PowerAtLeast(4))),
        ),
        "Flopsie, Bumi's Buddy" => s(
            &[
                "When Flopsie enters, put a +1/+1 counter on each creature you control.",
                "Each creature you control with power 4 or greater can't be blocked by more than one creature.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
                rule(d, one_blocker(Whose::Yours, Which::PowerAtLeast(4)));
            },
        ),
        "Rocksteady, Crash Courser" => s(
            &[
                "Rocksteady can't be blocked by more than one creature.",
                "Boars you control can't be blocked by more than one creature.",
                "Forestcycling {2}",
            ],
            |d, _| {
                rule(d, one_blocker(Whose::This, Which::Any));
                rule(d, one_blocker(Whose::Yours, Which::Subtype("Boar")));
                // As Elvish Aberration (CR 702.29e).
                let forest = SearchFor::LandTypes { types: land_types(&["Forest"]), basic: false };
                let n = activated(d, "{2}", false, vec![], vec![search(forest, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "April O'Neil, Kunoichi Trainee" => s(
            &["When April O'Neil enters, scry 2.", "April O'Neil can't be blocked by creatures with power 3 or greater."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
                rule(d, Rule::CantBeBlockedBy(These::THIS, By::PowerAtLeast(3)));
            },
        ),
        "Cheeky House-Mouse // Squeak By" => s(
            &["Omen: Target creature you control gets +1/+1 until end of turn. It can't be blocked by creatures with power 3 or greater this turn."],
            |d, _| {
                let pump = Effect::Pump { slot: 0, power: 1, toughness: 1 };
                let by = Rule::CantBeBlockedBy(These::THIS, By::PowerAtLeast(3));
                omen(d, Ability::new(vec![YOUR_CREATURE], vec![pump, makes(by, OnWhat::Slot(0), Until::EndOfTurn)]));
                d.adventure = true;
            },
        ),
        "Brazen Borrower // Petty Theft" => s(
            &[
                "This creature can block only creatures with flying.",
                "Omen: Return target nonland permanent an opponent controls to its owner's hand.",
            ],
            |d, _| {
                rule(d, Rule::BlocksOnlyFliers(These::THIS));
                omen(d, Ability::new(vec![OPP_NONLAND], vec![Effect::Bounce(0)]));
                d.adventure = true;
            },
        ),
        "Gingerbrute" => s(
            &[
                "{1}: This creature can't be blocked this turn except by creatures with haste.",
                "{2}, {T}, Sacrifice this creature: You gain 3 life.",
            ],
            |d, _| {
                let by = Rule::CantBeBlockedBy(These::THIS, By::Without(Keywords::HASTE));
                activated(d, "{1}", false, vec![], vec![makes(by, OnWhat::Source, Until::EndOfTurn)]);
                let n = activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "June, Bounty Hunter" => s(
            &[
                "June can't be blocked as long as you've drawn two or more cards this turn.",
                "{1}, Sacrifice another creature: Create a Clue token. Activate only during your turn.",
            ],
            |d, t| {
                let unblockable = Rule::CantBeBlockedBy(These::THIS, By::Any);
                d.mana_ext.w4c_restrict.rules.push((RuleWhen::If(Holds::DrewThisTurn(2)), unblockable));
                let n = activated(d, "{1}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.clue, n: 1 }]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Wall Crawl" => s(
            &[
                "When this enchantment enters, create a 2/1 green Spider creature token with reach, then you gain 1 life for each Spider you control.",
                "Spiders you control get +1/+1 and can't be blocked by creatures with defender.",
            ],
            |d, t| {
                const ONE: &Effect = &Effect::GainLife { who: Who::You, n: 1 };
                let gain = Effect::LaneLpPb(LpPbEffect::PerSubtypeYouControl { sub: "Spider", mult: 1, e: ONE });
                let spider = Effect::CreateToken { who: Who::You, def: t.grown("spider_2_1_green_reach"), n: 1 };
                on(d, When::Enters, vec![], vec![spider, gain]);
                lord(d, "Spider"); // the enchantment isn't a Spider itself
                let spiders = These::that(Whose::Yours, Which::Subtype("Spider"));
                rule(d, Rule::CantBeBlockedBy(spiders, By::With(Keywords::DEFENDER)));
            },
        ),
        "Wrecking Ball Arm" => s(
            &[
                "Equipped creature has base power and toughness 7/7 and can't be blocked by creatures with power 2 or less.",
                "Equip legendary creature {3}",
                "Equip {7}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").base_pt = Some((7, 7));
                rule(d, Rule::CantBeBlockedBy(These::all(Whose::Attached), By::PowerAtMost(2)));
                let legendary = Filter { legendary_only: true, ..YOUR_CREATURE };
                let n = activated(d, "{3}", false, vec![legendary], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
                equip(d, "{7}");
            },
        ),
        // ---- casting, drawing and the rest ----
        "Spirit of the Labyrinth" => s(&["Each player can't draw more than one card each turn."], |d, _| {
            rule(d, Rule::DrawAtMost(Players::Each, 1));
        }),
        "Angelic Arbiter" => s(
            &[
                "Each opponent who cast a spell this turn can't attack with creatures.",
                "Each opponent who attacked with a creature this turn can't cast spells.",
            ],
            |d, _| {
                let casters = These::that(Whose::Opponents, Which::ControllerCastSpell);
                rule(d, Rule::CantAttack(casters, Whom::Anyone));
                rule(d, Rule::CantCast(Players::OpponentsWhoAttacked, Spells::Any));
            },
        ),
        "Exclusion Ritual" => s(
            &[
                "Imprint — When this enchantment enters, exile target nonland permanent.",
                "Players can't cast spells with the same name as the exiled card.",
            ],
            |d, _| {
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                on(d, When::Enters, vec![nonland], vec![Effect::LaneW4cRestrict(W4cRestrictEffect::ExileWithSource(0))]);
                rule(d, Rule::CantCast(Players::Each, Spells::NamedAsExiled));
            },
        ),
        "Kunoros, Hound of Athreos" => s(
            &["Creature cards in graveyards can't enter the battlefield.", "Players can't cast spells from graveyards."],
            |d, _| {
                rule(d, Rule::CreaturesStayInGraveyards);
                rule(d, Rule::CantCast(Players::Each, Spells::FromGraveyards));
            },
        ),
        "Vines of Vastwood" => s(
            &[
                "Kicker {G}",
                "Target creature can't be the target of spells or abilities your opponents control this turn. If this spell was kicked, that creature gets +4/+4 until end of turn.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{G}");
                let safe = makes(Rule::CantBeYourOpponentsTarget(These::THIS), OnWhat::Slot(0), Until::EndOfTurn);
                spell(d, vec![CREATURE], vec![safe]);
                let pump = Effect::Pump { slot: 0, power: 4, toughness: 4 };
                d.kicked_spell = Some(Ability::new(vec![CREATURE], vec![safe, pump]));
            },
        ),
        "Mornsong Aria" => s(
            &[
                "Players can't draw cards or gain life.",
                "At the beginning of each player's draw step, that player loses 3 life, searches their library for a card, puts it into their hand, then shuffles.",
            ],
            |d, _| {
                rule(d, Rule::DrawAtMost(Players::Each, 0));
                d.lp_pb.players_cant_gain_life = true;
                let lose = Effect::LoseLife { who: Who::ActivePlayer, n: 3 };
                on(d, When::EachDrawStep, vec![], vec![lose, Effect::LaneW4cRestrict(W4cRestrictEffect::ActivePlayerSearches)]);
            },
        ),
        "Conqueror's Flail" => s(
            &[
                "Equipped creature gets +1/+1 for each color among permanents you control.",
                "As long as this Equipment is attached to a creature, your opponents can't cast spells during your turn.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerColorAmongYourPermanents);
                let quiet = Rule::CantCast(Players::YourOpponents, Spells::Any);
                d.mana_ext.w4c_restrict.rules.push((RuleWhen::If(Holds::AttachedOnYourTurn), quiet));
                equip(d, "{2}");
            },
        ),
        _ => None,
    }
}

pub const W4_C_RESTRICT_SCRIPTED: &[&str] = &[
    "Ensnaring Bridge",
    "Kulrath Knight",
    "Eriette of the Charmed Apple",
    "Rhonas the Indomitable",
    "Tiger-Dillo",
    "Technodrome",
    "The Lion-Turtle",
    "Pet Sehlat",
    "Weathered Sentinels",
    "Avatar of Slaughter",
    "Galactus, Devourer of Worlds",
    "Gideon Jura",
    "Kardur, Doomscourge",
    "Maximum Carnage",
    "Possession Engine",
    "Endbringer",
    "Brave the Sands",
    "Brutal Hordechief",
    "Treeshaker Chimera",
    "Tromokratis",
    "Forgotten Creation",
    "Behind the Scenes",
    "Herald of Hoofbeats",
    "Challenger Troll",
    "Flopsie, Bumi's Buddy",
    "Rocksteady, Crash Courser",
    "April O'Neil, Kunoichi Trainee",
    "Cheeky House-Mouse // Squeak By",
    "Brazen Borrower // Petty Theft",
    "Gingerbrute",
    "June, Bounty Hunter",
    "Wall Crawl",
    "Wrecking Ball Arm",
    "Spirit of the Labyrinth",
    "Angelic Arbiter",
    "Exclusion Ritual",
    "Kunoros, Hound of Athreos",
    "Vines of Vastwood",
    "Mornsong Aria",
    "Conqueror's Flail",
];
