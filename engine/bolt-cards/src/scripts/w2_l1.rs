//! Cards push 2, lane L1: the cards that waited only for a grown token (the lane that grows
//! tokens), card-only (no engine-core changes). Card text: assets/CMD_oracle(_ext).json. Tests:
//! tests/w2_l1.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, LpPbEffect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Finale of Devastation's "If X is 10 or more" (pg_d3): the Soldiers, then a stop unless
        // X >= 10, then the Angels (Valkyrie Harbinger's 4/4 white flying, vigilance).
        "Finale of Glory" => s(
            &["Create X 2/2 white Soldier creature tokens with vigilance. If X is 10 or more, also create X 4/4 white Angel creature tokens with flying and vigilance."],
            |d, t| {
                let mut a = Ability::new(
                    vec![],
                    vec![
                        Effect::CreateTokensX { def: t.grown("soldier_2_2_white_vigilance") },
                        Effect::StopUnlessCondition,
                        Effect::CreateTokensX { def: t.angel_4_vigilance },
                    ],
                );
                a.condition = Some(Condition::XAtLeast(10));
                d.spell = Some(a);
            },
        ),
        // The leaves-the-battlefield half as Ilharg, the Raze-Boar's (pg_b).
        "God-Eternal Oketra" => s(
            &[
                "Whenever you cast a creature spell, create a 4/4 black Zombie Warrior creature token with vigilance.",
                "When God-Eternal Oketra dies or is put into exile from the battlefield, you may put it into its owner's library third from the top.",
            ],
            |d, t| {
                let zombie = Effect::CreateToken { who: Who::You, def: t.grown("zombie_warrior_4_4_black_vigilance"), n: 1 };
                on(d, When::YouCastCreature, vec![], vec![zombie]);
                let mut a = Ability::new(vec![], vec![Effect::SourceThirdFromTop]).optional();
                a.condition = Some(Condition::SourceInGraveyardOrExile);
                d.triggers.push(Trigger { when: When::LeavesBattlefield, ability: a });
            },
        ),
        "Maja, Bretagard Protector" => s(
            &[
                "Other creatures you control get +1/+1.",
                "Landfall — Whenever a land you control enters, create a 1/1 white Human Warrior creature token.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                let warrior = Effect::CreateToken { who: Who::You, def: t.grown("human_warrior_1_1_white"), n: 1 };
                on(d, When::LandYouControlEnters, vec![], vec![warrior]);
            },
        ),
        // As Hunted Lammasu (pre_qb).
        "Hunted Horror" => s(
            &["When this creature enters, target opponent creates two 3/3 green Centaur creature tokens with protection from black."],
            |d, t| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let centaurs = Effect::CreateToken { who: Who::TargetPlayer(0), def: t.grown("centaur_3_3_green_pro_black"), n: 2 };
                on(d, When::Enters, vec![opp], vec![centaurs]);
            },
        ),
        "Rin and Seri, Inseparable" => s(
            &[
                "Whenever you cast a Dog spell, create a 1/1 green Cat creature token.",
                "Whenever you cast a Cat spell, create a 1/1 white Dog creature token.",
                "{R}{G}{W}, {T}: Rin and Seri deals damage to any target equal to the number of Dogs you control. You gain life equal to the number of Cats you control.",
            ],
            |d, t| {
                let cat = Effect::CreateToken { who: Who::You, def: t.grown("cat_1_1_green"), n: 1 };
                on(d, When::YouCastSubtype("Dog"), vec![], vec![cat]);
                on(d, When::YouCastSubtype("Cat"), vec![], vec![Effect::CreateToken { who: Who::You, def: t.dog_white, n: 1 }]);
                let damage = Effect::LaneLpPa(LpPaEffect::DamageSlotPerSubtypeYouControl { slot: 0, sub: "Dog" });
                let gain = Effect::LaneLpPb(LpPbEffect::PerSubtypeYouControl {
                    sub: "Cat",
                    mult: 1,
                    e: &Effect::GainLife { who: Who::You, n: 0 },
                });
                activated(d, "{R}{G}{W}", true, vec![Filter::ANY], vec![damage, gain]);
            },
        ),
        // The P/T as Moon-Vigil Adherents' scale (pg_d3) on a */* base; the Knights one per opponent
        // as Darksteel Splicer's Golems (pg_p3_ycomb).
        "Silverwing Squadron" => s(
            &[
                "Silverwing Squadron's power and toughness are each equal to the number of creatures you control.",
                "Whenever this creature attacks, create a number of 2/2 white Knight creature tokens with vigilance equal to the number of opponents you have.",
            ],
            |d, t| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                st.scale = Some(Scale::PerCreatureYouControl);
                let knights = Effect::LaneLpPa(LpPaEffect::CreateTokenPerOpponent(t.grown("knight_2_2_white_vigilance")));
                on(d, When::Attacks, vec![], vec![knights]);
            },
        ),
        // Lane L5's token park.
        "Dragon Fodder" => s(&["Create two 1/1 red Goblin creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("goblin_1_1_red"), n: 2 }]);
        }),
        // Lane L5's token park; storm as Empty the Warrens / Grapeshot.
        "Hunting Pack" => s(&["Create a 4/4 green Beast creature token.", "Storm"], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("beast_4_4_green"), n: 1 }]);
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
        }),
        // Lane L7's token park.
        "Myr Sire" => s(
            &["When this creature dies, create a 1/1 colorless Phyrexian Myr artifact creature token."],
            |d, t| {
                let myr = Effect::CreateToken { who: Who::You, def: t.grown("phyrexian_myr_1_1_artifact"), n: 1 };
                on(d, When::Dies, vec![], vec![myr]);
            },
        ),
        // Lane L7's token park; the counters as Ghave and Spike Feeder, the Pentavite sacrifice as
        // Quina's "Sacrifice a Frog".
        "Pentavus" => s(
            &[
                "This creature enters with five +1/+1 counters on it.",
                "{1}, Remove a +1/+1 counter from this creature: Create a 1/1 colorless Pentavite artifact creature token with flying.",
                "{1}, Sacrifice a Pentavite: Put a +1/+1 counter on this creature.",
            ],
            |d, t| {
                d.enters_counters = Some((5, Condition::Always));
                let pentavite = Effect::CreateToken { who: Who::You, def: t.grown("pentavite_1_1_artifact_flying"), n: 1 };
                let n = activated(d, "{1}", false, vec![], vec![pentavite]);
                d.activated[n].remove_plus_counters = 1;
                let n = activated(d, "{1}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].sacrifice_subtype = Some("Pentavite");
            },
        ),
        // Lane L7's token park.
        "Regal Caracal" => s(
            &[
                "Other Cats you control get +1/+1 and have lifelink.",
                "When this creature enters, create two 1/1 white Cat creature tokens with lifelink.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourSubtype("Cat"), false, Keywords::LIFELINK);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                let cats = Effect::CreateToken { who: Who::You, def: t.grown("cat_1_1_white_lifelink"), n: 2 };
                on(d, When::Enters, vec![], vec![cats]);
            },
        ),
        // Lane L7's token park; affinity as Amanda Grayson's (trc_ta).
        "Thrumming Hivepool" => s(
            &[
                "Affinity for Slivers",
                "Slivers you control have double strike and haste.",
                "At the beginning of your upkeep, create two 1/1 colorless Sliver creature tokens.",
            ],
            |d, t| {
                d.reduction = Some(Reduction::PerYouControl("Sliver"));
                // The Hivepool is no Sliver: "Slivers you control" are the others.
                static_on(d, Scope::OtherYourSubtype("Sliver"), false, Keywords::DOUBLE_STRIKE.with(Keywords::HASTE));
                let slivers = Effect::CreateToken { who: Who::You, def: t.grown("sliver_1_1_colorless"), n: 2 };
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![slivers]);
            },
        ),
        // Lane L2's token park; the Goblins as Jacked Rabbit's CreateTokensPower, after the counter.
        "Krenko, Tin Street Kingpin" => s(
            &["Whenever Krenko attacks, put a +1/+1 counter on it, then create a number of 1/1 red Goblin creature tokens equal to Krenko's power."],
            |d, t| {
                let goblins = Effect::CreateTokensPower { def: t.grown("goblin_1_1_red") };
                on(d, When::Attacks, vec![], vec![Effect::CountersSelf { n: 1 }, goblins]);
            },
        ),
        // Lane L2's token park; entwine as Rude Awakening's (pg_b).
        "Goblin War Party" => s(
            &[
                "Choose one —",
                "• Create three 1/1 red Goblin creature tokens.",
                "• Creatures you control get +1/+1 and gain haste until end of turn.",
                "Entwine {2}{R}",
            ],
            |d, t| {
                let goblins = Effect::CreateToken { who: Who::You, def: t.grown("goblin_1_1_red"), n: 3 };
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 1 };
                let haste = Effect::GrantAll { who: Who::You, keywords: Keywords::HASTE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![goblins]),
                        Ability::new(vec![], vec![pump, haste]),
                        Ability::new(vec![], vec![goblins, pump, haste]), // entwined
                    ],
                );
                d.entwine = ManaCost::parse("{2}{R}");
            },
        ),
        // Lane L5's token park.
        "Mabel, Heir to Cragflame" => s(
            &[
                "Other Mice you control get +1/+1.",
                "When Mabel enters, create Cragflame, a legendary colorless Equipment artifact token with \"Equipped creature gets +1/+1 and has vigilance, trample, and haste\" and equip {2}.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourSubtype("Mouse"), false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("cragflame"), n: 1 }]);
            },
        ),
        // Lane L2's token park; as Witch's Cottage (pg_d1).
        "Dwarven Mine" => s(
            &[
                "This land enters tapped unless you control three or more other Mountains.",
                "When this land enters untapped, create a 1/1 red Dwarf creature token.",
            ],
            |d, t| {
                d.mana = Some(ManaSource::of(&[Color::Red]));
                d.mana_ext.enters_tapped_unless_other_subtype = Some(("Mountain", 3));
                let dwarf = Effect::CreateToken { who: Who::You, def: t.grown("dwarf_1_1_red"), n: 1 };
                on(d, When::EntersUntapped, vec![], vec![dwarf]);
            },
        ),
        // Lane L3's token park; Putrefy's target, Beast Within's "its controller creates".
        "Bovine Intervention" => s(
            &["Destroy target artifact or creature. Its controller creates a 2/2 white Ox creature token."],
            |d, t| {
                let f = Filter { artifacts: true, ..CREATURE };
                let ox = Effect::CreateToken { who: Who::ControllerOf(0), def: t.grown("ox_2_2_white"), n: 1 };
                spell(d, vec![f], vec![Effect::Destroy(0), ox]);
            },
        ),
        // Lane L3's token park; kicker as Rite of Replication's (pg_c).
        "Conqueror's Pledge" => s(
            &[
                "Kicker {6}",
                "Create six 1/1 white Kor Soldier creature tokens. If this spell was kicked, create twelve of those tokens instead.",
            ],
            |d, t| {
                let kor = t.grown("kor_soldier_1_1_white");
                d.kicker = ManaCost::parse("{6}");
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: kor, n: 6 }]);
                d.kicked_spell = Some(Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: kor, n: 12 }]));
            },
        ),
        // Lane L8's token park.
        "Tuktuk the Explorer" => s(
            &["When Tuktuk the Explorer dies, create Tuktuk the Returned, a legendary 5/5 colorless Goblin Golem artifact creature token."],
            |d, t| {
                let tuktuk = Effect::CreateToken { who: Who::You, def: t.grown("tuktuk_the_returned"), n: 1 };
                on(d, When::Dies, vec![], vec![tuktuk]);
            },
        ),
        _ => None,
    }
}

pub const W2_L1_SCRIPTED: &[&str] = &[
    "Finale of Glory",
    "God-Eternal Oketra",
    "Maja, Bretagard Protector",
    "Hunted Horror",
    "Rin and Seri, Inseparable",
    "Silverwing Squadron",
    "Dragon Fodder",
    "Hunting Pack",
    "Myr Sire",
    "Pentavus",
    "Regal Caracal",
    "Thrumming Hivepool",
    "Krenko, Tin Street Kingpin",
    "Goblin War Party",
    "Mabel, Heir to Cragflame",
    "Dwarven Mine",
    "Bovine Intervention",
    "Conqueror's Pledge",
    "Tuktuk the Explorer",
];
