//! Part 3, Mac lane PA: reconfigure (CR 702.151) and the CMD pool's reconfigure cards: Komainu
//! Battle Armor (Adam's Marisi, NL 132). Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_p3_reconfig.rs. Engine pieces: bolt-core/src/game/lp_pa.rs and `Game::types_of`.

use super::*;
use bolt_core::LpPaEffect;

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

/// "Reconfigure [cost]" (CR 702.151a): "[Cost]: Attach this permanent to another target creature
/// you control. Activate only as a sorcery." and "[Cost]: Unattach this permanent. Activate only
/// if this permanent is attached to a creature and only as a sorcery." While attached it isn't a
/// creature (CR 702.151b, `LpPaExt::reconfigure`).
pub(super) fn reconfigure(d: &mut CardDef, cost: &str) {
    d.lp_pa.reconfigure = true;
    let another = Filter {
        other: true,
        ..YOUR_CREATURE
    };
    let n = activated(
        d,
        cost,
        false,
        vec![another],
        vec![lane(LpPaEffect::ReconfigureAttach(0))],
    );
    d.activated[n].sorcery = true;
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![lane(LpPaEffect::ReconfigureUnattach)],
    );
    d.activated[n].sorcery = true;
    d.activated[n].lpa_only_if = Some(Condition::LpPaSourceAttachedToCreature);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Komainu Battle Armor" => s(
            &[
                "Equipped creature gets +2/+2 and has menace.",
                "Whenever this creature or equipped creature deals combat damage to a player, goad each creature that player controls.",
                "Reconfigure {4}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::MENACE);
                let goad = vec![lane(LpPaEffect::GoadAllOfDamagedPlayer)];
                on(d, When::DealsCombatDamageToPlayer, vec![], goad.clone());
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], goad);
                reconfigure(d, "{4}");
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (checked by `tests/pg_p3_reconfig.rs`). Komainu Battle Armor is
/// the only reconfigure card in the CMD pool.
pub const PG_P3_RECONFIG_SCRIPTED: &[&str] = &["Komainu Battle Armor"];
