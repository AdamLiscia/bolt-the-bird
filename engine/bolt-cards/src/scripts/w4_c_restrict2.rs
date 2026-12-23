//! Cards push 4, engine lane restrict2: more rules on attacking and blocking
//! (bolt-core/src/game/w4c_restrict2.rs, on top of w4c_restrict.rs). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_restrict2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBEffect, W3cBWho, W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{
    LpPbEffect, W4cP11Check as Is, W4cRestrict2Effect as Two, W4cRestrictBlockers as By, W4cRestrictEffect,
    W4cRestrictGoal as Goal, W4cRestrictHolds as Holds, W4cRestrictOn as OnWhat,
    W4cRestrictPlayers as Players, W4cRestrictRule as Rule, W4cRestrictSpells as Spells,
    W4cRestrictUntil as Until, W4cRestrictWhen as RuleWhen, W4cRestrictWhich as Which,
    W4cRestrictWho as These, W4cRestrictWhom as Whom, W4cRestrictWhose as Whose,
};
use bolt_core::{W3cECards, W3cEWay, W3cHCount, W3cHEffect};

const WHITE: u8 = 0;
const BLACK: u8 = 2;

/// A static ability: the rule holds while the permanent is on the battlefield.
fn rule(d: &mut CardDef, r: Rule) {
    d.mana_ext.w4c_restrict.rules.push((RuleWhen::Always, r));
}

/// An effect that makes the rule for a while.
fn makes(rule: Rule, on: OnWhat, until: Until) -> Effect {
    Effect::LaneW4cRestrict(W4cRestrictEffect::Rule { rule, on, until })
}

fn two(e: Two) -> Effect {
    Effect::LaneW4cRestrict(W4cRestrictEffect::Two(e))
}

/// The card has a trigger only this lane fires.
fn lane(d: &mut CardDef) {
    d.mana_ext.w4c_restrict.effects = true;
}

/// "Target creature [slot 0] ... this turn".
fn this_turn(rule: Rule) -> Effect {
    makes(rule, OnWhat::Slot(0), Until::EndOfTurn)
}

/// "[These] can't block this turn": creatures that come later too (CR 611.2c).
fn none_block(these: These) -> Effect {
    makes(
        Rule::CantBlock(these, Whom::Anyone),
        OnWhat::Nothing,
        Until::EndOfTurn,
    )
}

/// Mentor (CR 702.134a), as pg_s15's Danny Pink.
fn mentor(d: &mut CardDef) {
    let lesser = Filter {
        attacking: true,
        power_less_than_source: true,
        ..CREATURE
    };
    on(
        d,
        When::Attacks,
        vec![lesser],
        vec![Effect::Counters { slot: 0, n: 1 }],
    );
}

