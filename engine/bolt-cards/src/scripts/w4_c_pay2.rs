//! Push 4 core, lane pay2: payments on resolution, mana with a restriction or a rider, mana that stays,
//! and morph costs with {X} (engine: game/w4c_pay2.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_pay2.rs.
//!
//! As in lane mana, a mana ability with a restriction or a rider beside no plain one is activated by the
//! player; the automatic payment doesn't use it.

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::{
    LpPaEffect, W4cManaCount, W4cManaEffect, W4cManaRider, W4cManaUse, W4cPay2Effect, W4cPay2Use,
};

const ANY_COLOR: [bool; 5] = [true; 5];

fn e(effect: W4cPay2Effect) -> Effect {
    Effect::LaneW4cPay2(effect)
}

/// A card of this lane: the engine's hooks run.
fn lane(d: &mut CardDef) {
    d.mana_ext.w4c_pay2.card = true;
}

/// "Add one [mana]. Spend this mana only to ...", or with a rider: a mana ability's effect.
fn one_mana(mana: ManaSource, use_: Option<W4cManaUse>, rider: Option<W4cManaRider>) -> Effect {
    let n = W4cManaCount::Fixed(1);
    Effect::LaneW4cMana(W4cManaEffect::Add { mana, n, use_, rider })
}

