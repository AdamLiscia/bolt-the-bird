//! Cards push 3, lane C_P: cards unlocked by the choices lane P gave the player
//! (bolt-core/src/game/w3c_p.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_p.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::SubsystemEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- the player picks every sacrifice, copies' targets, the commander equipped ----
        "Kellogg, Dangerous Mind" => s(
            &[
                "Whenever Kellogg attacks, create a Treasure token.",
                "Sacrifice five Treasures: Gain control of target creature for as long as you control Kellogg. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::Attacks, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                let n = activated(d, "", false, vec![CREATURE], vec![Effect::GainControlWhileSource(0)]);
                d.activated[n].sacrifice_subtype = Some("Treasure");
                d.activated[n].sacrifice_subtype_count = 5;
                d.activated[n].sorcery = true;
            },
        ),
        // Replicate as Pyromatics'.
        "Super Combo" => s(
            &["Replicate {2}", "Target creature you control deals damage equal to its power to target creature an opponent controls."],
            |d, _| {
                d.mana_ext.multikicker = ManaCost::parse("{2}");
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellPerReplicate]);
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bite { from: 0, to: 1 }]);
            },
        ),
        // As Commander's Plate.
        "Unstable Molecule Suit" => s(
            &["Equipped creature gets +2/+2 and has indestructible.", "Equip commander {2}", "Equip {4}"],
            |d, _| {
                attached(d, false, 2, 2, Keywords::INDESTRUCTIBLE);
                let to_commander = Effect::Subsystem(SubsystemEffect::AttachToYourCommander);
                let n = activated(d, "{2}", false, vec![], vec![to_commander]);
                d.activated[n].sorcery = true;
                equip(d, "{4}");
            },
        ),
        // ---- amass ----
        "Lazotep Reaver" => s(&["When this creature enters, amass Zombies 1."], |d, t| {
            let amass = Effect::Amass { subtype: "Zombie", n: 1, def: t.grown("zombie_army") };
            on(d, When::Enters, vec![], vec![amass]);
        }),
        // ---- escape ----
        "Sentinel's Eyes" => s(
            &["Enchant creature", "Enchanted creature gets +1/+1 and has vigilance.", "Escape—{W}, Exile two other cards from your graveyard."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::VIGILANCE);
                d.mana_ext.escape = Some((ManaCost::parse("{W}").expect("cost"), 2, 0));
            },
        ),
        "Ox of Agonas" => s(
            &[
                "When this creature enters, discard your hand, then draw three cards.",
                "Escape—{R}{R}, Exile eight other cards from your graveyard.",
                "This creature escapes with a +1/+1 counter on it.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::YouDiscardHand, draw(3)]);
                d.mana_ext.escape = Some((ManaCost::parse("{R}{R}").expect("cost"), 8, 1));
            },
        ),
        "Charred Graverobber" => s(
            &[
                "When this creature enters, return target outlaw card from your graveyard to your hand.",
                "Escape—{3}{B}{B}, Exile four other cards from your graveyard.",
                "This creature escapes with a +1/+1 counter on it.",
            ],
            |d, _| {
                // Outlaws (CR 700.12).
                let outlaw = Filter {
                    subtypes_any: &["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"],
                    ..graveyard_cards(false, Controller::You)
                };
                on(d, When::Enters, vec![outlaw], vec![Effect::Bounce(0)]);
                d.mana_ext.escape = Some((ManaCost::parse("{3}{B}{B}").expect("cost"), 4, 1));
            },
        ),
        // ---- copies of and new targets for spells and abilities ----
        // As Lithoform Engine's first ability; film counters as Wishclaw Talisman's.
        "Peter Parker's Camera" => s(
            &[
                "This artifact enters with three film counters on it.",
                "{2}, {T}, Remove a film counter from this artifact: Copy target activated or triggered ability you control. You may choose new targets for the copy.",
            ],
            |d, _| {
                d.zones.enters_with_kind_counters = 3;
                let ability = Filter { spells: false, abilities: true, controller: Controller::You, ..SPELL };
                let n = activated(d, "{2}", true, vec![ability], vec![Effect::CopyTargetAbilityYouControl(0)]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        "Return the Favor" => s(
            &[
                "Spree",
                "+ {1} — Copy target instant spell, sorcery spell, activated ability, or triggered ability. You may choose new targets for the copy.",
                "+ {1} — Change the target of target spell or ability with a single target.",
            ],
            |d, _| {
                // Spree: one mode for each combination of the + modes, each with their total cost.
                let any = Filter { abilities: true, spell_instant_or_sorcery: true, ..SPELL };
                let aimed = Filter { abilities: true, single_target: true, ..SPELL };
                d.modes = vec![
                    Ability::new(vec![any], vec![Effect::W3cPCopySpellOrAbility(0)]),
                    Ability::new(vec![aimed], vec![Effect::W3cPChangeTarget(0)]),
                    Ability::new(vec![any, aimed], vec![Effect::W3cPCopySpellOrAbility(0), Effect::W3cPChangeTarget(1)]),
                ];
                d.mode_costs = ["{1}", "{1}", "{2}"].map(|c| ManaCost::parse(c).expect("cost")).to_vec();
            },
        ),
        _ => None,
    }
}

pub const W3_C_P_SCRIPTED: &[&str] = &[
    "Kellogg, Dangerous Mind",
    "Super Combo",
    "Unstable Molecule Suit",
    "Lazotep Reaver",
    "Sentinel's Eyes",
    "Ox of Agonas",
    "Charred Graverobber",
    "Peter Parker's Camera",
    "Return the Favor",
];

// Parked:
// Amphibian Downpour: [needs:multiplayer] the storm count only counts seats 0 and 1's spells.
// Spreading Insurrection: [needs:multiplayer] the storm count only counts seats 0 and 1's spells.
// Overcharged Amalgam: [needs:keyword-trigger] a trigger on this creature exploiting a creature.
// Selfless Safewright: [needs:other] creatures of a chosen type gain hexproof and indestructible until end of turn.
// Azorius Guildmage: [needs:other] a target filter for activated abilities only.
// Abstruse Archaic: [needs:other] a target filter for abilities from a colorless source.
// The Peregrine Dynamo: [needs:other] a target filter for abilities from another legendary source that's no commander.
