//! Cards push 5, round 2, core lane oth4: the cards its pieces unlock (bolt-core game/w5c_oth4.rs):
//! damage prevention (statics, this-turn shields, "can't be prevented"), "plus N" damage, target
//! checks ("artifact or enchantment card", multicolored, colorless, "creature or planeswalker",
//! red or white, nonattacking) and "target creature becomes (un)prepared". Card text:
//! assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_oth4.rs (cards) and
//! tests/w5_core_oth4.rs (the pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w5c_small::W5cSmallKinds;
use bolt_core::{G13Effect, LpPaEffect, LpPbEffect, W5cOth4Check, W5cOth4Effect, W5cSmallEffect};

fn lane(e: W5cOth4Effect) -> Effect {
    Effect::LaneW5cOth4(e)
}

/// `f` with this lane's check.
const fn check(f: Filter, c: W5cOth4Check) -> Filter {
    Filter { w5c_oth4: c, ..f }
}

/// "target artifact or enchantment card from your graveyard".
const ART_OR_ENCH_CARD: Filter = check(
    graveyard_cards(false, Controller::You),
    W5cOth4Check::ArtifactOrEnchantmentCard,
);

/// A static: `power`/`toughness` and `keywords` for `scope`, as `condition` holds.
fn stat(
    scope: Scope,
    power: i32,
    toughness: i32,
    keywords: Keywords,
    condition: Option<StaticCondition>,
) -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition,
        power,
        toughness,
        keywords,
        set_colors: None,
        becomes_land: false,
    }
}

