//! Cards push 5, lane D: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_d.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::RestrictedManaUse;
use bolt_core::{GrowPcEffect, W3cFEffect};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "[scope] get +power/+toughness for each ...", continuously, as w3_c_a's.
fn per(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, n: N) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(n.scale()));
}

/// "Evoke {cost}" (CR 702.74), as pg_d1's.
fn evoke(d: &mut CardDef, cost: &str) {
    d.alt_cost = Some((ManaCost::parse(cost).expect("cost"), 0));
    d.mana_ext.evoke = true;
    on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
}

/// Exploit, as w3_c_f's.
fn exploit(d: &mut CardDef) {
    on(
        d,
        When::W3cFExploitEnters,
        vec![],
        vec![Effect::LaneW3cF(W3cFEffect::Exploit)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Front as Bogwater Lumaret; the sacrifice as Tavern Scoundrel's; back as Vengeful Bloodwitch.
        "Pious Evangel // Wayward Disciple" => s(
            &[
                "Whenever this creature or another creature you control enters, you gain 1 life.",
                "{2}, {T}, Sacrifice another permanent: Transform this creature.",
                "Back: Whenever this creature or another creature you control dies, target opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                for when in [When::Enters, When::AnotherCreatureYouControlEnters] {
                    on(d, when, vec![], vec![gain(1)]);
                }
                let n = activated(d, "{2}", true, vec![], vec![Effect::TransformSelf]);
                d.activated[n].sacrifice_artifact_or_creature = true;
                d.activated[n].lppa_sacrifice_any_permanent = true;
                d.activated[n].sacrifice_another = true;
                let b = d.back.as_mut().expect("Wayward Disciple");
                let drain = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }, gain(1)];
                on(b, When::CreatureYouControlDies, vec![OPPONENT], drain);
            },
        ),
        // The end step as Y'shtola's.
        "Knight of the Ebon Legion" => s(
            &[
                "{2}{B}: This creature gets +3/+3 and gains deathtouch until end of turn.",
                "At the beginning of your end step, if a player lost 4 or more life this turn, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                let grow = vec![
                    Effect::PumpSelf { power: 3, toughness: 3 },
                    Effect::GrantSelf { keywords: Keywords::DEATHTOUCH },
                ];
                activated(d, "{2}{B}", false, vec![], grow);
                let lost = Condition::PlayerLostLifeThisTurnAtLeast(4);
                let grow = vec![Effect::CountersSelf { n: 1 }];
                conditional(d, When::EndStep { your_turn_only: true }, lost, vec![], grow);
            },
        ),
        // Afterlife as Tithe Taker's.
        "Seraph of the Scales" => s(
            &[
                "{W}: This creature gains vigilance until end of turn.",
                "{B}: This creature gains deathtouch until end of turn.",
                "Afterlife 2",
            ],
            |d, t| {
                activated(d, "{W}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::VIGILANCE }]);
                activated(d, "{B}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::DEATHTOUCH }]);
                let spirits = Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 2 };
                on(d, When::Dies, vec![], vec![spirits]);
            },
        ),
        "Drana's Emissary" => s(
            &["At the beginning of your upkeep, each opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain(1)];
                on(d, When::Upkeep { your_turn_only: true }, vec![], drain);
            },
        ),
        // As Lumbering Falls.
        "Treetop Village" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G}.",
                "{1}{G}: This land becomes a 3/3 green Ape creature with trample until end of turn. It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 3,
                    subtypes: &["Ape"],
                    keywords: Keywords::TRAMPLE,
                    colors: Some([false, false, false, false, true]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{1}{G}", false, vec![], vec![animate]);
            },
        ),
        // As Deny Reality's.
        "Shardless Agent" => s(&["Cascade"], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
        }),
        "Surgical Skullbomb" => s(
            &[
                "{1}, Sacrifice this artifact: Draw a card.",
                "{2}{U}, Sacrifice this artifact: Return target creature to its owner's hand. Draw a card. Activate only as a sorcery.",
            ],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
                let n = activated(d, "{2}{U}", false, vec![CREATURE], vec![Effect::Bounce(0), draw(1)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // As Moan of the Unhallowed's flashback; the return as w2_l5's.
        "Dryad's Revival" => s(
            &["Return target card from your graveyard to your hand.", "Flashback {4}{G}"],
            |d, _| {
                spell(d, vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0)]);
                d.flashback = ManaCost::parse("{4}{G}");
            },
        ),
        // As Soul's Attendant's "may", for any other creature dying.
        "Deathgreeter" => s(&["Whenever another creature dies, you may gain 1 life."], |d, _| {
            may(d, When::AnotherCreatureDies, vec![], vec![gain(1)]);
        }),
        // As Barrin, Master Wizard's "Sacrifice a permanent".
        "Claws of Gix" => s(&["{1}, Sacrifice a permanent: You gain 1 life."], |d, _| {
            let n = activated(d, "{1}", false, vec![], vec![gain(1)]);
            d.activated[n].sacrifice_artifact_or_creature = true;
            d.activated[n].lppa_sacrifice_any_permanent = true;
        }),
        // As Angel of Invention's.
        "Weaponcraft Enthusiast" => s(&["Fabricate 2"], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::Fabricate { n: 2, servo: t.servo }]);
        }),
        // As Sidisi, Undead Vizier's.
        "Fell Stinger" => s(
            &["Exploit", "When this creature exploits a creature, target player draws two cards and loses 2 life."],
            |d, _| {
                exploit(d);
                let hit = vec![
                    Effect::Draw { who: Who::TargetPlayer(0), n: 2 },
                    Effect::LoseLife { who: Who::TargetPlayer(0), n: 2 },
                ];
                on(d, When::W3cFExploits, vec![Filter::PLAYER], hit);
            },
        ),
        // The damage as Plague Spitter's.
        "Pestilence" => s(
            &[
                "At the beginning of the end step, if no creatures are on the battlefield, sacrifice this enchantment.",
                "{B}: This enchantment deals 1 damage to each creature and each player.",
            ],
            |d, _| {
                let none = Condition::NoCreaturesOnBattlefield;
                conditional(d, When::EndStep { your_turn_only: false }, none, vec![], vec![Effect::SacrificeSource]);
                let each = vec![
                    damage(1, Recipient::EachCreature { without_flying: false }),
                    damage(1, Recipient::EachPlayer),
                ];
                activated(d, "{B}", false, vec![], each);
            },
        ),
        // The rider as an intervening "if" on the spell (`StopUnlessCondition`), as w3_s6's Infusion.
        "Liliana's Triumph" => s(
            &["Each opponent sacrifices a creature of their choice. If you control a Liliana planeswalker, each opponent also discards a card."],
            |d, _| {
                let edict = Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 };
                let discard = Effect::Discard { who: Who::EachOpponent, n: 1 };
                let mut a = Ability::new(vec![], vec![edict, Effect::StopUnlessCondition, discard]);
                a.condition = Some(Condition::ControlSubtypeAtLeast("Liliana", 1));
                d.spell = Some(a);
            },
        ),
        // The blessing static as Radiant Destiny's.
        "Illustrious Wanderglyph" => s(
            &[
                "Ascend",
                "Other artifact creatures you control get +2/+2 as long as you have the city's blessing.",
                "At the beginning of each upkeep, create a 1/1 colorless Gnome artifact creature token.",
            ],
            |d, t| {
                d.ascend = true;
                static_on(d, Scope::OtherYourArtifactCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (2, 2);
                st.condition = Some(StaticCondition::CitysBlessing);
                let gnome = Effect::CreateToken { who: Who::You, def: t.gnome, n: 1 };
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![gnome]);
            },
        ),
        // Annihilator as Ulamog's Crusher's; evoke as Mulldrifter's.
        "Nulldrifter" => s(
            &["When you cast this spell, draw two cards.", "Annihilator 1", "Evoke {2}{U}"],
            |d, _| {
                on(d, When::CastThisSpell, vec![], vec![draw(2)]);
                d.mp_pc.role = bolt_core::MpPcRole::ThatPlayer; // multiplayer: game/mp_pc.rs
                on(d, When::Attacks, vec![], vec![Effect::SacrificePermanents { who: Who::EachOpponent, n: 1 }]);
                evoke(d, "{2}{U}");
            },
        ),
        // The 1/1 filter as Sorcerer's Wand's (`lppa_one_one`).
        "Pendelhaven" => s(&["{T}: Add {G}.", "{T}: Target 1/1 creature gets +1/+2 until end of turn."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green]));
            let one_one = Filter { lppa_one_one: true, ..CREATURE };
            activated(d, "", true, vec![one_one], vec![Effect::Pump { slot: 0, power: 1, toughness: 2 }]);
        }),
        // As Truck Toss.
        "Wizard's Lightning" => s(
            &["This spell costs {2} less to cast if you control a Wizard.", "Wizard's Lightning deals 3 damage to any target."],
            |d, _| {
                d.reduction = Some(Reduction::IfYouControl("Wizard".into(), 2));
                spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
            },
        ),
        // Its controller is known while the spell is on the stack: the loss first, as Ertai Resurrected's draw.
        "Countersquall" => s(&["Counter target noncreature spell. Its controller loses 2 life."], |d, _| {
            let noncreature = Filter { spell_creature: Some(false), ..SPELL };
            let lose = Effect::LoseLife { who: Who::ControllerOf(0), n: 2 };
            spell(d, vec![noncreature], vec![lose, Effect::Counter(0)]);
        }),
        // As Old Thrush's search to the top.
        "Flamekin Harbinger" => s(
            &["When this creature enters, you may search your library for an Elemental card, reveal it, then shuffle and put that card on top."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Elemental"), SearchTo::Top)]),
        ),
        // The Dragon mana as Desolation of Smaug's; the tokens as Lathliss's.
        "Sarkhan, Fireblood" => s(
            &[
                "+1: You may discard a card. If you do, draw a card.",
                "+1: Add two mana in any combination of colors. Spend this mana only to cast Dragon spells.",
                "\u{2212}7: Create four 5/5 red Dragon creature tokens with flying.",
            ],
            |d, t| {
                loyalty(d, 1, Ability::new(vec![], vec![Effect::MayDiscardToDraw]));
                let mana = Effect::AddRestrictedMana { n: 2, use_: RestrictedManaUse::DragonSpell };
                loyalty(d, 1, Ability::new(vec![], vec![mana]));
                let dragons = Effect::CreateToken { who: Who::You, def: t.red_dragon_5, n: 4 };
                loyalty(d, -7, Ability::new(vec![], vec![dragons]));
            },
        ),
        // The exile as Aggressive Negotiations'.
        "Thought-Knot Seer" => s(
            &[
                "When this creature enters, target opponent reveals their hand. You choose a nonland card from it and exile that card.",
                "When this creature leaves the battlefield, target opponent draws a card.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPPONENT], vec![Effect::ChooseExileFromHand { slot: 0 }]);
                let draws = Effect::Draw { who: Who::TargetPlayer(0), n: 1 };
                on(d, When::LeavesBattlefield, vec![OPPONENT], vec![draws]);
            },
        ),
        // Ward as Evin's; "a creature dies" as Goblin Sharpshooter's, plus its own death.
        "Vein Ripper" => s(
            &["Ward\u{2014}Sacrifice a creature.", "Whenever a creature dies, target opponent loses 2 life and you gain 2 life."],
            |d, _| {
                d.ward_sacrifice = 1;
                d.ward_sacrifice_creature = true;
                for when in [When::Dies, When::AnotherCreatureDies] {
                    let drain = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 2 }, gain(2)];
                    on(d, when, vec![OPPONENT], drain);
                }
            },
        ),
        // Lane A's count (w3c_a): any player or planeswalker, not a creature.
        "Feedback Bolt" => s(
            &["Feedback Bolt deals damage to target player or planeswalker equal to the number of artifacts you control."],
            |d, _| {
                let player_or_walker = Filter { creatures: false, ..Filter::ANY };
                spell(d, vec![player_or_walker], vec![run(N::Permanents(W::You, What::ARTIFACT), Do::Damage(To::Slot(0)))]);
            },
        ),
        "Boon of Boseiju" => s(
            &["Target creature gets +X/+X until end of turn, where X is the greatest mana value among permanents you control. Untap it."],
            |d, _| {
                let x = N::Greatest(Stat::ManaValue, W::You, What::ANY);
                let pump = run(x, Do::Pump { on: On::Slot(0), power: 1, toughness: 1 });
                spell(d, vec![CREATURE], vec![pump, Effect::UntapTarget(0)]);
            },
        ),
        // "and/or": each permanent once (What's subtypes are "any of").
        "Bearded Axe" => s(
            &["Equipped creature gets +1/+1 for each Dwarf, Equipment, and/or Vehicle you control.", "Equip {2}"],
            |d, _| {
                per(d, Scope::Attached, 1, 1, N::Permanents(W::You, What::sub(&["Dwarf", "Equipment", "Vehicle"])));
                equip(d, "{2}");
            },
        ),
        // "Sacrifice a Forest or Plains": one ability per subtype, the player picks which (and the victim).
        "Knight of the Reliquary" => s(
            &[
                "This creature gets +1/+1 for each land card in your graveyard.",
                "{T}, Sacrifice a Forest or Plains: Search your library for a land card, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                per(d, Scope::This, 1, 1, N::Cards(W::You, What::LAND));
                for sub in ["Forest", "Plains"] {
                    let fetch = search(SearchFor::Land, SearchTo::Battlefield { tapped: false });
                    let n = activated(d, "", true, vec![], vec![fetch]);
                    d.activated[n].sacrifice_subtype = Some(sub);
                }
            },
        ),
        // The token grant as Ainok Strike Leader's.
        "King Darien XLVIII" => s(
            &[
                "Other creatures you control get +1/+1.",
                "{3}{G}{W}: Put a +1/+1 counter on King Darien and create a 1/1 white Soldier creature token.",
                "Sacrifice King Darien: Creature tokens you control gain hexproof and indestructible until end of turn.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (1, 1);
                let soldier = Effect::CreateToken { who: Who::You, def: t.grown("soldier_1_1_white"), n: 1 };
                activated(d, "{3}{G}{W}", false, vec![], vec![Effect::CountersSelf { n: 1 }, soldier]);
                let keywords = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                let n = activated(d, "", false, vec![], vec![Effect::GrowPc(GrowPcEffect::GrantCreatureTokensEot(keywords))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Ramunap Ruins.
        "Ipnu Rivulet" => s(
            &[
                "{T}: Add {C}.",
                "{T}, Pay 1 life: Add {U}.",
                "{1}{U}, {T}, Sacrifice a Desert: Target player mills four cards.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::of(&[Color::Blue]) });
                d.mana_ext.colored_life_cost = true;
                let mill = Effect::Mill { who: Who::TargetPlayer(0), n: 4 };
                let n = activated(d, "{1}{U}", true, vec![Filter::PLAYER], vec![mill]);
                d.activated[n].sacrifice_subtype = Some("Desert");
            },
        ),
        "Seeker of Skybreak" => s(&["{T}: Untap target creature."], |d, _| {
            activated(d, "", true, vec![CREATURE], vec![Effect::UntapTarget(0)]);
        }),
        // Devoid as Drowner of Hope's.
        "Sowing Mycospawn" => s(
            &[
                "Devoid",
                "Kicker {1}{C}",
                "When you cast this spell, search your library for a land card, put it onto the battlefield, then shuffle.",
                "When you cast this spell, if it was kicked, exile target land.",
            ],
            |d, _| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                d.kicker = ManaCost::parse("{1}{C}");
                let fetch = search(SearchFor::Land, SearchTo::Battlefield { tapped: false });
                on(d, When::CastThisSpell, vec![], vec![fetch]);
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                conditional(d, When::CastThisSpell, Condition::Kicked, vec![land], vec![Effect::Exile(0)]);
            },
        ),
        // The Forest trigger as Necklace of Girion's; "five other Forests" counts the one that entered.
        "Roiling Canopy" => s(
            &[
                "This land enters tapped.",
                "Whenever a Forest you control enters, if you control at least five other Forests, target creature you control gets +3/+3 until end of turn.",
                "{T}: Add {G}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let six = Condition::ControlSubtypeAtLeast("Forest", 6);
                let pump = vec![Effect::Pump { slot: 0, power: 3, toughness: 3 }];
                conditional(d, When::LpPaForestYouControlEnters, six, vec![YOUR_CREATURE], pump);
            },
        ),
        _ => None,
    }
}

pub const W5_D_SCRIPTED: &[&str] = &[
    "Pious Evangel // Wayward Disciple",
    "Knight of the Ebon Legion",
    "Seraph of the Scales",
    "Drana's Emissary",
    "Treetop Village",
    "Shardless Agent",
    "Surgical Skullbomb",
    "Dryad's Revival",
    "Deathgreeter",
    "Claws of Gix",
    "Weaponcraft Enthusiast",
    "Fell Stinger",
    "Pestilence",
    "Liliana's Triumph",
    "Illustrious Wanderglyph",
    "Nulldrifter",
    "Pendelhaven",
    "Wizard's Lightning",
    "Countersquall",
    "Flamekin Harbinger",
    "Sarkhan, Fireblood",
    "Thought-Knot Seer",
    "Vein Ripper",
    "Feedback Bolt",
    "Boon of Boseiju",
    "Bearded Axe",
    "Knight of the Reliquary",
    "King Darien XLVIII",
    "Ipnu Rivulet",
    "Seeker of Skybreak",
    "Sowing Mycospawn",
    "Roiling Canopy",
];