/// "Reconfigure [cost]" (CR 702.151a), as Komainu Battle Armor's (pg_p3_reconfig.rs).
fn reconfigure(d: &mut CardDef, cost: &str) {
    d.lp_pa.reconfigure = true;
    let another = Filter {
        other: true,
        ..YOUR_CREATURE
    };
    let attach = Effect::LaneLpPa(LpPaEffect::ReconfigureAttach(0));
    let n = activated(d, cost, false, vec![another], vec![attach]);
    d.activated[n].sorcery = true;
    let unattach = Effect::LaneLpPa(LpPaEffect::ReconfigureUnattach);
    let n = activated(d, cost, false, vec![], vec![unattach]);
    d.activated[n].sorcery = true;
    d.activated[n].lpa_only_if = Some(Condition::LpPaSourceAttachedToCreature);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- mana with a new restriction ----
        "Lord of the Forsaken" => s(
            &[
                "{B}, Sacrifice another creature: Target player mills three cards.",
                "Pay 1 life: Add {C}. Spend this mana only to cast a spell from your graveyard.",
            ],
            |d, _| {
                lane(d);
                let mill = Effect::Mill { who: Who::TargetPlayer(0), n: 3 };
                let n = activated(d, "{B}", false, vec![Filter::PLAYER], vec![mill]);
                d.activated[n].sacrifice_other_creature = true;
                let c = ManaSource { colorless: true, ..ManaSource::default() };
                let graveyard = W4cManaUse::W4cPay2(W4cPay2Use::SpellsFromYourGraveyard);
                let n = activated(d, "", false, vec![], vec![one_mana(c, Some(graveyard), None)]);
                d.activated[n].life = 1;
            },
        ),
        "Galazeth Prismari" => s(
            &[
                "When Galazeth Prismari enters, create a Treasure token.",
                "Artifacts you control have \"{T}: Add one mana of any color. Spend this mana only to cast an instant or sorcery spell.\"",
            ],
            |d, t| {
                lane(d);
                d.mana_ext.w4c_pay2.artifacts_make_spell_mana = true;
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::Enters, vec![], vec![treasure]);
            },
        ),
        "Narset of the Ancient Way" => s(
            &[
                "+1: You gain 2 life. Add {U}, {R}, or {W}. Spend this mana only to cast a noncreature spell.",
                "\u{2212}2: Draw a card, then you may discard a card. When you discard a nonland card this way, Narset deals damage equal to that card's mana value to target creature or planeswalker.",
                "\u{2212}6: You get an emblem with \"Whenever you cast a noncreature spell, this emblem deals 2 damage to any target.\"",
            ],
            |d, _| {
                lane(d);
                let mana = W4cPay2Effect::AddOneColor {
                    of: [true, true, false, true, false],
                    n: W4cManaCount::Fixed(1),
                    kept: false,
                    use_: Some(W4cManaUse::W4cPay2(W4cPay2Use::NoncreatureSpells)),
                };
                let gain = Effect::GainLife { who: Who::You, n: 2 };
                loyalty(d, 1, Ability::new(vec![], vec![gain, e(mana)]));
                // Trigger 0, "when you discard a nonland card this way"; trigger 1, the emblem's.
                let by_value = W3cAEffect::Run(W3cACount::Amount, W3cADo::Damage(W3cATo::Slot(0)));
                on(d, When::Never, vec![CREATURE_OR_PLANESWALKER], vec![by_value.effect()]);
                on(d, When::Never, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
                let discard = vec![
                    draw(1),
                    e(W4cPay2Effect::MayDiscardNoted),
                    e(W4cPay2Effect::ReflexiveIfNonlandDiscarded(0)),
                ];
                loyalty(d, -2, Ability::new(vec![], discard));
                let kind = EmblemKind::Triggered { when: When::YouCastNoncreature, trigger: 1 };
                loyalty(d, -6, Ability::new(vec![], vec![Effect::Emblem(kind)]));
            },
        ),
        // ---- mana with a rider for the spell it pays for ----
        "Biophagus" => s(
            &["Genomic Enhancement \u{2014} {T}: Add one mana of any color. If this mana is spent to cast a creature spell, that creature enters with an additional +1/+1 counter on it."],
            |d, _| {
                lane(d);
                let rider = Some(W4cManaRider::W4cPay2CreatureCounter);
                activated(d, "", true, vec![], vec![one_mana(ManaSource::of(&Color::ALL), None, rider)]);
            },
        ),
        // ---- mana that stays, in a color chosen then ----
        "Photon, Mighty Marvel" => s(
            &["Whenever Photon deals combat damage to a player, add that much mana of any one color. Until end of turn, you don't lose this mana as steps and phases end."],
            |d, _| {
                lane(d);
                let mana = W4cPay2Effect::AddOneColor { of: ANY_COLOR, n: W4cManaCount::Amount, kept: true, use_: None };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![e(mana)]);
            },
        ),
        "Tanuki Transplanter" => s(
            &[
                "Whenever this creature or equipped creature attacks, add an amount of {G} equal to its power. Until end of turn, you don't lose this mana as steps and phases end.",
                "Reconfigure {3}",
            ],
            |d, _| {
                lane(d);
                d.lp_pb.w4c_actcost2.equipped_attacks = true; // which creature it was
                let mana = ManaSource::of(&[Color::Green]);
                let add = |equipped| vec![e(W4cPay2Effect::AddKeptAttackersPower { mana, equipped })];
                on(d, When::Attacks, vec![], add(false));
                on(d, When::EquippedAttacks, vec![], add(true));
                reconfigure(d, "{3}");
            },
        ),
        "Branch of Vitu-Ghazi" => s(
            &[
                "{T}: Add {C}.",
                "Disguise {3}",
                "When this land is turned face up, add two mana of any one color. Until end of turn, you don't lose this mana as steps and phases end.",
            ],
            |d, _| {
                lane(d);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.morph = ManaCost::parse("{3}");
                d.lp_pc.disguise = true;
                let mana = W4cPay2Effect::AddOneColor { of: ANY_COLOR, n: W4cManaCount::Fixed(2), kept: true, use_: None };
                on(d, When::TurnedFaceUp, vec![], vec![e(mana)]);
            },
        ),
        // ---- payments as something resolves ----
        "Mortarion, Daemon Primarch" => s(
            &["Primarch of the Death Guard \u{2014} At the beginning of your end step, you may pay {X}. If you do, create X 2/2 black Astartes Warrior creature tokens with menace. X can't be greater than the amount of life you lost this turn."],
            |d, t| {
                lane(d);
                let def = t.grown("astartes_warrior_2_2_black_menace");
                let end = When::EndStep { your_turn_only: true };
                on(d, end, vec![], vec![e(W4cPay2Effect::MayPayXTokensLifeLost { def })]);
            },
        ),
        // ---- morph costs with {X} ----
        "Bane of the Living" => s(
            &[
                "Morph {X}{B}{B}",
                "When this creature is turned face up, all creatures get -X/-X until end of turn.",
            ],
            |d, _| {
                lane(d);
                d.morph = ManaCost::parse("{X}{B}{B}");
                const ALL: W3cAOn = W3cAOn::Each(W3cAWho::Everyone, W3cAWhat::CREATURE);
                let shrink = W3cAEffect::Run(W3cACount::X, W3cADo::Pump { on: ALL, power: -1, toughness: -1 });
                on(d, When::TurnedFaceUp, vec![], vec![shrink.effect()]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_PAY2_SCRIPTED: &[&str] = &[
    "Lord of the Forsaken",
    "Galazeth Prismari",
    "Narset of the Ancient Way",
    "Biophagus",
    "Photon, Mighty Marvel",
    "Tanuki Transplanter",
    "Branch of Vitu-Ghazi",
    "Mortarion, Daemon Primarch",
    "Bane of the Living",
];
