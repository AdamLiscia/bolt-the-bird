//! Cards push 5, lane S: the next most-used Commander cards (pool round 3), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_s.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::GrowPcEffect;

const PERMANENT: Filter = Filter {
    any_permanent: true,
    players: false,
    creatures: false,
    planeswalkers: false,
    ..Filter::ANY
};

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

fn opponent() -> Filter {
    Filter::PLAYER.controlled_by(Controller::Opponent)
}

/// You create `n` `def` tokens.
fn make(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// "Enchant creature" and the Aura's static, as De-evolve's (w3_s2).
fn aura_creature(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, power, toughness, keywords);
}

/// "Unearth {cost}" (as Perennial Behemoth, pg_b; w3_d7's helper).
fn unearth(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![Effect::Unearth]);
    d.activated[n].from_graveyard = true;
    d.activated[n].sorcery = true;
}

fn pump(slot: u8, power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot,
        power,
        toughness,
    }
}

/// "Crew N" (as The Regalia, pg_grow_r2_pc; w3_d7's helper).
fn crew(d: &mut CardDef, power: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[n].crew = power;
}

/// "Ninjutsu {cost}" (CR 702.49), as w4_c_zonecast2's.
fn ninjutsu(d: &mut CardDef, cost: &str) {
    let ninja = Effect::LaneLpCl(bolt_core::LpClEffect::Ninjutsu);
    let n = activated(d, cost, false, vec![], vec![ninja]);
    d.activated[n].lpcl_ninjutsu = true;
}

