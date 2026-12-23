//! Cards push 3, Standard lane S16: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s16.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{EntryDoubler, LpBEffect, LpPdEffect};

/// Station (CR 702.184) as Borg Scout Sphere: the player names the other creature to tap; its
/// power in charge counters, only as a sorcery. An artifact creature at `at`+.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

fn crew(d: &mut CardDef, power: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[n].crew = power;
}

fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

fn exhaust(d: &mut CardDef, cost: &str, tap: bool, targets: Vec<Filter>, effects: Vec<Effect>) {
    let n = activated(d, cost, tap, targets, effects);
    d.activated[n].exhaust = true;
}

/// Job select: a 1/1 colorless Hero token, then attach the source to it; the equipped creature is
/// also a `job`.
fn job_select(d: &mut CardDef, t: &Tokens, job: &'static str) {
    let hero = Effect::LaneLpB(LpBEffect::CreateTokenAttachSource(t.hero));
    on(d, When::Enters, vec![], vec![hero]);
    d.lp_b.equipped_subtype = Some(job);
}

fn token(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

fn each_opponent_discards() -> Effect {
    Effect::Discard {
        who: Who::EachOpponent,
        n: 1,
    }
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn grant(slot: u8, keywords: Keywords) -> Effect {
    Effect::Grant { slot, keywords }
}

fn pump(power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot: 0,
        power,
        toughness,
    }
}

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
        // ---- spm ----
        "Shriek, Treblemaker" => s(
            &[
                "At the beginning of your first main phase, you may discard a card. When you do, target creature can't block this turn.",
                "Sonic Blast — Whenever a creature an opponent controls dies, Shriek deals 1 damage to that player.",
            ],
            |d, _| {
                let may = vec![Effect::MayDiscardThen, Effect::Reflexive(2)];
                on(d, When::FirstMainPhaseYourTurn, vec![], may);
                on(d, When::OpponentCreatureDies, vec![], vec![damage(1, Recipient::OpponentThatPlayer)]);
                on(d, When::Never, vec![CREATURE], vec![grant(0, Keywords::CANT_BLOCK)]);
            },
        ),
        "Mysterio's Phantasm" => s(&["Whenever this creature attacks, mill a card."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::Mill { who: Who::You, n: 1 }]);
        }),
        "Masked Meower" => s(&["Discard a card, Sacrifice this creature: Draw a card."], |d, _| {
            let n = activated(d, "", false, vec![], vec![draw(1)]);
            d.activated[n].discard_any_card = true;
            d.activated[n].sacrifice_self = true;
        }),
        "Kapow!" => s(
            &["Put a +1/+1 counter on target creature you control. It fights target creature an opponent controls."],
            |d, _| {
                let fx = vec![Effect::Counters { slot: 0, n: 1 }, Effect::FightBetween { a: 0, b: 1 }];
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], fx);
            },
        ),
        "Passenger Ferry" => s(
            &[
                "Whenever this Vehicle attacks, you may pay {U}. When you do, another target attacking creature can't be blocked this turn.",
                "Crew 2",
            ],
            |d, _| {
                let may = vec![Effect::MayPay(ManaCost::parse("{U}").expect("cost")), Effect::Reflexive(1)];
                on(d, When::Attacks, vec![], may);
                let other = Filter { attacking: true, other: true, ..CREATURE };
                on(d, When::Never, vec![other], vec![grant(0, Keywords::UNBLOCKABLE)]);
                crew(d, 2);
            },
        ),
        "University Campus" => s(
            &["This land enters tapped.", "{T}: Add {W} or {U}.", "{4}, {T}: Surveil 1."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
                activated(d, "{4}", true, vec![], vec![Effect::Surveil { n: 1 }]);
            },
        ),
        // ---- eoe ----
        "Lumen-Class Frigate" => s(
            &["Station", "2+ | Other creatures you control get +1/+1.", "12+ | Flying, lifelink"],
            |d, _| {
                station(d, 12);
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                st.condition = Some(StaticCondition::KindCountersAtLeast(2));
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::LIFELINK);
            },
        ),
        "Starfield Vocalist" => s(
            &[
                "If a permanent entering the battlefield causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time.",
                "Warp {1}{U}",
            ],
            |d, _| {
                d.entering_triggers_again = Some(EntryDoubler::Permanent);
                d.warp = ManaCost::parse("{1}{U}");
            },
        ),
        "Mechan Navigator" => s(
            &["Whenever this creature becomes tapped, draw a card, then discard a card."],
            |d, _| on(d, When::BecomesTapped, vec![], vec![draw(1), discard(1)]),
        ),
        "Uthros Scanship" => s(
            &["When this Spacecraft enters, draw two cards, then discard a card.", "Station", "8+ | Flying"],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(2), discard(1)]);
                station(d, 8);
                d.keywords = d.keywords.with(Keywords::FLYING);
            },
        ),
        "Molecular Modifier" => s(
            &["At the beginning of combat on your turn, target creature you control gets +1/+0 and gains first strike until end of turn."],
            |d, _| {
                on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], vec![pump(1, 0), grant(0, Keywords::FIRST_STRIKE)]);
            },
        ),
        "Atmospheric Greenhouse" => s(
            &[
                "When this Spacecraft enters, put a +1/+1 counter on each creature you control.",
                "Station",
                "8+ | Flying, trample",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
                station(d, 8);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::TRAMPLE);
            },
        ),
        "Hemosymbic Mite" => s(
            &["Whenever this creature becomes tapped, another target creature you control gets +X/+X until end of turn, where X is this creature's power."],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                on(d, When::BecomesTapped, vec![other], vec![Effect::PumpBySourcePower(0)]);
            },
        ),
        "Squire's Lightblade" => s(
            &[
                "When this Equipment enters, attach it to target creature you control. That creature gains first strike until end of turn.",
                "Equipped creature gets +1/+0.",
                "Equip {3}",
            ],
            |d, _| {
                let fx = vec![Effect::Attach { slot: 0 }, grant(0, Keywords::FIRST_STRIKE)];
                on(d, When::Enters, vec![YOUR_CREATURE], fx);
                attached(d, false, 1, 0, Keywords::NONE);
                equip(d, "{3}");
            },
        ),
        "Kavaron Turbodrone" => s(
            &["{T}: Target creature you control gets +1/+1 and gains haste until end of turn. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "", true, vec![YOUR_CREATURE], vec![pump(1, 1), grant(0, Keywords::HASTE)]);
                d.activated[n].sorcery = true;
            },
        ),
        "Icecave Crasher" => s(
            &["Landfall — Whenever a land you control enters, this creature gets +1/+0 until end of turn."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]),
        ),
        "Nutrient Block" => s(
            &[
                "{2}, {T}, Sacrifice this artifact: You gain 3 life.",
                "When this artifact is put into a graveyard from the battlefield, draw a card.",
            ],
            |d, _| {
                let n = activated(d, "{2}", true, vec![], vec![gain(3)]);
                d.activated[n].sacrifice_self = true;
                on(d, When::Dies, vec![], vec![draw(1)]);
            },
        ),
        // ---- fin ----
        "Machinist's Arsenal" => s(
            &[
                "Job select",
                "Equipped creature gets +2/+2 for each artifact you control and is an Artificer in addition to its other types.",
                "Machina — Equip {4}",
            ],
            |d, t| {
                job_select(d, t, "Artificer");
                attached(d, false, 2, 2, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerArtifactYouControl);
                equip(d, "{4}");
            },
        ),
        "Summon: G.F. Cerberus" => s(
            &[
                "I — Surveil 1.",
                "II — Double — When you next cast an instant or sorcery spell this turn, copy it. You may choose new targets for the copy.",
                "III — Triple — When you next cast an instant or sorcery spell this turn, copy it twice. You may choose new targets for the copies.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![], vec![Effect::Surveil { n: 1 }]));
                chapter(d, 2, Ability::new(vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(3)]));
                chapter(d, 3, Ability::new(vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(4)]));
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets, Effect::CopySpellNewTargets]);
            },
        ),
        "Balamb Garden, SeeD Academy // Balamb Garden, Airborne" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G} or {U}.",
                "{5}{G}{U}, {T}: Transform this land. This ability costs {1} less to activate for each other Town you control.",
                "Back: Whenever Balamb Garden attacks, draw a card.",
                "Back: Crew 1",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
                // "each other Town": this land is a Town itself, so one more generic mana and one
                // less for every Town.
                let n = activated(d, "{6}{G}{U}", true, vec![], vec![Effect::TransformSelf]);
                d.activated[n].lppb_less_per_subtype = Some("Town");
                let b = d.back.as_mut().expect("Balamb Garden, Airborne");
                on(b, When::Attacks, vec![], vec![draw(1)]);
                crew(b, 1);
            },
        ),
        "Ashe, Princess of Dalmasca" => s(
            &["Whenever Ashe attacks, look at the top five cards of your library. You may reveal an artifact card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 5,
                    pick: Pick::LpGuArtifact,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Attacks, vec![], vec![look]);
            },
        ),
        "Magitek Armor" => s(
            &["When this Vehicle enters, create a 1/1 colorless Hero creature token.", "Crew 1"],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.hero)]);
                crew(d, 1);
            },
        ),
        "Il Mheg Pixie" => s(&["Whenever this creature attacks, surveil 1."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Summon: Anima" => s(
            &[
                "I, II, III — Pain — You draw a card and you lose 1 life.",
                "IV — Oblivion — Each opponent sacrifices a creature of their choice and loses 3 life.",
            ],
            |d, _| {
                for n in 1..=3 {
                    chapter(d, n, Ability::new(vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]));
                }
                let oblivion = vec![
                    Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 },
                    Effect::LoseLife { who: Who::EachOpponent, n: 3 },
                ];
                chapter(d, 4, Ability::new(vec![], oblivion));
            },
        ),
        "Queen Brahne" => s(
            &[
                "Prowess",
                "Whenever Queen Brahne attacks, create a 0/1 black Wizard creature token with \"Whenever you cast a noncreature spell, this token deals 1 damage to each opponent.\"",
            ],
            |d, t| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                on(d, When::Attacks, vec![], vec![token(t.wizard_ping)]);
            },
        ),
        "Giott, King of the Dwarves" => s(
            &["Whenever Giott or another Dwarf you control enters and whenever an Equipment you control enters, you may discard a card. If you do, draw a card."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::MayDiscardToDraw]);
                let others = When::AnotherYouControlEntersWithAnySubtype(&["Dwarf", "Equipment"]);
                on(d, others, vec![], vec![Effect::MayDiscardToDraw]);
            },
        ),
        "Dwarven Castle Guard" => s(
            &["When this creature dies, create a 1/1 colorless Hero creature token."],
            |d, t| on(d, When::Dies, vec![], vec![token(t.hero)]),
        ),
        "White Mage's Staff" => s(
            &[
                "Job select",
                "Equipped creature gets +1/+1, has \"Whenever this creature attacks, you gain 1 life,\" and is a Cleric in addition to its other types.",
                "Equip {3}",
            ],
            |d, t| {
                job_select(d, t, "Cleric");
                attached(d, false, 1, 1, Keywords::NONE);
                on(d, When::EquippedAttacks, vec![], vec![gain(1)]);
                equip(d, "{3}");
            },
        ),
        "Hecteyes" => s(&["When this creature enters, each opponent discards a card."], |d, _| {
            on(d, When::Enters, vec![], vec![each_opponent_discards()]);
        }),
        "Vincent's Limit Break" => s(
            &[
                "Tiered",
                "Until end of turn, target creature you control gains \"When this creature dies, return it to the battlefield tapped under its owner's control\" and has the chosen base power and toughness.",
                "• Galian Beast — {0} — 3/2.",
                "• Death Gigas — {1} — 5/2.",
                "• Hellmasker — {3} — 7/2.",
            ],
            |d, _| {
                // Tiered: exactly one mode, each with its additional cost (as Tifa's Limit Break).
                d.modes = [3, 5, 7]
                    .map(|power| {
                        let base = Effect::BasePtEot { slot: 0, power, toughness: 2 };
                        Ability::new(vec![YOUR_CREATURE], vec![Effect::GrantDiesTrigger { slot: 0, trigger: 0 }, base])
                    })
                    .to_vec();
                d.mode_costs = ["{0}", "{1}", "{3}"].map(|c| ManaCost::parse(c).expect("cost")).to_vec();
                on(d, When::Never, vec![graveyard_cards(false, Controller::Any)], vec![Effect::ReturnTapped(0)]);
            },
        ),
        "Red Mage's Rapier" => s(
            &[
                "Job select",
                "Equipped creature has \"Whenever you cast a noncreature spell, this creature gets +2/+0 until end of turn\" and is a Wizard in addition to its other types.",
                "Equip {3}",
            ],
            |d, t| {
                job_select(d, t, "Wizard");
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpAttached { power: 2, toughness: 0 }]);
                equip(d, "{3}");
            },
        ),
        "Blitzball Shot" => s(
            &["Target creature gets +3/+3 and gains trample until end of turn."],
            |d, _| spell(d, vec![CREATURE], vec![pump(3, 3), grant(0, Keywords::TRAMPLE)]),
        ),
        "World Map" => s(
            &[
                "{1}, {T}, Sacrifice this artifact: Search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "{3}, {T}, Sacrifice this artifact: Search your library for a land card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                for (cost, what) in [("{1}", SearchFor::BasicLand), ("{3}", SearchFor::Land)] {
                    let n = activated(d, cost, true, vec![], vec![search(what, SearchTo::Hand)]);
                    d.activated[n].sacrifice_self = true;
                }
            },
        ),
        "Rabanastre, Royal City" => s(&["This land enters tapped.", "{T}: Add {R} or {W}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Red, Color::White]));
        }),
        // ---- dft ----
        "Loot, the Pathfinder" => s(
            &[
                "Exhaust — {G}, {T}: Add three mana of any one color.",
                "Exhaust — {U}, {T}: Draw three cards.",
                "Exhaust — {R}, {T}: Loot deals 3 damage to any target.",
            ],
            |d, _| {
                exhaust(d, "{G}", true, vec![], vec![Effect::AddManaOneColor(3)]);
                exhaust(d, "{U}", true, vec![], vec![draw(3)]);
                exhaust(d, "{R}", true, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
            },
        ),
        "Repurposing Bay" => s(
            &["{2}, {T}, Sacrifice another artifact: Search your library for an artifact card with mana value equal to 1 plus the sacrificed artifact's mana value, put that card onto the battlefield, then shuffle. Activate only as a sorcery."],
            |d, _| {
                let find = Effect::GrowPd(bolt_core::GrowPdEffect::SearchArtifactOneMoreThanSacrificed);
                let n = activated(d, "{2}", true, vec![], vec![find]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].sacrifice_another = true;
                d.activated[n].victim_in_extra = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Guidelight Synergist" => s(&["This creature gets +1/+0 for each artifact you control."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.power = 1;
            st.scale = Some(Scale::PerArtifactYouControl);
        }),
        "Caelorna, Coral Tyrant" => s(&[], |_, _| {}),
        "Trade the Helm" => s(
            &[
                "Exchange control of target artifact or creature you control and target artifact or creature an opponent controls.",
                "Cycling {2}",
            ],
            |d, _| {
                let mine = Filter { artifacts: true, ..YOUR_CREATURE };
                let theirs = Filter { artifacts: true, ..OPP_CREATURE };
                spell(d, vec![mine, theirs], vec![Effect::LaneLpPd(LpPdEffect::Exchange { a: 0, b: 1 })]);
                cycling(d, "{2}");
            },
        ),
        "Locust Spray" => s(&["Target creature gets -1/-1 until end of turn.", "Cycling {B}"], |d, _| {
            spell(d, vec![CREATURE], vec![pump(-1, -1)]);
            cycling(d, "{B}");
        }),
        "Skycrash" => s(&["Destroy target artifact.", "Cycling {R}"], |d, _| {
            spell(d, vec![ARTIFACT], vec![Effect::Destroy(0)]);
            cycling(d, "{R}");
        }),
        "Thundering Broodwagon" => s(
            &[
                "When this Vehicle enters, destroy target nonland permanent an opponent controls with mana value 4 or less.",
                "Crew 3",
                "Cycling {2}",
            ],
            |d, _| {
                let small = Filter { max_mana_value: Some(4), ..OPP_NONLAND };
                on(d, When::Enters, vec![small], vec![Effect::Destroy(0)]);
                crew(d, 3);
                cycling(d, "{2}");
            },
        ),
        "Foul Roads" => s(
            &[
                "This land enters tapped unless you control a Mount or Vehicle.",
                "{T}: Add {B}.",
                "{1}{B}, {T}, Sacrifice this land: Create a 1/1 colorless Pilot creature token with \"This token saddles Mounts and crews Vehicles as though its power were 2 greater.\" Activate only as a sorcery.",
            ],
            |d, t| {
                d.enters_tapped_unless = Some(["Mount", "Vehicle"]);
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let n = activated(d, "{1}{B}", true, vec![], vec![token(t.pilot)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Daring Mechanic" => s(&["{3}{W}: Put a +1/+1 counter on target Mount or Vehicle."], |d, _| {
            let ride = Filter { subtypes_any: &["Mount", "Vehicle"], ..PERMANENT };
            activated(d, "{3}{W}", false, vec![ride], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        "Hulldrifter" => s(&["When this Vehicle enters, draw two cards.", "Crew 3"], |d, _| {
            on(d, When::Enters, vec![], vec![draw(2)]);
            crew(d, 3);
        }),
        "Ripclaw Wrangler" => s(
            &["When this Vehicle enters, each opponent discards a card.", "Crew 2"],
            |d, _| {
                on(d, When::Enters, vec![], vec![each_opponent_discards()]);
                crew(d, 2);
            },
        ),
        "Crash and Burn" => s(
            &[
                "Choose one —",
                "• Destroy target Vehicle.",
                "• Crash and Burn deals 6 damage to target creature or planeswalker.",
            ],
            |d, _| {
                let vehicle = Filter { subtype: Some("Vehicle"), ..PERMANENT };
                modes(
                    d,
                    vec![
                        Ability::new(vec![vehicle], vec![Effect::Destroy(0)]),
                        Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![damage(6, Recipient::Target(0))]),
                    ],
                );
            },
        ),
        "Prowcatcher Specialist" => s(&["Exhaust — {3}{R}: Put two +1/+1 counters on this creature."], |d, _| {
            exhaust(d, "{3}{R}", false, vec![], vec![Effect::CountersSelf { n: 2 }]);
        }),
        "Migrating Ketradon" => s(&["When this creature enters, you gain 4 life.", "Cycling {2}"], |d, _| {
            on(d, When::Enters, vec![], vec![gain(4)]);
            cycling(d, "{2}");
        }),
        "Camera Launcher" => s(
            &["Exhaust — {3}: Put a +1/+1 counter on this creature. Create a 1/1 colorless Thopter artifact creature token with flying."],
            |d, t| exhaust(d, "{3}", false, vec![], vec![Effect::CountersSelf { n: 1 }, token(t.thopter)]),
        ),
        // ---- fdn ----
        "Storm Fleet Spy" => s(
            &["Raid — When this creature enters, if you attacked this turn, draw a card."],
            |d, _| on_if(d, Condition::Attacked, vec![], vec![draw(1)]),
        ),
        "Shipwreck Dowser" => s(
            &[
                "Prowess",
                "When this creature enters, return target instant or sorcery card from your graveyard to your hand.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Ravenous Giant" => s(
            &["At the beginning of your upkeep, this creature deals 1 damage to you."],
            |d, _| on(d, When::Upkeep { your_turn_only: true }, vec![], vec![damage(1, Recipient::You)]),
        ),
        "Pelakka Wurm" => s(
            &["When this creature enters, you gain 7 life.", "When this creature dies, draw a card."],
            |d, _| {
                on(d, When::Enters, vec![], vec![gain(7)]);
                on(d, When::Dies, vec![], vec![draw(1)]);
            },
        ),
        "Burrog Befuddler" => s(
            &["When this creature enters, target creature an opponent controls gets -1/-0 until end of turn."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![pump(-1, 0)]),
        ),
        "Untamed Hunger" => s(&["Enchant creature", "Enchanted creature gets +2/+1 and has menace."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 2, 1, Keywords::MENACE);
        }),
        "Skyraker Giant" => s(&[], |_, _| {}),
        "Pirate's Cutlass" => s(
            &[
                "When this Equipment enters, attach it to target Pirate you control.",
                "Equipped creature gets +2/+1.",
                "Equip {2}",
            ],
            |d, _| {
                let pirate = Filter { subtype: Some("Pirate"), ..YOUR_CREATURE };
                on(d, When::Enters, vec![pirate], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 2, 1, Keywords::NONE);
                equip(d, "{2}");
            },
        ),
        _ => None,
    }
}

pub const W3_S16_SCRIPTED: &[&str] = &[
    "Shriek, Treblemaker",
    "Mysterio's Phantasm",
    "Masked Meower",
    "Kapow!",
    "Passenger Ferry",
    "University Campus",
    "Lumen-Class Frigate",
    "Starfield Vocalist",
    "Mechan Navigator",
    "Uthros Scanship",
    "Molecular Modifier",
    "Atmospheric Greenhouse",
    "Hemosymbic Mite",
    "Squire's Lightblade",
    "Kavaron Turbodrone",
    "Icecave Crasher",
    "Nutrient Block",
    "Machinist's Arsenal",
    "Summon: G.F. Cerberus",
    "Balamb Garden, SeeD Academy // Balamb Garden, Airborne",
    "Ashe, Princess of Dalmasca",
    "Magitek Armor",
    "Il Mheg Pixie",
    "Summon: Anima",
    "Queen Brahne",
    "Giott, King of the Dwarves",
    "Dwarven Castle Guard",
    "White Mage's Staff",
    "Hecteyes",
    "Vincent's Limit Break",
    "Red Mage's Rapier",
    "Blitzball Shot",
    "World Map",
    "Rabanastre, Royal City",
    "Loot, the Pathfinder",
    "Repurposing Bay",
    "Guidelight Synergist",
    "Caelorna, Coral Tyrant",
    "Trade the Helm",
    "Locust Spray",
    "Skycrash",
    "Thundering Broodwagon",
    "Foul Roads",
    "Daring Mechanic",
    "Hulldrifter",
    "Ripclaw Wrangler",
    "Crash and Burn",
    "Prowcatcher Specialist",
    "Migrating Ketradon",
    "Camera Launcher",
    "Storm Fleet Spy",
    "Shipwreck Dowser",
    "Ravenous Giant",
    "Pelakka Wurm",
    "Burrog Befuddler",
    "Untamed Hunger",
    "Skyraker Giant",
    "Pirate's Cutlass",
];