/// The targets in slots 0 to `n` - 1 each gain haste and can't be blocked except by creatures with
/// haste, this turn.
fn hasty_escape(n: u8) -> Vec<Effect> {
    let slips = Rule::CantBeBlockedBy(These::THIS, By::Without(Keywords::HASTE));
    let haste = |slot| Effect::Grant {
        slot,
        keywords: Keywords::HASTE,
    };
    let hard = |slot| makes(slips, OnWhat::Slot(slot), Until::EndOfTurn);
    (0..n).flat_map(|slot| [haste(slot), hard(slot)]).collect()
}

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- attacking ----
        "Silver Surfer, Galactus's Herald" => s(
            &[
                "When Silver Surfer enters, you may search your library for a card named Galactus, Devourer of Worlds, reveal it, put it into your hand, then shuffle.",
                "Whenever Silver Surfer deals combat damage to a player, until the end of your next turn, target creature attacks that player each combat if able.",
            ],
            |d, _| {
                let galactus = SearchFor::Named(&["Galactus, Devourer of Worlds"]);
                may(d, When::Enters, vec![], vec![search(galactus, SearchTo::Hand)]);
                let must = Rule::MustAttack(These::THIS, Goal::ThatPlayer);
                let must = makes(must, OnWhat::Slot(0), Until::EndOfYourNextTurn);
                on(d, When::DealsCombatDamageToPlayer, vec![CREATURE], vec![must]);
            },
        ),
        "Legion Warboss" => s(
            &[
                "Mentor",
                "At the beginning of combat on your turn, create a 1/1 red Goblin creature token. That token gains haste until end of turn and attacks this combat if able.",
            ],
            |d, t| {
                mentor(d);
                let def = t.grown("goblin_1_1_red");
                let goblin = two(Two::TokensAttackThisCombat { def, n: 1 });
                on(d, When::BeginCombatYourTurn, vec![], vec![goblin]);
            },
        ),
        "Seeker of Slaanesh" => s(
            &["Allure of Slaanesh — Each opponent must attack with at least one creature each combat if able."],
            |d, _| rule(d, Rule::OneMustAttack(Players::YourOpponents)),
        ),
        "Ravener" => s(
            &["Ravenous", "When this creature enters, target creature attacks target opponent this turn if able."],
            |d, _| {
                d.enters_with_x_counters = true;
                conditional(d, When::Enters, Condition::XAtLeast(5), vec![], vec![draw(1)]);
                let must = this_turn(Rule::MustAttack(These::THIS, Goal::SlotPlayer(1)));
                on(d, When::Enters, vec![CREATURE, OPPONENT], vec![must]);
            },
        ),
        "Dulcet Sirens" => s(
            &["{U}, {T}: Target creature attacks target opponent this turn if able.", "Morph {U}"],
            |d, _| {
                let must = this_turn(Rule::MustAttack(These::THIS, Goal::SlotPlayer(1)));
                activated(d, "{U}", true, vec![CREATURE, OPPONENT], vec![must]);
                d.morph = ManaCost::parse("{U}");
            },
        ),
        "Slipstream Eel" => s(
            &["This creature can't attack unless defending player controls an Island.", "Cycling {1}{U}"],
            |d, _| {
                rule(d, Rule::NeedsDefenderToControl(These::THIS, "Island"));
                let n = activated(d, "{1}{U}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Basandra, Battle Seraph" => s(
            &["Players can't cast spells during combat.", "{R}: Target creature attacks this turn if able."],
            |d, _| {
                let quiet = Rule::CantCast(Players::Each, Spells::Any);
                d.mana_ext.w4c_restrict.rules.push((RuleWhen::If(Holds::DuringCombat), quiet));
                let must = this_turn(Rule::MustAttack(These::THIS, Goal::Any));
                activated(d, "{R}", false, vec![CREATURE], vec![must]);
            },
        ),
        "Wakestone Gargoyle" => s(
            &["{1}{W}: Creatures you control with defender can attack this turn as though they didn't have defender."],
            |d, _| {
                let walls = These::that(Whose::Yours, Which::With(Keywords::DEFENDER));
                let go = makes(Rule::IgnoresDefender(walls), OnWhat::Nothing, Until::EndOfTurn);
                activated(d, "{1}{W}", false, vec![], vec![go]);
            },
        ),
        "Walking Bulwark" => s(
            &["{2}: Until end of turn, target creature with defender gains haste, can attack as though it didn't have defender, and assigns combat damage equal to its toughness rather than its power. Activate only as a sorcery."],
            |d, _| {
                let wall = Filter { creature_needs_defender: true, ..CREATURE };
                let effects = vec![
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                    this_turn(Rule::IgnoresDefender(These::THIS)),
                    this_turn(Rule::AssignsByToughness(These::THIS)),
                ];
                let n = activated(d, "{2}", false, vec![wall], effects);
                d.activated[n].sorcery = true;
            },
        ),
        // ---- blocking ----
        "Peema Aether-Seer" => s(
            &[
                "When this creature enters, you get an amount of {E}  equal to the greatest power among creatures you control.",
                "Pay {E}{E}{E}: Target creature blocks this turn if able.",
            ],
            |d, _| {
                let power = N::Greatest(Stat::Power, W::You, What::CREATURE);
                on(d, When::Enters, vec![], vec![W3cAEffect::Run(power, Do::Energy).effect()]);
                let must = this_turn(Rule::MustBlock(These::THIS));
                let n = activated(d, "", false, vec![CREATURE], vec![must]);
                d.activated[n].lppa_energy = 3;
            },
        ),
        "Sidar Kondo of Jamuraa" => s(
            &[
                "Flanking",
                "Creatures your opponents control without flying or reach can't block creatures with power 2 or less.",
                "Partner",
            ],
            |d, _| {
                // Flanking (CR 702.25a).
                let weaker = two(Two::PumpEventCreature { power: -1, toughness: -1 });
                on(d, When::W4cRestrictFlanking, vec![], vec![weaker]);
                let grounded = Which::WithNone(Keywords::FLYING.with(Keywords::REACH));
                let small = These::that(Whose::Anyone, Which::PowerAtMost(2));
                rule(d, Rule::CantBlockThese(These::that(Whose::Opponents, grounded), small));
            },
        ),
        "Azure Fleet Admiral" => s(
            &[
                "When this creature enters, you become the monarch.",
                "This creature can't be blocked by creatures the monarch controls.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                rule(d, Rule::CantBeBlockedBy(These::THIS, By::TheMonarchs));
            },
        ),
        "Departed Deckhand" => s(
            &[
                "When this creature becomes the target of a spell, sacrifice it.",
                "This creature can't be blocked except by Spirits.",
                "{3}{U}: Another target creature you control can't be blocked this turn except by Spirits.",
            ],
            |d, _| {
                // As its controller, and only while they still control it (CR 701.21a).
                let sacrifice = W3cBEffect::Must {
                    who: W3cBWho::You,
                    act: W3cBAct::SacrificeSource,
                    then: &[],
                    otherwise: &[],
                };
                on(d, When::BecomesTargetOfSpell, vec![], vec![Effect::LaneW3cB(sacrifice)]);
                let ghostly = Rule::CantBeBlockedBy(These::THIS, By::NotSubtype("Spirit"));
                rule(d, ghostly);
                let other = Filter { other: true, ..YOUR_CREATURE };
                activated(d, "{3}{U}", false, vec![other], vec![this_turn(ghostly)]);
            },
        ),
        "Silhana Ledgewalker" => s(&["This creature can't be blocked except by creatures with flying."], |d, _| {
            rule(d, Rule::CantBeBlockedBy(These::THIS, By::Without(Keywords::FLYING)));
        }),
        "Frost Fair Lure Fish" => s(
            &[
                "When this creature enters, create two 1/1 blue Fish creature tokens and create two tapped Treasure tokens.",
                "Fish you control have haste and can't be blocked by Humans.",
                "Foretell {3}{U}{R}",
            ],
            |d, t| {
                let fish = Effect::CreateToken { who: Who::You, def: t.fish, n: 2 };
                let treasure = Effect::CreateTokensTapped { def: t.treasure, n: 2 };
                on(d, When::Enters, vec![], vec![fish, treasure]);
                static_on(d, Scope::This, false, Keywords::HASTE); // a Fish itself
                static_on(d, Scope::OtherYourSubtype("Fish"), false, Keywords::HASTE);
                let fish = These::that(Whose::Yours, Which::Subtype("Fish"));
                rule(d, Rule::CantBeBlockedBy(fish, By::Subtype("Human")));
                // Foretell (CR 702.143), as w3_l8.
                d.mana_ext.foretell = ManaCost::parse("{3}{U}{R}");
                let n = activated(d, "{2}", false, vec![], vec![]);
                d.activated[n].foretell = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Dauthi Horror" => s(&["This creature can't be blocked by white creatures."], |d, _| {
            rule(d, Rule::CantBeBlockedBy(These::THIS, By::Color(WHITE)));
        }),
        "Hooded Horror" => s(
            &["This creature can't be blocked as long as defending player controls the most creatures or is tied for the most."],
            |d, _| rule(d, Rule::CantBeBlockedBy(These::THIS, By::AnyIfDefenderHasMost)),
        ),
        "Razorjaw Oni" => s(&["Black creatures can't block."], |d, _| {
            let black = These::that(Whose::Anyone, Which::Color(BLACK));
            rule(d, Rule::CantBlock(black, Whom::Anyone));
        }),
        // A split card (CR 709), as pg_d4's.
        "Order // Chaos" => s(
            &["Exile target attacking creature.", "Split: Creatures can't block this turn."],
            |d, _| {
                spell(d, vec![Filter { attacking: true, ..CREATURE }], vec![Effect::Exile(0)]);
                omen(d, Ability::new(vec![], vec![none_block(These::ANYONES)]));
            },
        ),
        "Temur Charm" => s(
            &[
                "Choose one —",
                "• Target creature you control gets +1/+1 until end of turn. It fights target creature you don't control.",
                "• Counter target spell unless its controller pays {3}.",
                "• Creatures with power 3 or less can't block this turn.",
            ],
            |d, _| {
                let fight = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 1 },
                    Effect::FightBetween { a: 0, b: 1 },
                ];
                let small = These::that(Whose::Anyone, Which::PowerAtMost(3));
                modes(
                    d,
                    vec![
                        Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], fight),
                        Ability::new(vec![SPELL], vec![Effect::CounterUnlessPays(0, 3, 3)]),
                        Ability::new(vec![], vec![none_block(small)]),
                    ],
                );
            },
        ),
        "Stoneshock Giant" => s(
            &[
                "{6}{R}{R}: Monstrosity 3.",
                "When this creature becomes monstrous, creatures without flying your opponents control can't block this turn.",
            ],
            |d, _| {
                activated(d, "{6}{R}{R}", false, vec![], vec![two(Two::Monstrosity(3))]);
                let grounded = These::that(Whose::Opponents, Which::WithNone(Keywords::FLYING));
                on(d, When::LpHBecomesMonstrous, vec![], vec![none_block(grounded)]);
            },
        ),
        "Grappling Hook" => s(
            &[
                "Equipped creature has double strike.",
                "Whenever equipped creature attacks, you may have target creature block it this turn if able.",
                "Equip {4}",
            ],
            |d, _| {
                lane(d);
                attached(d, false, 0, 0, Keywords::DOUBLE_STRIKE);
                may(d, When::W4cRestrictEquippedCreatureAttacks, vec![CREATURE], vec![two(Two::BlocksEventCreature(0))]);
                equip(d, "{4}");
            },
        ),
        "Fumiko the Lowblood" => s(
            &[
                "Fumiko has bushido X, where X is the number of attacking creatures.",
                "Creatures your opponents control attack each combat if able.",
            ],
            |d, _| {
                // A creature can't both block and become blocked in one combat (CR 702.45a).
                for when in [When::Blocks, When::BecomesBlocked] {
                    on(d, when, vec![], vec![two(Two::PumpSourcePerAttacker)]);
                }
                rule(d, Rule::MustAttack(These::OPPONENTS, Goal::Any));
            },
        ),
        "Nick Valentine, Private Eye" => s(
            &[
                "Nick Valentine can't be blocked except by artifact creatures.",
                "Whenever Nick Valentine or another artifact creature you control dies, you may investigate.",
            ],
            |d, t| {
                rule(d, Rule::CantBeBlockedBy(These::THIS, By::NotArtifact));
                let other = W3cWhich { other: true, artifact: true, yours: Some(true), ..W3cWhich::CREATURE };
                for when in [When::Dies, When::W3cC(W3cWhen::Dies(other))] {
                    may(d, when, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
                }
            },
        ),
        "Become the Pilot" => s(
            &[
                "Enchant noncommander creature",
                "You control enchanted creature.",
                "Enchanted creature gets +2/+2 and can't be blocked unless it's attacking its owner or a permanent its owner controls.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter { lppa_not_commander: true, ..CREATURE }], vec![]);
                d.controls_enchanted = true;
                attached(d, false, 2, 2, Keywords::NONE);
                let it = These::all(Whose::Attached);
                rule(d, Rule::CantBeBlockedBy(it, By::AnyUnlessAttackingItsOwner));
            },
        ),
        "Run for Your Life" => s(
            &[
                "One or two target creatures each gain haste until end of turn. They can't be blocked this turn except by creatures with haste.",
                "Escape—{2}{U}{R}, Exile four other cards from your graveyard.",
            ],
            |d, _| {
                let mut a = up_to(vec![CREATURE; 2], hasty_escape(2));
                a.min_targets = Some(1);
                d.spell = Some(a);
                d.mana_ext.escape = Some((ManaCost::parse("{2}{U}{R}").expect("cost"), 4, 0));
            },
        ),
        "Agility Bobblehead" => s(
            &[
                "{T}: Add one mana of any color.",
                "{3}, {T}: Up to X target creatures you control each gain haste until end of turn and can't be blocked this turn except by creatures with haste, where X is the number of Bobbleheads you control as you activate this ability.",
            ],
            |d, _| {
                lane(d);
                d.mana = Some(ManaSource::of(&Color::ALL));
                let yours = Filter { up_to_x: true, ..YOUR_CREATURE };
                let n = activated(d, "{3}", true, vec![yours; 40], hasty_escape(40));
                d.activated[n].ability.min_targets = Some(0);
                d.mana_ext.w4c_restrict.activation_x = Some((n as u8, "Bobblehead"));
            },
        ),
        "Hazezon, Shaper of Sand" => s(
            &[
                "Desertwalk",
                "You may play Desert lands from your graveyard.",
                "Whenever a Desert you control enters, create two 1/1 red, green, and white Sand Warrior creature tokens.",
            ],
            |d, t| {
                rule(d, Rule::CantBeBlockedBy(These::THIS, By::AnyIfDefenderControls("Desert")));
                // As Titania, Nature's Force (w3_c_e).
                d.zones.w3c_e.ways = vec![W3cEWay { cards: W3cECards::Subtype("Desert"), lands: true, ..W3cEWay::NONE }];
                let warriors = Effect::CreateToken { who: Who::You, def: t.grown("sand_warrior_1_1_red_green_white"), n: 2 };
                on(d, When::SubtypeYouControlEnters("Desert"), vec![], vec![warriors]);
            },
        ),
        "MacCready, Lamplight Mayor" => s(
            &[
                "Whenever a creature you control with power 2 or less attacks, it gains skulk until end of turn.",
                "Whenever a creature with power 4 or greater attacks you, its controller loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                lane(d);
                let skulk = makes(Rule::Skulk(These::THIS), OnWhat::EventCreature, Until::EndOfTurn);
                on(d, When::W4cRestrictYourCreatureAttacks(2), vec![], vec![skulk]);
                let drain = vec![two(Two::EventControllerLoses(2)), Effect::GainLife { who: Who::You, n: 2 }];
                on(d, When::W4cRestrictCreatureAttacksYou(4), vec![], drain);
            },
        ),
        "The Motherlode, Excavator" => s(
            &[
                "When The Motherlode enters, choose target opponent. You get an amount of {E}  equal to the number of nonbasic lands that player controls.",
                "Whenever The Motherlode attacks, you may pay {E}{E}{E}{E}. When you do, destroy target nonbasic land defending player controls, and creatures that player controls without flying can't block this turn.",
            ],
            |d, _| {
                lane(d);
                let theirs = N::Permanents(W::Slot(0), What { nonbasic: true, ..What::LAND });
                on(d, When::Enters, vec![OPPONENT], vec![W3cAEffect::Run(theirs, Do::Energy).effect()]);
                // It keeps the defending player (CR 508.5), whatever happens to The Motherlode.
                const WHEN_YOU_DO: Effect = Effect::LaneW4cRestrict(W4cRestrictEffect::Two(Two::Reflexive(2)));
                let pay = W3cHEffect::MayPayEnergy { n: W3cHCount::Fixed(4), then: &[WHEN_YOU_DO] };
                on(d, When::Attacks, vec![], vec![Effect::LaneW3cH(pay)]);
                let land = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    nonbasic: true,
                    controller: Controller::Opponent,
                    mp_that_player: true,
                    ..Filter::ANY
                };
                let grounded = two(Two::SlotsControllerCantBlockWithout { slot: 0, keywords: Keywords::FLYING });
                on(d, When::Never, vec![land], vec![grounded, Effect::Destroy(0)]); // trigger 2: "when you do"
            },
        ),
        "Assault Formation" => s(
            &[
                "Each creature you control assigns combat damage equal to its toughness rather than its power.",
                "{G}: Target creature with defender can attack this turn as though it didn't have defender.",
                "{2}{G}: Creatures you control get +0/+1 until end of turn.",
            ],
            |d, _| {
                rule(d, Rule::AssignsByToughness(These::YOURS));
                let wall = Filter { creature_needs_defender: true, ..CREATURE };
                activated(d, "{G}", false, vec![wall], vec![this_turn(Rule::IgnoresDefender(These::THIS))]);
                let on = On::Each(W::You, What::CREATURE);
                let grow = W3cAEffect::Run(N::Fixed(1), Do::Pump { on, power: 0, toughness: 1 });
                activated(d, "{2}{G}", false, vec![], vec![grow.effect()]);
            },
        ),
        "Baldin, Century Herdmaster" => s(
            &[
                "During your turn, each creature assigns combat damage equal to its toughness rather than its power.",
                "Whenever Baldin attacks, up to one hundred target creatures each get +0/+X until end of turn, where X is the number of cards in your hand.",
            ],
            |d, _| {
                let tough = Rule::AssignsByToughness(These::ANYONES);
                d.mana_ext.w4c_restrict.rules.push((RuleWhen::If(Holds::YourTurn), tough));
                let grow = |slot| {
                    let pump = Do::Pump { on: On::Slot(slot), power: 0, toughness: 1 };
                    W3cAEffect::Run(N::Hand(W::You), pump).effect()
                };
                let ability = up_to(vec![CREATURE; 100], (0..100).map(grow).collect());
                d.triggers.push(Trigger { when: When::Attacks, ability });
            },
        ),
        "Bast, Panther Goddess" => s(
            &[
                "Bast can't attack or block unless you control three or more creatures.",
                "Whenever you attack, target attacking creature gets +X/+X until end of turn, where X is the number of creatures you control.",
            ],
            |d, _| {
                let unless = RuleWhen::Unless(Holds::CreaturesAtLeast(3));
                for r in [Rule::CantAttack(These::THIS, Whom::Anyone), Rule::CantBlock(These::THIS, Whom::Anyone)] {
                    d.mana_ext.w4c_restrict.rules.push((unless, r));
                }
                let pump = Do::Pump { on: On::Slot(0), power: 1, toughness: 1 };
                let pump = W3cAEffect::Run(N::Permanents(W::You, What::CREATURE), pump).effect();
                on(d, When::YouAttack, vec![Filter { attacking: true, ..CREATURE }], vec![pump]);
            },
        ),
        "Pursued Whale" => s(
            &[
                "When this creature enters, each opponent creates a 1/1 red Pirate creature token with \"This token can't block\" and \"Creatures you control attack each combat if able.\"",
                "Spells your opponents cast that target this creature cost {3} more to cast.",
            ],
            |d, t| {
                let def = t.grown("pirate_1_1_red_cant_block_yours_attack");
                let pirates = Do::Tokens { who: W::Opponents, def };
                on(d, When::Enters, vec![], vec![W3cAEffect::Run(N::Fixed(1), pirates).effect()]);
                d.lp_p.targeted_tax = 3;
            },
        ),
        "Doomed Artisan" => s(
            &[
                "Sculptures you control can't attack or block.",
                "At the beginning of your end step, create a colorless Sculpture artifact creature token with \"This token's power and toughness are each equal to the number of Sculptures you control.\"",
            ],
            |d, t| {
                let sculptures = These::that(Whose::Yours, Which::Subtype("Sculpture"));
                rule(d, Rule::CantAttack(sculptures, Whom::Anyone));
                rule(d, Rule::CantBlock(sculptures, Whom::Anyone));
                let def = t.grown("sculpture_per_sculpture");
                let one = Effect::CreateToken { who: Who::You, def, n: 1 };
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![one]);
            },
        ),
        // ---- the rest ----
        "Rikku, Resourceful Guardian" => s(
            &[
                "Whenever you put one or more counters on a creature, until end of turn, that creature can't be blocked by creatures your opponents control.",
                "Steal — {1}, {T}: Move a counter from target creature an opponent controls onto target creature you control. Activate only as a sorcery.",
            ],
            |d, _| {
                lane(d);
                let slips = Rule::CantBeBlockedBy(These::THIS, By::YourOpponents);
                let slips = makes(slips, OnWhat::EventCreature, Until::EndOfTurn);
                on(d, When::W4cRestrictYouPutCountersOnCreature, vec![], vec![slips]);
                let shift = two(Two::MoveCounter { from: 0, to: 1 });
                let n = activated(d, "{1}", true, vec![OPP_CREATURE, YOUR_CREATURE], vec![shift]);
                d.activated[n].sorcery = true;
            },
        ),
        "Council of Reeds" => s(
            &[
                "The \"legend rule\" doesn't apply to creatures you control.",
                "At the beginning of combat on your turn, if you've cast a noncreature spell this turn, create a token that's a copy of Council of Reeds.",
            ],
            |d, _| {
                rule(d, Rule::NoLegendRule(These::that(Whose::Yours, Which::Creature)));
                let copy = bolt_core::effect::W3cTokens::of(bolt_core::effect::W3cObjs::Source).effect();
                let cast = Condition::W3cC(bolt_core::effect::W3cIf::CastNoncreatureThisTurn);
                conditional(d, When::BeginCombatYourTurn, cast, vec![], vec![copy]);
            },
        ),
        "Furygale Flocking" => s(
            &[
                "This spell costs {1} less to cast for each instant and sorcery card in your graveyard.",
                "For each opponent, create two 3/3 blue and red Elemental creature tokens with flying that attack that opponent this turn if able. They gain haste until end of turn.",
            ],
            |d, t| {
                d.reduction = Some(Reduction::PerInstantSorceryInGraveyard);
                let def = t.grown("elemental_3_3_blue_red_flying");
                let flock = W4cRestrictEffect::TokensAttackEachOpponent { def, n: 2 };
                spell(d, vec![], vec![Effect::LaneW4cRestrict(flock)]);
            },
        ),
        "Summon: Yojimbo" => s(
            &[
                "I — Exile target artifact, enchantment, or tapped creature an opponent controls.",
                "II, III — Until your next turn, creatures can't attack you unless their controller pays {2} for each of those creatures.",
                "IV — Create X Treasure tokens, where X is the number of opponents who control a creature with power 4 or greater.",
            ],
            |d, t| {
                const WHAT: &[Is] = &[Is::Artifact, Is::Enchantment, Is::AllOf(&[Is::Creature, Is::Tapped])];
                let target = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    controller: Controller::Opponent,
                    w4c_p11: &[Is::AnyOf(WHAT)], // game/w4c_p11.rs
                    ..Filter::ANY
                };
                chapter(d, 1, Ability::new(vec![target], vec![Effect::Exile(0)]));
                for n in [2, 3] {
                    let tax = makes(Rule::AttackTax(2), OnWhat::Nothing, Until::YourNextTurn);
                    chapter(d, n, Ability::new(vec![], vec![tax]));
                }
                let big = What { creature: true, min_power: Some(4), ..What::ANY };
                let treasures = Do::Tokens { who: W::You, def: t.treasure };
                let count = W3cAEffect::Run(N::OpponentsControlling(big), treasures).effect();
                chapter(d, 4, Ability::new(vec![], vec![count]));
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts, for the reports and the load check.
pub const W4_C_RESTRICT2_SCRIPTED: &[&str] = &[
    "Silver Surfer, Galactus's Herald",
    "Legion Warboss",
    "Seeker of Slaanesh",
    "Ravener",
    "Dulcet Sirens",
    "Slipstream Eel",
    "Basandra, Battle Seraph",
    "Wakestone Gargoyle",
    "Walking Bulwark",
    "Peema Aether-Seer",
    "Sidar Kondo of Jamuraa",
    "Azure Fleet Admiral",
    "Departed Deckhand",
    "Silhana Ledgewalker",
    "Frost Fair Lure Fish",
    "Dauthi Horror",
    "Hooded Horror",
    "Razorjaw Oni",
    "Order // Chaos",
    "Temur Charm",
    "Stoneshock Giant",
    "Grappling Hook",
    "Fumiko the Lowblood",
    "Nick Valentine, Private Eye",
    "Become the Pilot",
    "Run for Your Life",
    "Agility Bobblehead",
    "Hazezon, Shaper of Sand",
    "MacCready, Lamplight Mayor",
    "The Motherlode, Excavator",
    "Assault Formation",
    "Baldin, Century Herdmaster",
    "Bast, Panther Goddess",
    "Pursued Whale",
    "Doomed Artisan",
    "Rikku, Resourceful Guardian",
    "Council of Reeds",
    "Furygale Flocking",
    "Summon: Yojimbo",
];