/// "Reinforce N—{cost}" (CR 702.77): "{cost}, Discard this card: Put N +1/+1 counters on target
/// creature." from the hand, any time you could cast an instant, as cycling is.
fn reinforce(d: &mut CardDef, cost: &str, n: i32) {
    let k = activated(
        d,
        cost,
        false,
        vec![CREATURE],
        vec![Effect::Counters { slot: 0, n }],
    );
    d.activated[k].from_hand_discard = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- batch 1 ----
        // As Monk Idealist (w3_d1), optional.
        "Auramancer" => s(
            &["When this creature enters, you may return target enchantment card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { enchantment_cards: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Bone Saw" => s(&["Equipped creature gets +1/+0.", "Equip {1}"], |d, _| {
            attached(d, false, 1, 0, Keywords::NONE);
            equip(d, "{1}");
        }),
        // ETB damage as Blazing Bomb's (w3_s18); escape as Charred Graverobber's (w3_c_p).
        "Chainweb Aracnir" => s(
            &[
                "When this creature enters, it deals damage equal to its power to target creature with flying an opponent controls.",
                "Escape—{3}{G}{G}, Exile four other cards from your graveyard.",
                "This creature escapes with three +1/+1 counters on it.",
            ],
            |d, _| {
                let flier = Filter { creature_needs_flying: true, ..OPP_CREATURE };
                on(d, When::Enters, vec![flier], vec![Effect::DamageEqualSourcePower(0)]);
                d.mana_ext.escape = Some((ManaCost::parse("{3}{G}{G}").expect("cost"), 4, 3));
            },
        ),
        // As Infectious Bite (pg_t7): yours and not yours can't overlap.
        "Rabid Bite" => s(
            &["Target creature you control deals damage equal to its power to target creature you don't control."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::Bite { from: 0, to: 1 }]);
            },
        ),
        "Goldmeadow Harrier" => s(&["{W}, {T}: Tap target creature."], |d, _| {
            activated(d, "{W}", true, vec![CREATURE], vec![Effect::Tap(0)]);
        }),
        "Twin-Silk Spider" => s(
            &["When this creature enters, create a 1/2 green Spider creature token with reach."],
            |d, t| on(d, When::Enters, vec![], vec![make(t.grown("spider_1_2_green_reach"), 1)]),
        ),
        // Untap as Tal Shiar Analyst's (w3_s1).
        "Kindlespark Duo" => s(
            &["{T}: This creature deals 1 damage to target opponent.", "Whenever you cast a noncreature spell, untap this creature."],
            |d, _| {
                activated(d, "", true, vec![opponent()], vec![damage(1, Recipient::Target(0))]);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::UntapSelf]);
            },
        ),
        // "You may tap or untap" as Hidden Strings' (pg_grow_r11_pc).
        "Fatestitcher" => s(&["{T}: You may tap or untap another target permanent.", "Unearth {U}"], |d, _| {
            let another = Filter { other: true, ..PERMANENT };
            activated(d, "", true, vec![another], vec![Effect::GrowPc(GrowPcEffect::MayTapOrUntap(0))]);
            d.gr_pc.round11 = true; // turns on the round-11 hooks (game/gr_pc.rs), as Hidden Strings
            unearth(d, "{U}");
        }),
        "Lifelink" => s(&["Enchant creature", "Enchanted creature has lifelink."], |d, _| {
            aura_creature(d, 0, 0, Keywords::LIFELINK);
        }),
        "Titan's Strength" => s(&["Target creature gets +3/+1 until end of turn. Scry 1."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 3, 1), Effect::Scry { n: 1 }]);
        }),
        "Brood Weaver" => s(
            &["When this creature dies, create a 1/2 green Spider creature token with reach."],
            |d, t| on(d, When::Dies, vec![], vec![make(t.grown("spider_1_2_green_reach"), 1)]),
        ),
        "Brute Force" => s(&["Target creature gets +3/+3 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 3, 3)]);
        }),
        // ---- batch 2 ----
        // Nosh as Bagel and Schmear's (w3_s10); the Food and Clue abilities are printed, not implied.
        "Candy Trail" => s(
            &["When this artifact enters, scry 2.", "{2}, {T}, Sacrifice this artifact: You gain 3 life and draw a card."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
                let n = activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }, draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Exalted as Qasali Pridemage's (w3_d13); {C} as Command Beacon's (pg_c).
        "Cathedral of War" => s(&["This land enters tapped.", "Exalted", "{T}: Add {C}."], |d, _| {
            d.enters_tapped = true;
            on(d, When::YouAttack, vec![], vec![Effect::Exalted]);
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
        }),
        "Accorder's Shield" | "Cathar's Shield" => s(&["Equipped creature gets +0/+3 and has vigilance.", "Equip {3}"], |d, _| {
            attached(d, false, 0, 3, Keywords::VIGILANCE);
            equip(d, "{3}");
        }),
        "Infuriate" => s(&["Target creature gets +3/+2 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 3, 2)]);
        }),
        // As Chomping Changeling (pg_lp_pa).
        "Avian Changeling" => s(&["Changeling"], |d, _| d.changeling = true),
        "Wizened Cenn" => s(&["Other Kithkin creatures you control get +1/+1."], |d, _| lord(d, "Kithkin")),
        // "Sliver creatures you control": this one and the others, as Bonescythe Sliver's (w3_d13).
        "Predatory Sliver" => s(&["Sliver creatures you control get +1/+1."], |d, _| {
            lord(d, "Sliver");
            lord(d, "Sliver");
            d.statics.last_mut().expect("the second static").scope = Scope::This;
        }),
        // As Revoke Existence (pg_p3_interact).
        "Ironwright's Cleansing" => s(&["Exile target artifact or enchantment."], |d, _| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Exile(0)]);
        }),
        // The same text as these cards' scripts.
        "Tempest Angler" => super::w3_s15::script("Boar-q-pine"),
        "Golden Egg" => super::w3_s15::script("Omni-Cheese Pizza"),
        "Muscle Sliver" => super::w3_d14::script("Sinew Sliver"),
        // Pacifism (w3_s14) and an optional upkeep gain.
        "Recumbent Bliss" => s(
            &["Enchant creature", "Enchanted creature can't attack or block.", "At the beginning of your upkeep, you may gain 1 life."],
            |d, _| {
                aura_creature(d, 0, 0, Keywords::NONE);
                d.zones.enchanted_cant_attack_or_block = true;
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![gain]);
            },
        ),
        // ---- batch 3 ----
        // White spells as Ardbert's (w3_c_h), optional.
        "Ballynock Trapper" => s(&["{T}: Tap target creature.", "Whenever you cast a white spell, you may untap this creature."], |d, _| {
            activated(d, "", true, vec![CREATURE], vec![Effect::Tap(0)]);
            may(d, When::YouCastColor(0), vec![], vec![Effect::UntapSelf]);
        }),
        "Spidersilk Net" => s(&["Equipped creature gets +0/+2 and has reach.", "Equip {2}"], |d, _| {
            attached(d, false, 0, 2, Keywords::REACH);
            equip(d, "{2}");
        }),
        // As Easy Pickings (w3_s7).
        "Scouring Sands" => s(&["Scouring Sands deals 1 damage to each creature your opponents control. Scry 1."], |d, _| {
            let ping = Effect::DamageEachOpponentAndTheirs { amount: 1, player: false, planeswalkers: false };
            spell(d, vec![], vec![ping, Effect::Scry { n: 1 }]);
        }),
        "Blazing Volley" => s(&["Blazing Volley deals 1 damage to each creature your opponents control."], |d, _| {
            let ping = Effect::DamageEachOpponentAndTheirs { amount: 1, player: false, planeswalkers: false };
            spell(d, vec![], vec![ping]);
        }),
        "Kite Shield" => s(&["Equipped creature gets +0/+3.", "Equip {3}"], |d, _| {
            attached(d, false, 0, 3, Keywords::NONE);
            equip(d, "{3}");
        }),
        "Inspired Charge" => s(&["Creatures you control get +2/+1 until end of turn."], |d, _| {
            spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 1 }]);
        }),
        "Glorious Charge" => s(&["Creatures you control get +1/+1 until end of turn."], |d, _| {
            spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
        }),
        // As Cast Away Doubt's damage (w3_s6).
        "Spear Spewer" => s(&["{T}: This creature deals 1 damage to each player."], |d, _| {
            activated(d, "", true, vec![], vec![damage(1, Recipient::EachPlayer)]);
        }),
        "Hithlain Knots" => s(&["Tap target creature. Scry 1.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Tap(0), Effect::Scry { n: 1 }, draw(1)]);
        }),
        "Playful Shove" => s(&["Playful Shove deals 1 damage to any target.", "Draw a card."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(1, Recipient::Target(0)), draw(1)]);
        }),
        "Spellgyre" => s(&["Choose one —", "• Counter target spell.", "• Surveil 2, then draw two cards."], |d, _| {
            modes(
                d,
                vec![
                    Ability::new(vec![SPELL], vec![Effect::Counter(0)]),
                    Ability::new(vec![], vec![Effect::Surveil { n: 2 }, draw(2)]),
                ],
            );
        }),
        // As Defend the Rider's Pilot token (scripts.rs).
        "Hotshot Mechanic" => s(&["This creature crews Vehicles as though its power were 2 greater."], |d, _| {
            d.zones.crews_as_power_plus = 2;
        }),
        "Consulate Dreadnought" => s(&["Crew 6"], |d, _| crew(d, 6)),
        // As Wall of Reverence's gain (pg_d3).
        "Soul's Grace" => s(&["You gain life equal to target creature's power."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::GainLifeSlotPower(0)]);
        }),
        // ---- batch 4 ----
        "Slagwurm Armor" => s(&["Equipped creature gets +0/+6.", "Equip {3}"], |d, _| {
            attached(d, false, 0, 6, Keywords::NONE);
            equip(d, "{3}");
        }),
        "Chariot of Victory" => s(&["Equipped creature has first strike, trample, and haste.", "Equip {1}"], |d, _| {
            let k = Keywords::FIRST_STRIKE.with(Keywords::TRAMPLE).with(Keywords::HASTE);
            attached(d, false, 0, 0, k);
            equip(d, "{1}");
        }),
        // As Aqueous Form (w2_l3).
        "Cloak of Mists" => s(&["Enchant creature", "Enchanted creature can't be blocked."], |d, _| {
            aura_creature(d, 0, 0, Keywords::UNBLOCKABLE);
        }),
        // As Winged Sliver (w3_d12).
        "Heart Sliver" => s(&["All Sliver creatures have haste."], |d, _| {
            static_on(d, Scope::LpJSubtypeCreatures("Sliver"), false, Keywords::HASTE);
        }),
        // As Fugitive Listener (w3_s2).
        "Liliana's Specter" => s(&["When this creature enters, each opponent discards a card."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
        }),
        "Novice Inspector" => s(&["When this creature enters, investigate."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        // Each player's discard in APNAP order, as Rankle, Master of Pranks (pg_b).
        "Delirium Skeins" => s(&["Each player discards three cards."], |d, _| {
            let effects = [Who::ActivePlayer, Who::NonActivePlayers].iter().map(|&who| Effect::Discard { who, n: 3 }).collect();
            spell(d, vec![], effects);
        }),
        // As Poison Dart Frog's (pg_p3_dorks).
        "Battlefly Swarm" => s(&["{B}: This creature gains deathtouch until end of turn."], |d, _| {
            activated(d, "{B}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::DEATHTOUCH }]);
        }),
        "Blood Mist" => s(
            &["At the beginning of combat on your turn, target creature you control gains double strike until end of turn."],
            |d, _| {
                let grant = Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE };
                on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], vec![grant]);
            },
        ),
        "Forced Adaptation" => s(
            &["Enchant creature", "At the beginning of your upkeep, put a +1/+1 counter on enchanted creature."],
            |d, _| {
                aura_creature(d, 0, 0, Keywords::NONE);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::CountersOnAttached(1)]);
            },
        ),
        "Armory of Iroas" => s(&["Whenever equipped creature attacks, put a +1/+1 counter on it.", "Equip {2}"], |d, _| {
            on(d, When::EquippedAttacks, vec![], vec![Effect::CountersOnAttached(1)]);
            equip(d, "{2}");
        }),
        // As Eel Umbra (pg_c).
        "Spider Umbra" => s(&["Enchant creature", "Enchanted creature gets +1/+1 and has reach.", "Umbra armor"], |d, _| {
            aura_creature(d, 1, 1, Keywords::REACH);
            d.umbra_armor = true;
        }),
        "Run Amok" => s(&["Target attacking creature gets +3/+3 and gains trample until end of turn."], |d, _| {
            let attacker = Filter { attacking: true, ..CREATURE };
            spell(d, vec![attacker], vec![pump(0, 3, 3), Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }]);
        }),
        // As Rinoa's Angelo Cannon (w5_t), counted as it resolves.
        "Might of the Masses" => s(&["Target creature gets +1/+1 until end of turn for each creature you control."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::PumpPerCreatures { slot: 0, attacking: false }]);
        }),
        "Get a Leg Up" => s(
            &["Until end of turn, target creature gets +1/+1 for each creature you control and gains reach."],
            |d, _| {
                let reach = Effect::Grant { slot: 0, keywords: Keywords::REACH };
                spell(d, vec![CREATURE], vec![Effect::PumpPerCreatures { slot: 0, attacking: false }, reach]);
            },
        ),
        // Living weapon as Batterskull's kind (pg_c).
        "Flayer Husk" => s(&["Living weapon", "Equipped creature gets +1/+1.", "Equip {2}"], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.germ, n: 1 }, Effect::AttachToCreated]);
            attached(d, false, 1, 1, Keywords::NONE);
            equip(d, "{2}");
        }),
        // ---- batch 5 ----
        // Persist as Ingot Chewer's kind (pg_grow_r8_pd).
        "Kithkin Spellduster" => s(
            &["{1}{W}, Sacrifice this creature: Destroy target enchantment.", "Persist"],
            |d, _| {
                let ench = ENCHANTMENT;
                let n = activated(d, "{1}{W}", false, vec![ench], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
                on(d, When::Dies, vec![], vec![Effect::Persist]);
            },
        ),
        "Mirkwood Spider" => s(
            &["Whenever this creature attacks, target legendary creature you control gains deathtouch until end of turn."],
            |d, _| {
                let legend = Filter { legendary_only: true, ..YOUR_CREATURE };
                on(d, When::Attacks, vec![legend], vec![Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }]);
            },
        ),
        // Mill as Thought Scour's (pg_grow_r10_pa).
        "Gnawing Vermin" => s(
            &["When this creature enters, target player mills two cards.", "When this creature dies, target creature you don't control gets -1/-1 until end of turn."],
            |d, _| {
                on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }]);
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                on(d, When::Dies, vec![theirs], vec![pump(0, -1, -1)]);
            },
        ),
        "Eroded Canyon" => s(
            &["This land enters tapped.", "When this land enters, it deals 1 damage to target opponent.", "{T}: Add {U} or {R}."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![opponent()], vec![damage(1, Recipient::Target(0))]);
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]));
            },
        ),
        // The sacrifice-draw as Fiery Islet's (pg_grow_r10_pa).
        "The Fair Basilica" => s(&["This land enters tapped.", "{T}: Add {W}.", "{1}{W}, {T}, Sacrifice this land: Draw a card."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::White]));
            let n = activated(d, "{1}{W}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Reckless Lackey" => s(&["{2}{R}, Sacrifice this creature: Draw a card and create a Treasure token."], |d, t| {
            let n = activated(d, "{2}{R}", false, vec![], vec![draw(1), make(t.treasure, 1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Herbal Poultice" => s(&["{3}, Sacrifice this artifact: Regenerate target creature."], |d, _| {
            let n = activated(d, "{3}", false, vec![CREATURE], vec![Effect::Regenerate(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // As Goldvein Pick (scripts.rs), +1/+0.
        "Prying Blade" => s(
            &["Equipped creature gets +1/+0.", "Whenever equipped creature deals combat damage to a player, create a Treasure token.", "Equip {2}"],
            |d, t| {
                attached(d, false, 1, 0, Keywords::NONE);
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![make(t.treasure, 1)]);
                equip(d, "{2}");
            },
        ),
        // The attach as Embercleave's (scripts.rs).
        "Cliffhaven Kitesail" => s(
            &["When this Equipment enters, attach it to target creature you control.", "Equipped creature has flying.", "Equip {2}"],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 0, 0, Keywords::FLYING);
                equip(d, "{2}");
            },
        ),
        // The mill read before the counter, as lane A's Didn't Say Please.
        "Thought Collapse" => s(&["Counter target spell. Its controller mills three cards."], |d, _| {
            spell(d, vec![SPELL], vec![Effect::Mill { who: Who::ControllerOf(0), n: 3 }, Effect::Counter(0)]);
        }),
        "Dawnbringer Cleric" => s(
            &[
                "When this creature enters, choose one —",
                "• Cure Wounds — You gain 2 life.",
                "• Dispel Magic — Destroy target enchantment.",
                "• Gentle Repose — Exile target card from a graveyard.",
            ],
            |d, _| {
                let ench = ENCHANTMENT;
                let modes = vec![
                    Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]),
                    Ability::new(vec![ench], vec![Effect::Destroy(0)]),
                    Ability::new(vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]),
                ];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        "Pollenbright Druid" => s(
            &["When this creature enters, choose one —", "• Put a +1/+1 counter on target creature.", "• Proliferate."],
            |d, _| {
                let modes = vec![
                    Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
                    Ability::new(vec![], vec![Effect::Proliferate]),
                ];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        // ---- batch 6 ----
        "Nezumi Prowler" => s(
            &["Ninjutsu {1}{B}", "When this creature enters, target creature you control gains deathtouch and lifelink until end of turn."],
            |d, _| {
                ninjutsu(d, "{1}{B}");
                let k = Keywords::DEATHTOUCH.with(Keywords::LIFELINK);
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Grant { slot: 0, keywords: k }]);
            },
        ),
        "Mukotai Ambusher" => s(&["Ninjutsu {1}{B}"], |d, _| ninjutsu(d, "{1}{B}")),
        // Evolve as Fathom Mage's (pg_lp_q).
        "Cloudfin Raptor" => s(&["Evolve"], |d, _| {
            let that = Filter { triggering: true, ..CREATURE };
            on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![Effect::Evolve(0)]);
        }),
        // Every nonempty set of the modes, as Kill! Maim! Burn! (w3_d7); each player's discard and
        // sacrifice in APNAP order, as Rankle, Master of Pranks (pg_b).
        "Rankle's Prank" => s(
            &[
                "Choose one or more —",
                "• Each player discards two cards.",
                "• Each player loses 4 life.",
                "• Each player sacrifices two creatures of their choice.",
            ],
            |d, _| {
                let part = |i: usize| -> Vec<Effect> {
                    let apnap = [Who::ActivePlayer, Who::NonActivePlayers];
                    match i {
                        0 => apnap.iter().map(|&who| Effect::Discard { who, n: 2 }).collect(),
                        1 => [Who::You, Who::EachOpponent].iter().map(|&who| Effect::LoseLife { who, n: 4 }).collect(),
                        _ => apnap.iter().map(|&who| Effect::SacrificeCreatures { who, n: 2 }).collect(),
                    }
                };
                let sets = (1u32..8)
                    .map(|m| Ability::new(vec![], (0..3).filter(|i| m & (1 << i) != 0).flat_map(part).collect()))
                    .collect();
                modes(d, sets);
            },
        ),
        // As Barrenton Medic's first ability (pg_grow_r8_pd).
        "Kithkin Healer" => s(&["{T}: Prevent the next 1 damage that would be dealt to any target this turn."], |d, _| {
            let shield = Effect::GrowPd(bolt_core::GrowPdEffect::PreventNextToAnyTarget { slot: 0, n: 1 });
            activated(d, "", true, vec![Filter::ANY], vec![shield]);
        }),
        // Replicate as Super Combo's (w3_c_p).
        "Shattering Spree" => s(&["Replicate {R}", "Destroy target artifact."], |d, _| {
            d.mana_ext.multikicker = ManaCost::parse("{R}");
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellPerReplicate]);
            spell(d, vec![ARTIFACT], vec![Effect::Destroy(0)]);
        }),
        // Dredge as Life from the Loam's (pg_lp_g).
        "Shenanigans" => s(&["Destroy target artifact.", "Dredge 1"], |d, _| {
            spell(d, vec![ARTIFACT], vec![Effect::Destroy(0)]);
            d.zones.lpg_dredge = 1;
        }),
        // The protection as Mother of Runes' (pg_c).
        "Feat of Resistance" => s(
            &["Put a +1/+1 counter on target creature you control. It gains protection from the color of your choice until end of turn."],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::ProtectionChosenColorEot(Some(0))]);
            },
        ),
        // The intervening "if" as Gift of Estates' kind (`StopUnlessCondition`, w3_s6).
        "Fungal Rebirth" => s(
            &["Return target permanent card from your graveyard to your hand. If a creature died this turn, create two 1/1 green Saproling creature tokens."],
            |d, t| {
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                let mut a = Ability::new(vec![card], vec![Effect::Bounce(0), Effect::StopUnlessCondition, make(t.saproling, 2)]);
                a.condition = Some(Condition::CreatureDiedThisTurn);
                d.spell = Some(a);
            },
        ),
        "Surge of Thoughtweft" => s(
            &["Creatures you control get +1/+1 until end of turn. If you control a Kithkin, draw a card."],
            |d, _| {
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 1 };
                let mut a = Ability::new(vec![], vec![pump, Effect::StopUnlessCondition, draw(1)]);
                a.condition = Some(Condition::ControlSubtypeAtLeast("Kithkin", 1));
                d.spell = Some(a);
            },
        ),
        // Reinforce: from the hand, discarding it, as cycling (blc_c).
        "Burrenton Bombardier" => s(&["Reinforce 2—{2}{W}"], |d, _| reinforce(d, "{2}{W}", 2)),
        "Mosquito Guard" => s(&["Reinforce 1—{1}{W}"], |d, _| reinforce(d, "{1}{W}", 1)),
        // Counting as w3_c_a's.
        "Landbind Ritual" => s(&["You gain 2 life for each Plains you control."], |d, _| {
            const PLAINS: N = N::Permanents(W::You, What::sub(&["Plains"]));
            spell(d, vec![], vec![W3cAEffect::Run(N::Times(2, &PLAINS), Do::GainLife(W::You)).effect()]);
        }),
        "Kithkin Rabble" => s(
            &["Kithkin Rabble's power and toughness are each equal to the number of white permanents you control."],
            |d, _| {
                const WHITE: N = N::Permanents(W::You, What { color: Some(0), ..What::ANY });
                d.subsystems.w3c_a.cda = Some((Some(WHITE), Some(WHITE)));
            },
        ),
        // As Goblin Piledriver (w3_c_a).
        "Cenn's Heir" => s(
            &["Whenever this creature attacks, it gets +1/+1 until end of turn for each other attacking Kithkin."],
            |d, _| {
                let others = What { attacking: true, ..What::sub(&["Kithkin"]).other() };
                let pump = Do::Pump { on: On::Source, power: 1, toughness: 1 };
                on(d, When::Attacks, vec![], vec![W3cAEffect::Run(N::Permanents(W::Everyone, others), pump).effect()]);
            },
        ),
        // Every Sliver, as Sinew Sliver (w3_d14); each counts every Sliver but itself.
        "Sliver Legion" => s(&["All Sliver creatures get +1/+1 for each other Sliver on the battlefield."], |d, _| {
            // Every affected creature is a Sliver, so "each other Sliver" is the same count for
            // all of them: every Sliver but one, this one being a Sliver.
            const OTHERS: N = N::Permanents(W::Everyone, What::sub(&["Sliver"]).other());
            static_on(d, Scope::LpJSubtypeCreatures("Sliver"), false, Keywords::NONE);
            let s = d.statics.last_mut().expect("just added");
            (s.power, s.toughness, s.scale) = (1, 1, Some(OTHERS.scale()));
        }),
        "Rise from the Tides" => s(
            &["Create a tapped 2/2 black Zombie creature token for each instant and sorcery card in your graveyard."],
            |d, t| {
                let spells = What { instant: true, sorcery: true, ..What::ANY };
                let zombies = Do::TokensTapped { def: t.zombie };
                spell(d, vec![], vec![W3cAEffect::Run(N::Cards(W::You, spells), zombies).effect()]);
            },
        ),
        // ---- batch 7 ----
        // As Bite Down (scripts.rs): yours and not yours can't overlap.
        "Master's Rebuke" => s(
            &["Target creature you control deals damage equal to its power to target creature or planeswalker you don't control."],
            |d, _| {
                let theirs = Filter { players: false, ..Filter::ANY }.controlled_by(Controller::Opponent);
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::Bite { from: 0, to: 1 }]);
            },
        ),
        // As Goblin Dark-Dwellers (w3_l7), mana value 4.
        "Daring Waverider" => s(
            &["When this creature enters, you may cast target instant or sorcery card with mana value 4 or less from your graveyard without paying its mana cost. If that spell would be put into your graveyard, exile it instead."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, max_mana_value: Some(4), ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::LaneLpP(bolt_core::LpPEffect::MayCastSlotFreeExiledAfter(0))]);
            },
        ),
        // The same text as Gundabad Opportunist's script (w3_s3).
        "Alania's Pathmaker" => super::w3_s3::script("Gundabad Opportunist"),
        // Modes as Strategic Planning (w3_d12) and Wesley Crusher's counter (w3_s2).
        "Confounding Riddle" => s(
            &[
                "Choose one —",
                "• Look at the top four cards of your library. Put one of them into your hand and the rest into your graveyard.",
                "• Counter target spell unless its controller pays {4}.",
            ],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeOne };
                modes(
                    d,
                    vec![Ability::new(vec![], vec![look]), Ability::new(vec![SPELL], vec![Effect::CounterUnlessPays(0, 4, 4)])],
                );
            },
        ),
        // The granted exalted as Order of Sacred Dusk's (w4_c_ready5).
        "Sublime Archangel" => s(&["Exalted", "Other creatures you control have exalted."], |d, _| {
            on(d, When::YouAttack, vec![], vec![Effect::Exalted]);
            let gives = bolt_core::W4cP2Gives::trigger(When::YouAttack, vec![], vec![Effect::Exalted]);
            d.mana_ext.w4c_p2.grant(bolt_core::W4cP2Who::YOUR_OTHER_CREATURES, gives);
        }),
        // "You may pay {W}. If you do" as w3_d8's.
        "Order of the Golden Cricket" => s(
            &["Whenever this creature attacks, you may pay {W}. If you do, it gains flying until end of turn."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{W}").expect("cost"));
                on(d, When::Attacks, vec![], vec![pay, Effect::GrantSelf { keywords: Keywords::FLYING }]);
            },
        ),
        // An Adventure as an Omen half (w3_s3's adventures); attacks or blocks as pg_b's.
        "Sapphire Dragon // Psionic Pulse" => s(
            &["Whenever this creature attacks or blocks, scry 2.", "Omen: Counter target noncreature spell."],
            |d, _| {
                for when in [When::Attacks, When::Blocks] {
                    on(d, when, vec![], vec![Effect::Scry { n: 2 }]);
                }
                let noncreature = Filter { spell_creature: Some(false), ..SPELL };
                omen(d, Ability::new(vec![noncreature], vec![Effect::Counter(0)]));
                d.adventure = true;
            },
        ),
        // The attach as Embercleave's, the bite as Bite Down's (the second target is optional and
        // can't be yours); ward as Sheltered by Ghosts' (an Equipment's too, game.rs).
        "Hunter's Bow" => s(
            &[
                "When this Equipment enters, attach it to target creature you control. That creature deals damage equal to its power to up to one target creature you don't control.",
                "Equipped creature has reach and ward {2}.",
                "Equip {1}",
            ],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                let mut ability = Ability::new(vec![YOUR_CREATURE, theirs], vec![Effect::Attach { slot: 0 }, Effect::Bite { from: 0, to: 1 }]);
                ability.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::Enters, ability });
                attached(d, false, 0, 0, Keywords::REACH);
                d.enchanted_ward = Some(ManaCost::parse("{2}").expect("cost"));
                equip(d, "{1}");
            },
        ),
        // The Merfolk sacrifice as Siege-Gang's (itself included).
        "Vodalian Hexcatcher" => s(
            &["Other Merfolk you control get +1/+1.", "Sacrifice a Merfolk: Counter target noncreature spell unless its controller pays {1}."],
            |d, _| {
                lord(d, "Merfolk");
                let noncreature = Filter { spell_creature: Some(false), ..SPELL };
                let n = activated(d, "", false, vec![noncreature], vec![Effect::CounterUnlessPays(0, 1, 1)]);
                d.activated[n].sacrifice_subtype = Some("Merfolk");
            },
        ),
        // As Sheltered by Ghosts' Aura (pg_b); discover as Trumpeting Carnosaur's.
        "Etali's Favor" => s(
            &["Enchant creature you control", "When this Aura enters, discover 3.", "Enchanted creature gets +1/+1 and has trample."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![Effect::Discover(3)]);
                attached(d, false, 1, 1, Keywords::TRAMPLE);
            },
        ),
        // Plot as Outcaster Trailblazer's (pg_grow_r6_pc).
        "Demonic Ruckus" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1 and has menace and trample.",
                "When this Aura is put into a graveyard from the battlefield, draw a card.",
                "Plot {R}",
            ],
            |d, _| {
                aura_creature(d, 1, 1, Keywords::MENACE.with(Keywords::TRAMPLE));
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![draw(1)]);
                let n = activated(d, "{R}", false, vec![], vec![]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Freerunning as Overpowering Attack's (pg_b).
        "Eagle Vision" => s(&["Freerunning {1}{U}", "Draw three cards."], |d, _| {
            spell(d, vec![], vec![draw(3)]);
            d.mana_ext.freerunning = ManaCost::parse("{1}{U}");
        }),
        // ---- batch 8 ----
        // Pacifism (w3_s14) and Stuck in Summoner's Sanctum's activation lock (pg_c).
        "Arrest" => s(&["Enchant creature", "Enchanted creature can't attack or block, and its activated abilities can't be activated."], |d, _| {
            aura_creature(d, 0, 0, Keywords::NONE);
            d.zones.enchanted_cant_attack_or_block = true;
            d.enchanted_stops_activations = true;
        }),
        // As Legitimate Business's static (scripts.rs) without the colors and name; the exile as
        // De-evolve's (w3_s2).
        "Utter Insignificance" => s(
            &["Enchant creature", "Enchanted creature loses all abilities and has base power and toughness 1/1.", "{2}{C}: Exile enchanted creature."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: true,
                    base_pt: Some((1, 1)),
                    protection: [false; 5],
                    scale: None,
                    scope: Scope::Attached,
                    your_turn_only: false,
                    condition: None,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::NONE,
                    set_colors: None,
                    becomes_land: false,
                });
                activated(d, "{2}{C}", false, vec![], vec![Effect::LaneLpO(bolt_core::LpOEffect::ExileEnchanted)]);
            },
        ),
        // Offspring as pg_d2's; the look as Spock's (w3_s2) with a random bottom.
        "Thundertrap Trainer" => s(
            &[
                "Offspring {4}",
                "When this creature enters, look at the top four cards of your library. You may reveal a noncreature, nonland card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.offspring = ManaCost::parse("{4}");
                let look = Effect::LookAtTop { n: 4, pick: Pick::NoncreatureNonland, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        // Chapter III's check is on resolution (no intervening "if").
        "The First Iroan Games" => s(
            &[
                "I — Create a 1/1 white Human Soldier creature token.",
                "II — Put three +1/+1 counters on target creature you control.",
                "III — If you control a creature with power 4 or greater, draw two cards.",
                "IV — Create a Gold token.",
            ],
            |d, t| {
                chapter(d, 1, Ability::new(vec![], vec![make(t.grown("human_soldier_1_1_white"), 1)]));
                chapter(d, 2, Ability::new(vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 3 }]));
                chapter(d, 3, Ability::new(vec![], vec![Effect::GateControlPowerAtLeast(4), draw(2)]));
                chapter(d, 4, Ability::new(vec![], vec![make(t.gold, 1)]));
            },
        ),
        // The exile cost as pg_c's; the drain counted as it resolves (w3_c_a), after the new Spider.
        "Rotwidow Pack" => s(
            &["{3}{B}{G}, Exile a creature card from your graveyard: Create a 1/2 green Spider creature token with reach, then each opponent loses 1 life for each Spider you control."],
            |d, t| {
                let spiders = N::Permanents(W::You, What::sub(&["Spider"]));
                let drain = W3cAEffect::Run(spiders, Do::LoseLife(W::Opponents)).effect();
                let n = activated(d, "{3}{B}{G}", false, vec![], vec![make(t.grown("spider_1_2_green_reach"), 1), drain]);
                d.activated[n].exile_creature_card = true;
            },
        ),
        "Sliver Overlord" => s(
            &[
                "{3}: Search your library for a Sliver card, reveal that card, put it into your hand, then shuffle.",
                "{3}: Gain control of target Sliver.",
            ],
            |d, _| {
                activated(d, "{3}", false, vec![], vec![search(SearchFor::Subtype("Sliver"), SearchTo::Hand)]);
                let sliver = Filter { subtypes_any: &["Sliver"], ..PERMANENT };
                activated(d, "{3}", false, vec![sliver], vec![Effect::GainControlBecomesSubtypes(0, &[])]);
            },
        ),
        // Companion is a deckbuilding choice, as Zirda's (pg_d1); the copy as Naru Meha's (pg_p3_wizards).
        "Lutri, the Spellchaser" => s(
            &[
                "Companion — Each nonland card in your starting deck has a different name.",
                "When Lutri enters, if you cast it, copy target instant or sorcery spell you control. You may choose new targets for the copy.",
            ],
            |d, _| {
                let yours = Filter { controller: Controller::You, spell_instant_or_sorcery: true, ..SPELL };
                let copy = Effect::CopyTargetSpellYouControl { slot: 0, permanent: false };
                conditional(d, When::Enters, Condition::CastIt, vec![yours], vec![copy]);
            },
        ),
        _ => None,
    }
}

