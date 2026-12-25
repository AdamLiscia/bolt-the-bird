//! Cards push 5, lane PD: Commander precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_pd.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAWho as W};
use bolt_core::W4cMassAct as Act;
use bolt_core::W4cMassCmp::AtLeast;
use bolt_core::W4cMassEffect as Mass;
use bolt_core::W4cMassKind::{Creature, Subtype};
use bolt_core::W4cMassNum::N as Num;
use bolt_core::W4cMassTest::{NotSource, OneOf, Power};
use bolt_core::W4cMassWho::{Everyone, You};
use bolt_core::W4cP910When as P9When;
use bolt_core::{
    LpBEffect, LpFEffect, W3cHCount, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W3cHSet,
};

const OTHER_YOURS: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};

/// A lane A count run ("draws X cards", "mills twice X cards").
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Purestrain Genestealer's enters counters; Steelbane Hydra's counter cost; Restorative
        // Technique's "target player searches".
        "Fertilid" => s(
            &[
                "This creature enters with two +1/+1 counters on it.",
                "{1}{G}, Remove a +1/+1 counter from this creature: Target player searches their library for a basic land card, puts it onto the battlefield tapped, then shuffles.",
            ],
            |d, _| {
                d.enters_counters = Some((2, Condition::Always));
                let search = Effect::SlotPlayerSearches {
                    slot: 0,
                    what: SearchFor::BasicLand,
                    to: SearchTo::Battlefield { tapped: true },
                };
                let n = activated(d, "{1}{G}", false, vec![Filter::PLAYER], vec![search]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        // Glen Elendra Guardian's -1/-1 counter; Grim Poppet's -1/-1 counter cost (core lane H).
        "Wickerbough Elder" => s(
            &[
                "This creature enters with a -1/-1 counter on it.",
                "{G}, Remove a -1/-1 counter from this creature: Destroy target artifact or enchantment.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                d.mana_ext.enters_with_minus_counters = 1;
                let n = activated(d, "{G}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.activated[n].w3c_h.remove = Some((Kinds::MINUS, 1));
            },
        ),
        // Multikicker (its kicks are the permanent's X, `Game::times_kicked`) and Champions from
        // Beyond's X tokens; d1's 2/2 green Wolf. Cap (that recipe's): the count is the permanent's
        // X as the trigger resolves, so if this creature has left the battlefield by then (its X is
        // reset as it moves), no Wolves are made, where last-known information would make them.
        "Wolfbriar Elemental" => s(
            &[
                "Multikicker {G}",
                "When this creature enters, create a 2/2 green Wolf creature token for each time it was kicked.",
            ],
            |d, t| {
                d.mana_ext.multikicker = ManaCost::parse("{G}");
                on(d, When::Enters, vec![], vec![Effect::LaneLpB(LpBEffect::CreateTokensSourceX(t.wolf_green))]);
            },
        ),
        // Dwarven Mauler's equip discount; any other attacking creature as the target.
        "Helitrooper" => s(
            &[
                "Whenever this creature attacks, another target attacking creature gains flying until end of turn.",
                "Equip abilities you activate that target this creature cost {2} less to activate.",
            ],
            |d, _| {
                let other_attacker = Filter { attacking: true, other: true, ..CREATURE };
                on(d, When::Attacks, vec![other_attacker], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
                d.lp_f.equip_discount_targeting_self = 2;
            },
        ),
        // Puresteel Paladin's Equipment trigger; lane F's 2/2 red Rebel; Swordsman, Sharp
        // Scoundrel's "attach up to one target Equipment you control to target creature" (the
        // Rebel slot first, the Equipment slot optional).
        "Barret, Avalanche Leader" => s(
            &[
                "Avalanche! \u{2014} Whenever an Equipment you control enters, create a 2/2 red Rebel creature token.",
                "At the beginning of combat on your turn, attach up to one target Equipment you control to target Rebel you control.",
            ],
            |d, t| {
                let rebel = Effect::CreateToken { who: Who::You, def: t.rebel, n: 1 };
                on(d, When::LpSEquipmentYouControlEnters, vec![], vec![rebel]);
                let gear = Filter { subtype: Some("Equipment"), controller: Controller::You, ..ARTIFACT };
                let your_rebel = Filter { subtype: Some("Rebel"), ..YOUR_CREATURE };
                let attach = Effect::LaneLpF(LpFEffect::AttachSlotTo { what: 1, to: 0 });
                let mut a = Ability::new(vec![your_rebel, gear], vec![attach]);
                a.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability: a });
            },
        ),
        // The commander "choose both" as Nexus Mentality's; X draws and twice X milled as lane A
        // counts. Both modes: two "target player" words, so the second slot's filter differs
        // (`other`, which players ignore) and one player may be chosen for both.
        "Drown in Dreams" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "\u{2022} Target player draws X cards.",
                "\u{2022} Target player mills twice X cards.",
            ],
            |d, _| {
                let again = Filter { other: true, ..Filter::PLAYER };
                let draw = run(N::X, Do::Draw(W::Slot(0)));
                let mill = |slot| run(N::Times(2, &N::X), Do::Mill(W::Slot(slot)));
                d.modes = vec![
                    Ability::new(vec![Filter::PLAYER], vec![draw]),
                    Ability::new(vec![Filter::PLAYER], vec![mill(0)]),
                    Ability::new(vec![Filter::PLAYER, again], vec![draw, mill(1)]),
                ];
                d.last_mode_needs_commander = true;
            },
        ),
        "Restore" => s(&["Put target land card from a graveyard onto the battlefield under your control."], |d, _| {
            let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::Any) };
            spell(d, vec![land], vec![Effect::Reanimate(0)]);
        }),
        // Eternal Skylord's amass and Zombie-token static (the Army is asked for with two or more).
        "Gleaming Overseer" => s(
            &["When this creature enters, amass Zombies 1.", "Zombie tokens you control have hexproof and menace."],
            |d, t| {
                let amass = Effect::Amass { subtype: "Zombie", n: 1, def: t.grown("zombie_army") };
                on(d, When::Enters, vec![], vec![amass]);
                let both = Keywords::HEXPROOF.with(Keywords::MENACE);
                static_on(d, Scope::W4cSmallYourSubtypeTokens("Zombie"), false, both);
            },
        ),
        // Architect of the Untamed's energy cost; lane mass's "all other creatures" to hand.
        "Aethersquall Ancient" => s(
            &[
                "At the beginning of your upkeep, you get {E}{E}{E} .",
                "Pay eight {E}: Return all other creatures to their owners' hands. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Energy(3)]);
                let others = Effect::LaneW4cMass(Mass::All {
                    who: Everyone,
                    tests: &[OneOf(&[Creature]), NotSource],
                    acts: &[Act::ReturnToHand],
                });
                let n = activated(d, "", false, vec![], vec![others]);
                d.activated[n].lppa_energy = 8;
                d.activated[n].sorcery = true;
            },
        ),
        // Darien's "whenever you're dealt damage" (the damage as the amount); Prize Pig's "that
        // many" counters of the card's own kind (charge); Purestrain Genestealer's "you may remove
        // ... If you do".
        "Sun Droplet" => s(
            &[
                "Whenever you're dealt damage, put that many charge counters on this artifact.",
                "At the beginning of each upkeep, you may remove a charge counter from this artifact. If you do, you gain 1 life.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                const CHARGE: Effect = Effect::LaneW3cH(Op::Put { on: At::Source, kind: Kinds::OWN, n: 1 });
                let that_many = Effect::LaneW3cH(Op::With { count: W3cHCount::EventAmount, e: &CHARGE });
                on(d, When::LpOYoureDealtDamage, vec![], vec![that_many]);
                const THEN: &[Effect] = &[
                    Effect::LaneW3cH(Op::Remove { from: At::Source, kinds: Kinds::OWN, n: 1, up_to: false }),
                    Effect::GainLife { who: Who::You, n: 1 },
                ];
                let ask = Effect::LaneW3cH(Op::May { count: W3cHCount::OnSource(Kinds::OWN), at_least: 1, then: THEN });
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![ask]);
            },
        ),
        // ---- Round 2 ----
        // Surly Badgersaur's three discard triggers (lane p910); the 2/2 black Zombie.
        "Bone Miser" => s(
            &[
                "Whenever you discard a creature card, create a 2/2 black Zombie creature token.",
                "Whenever you discard a land card, add {B}{B}.",
                "Whenever you discard a noncreature, nonland card, draw a card.",
            ],
            |d, t| {
                let discard = |creature, land| When::W4cP910(P9When::YouDiscard { creature, land });
                on(d, discard(true, false), vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 }]);
                on(d, discard(false, true), vec![], vec![Effect::AddMana { color: Color::Black, n: 2 }]);
                on(d, discard(false, false), vec![], vec![Effect::Draw { who: Who::You, n: 1 }]);
            },
        ),
        // Secrets of the Dead's trigger (lane E).
        "Burning Vengeance" => s(
            &["Whenever you cast a spell from your graveyard, this enchantment deals 2 damage to any target."],
            |d, _| {
                let when = When::LaneW3cE(bolt_core::game::w3c_e::W3cEWhen::YouCastFromYourGraveyard);
                on(d, when, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
            },
        ),
        // The Sieges' chosen mode (Citadel Siege, Frontier Siege).
        "Palace Siege" => s(
            &[
                "As this enchantment enters, choose Khans or Dragons.",
                "\u{2022} Khans \u{2014} At the beginning of your upkeep, return target creature card from your graveyard to your hand.",
                "\u{2022} Dragons \u{2014} At the beginning of your upkeep, each opponent loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                d.enter_modes = true;
                let upkeep = When::Upkeep { your_turn_only: true };
                let card = graveyard_cards(true, Controller::You);
                conditional(d, upkeep, Condition::ChosenMode(0), vec![card], vec![Effect::Bounce(0)]);
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }];
                conditional(d, upkeep, Condition::ChosenMode(1), vec![], drain);
            },
        ),
        // Honored Knight-Captain's Equipment search, as a "may"; Aurelia's first-attack trigger,
        // with lane mass untapping the Samurai.
        "Godo, Bandit Warlord" => s(
            &[
                "When Godo enters, you may search your library for an Equipment card, put it onto the battlefield, then shuffle.",
                "Whenever Godo attacks for the first time each turn, untap it and all Samurai you control. After this phase, there is an additional combat phase.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Equipment"), SearchTo::Battlefield { tapped: false })]);
                let samurai = Effect::LaneW4cMass(Mass::All { who: You, tests: &[OneOf(&[Subtype("Samurai")])], acts: &[Act::Untap] });
                let effects = vec![Effect::UntapSelf, samurai, Effect::AdditionalCombatAfterThisPhase];
                on(d, When::AttacksFirstTimeEachTurn, vec![], effects);
            },
        ),
        // ---- Round 3 ----
        // Level up as Guul Draz Assassin's (level counters are its kind counters); the printed
        // Flying lines belong to the level bands, so the card's own flying is a level-2 static, and
        // the Merfolk lord static is level 4's.
        "Coralhelm Commander" => s(
            &["Level up {1}", "LEVEL 2-3", "3/3", "LEVEL 4+", "4/4", "Other Merfolk creatures you control get +1/+1."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].sorcery = true; // "Level up only as a sorcery."
                d.mana_ext.level_pt = [(2, 3, 3), (4, 4, 4)];
                d.keywords = d.keywords.without(Keywords::FLYING);
                static_on(d, Scope::This, false, Keywords::FLYING);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(2));
                static_on(d, Scope::OtherYourSubtype("Merfolk"), false, Keywords::NONE);
                let lord = d.statics.last_mut().expect("just added");
                (lord.power, lord.toughness) = (1, 1);
                lord.condition = Some(StaticCondition::KindCountersAtLeast(4));
            },
        ),
        // "Whenever this creature is dealt damage"; Mikaeus's counters on each other creature you
        // control (core lane H).
        "Bellowing Aegisaur" => s(
            &["Enrage \u{2014} Whenever this creature is dealt damage, put a +1/+1 counter on each other creature you control."],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let each = Effect::LaneW3cH(Op::PutEach { set: W3cHSet::Filter(&OTHER_YOURS), n: 1, untap: false });
                on(d, When::DealtDamage, vec![], vec![each]);
            },
        ),
        // A Saga as Three Blind Mice; lane mass's power test.
        "Vault 75: Middle School" => s(
            &[
                "I \u{2014} Exile all creatures with power 4 or greater.",
                "II, III \u{2014} Put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                let big = Effect::LaneW4cMass(Mass::All {
                    who: Everyone,
                    tests: &[OneOf(&[Creature]), Power(AtLeast, Num(4))],
                    acts: &[Act::Exile],
                });
                chapter(d, 1, Ability::new(vec![], vec![big]));
                for n in [2, 3] {
                    chapter(d, n, Ability::new(vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]));
                }
            },
        ),
        // Sarkhan, Soul Aflame's subtype discount; any Dinosaur as the target.
        "Otepec Huntmaster" => s(
            &["Dinosaur spells you cast cost {1} less to cast.", "{T}: Target Dinosaur gains haste until end of turn."],
            |d, _| {
                d.mana_ext.subtype_spell_discount = Some(("Dinosaur", 1));
                let dino = Filter { subtype: Some("Dinosaur"), ..CREATURE };
                activated(d, "", true, vec![dino], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
            },
        ),
        _ => None,
    }
}

pub const W5_PD_SCRIPTED: &[&str] = &[
    "Fertilid",
    "Wickerbough Elder",
    "Wolfbriar Elemental",
    "Helitrooper",
    "Barret, Avalanche Leader",
    "Drown in Dreams",
    "Restore",
    "Gleaming Overseer",
    "Aethersquall Ancient",
    "Sun Droplet",
    "Bone Miser",
    "Burning Vengeance",
    "Palace Siege",
    "Godo, Bandit Warlord",
    "Coralhelm Commander",
    "Bellowing Aegisaur",
    "Vault 75: Middle School",
    "Otepec Huntmaster",
];
