//! Playgroup decks, Mac lane CL: Cloud Strife's (NL 398) parked cards, each needing a rules
//! mechanism. Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_lp_cl.rs. Engine pieces: bolt-core/src/game/lp_cl.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpClEffect;

fn lane(e: LpClEffect) -> Effect {
    Effect::LaneLpCl(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Yuffie, Materia Hunter" => s(
            &[
                "Ninjutsu {1}{R}",
                "When Yuffie enters, gain control of target noncreature artifact for as long as you control Yuffie. Then you may attach an Equipment you control to Yuffie.",
            ],
            |d, _| {
                // Ninjutsu (CR 702.49): from hand, returning an unblocked attacker (game/lp_cl.rs).
                let n = activated(d, "{1}{R}", false, vec![], vec![lane(LpClEffect::Ninjutsu)]);
                d.activated[n].lpcl_ninjutsu = true;
                let noncreature_artifact = Filter { noncreature: true, ..ARTIFACT };
                on(
                    d,
                    When::Enters,
                    vec![noncreature_artifact],
                    vec![Effect::GainControlWhileSource(0), lane(LpClEffect::MayAttachEquipmentToSource)],
                );
            },
        ),
        "Fighter Class" => s(
            &[
                "When this Class enters, search your library for an Equipment card, reveal it, put it into your hand, then shuffle.",
                "{1}{R}{W}: Level 2",
                "Equip abilities you activate cost {2} less to activate.",
                "{3}{R}{W}: Level 3",
                "Whenever a creature you control attacks, up to one target creature blocks it this combat if able.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Equipment"), SearchTo::Hand)]);
                let n = activated(d, "{1}{R}{W}", false, vec![], vec![Effect::ClassLevelUp(2)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 2;
                // Lane F's equip discount, from level 2 (game/lp_f.rs).
                d.lp_f.equip_discount = 2;
                d.lp_f.equip_discount_class_level = 2;
                let n = activated(d, "{3}{R}{W}", false, vec![], vec![Effect::ClassLevelUp(3)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 3;
                // A blocking requirement on the target (CR 509.1c; game/lp_cl.rs), the attacker in
                // the trigger's `extra`.
                let mut lure = Ability::new(vec![CREATURE], vec![lane(LpClEffect::SlotBlocksExtraIfAble(0))]);
                lure.min_targets = Some(0);
                lure.condition = Some(Condition::ClassLevelAtLeast(3));
                d.triggers.push(Trigger { when: When::LpClCreatureYouControlAttacksExtra, ability: lure });
            },
        ),
        "The Aetherspark" => s(
            &[
                "As long as The Aetherspark is attached to a creature, The Aetherspark can't be attacked and has \"Whenever equipped creature deals combat damage during your turn, put that many loyalty counters on The Aetherspark.\"",
                "+1: Attach The Aetherspark to up to one target creature you control. Put a +1/+1 counter on that creature.",
                "\u{2212}5: Draw two cards.",
                "\u{2212}10: Add ten mana of any one color.",
            ],
            |d, _| {
                // Unattached it has no equipped creature, so the granted trigger never fires.
                d.lp_cl.cant_be_attacked_while_attached = true;
                on(d, When::LpClEquippedDealsCombatDamageYourTurn, vec![], vec![lane(LpClEffect::LoyaltyCountersAmount)]);
                let mut attach = Ability::new(vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }, Effect::Counters { slot: 0, n: 1 }]);
                attach.min_targets = Some(0);
                loyalty(d, 1, attach);
                loyalty(d, -5, Ability::new(vec![], vec![draw(2)]));
                loyalty(d, -10, Ability::new(vec![], vec![Effect::AddManaOneColor(10)]));
            },
        ),
        _ => None,
    }
}

/// The cards this lane scripts.
pub const PG_LP_CL_SCRIPTED: &[&str] = &["Yuffie, Materia Hunter", "Fighter Class", "The Aetherspark"];