pub const W5_S_SCRIPTED: &[&str] = &[
    "Auramancer",
    "Bone Saw",
    "Chainweb Aracnir",
    "Rabid Bite",
    "Goldmeadow Harrier",
    "Twin-Silk Spider",
    "Kindlespark Duo",
    "Fatestitcher",
    "Lifelink",
    "Titan's Strength",
    "Brood Weaver",
    "Brute Force",
    "Candy Trail",
    "Cathedral of War",
    "Accorder's Shield",
    "Cathar's Shield",
    "Infuriate",
    "Avian Changeling",
    "Wizened Cenn",
    "Predatory Sliver",
    "Ironwright's Cleansing",
    "Tempest Angler",
    "Golden Egg",
    "Muscle Sliver",
    "Recumbent Bliss",
    "Ballynock Trapper",
    "Spidersilk Net",
    "Scouring Sands",
    "Blazing Volley",
    "Kite Shield",
    "Inspired Charge",
    "Glorious Charge",
    "Spear Spewer",
    "Hithlain Knots",
    "Playful Shove",
    "Spellgyre",
    "Hotshot Mechanic",
    "Consulate Dreadnought",
    "Soul's Grace",
    "Slagwurm Armor",
    "Chariot of Victory",
    "Cloak of Mists",
    "Heart Sliver",
    "Liliana's Specter",
    "Novice Inspector",
    "Delirium Skeins",
    "Battlefly Swarm",
    "Blood Mist",
    "Forced Adaptation",
    "Armory of Iroas",
    "Spider Umbra",
    "Run Amok",
    "Might of the Masses",
    "Get a Leg Up",
    "Flayer Husk",
    "Kithkin Spellduster",
    "Mirkwood Spider",
    "Gnawing Vermin",
    "Eroded Canyon",
    "The Fair Basilica",
    "Reckless Lackey",
    "Herbal Poultice",
    "Prying Blade",
    "Cliffhaven Kitesail",
    "Thought Collapse",
    "Dawnbringer Cleric",
    "Pollenbright Druid",
    "Nezumi Prowler",
    "Mukotai Ambusher",
    "Cloudfin Raptor",
    "Rankle's Prank",
    "Kithkin Healer",
    "Shattering Spree",
    "Shenanigans",
    "Feat of Resistance",
    "Fungal Rebirth",
    "Surge of Thoughtweft",
    "Burrenton Bombardier",
    "Mosquito Guard",
    "Landbind Ritual",
    "Kithkin Rabble",
    "Cenn's Heir",
    "Sliver Legion",
    "Rise from the Tides",
    "Master's Rebuke",
    "Daring Waverider",
    "Alania's Pathmaker",
    "Confounding Riddle",
    "Sublime Archangel",
    "Order of the Golden Cricket",
    "Sapphire Dragon // Psionic Pulse",
    "Hunter's Bow",
    "Vodalian Hexcatcher",
    "Etali's Favor",
    "Demonic Ruckus",
    "Eagle Vision",
    "Arrest",
    "Utter Insignificance",
    "Thundertrap Trainer",
    "The First Iroan Games",
    "Rotwidow Pack",
    "Sliver Overlord",
    "Lutri, the Spellchaser",
];