/// The lane's effects turn the lane on through the card's text.
fn uses_effects(d: &mut CardDef) {
    d.lp_pb.w5c_oth4.effects = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- prevention statics ----
        // Flying: its keyword line.
        "Seraph of the Sword" => s(&["Prevent all combat damage that would be dealt to this creature."], |d, _| {
            d.lp_pb.w5c_oth4.prevent_combat_to_self = true;
        }),
        // Defender and flying: keyword lines.
        "Fog Bank" => s(
            &["Prevent all combat damage that would be dealt to and dealt by this creature."],
            |d, _| {
                d.lp_pb.w5c_oth4.prevent_combat_to_self = true;
                d.lp_pb.w5c_oth4.prevent_combat_by_self = true;
            },
        ),
        "Emmara Tandris" => s(&["Prevent all damage that would be dealt to creature tokens you control."], |d, _| {
            d.lp_pb.w5c_oth4.prevent_to_your_creature_tokens = true;
        }),
        "The Wanderer" => s(
            &[
                "Prevent all noncombat damage that would be dealt to you and other permanents you control.",
                "\u{2212}2: Exile target creature with power 4 or greater.",
            ],
            |d, _| {
                d.lp_pb.w5c_oth4.prevent_noncombat_to_you_and_others = true;
                let big = Filter { creature_min_power: Some(4), ..CREATURE };
                loyalty(d, -2, Ability::new(vec![big], vec![Effect::Exile(0)]));
            },
        ),
        "Temple Altisaur" => s(
            &["If a source would deal damage to another Dinosaur you control, prevent all but 1 of that damage."],
            |d, _| d.lp_pb.w5c_oth4.all_but_one_to_other = Some("Dinosaur"),
        ),
        "Panther Habit" => s(
            &[
                "If equipped creature would be dealt damage, prevent that damage and put that many +1/+1 counters on it.",
                "Equip {2}",
            ],
            |d, _| {
                d.lp_pb.w5c_oth4.equipped_damage_becomes_counters = true;
                equip(d, "{2}");
            },
        ),
        // ---- prevention this turn ----
        // Vigilance: its keyword line. Lieutenant as Loyal Guardian's (pre_rc).
        "Loyal Unicorn" => s(
            &["Lieutenant \u{2014} At the beginning of combat on your turn, if you control your commander, prevent all combat damage that would be dealt to creatures you control this turn. Other creatures you control gain vigilance until end of turn."],
            |d, _| {
                uses_effects(d);
                let shield = lane(W5cOth4Effect::PreventCombatDamageToYoursThisTurn(None));
                let vigilance = Effect::PumpOthersAndGrant { power: 0, toughness: 0, keywords: Keywords::VIGILANCE };
                conditional(d, When::BeginCombatYourTurn, Condition::ControlCommander, vec![], vec![shield, vigilance]);
            },
        ),
        "Pack Leader" => s(
            &[
                "Other Dogs you control get +1/+1.",
                "Whenever this creature attacks, prevent all combat damage that would be dealt this turn to Dogs you control.",
            ],
            |d, _| {
                uses_effects(d);
                lord(d, "Dog");
                let shield = lane(W5cOth4Effect::PreventCombatDamageToYoursThisTurn(Some("Dog")));
                on(d, When::Attacks, vec![], vec![shield]);
            },
        ),
        "Chant of Vitu-Ghazi" => s(
            &[
                "Convoke",
                "Prevent all damage that would be dealt by creatures this turn. You gain life equal to the damage prevented this way.",
            ],
            |d, _| {
                uses_effects(d);
                d.mana_ext.convoke = true;
                spell(d, vec![], vec![lane(W5cOth4Effect::PreventDamageByCreaturesGainLife)]);
            },
        ),
        "Impractical Joke" => s(
            &["Damage can't be prevented this turn. Impractical Joke deals 3 damage to up to one target creature or planeswalker."],
            |d, _| {
                uses_effects(d);
                let fx = vec![lane(W5cOth4Effect::DamageCantBePreventedThisTurn), damage(3, Recipient::Target(0))];
                d.spell = Some(up_to(vec![CREATURE_OR_PLANESWALKER], fx));
            },
        ),
        // ---- "plus N" damage ----
        // Prowess as Bloodwater Entity's (w5_aa).
        "Tomik, Izzet Sparkmage" => s(
            &[
                "Prowess",
                "If a source you control would deal noncombat damage to an opponent or a permanent an opponent controls, it deals that much damage plus 1 instead.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                d.lp_pb.w5c_oth4.noncombat_plus_one = true;
            },
        ),
        // Reach: its keyword line.
        "Hawkeye, Young Avenger" => s(
            &["If a source you control would deal noncombat damage to an opponent or a permanent an opponent controls, instead it deals that much damage plus X, where X is Hawkeye's power."],
            |d, _| d.lp_pb.w5c_oth4.noncombat_plus_power = true,
        ),
        // Flash: its keyword line. The fire counters are its kind counters, as Astral Cornucopia's
        // charge counters (pg_t7).
        "Fated Firepower" => s(
            &[
                "This enchantment enters with X fire counters on it.",
                "If a source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus an amount of damage equal to the number of fire counters on this enchantment instead.",
            ],
            |d, _| {
                d.mana_ext.enters_with_x_kind_counters = true;
                d.lp_pb.w5c_oth4.plus_kind_counters = true;
            },
        ),
        // ---- target checks ----
        // Modes as Daily Bugle Reporters' (w3_s12).
        "White Widow, Free Agent" => s(
            &[
                "When White Widow enters, choose one \u{2014}",
                "\u{2022} Put a +1/+1 counter on each of up to two target creatures.",
                "\u{2022} Return target artifact or enchantment card from your graveyard to your hand.",
            ],
            |d, _| {
                let counters = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                let modes = vec![
                    up_to(vec![CREATURE; 2], counters),
                    Ability::new(vec![ART_OR_ENCH_CARD], vec![Effect::Bounce(0)]),
                ];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        "Hanna, Ship's Navigator" => s(
            &["{1}{W}{U}, {T}: Return target artifact or enchantment card from your graveyard to your hand."],
            |d, _| {
                activated(d, "{1}{W}{U}", true, vec![ART_OR_ENCH_CARD], vec![Effect::Bounce(0)]);
            },
        ),
        "Obscura Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Return target multicolored permanent card with mana value 3 or less from your graveyard to the battlefield tapped.",
                "\u{2022} Counter target instant or sorcery spell.",
                "\u{2022} Destroy target creature or planeswalker with mana value 3 or less.",
            ],
            |d, _| {
                let card = Filter {
                    permanent_cards: true,
                    max_mana_value: Some(3),
                    ..check(graveyard_cards(false, Controller::You), W5cOth4Check::Multicolored)
                };
                let instant_or_sorcery = Filter { spell_instant_or_sorcery: true, ..SPELL };
                let small = Filter { max_mana_value: Some(3), ..CREATURE_OR_PLANESWALKER };
                modes(
                    d,
                    vec![
                        Ability::new(vec![card], vec![Effect::ReanimateTapped(0)]),
                        Ability::new(vec![instant_or_sorcery], vec![Effect::Counter(0)]),
                        Ability::new(vec![small], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        // One ability per mode, each with the whole cost, as Cankerbloom's (pg_t7).
        "Goblin Cratermaker" => s(
            &[
                "{1}, Sacrifice this creature: Choose one \u{2014}",
                "\u{2022} This creature deals 2 damage to target creature.",
                "\u{2022} Destroy target colorless nonland permanent.",
            ],
            |d, _| {
                let colorless = check(OPP_NONLAND.controlled_by(Controller::Any), W5cOth4Check::Colorless);
                for (targets, effects) in [
                    (vec![CREATURE], vec![damage(2, Recipient::Target(0))]),
                    (vec![colorless], vec![Effect::Destroy(0)]),
                ] {
                    let n = activated(d, "{1}", false, targets, effects);
                    d.activated[n].sacrifice_self = true;
                }
            },
        ),
        "Launch Mishap" => s(
            &["Counter target creature or planeswalker spell. Create a 1/1 colorless Thopter artifact creature token with flying."],
            |d, t| {
                let spell_cp = check(SPELL, W5cOth4Check::CreatureOrPlaneswalker);
                let thopter = Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 };
                spell(d, vec![spell_cp], vec![Effect::Counter(0), thopter]);
            },
        ),
        // The bite as Ram Through's (pg_grow_r3_pd); losing abilities as Merfolk Trickster's (w5_z).
        "Flourishing Grapple" => s(
            &["Target creature or planeswalker an opponent controls that's red or white loses all abilities until end of turn. Target creature you control deals damage equal to its power to that permanent."],
            |d, _| {
                let theirs = check(
                    CREATURE_OR_PLANESWALKER.controlled_by(Controller::Opponent),
                    W5cOth4Check::RedOrWhite,
                );
                let lose = Effect::LaneW5cSmall(W5cSmallEffect::LoseAllAbilitiesEot(0));
                spell(d, vec![theirs, YOUR_CREATURE], vec![lose, Effect::Bite { from: 1, to: 0 }]);
            },
        ),
        // Flash, reach and vigilance: keyword lines. "You may tap him. When you do" as The Fire
        // Nation Drill's (w3_s17).
        "Spider-Man, To the Rescue" => s(
            &["No One Dies! \u{2014} When Spider-Man enters, you may tap him. When you do, another target nonattacking creature you control gains indestructible until end of turn."],
            |d, _| {
                let mut tap = Ability::new(vec![], vec![Effect::TapSelf, Effect::Reflexive(1)]).optional();
                tap.condition = Some(Condition::SourceUntapped);
                d.triggers.push(Trigger { when: When::Enters, ability: tap });
                let other = check(Filter { other: true, ..YOUR_CREATURE }, W5cOth4Check::Nonattacking);
                let indestructible = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                on(d, When::Never, vec![other], vec![indestructible]);
            },
        ),
        // Empower Jace as Fatehold Charm's (pg_grow_r13_pb).
        "Rewrite Regrets" => s(
            &[
                "Return target creature or planeswalker card with mana value 6 or less from your graveyard to the battlefield.",
                "Empower Jace 2.",
            ],
            |d, t| {
                let card = Filter {
                    max_mana_value: Some(6),
                    ..check(graveyard_cards(false, Controller::You), W5cOth4Check::CreatureOrPlaneswalker)
                };
                let jace = Effect::LaneLpPb(LpPbEffect::G13(G13Effect::EmpowerJace { n: 2, def: t.grown("jace_empower") }));
                spell(d, vec![card], vec![Effect::Reanimate(0), jace]);
            },
        ),
        // ---- prepare a target ----
        // "Choose up to one" as Ertai Resurrected's (pg_p3_wizards).
        "Biblioplex Tomekeeper" => s(
            &[
                "When this creature enters, choose up to one \u{2014}",
                "\u{2022} Target creature becomes prepared.",
                "\u{2022} Target creature becomes unprepared.",
            ],
            |d, _| {
                uses_effects(d);
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![CREATURE], vec![lane(W5cOth4Effect::BecomePrepared(0))]),
                        Ability::new(vec![CREATURE], vec![lane(W5cOth4Effect::BecomeUnprepared(0))]),
                        Ability::new(vec![], vec![]), // "up to one": none
                    ],
                );
            },
        ),
        // The mana ability as Rishadan Port's (w5_ac).
        "Skycoach Waypoint" => s(&["{T}: Add {C}.", "{3}, {T}: Target creature becomes prepared."], |d, _| {
            uses_effects(d);
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            activated(d, "{3}", true, vec![CREATURE], vec![lane(W5cOth4Effect::BecomePrepared(0))]);
        }),
        // ---- scopes and a static condition ----
        // Flying: its keyword line.
        "Harmonious Archon" => s(
            &[
                "Non-Archon creatures have base power and toughness 3/3.",
                "When this creature enters, create two 1/1 white Human creature tokens.",
            ],
            |d, t| {
                uses_effects(d); // the base P/T hook (game.rs `base_pt_set`) reads the lane
                let base = Static {
                    base_pt: Some((3, 3)),
                    ..stat(Scope::W5cOth4NonSubtypeCreatures("Archon"), 0, 0, Keywords::NONE, None)
                };
                d.statics.push(base);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.human, n: 2 }]);
            },
        ),
        "On the Shoulders of Giants" => s(&["Historic creatures you control have flying."], |d, _| {
            static_on(d, Scope::W5cOth4YourHistoricCreatures, false, Keywords::FLYING);
        }),
        "Kirri, Talented Sprout" => s(
            &[
                "Other Plants and Treefolk you control get +2/+0.",
                "At the beginning of each of your postcombat main phases, return target Plant, Treefolk, or land card from your graveyard to your hand.",
            ],
            |d, _| {
                let plants: &'static [&'static str] = &["Plant", "Treefolk"];
                d.statics.push(stat(Scope::W5cOth4OtherYourAnyOf(plants), 2, 0, Keywords::NONE, None));
                let card = check(graveyard_cards(false, Controller::You), W5cOth4Check::LandOrAnyOf(plants));
                on(d, When::PostcombatMainYourTurn, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        // "Can't be blocked by power 2 or less" as Steel Leaf Champion's (pre_pa).
        "Bristlebane Outrider" => s(
            &[
                "This creature can't be blocked by creatures with power 2 or less.",
                "As long as another creature entered the battlefield under your control this turn, this creature gets +2/+0.",
            ],
            |d, _| {
                uses_effects(d);
                d.not_blocked_by_power_at_most = Some(2);
                let entered = Some(StaticCondition::W5cOth4OtherCreatureEntered);
                d.statics.push(stat(Scope::This, 2, 0, Keywords::NONE, entered));
            },
        ),
        // Exile instead of a graveyard next to Rest in Peace's (game.rs `move_to`).
        "Dryad Militant" => s(
            &["If an instant or sorcery card would be put into a graveyard from anywhere, exile it instead."],
            |d, _| d.lp_pb.w5c_oth4.exile_instant_sorcery_cards = true,
        ),
        // ---- small effects ----
        "Panther Pounce" => s(
            &["Target player investigates. Target creature gets +1/+0 and gains flying until end of turn. Untap it."],
            |d, t| {
                uses_effects(d);
                let fx = vec![
                    lane(W5cOth4Effect::TargetPlayerInvestigates { slot: 0, def: t.clue }),
                    Effect::Pump { slot: 1, power: 1, toughness: 0 },
                    Effect::Grant { slot: 1, keywords: Keywords::FLYING },
                    Effect::UntapTarget(1),
                ];
                spell(d, vec![Filter::PLAYER, CREATURE], fx);
            },
        ),
        "Live Long and Prosper" => s(
            &[
                "This spell can't be countered.",
                "Double your life total. Draw cards equal to the number of cards in your hand. You have no maximum hand size until your next turn.",
            ],
            |d, _| {
                uses_effects(d);
                d.uncounterable = true;
                spell(d, vec![], vec![lane(W5cOth4Effect::DoubleLifeDrawHandNoMaximum)]);
            },
        ),
        // Tiered as Tifa's Limit Break (pg_d1); the top-or-bottom as Moonsnare Prototype's Tuck.
        "Ice Magic" => s(
            &[
                "Tiered",
                "\u{2022} Blizzard \u{2014} {0} \u{2014} Return target creature to its owner's hand.",
                "\u{2022} Blizzara \u{2014} {2} \u{2014} Target creature's owner puts it on their choice of the top or bottom of their library.",
                "\u{2022} Blizzaga \u{2014} {5}{U} \u{2014} Target creature's owner shuffles it into their library.",
            ],
            |d, _| {
                uses_effects(d);
                d.modes = vec![
                    Ability::new(vec![CREATURE], vec![Effect::Bounce(0)]),
                    Ability::new(vec![CREATURE], vec![Effect::Tuck(0)]),
                    Ability::new(vec![CREATURE], vec![lane(W5cOth4Effect::ShuffleIntoOwnersLibrary(0))]),
                ];
                d.mode_costs = ["{0}", "{2}", "{5}{U}"].map(|c| ManaCost::parse(c).expect("cost")).to_vec();
            },
        ),
        // ---- searches ----
        "Mystical Teachings" => s(
            &[
                "Search your library for an instant card or a card with flash, reveal it, put it into your hand, then shuffle.",
                "Flashback {5}{B}",
            ],
            |d, _| {
                d.flashback = ManaCost::parse("{5}{B}");
                spell(d, vec![], vec![search(SearchFor::W5cOth4InstantOrFlash, SearchTo::Hand)]);
            },
        ),
        // Lane small3's kinds: a planeswalker card.
        "Loyal Tutor" => s(
            &["Search your library for a planeswalker card, reveal it, then shuffle and put that card on top."],
            |d, _| {
                let walker = W5cSmallKinds { planeswalker: true, ..W5cSmallKinds::default() };
                spell(d, vec![], vec![search(SearchFor::W5cSmallAnyOf(walker), SearchTo::Top)]);
            },
        ),
        // ---- prepare ----
        // Prepare as Emeritus of Abundance (w3_l11); "for each opponent" as Darksteel Splicer's.
        "Eccentric Pestfinder" => s(
            &["At the beginning of each end step, if you gained life this turn, this creature becomes prepared."],
            |d, t| {
                d.prepare.card = true;
                d.omen = Some(bolt_core::Omen {
                    name: "Turn Stones".into(),
                    cost: ManaCost::parse("{B}{G}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![], vec![Effect::LaneLpPa(LpPaEffect::CreateTokenPerOpponent(t.pest))]),
                });
                let when = When::EndStep { your_turn_only: false };
                let prepared = vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)];
                conditional(d, when, Condition::YouGainedLifeThisTurn, vec![], prepared);
            },
        ),
        _ => None,
    }
}

/// The cards this lane scripts.
pub const W5_OTH4_SCRIPTED: &[&str] = &[
    "Seraph of the Sword",
    "Fog Bank",
    "Emmara Tandris",
    "The Wanderer",
    "Temple Altisaur",
    "Panther Habit",
    "Loyal Unicorn",
    "Pack Leader",
    "Chant of Vitu-Ghazi",
    "Impractical Joke",
    "Tomik, Izzet Sparkmage",
    "Hawkeye, Young Avenger",
    "Fated Firepower",
    "White Widow, Free Agent",
    "Hanna, Ship's Navigator",
    "Obscura Charm",
    "Goblin Cratermaker",
    "Launch Mishap",
    "Flourishing Grapple",
    "Spider-Man, To the Rescue",
    "Rewrite Regrets",
    "Biblioplex Tomekeeper",
    "Skycoach Waypoint",
    "Harmonious Archon",
    "On the Shoulders of Giants",
    "Kirri, Talented Sprout",
    "Bristlebane Outrider",
    "Dryad Militant",
    "Panther Pounce",
    "Live Long and Prosper",
    "Ice Magic",
    "Mystical Teachings",
    "Loyal Tutor",
    "Eccentric Pestfinder",
];
