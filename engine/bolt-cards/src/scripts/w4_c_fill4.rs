//! Cards push 4, engine lane fill4: the last precon cards that need a piece of their own
//! (bolt-core/src/game/w4c_fill4.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_fill4.rs.

use super::*;
use bolt_core::{LpNEffect, T8Effect, W3cRider, W4cCtypeDoubler};
use bolt_core::{W4cFill4Effect as Fill, W4cFill4When};

fn lane(e: Fill) -> Effect {
    Effect::LaneW4cFill4(e)
}

/// A card with this lane's hooks (it turns them on in a game).
fn uses(d: &mut CardDef) {
    d.mana_ext.w4c_fill4.uses = true;
}

/// "Fortify {cost}": attach to target land you control, as a sorcery (CR 702.67a).
fn fortify(d: &mut CardDef, cost: &str) {
    uses(d);
    let land = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        lands: true,
        ..Filter::ANY
    };
    let land = land.controlled_by(Controller::You);
    let n = activated(d, cost, false, vec![land], vec![Effect::Attach { slot: 0 }]);
    d.activated[n].sorcery = true;
}

/// Harold and Bob's rad counters' trigger. It's number 0 on the creature and on the Aura.
fn rad_trigger(d: &mut CardDef) {
    on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
}

/// "It's an Aura enchantment with enchant Forest you control and 'Enchanted Forest has "{T}: Add three
/// mana of any one color. You get two rad counters."'" The granted ability as Gift of Paradise's.
fn harold_and_bob_aura(d: &mut CardDef) {
    rad_trigger(d);
    let forest = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        lands: true,
        subtype: Some("Forest"),
        ..Filter::ANY
    };
    let forest = forest.controlled_by(Controller::You);
    d.spell = Some(Ability::new(vec![forest], vec![]));
    let rad = LpNEffect::GetRad {
        who: Who::You,
        each_player: false,
        n: 2,
        trigger: 0,
    };
    let effects = vec![Effect::AddManaOneColor(3), Effect::LaneLpN(rad)];
    let n = activated(d, "", false, vec![], effects);
    d.activated[n].granted_to_attached = true;
    d.activated[n].tap_attached = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "C.A.M.P." => s(
            &[
                "Whenever fortified land is tapped for mana, put a +1/+1 counter on target creature you control. If that creature shares a color with the mana that land produced, create a Junk token.",
                "Fortify {3}",
            ],
            |d, t| {
                let junk = Fill::IfSharesManaColorCreate {
                    slot: 0,
                    def: t.grown("junk"),
                };
                on(
                    d,
                    When::W4cFill4(W4cFill4When::FortifiedLandTappedForMana),
                    vec![YOUR_CREATURE],
                    vec![Effect::Counters { slot: 0, n: 1 }, lane(junk)],
                );
                fortify(d, "{3}");
            },
        ),
        "Harold and Bob, First Numens" => s(
            &[
                "When Harold and Bob dies, if it was a creature, return it to the battlefield. It's an Aura enchantment with enchant Forest you control and \"Enchanted Forest has '{T}: Add three mana of any one color. You get two rad counters.'\" Harold and Bob loses all other abilities.",
            ],
            |d, _| {
                uses(d);
                rad_trigger(d);
                let returns = Fill::ReturnAsAura(W3cRider(harold_and_bob_aura));
                on(d, When::Dies, vec![], vec![lane(returns)]);
            },
        ),
        "Clara Oswald" => s(
            &[
                "Impossible Girl — If Clara Oswald is your commander, choose a color before the game begins. Clara Oswald is the chosen color.",
                "If a triggered ability of a Doctor you control triggers, that ability triggers an additional time.",
                "Doctor's companion",
            ],
            |d, _| {
                uses(d);
                d.mana_ext.w4c_fill4.commander_chooses_color = true;
                d.lp_pb.w4c_ctype.doubles = Some(W4cCtypeDoubler::SubtypeCreature("Doctor"));
                // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
            },
        ),
        "Space Beleren" => s(
            &[
                "Space sculptor",
                "+1: Creatures in each sector can be blocked this turn only by creatures in the same sector.",
                "−1: Put a +1/+1 counter on each creature in the sector of your choice.",
                "−5: Destroy all creatures in the sector of your choice.",
            ],
            |d, _| {
                uses(d);
                d.mana_ext.w4c_fill4.space_sculptor = true;
                loyalty(d, 1, Ability::new(vec![], vec![lane(Fill::BlockedOnlyInSector)]));
                loyalty(d, -1, Ability::new(vec![], vec![lane(Fill::CounterOnSector)]));
                loyalty(d, -5, Ability::new(vec![], vec![lane(Fill::DestroySector)]));
            },
        ),
        _ => None,
    }
}

pub const W4_C_FILL4_SCRIPTED: &[&str] = &[
    "C.A.M.P.",
    "Harold and Bob, First Numens",
    "Clara Oswald",
    "Space Beleren",
];
