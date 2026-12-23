//! Push 4 core piece dmgmod: cards whose static changes damage (bolt-core/src/game/w4c_dmgmod.rs). Card
//! text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_dmgmod.rs.

use super::*;
use bolt_core::game::w4c_dmgmod::{
    DmgChange, DmgKind, DmgMod, DmgRecipient as To, DmgSource as From, W4cDmgmodEffect as Dmg,
};

const fn dmg(source: From, to: To, kind: DmgKind, change: DmgChange) -> DmgMod {
    DmgMod {
        source,
        to,
        kind,
        change,
    }
}

const ANY: DmgKind = DmgKind::Any;
const COMBAT: DmgKind = DmgKind::Combat;
const NONCOMBAT: DmgKind = DmgKind::Noncombat;
const DOUBLE: DmgChange = DmgChange::Times(2);
const PLUS_ONE: DmgChange = DmgChange::Plus(1);
const PREVENT: DmgChange = DmgChange::PreventAll;

const RED: u8 = 3; // WUBRG

static MECHANIZED: &[DmgMod] = &[dmg(
    From::YoursOfColorOrArtifact(RED),
    To::OpponentOrTheirs,
    ANY,
    PLUS_ONE,
)];
static TOR_WAUKI: &[DmgMod] = &[dmg(From::AnotherYours, To::Anyone, NONCOMBAT, PLUS_ONE)];
static MARAUDERS: &[DmgMod] = &[dmg(From::Yours, To::Anyone, ANY, DOUBLE)];
static FOG_BANK: &[DmgMod] = &[
    dmg(From::Any, To::This, COMBAT, PREVENT),
    dmg(From::This, To::Anyone, COMBAT, PREVENT),
];
static FLAIL: &[DmgMod] = &[
    dmg(From::Attached, To::Anyone, COMBAT, DOUBLE),
    dmg(From::CreatureOtherThanAttached, To::Attached, COMBAT, DOUBLE),
];
static WANDERER: &[DmgMod] = &[dmg(From::Any, To::YouOrYourOthers, NONCOMBAT, PREVENT)];
static ALTISAUR: &[DmgMod] = &[dmg(
    From::Any,
    To::YourOther("Dinosaur"),
    ANY,
    DmgChange::PreventAllBut(1),
)];
static UNREST: &[DmgMod] = &[dmg(From::YourCreatureWithPlusCounter, To::Anyone, ANY, DOUBLE)];
static THOR: &[DmgMod] = &[dmg(From::AnotherYours, To::OpponentOrTheirs, ANY, PLUS_ONE)];
static HABIT: &[DmgMod] = &[dmg(From::Any, To::Attached, ANY, DmgChange::PreventAddCounters)];
static OBOSH: &[DmgMod] = &[dmg(From::YoursWithOddManaValue, To::Anyone, ANY, DOUBLE)];

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Mechanized Warfare" => s(
            &["If a red or artifact source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 1 instead."],
            |d, _| d.zones.w4c_dmgmod.mods = MECHANIZED,
        ),
        "Tor Wauki the Younger" => s(
            &[
                "If another source you control would deal noncombat damage to a permanent or player, it deals that much damage plus 1 to that permanent or player instead.",
                "Whenever you cast an instant or sorcery spell, Tor Wauki deals 2 damage to any target.",
            ],
            |d, _| {
                d.zones.w4c_dmgmod.mods = TOR_WAUKI;
                on(d, When::YouCastInstantOrSorcery, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
            },
        ),
        "Angrath's Marauders" => s(
            &["If a source you control would deal damage to a permanent or player, it deals double that damage to that permanent or player instead."],
            |d, _| d.zones.w4c_dmgmod.mods = MARAUDERS,
        ),
        "Fog Bank" => s(
            &["Prevent all combat damage that would be dealt to and dealt by this creature."],
            |d, _| d.zones.w4c_dmgmod.mods = FOG_BANK,
        ),
        "Lightning, Army of One" => s(
            &["Stagger — Whenever Lightning deals combat damage to a player, until your next turn, if a source would deal damage to that player or a permanent that player controls, it deals double that damage instead."],
            |d, _| {
                let double = Effect::LaneW4cDmgmod(Dmg::DoubleToDamagedPlayer);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![double]);
            },
        ),
        "Inquisitor's Flail" => s(
            &[
                "If equipped creature would deal combat damage, it deals double that damage instead.",
                "If another creature would deal combat damage to equipped creature, it deals double that damage to equipped creature instead.",
                "Equip {2}",
            ],
            |d, _| {
                d.zones.w4c_dmgmod.mods = FLAIL;
                equip(d, "{2}");
            },
        ),
        "Old Fat Spider Can't See Me" => s(
            &[
                "I — Target creature you control gains hexproof for as long as this Saga remains on the battlefield.",
                "II — Prevent all damage that would be dealt by up to one target creature for as long as this Saga remains on the battlefield.",
                "III, IV — Draw a card.",
            ],
            |d, _| {
                let hexproof = Effect::LaneW4cDmgmod(Dmg::HexproofWhileSource(0));
                chapter(d, 1, Ability::new(vec![YOUR_CREATURE], vec![hexproof]));
                let prevent = Effect::LaneW4cDmgmod(Dmg::PreventFromWhileSource(0));
                chapter(d, 2, up_to(vec![CREATURE], vec![prevent]));
                chapter(d, 3, Ability::new(vec![], vec![draw(1)]));
                chapter(d, 4, Ability::new(vec![], vec![draw(1)]));
            },
        ),
        "The Wanderer" => s(
            &[
                "Prevent all noncombat damage that would be dealt to you and other permanents you control.",
                "−2: Exile target creature with power 4 or greater.",
            ],
            |d, _| {
                d.zones.w4c_dmgmod.mods = WANDERER;
                let big = Filter { creature_min_power: Some(4), ..CREATURE };
                loyalty(d, -2, Ability::new(vec![big], vec![Effect::Exile(0)]));
            },
        ),
        "Temple Altisaur" => s(
            &["If a source would deal damage to another Dinosaur you control, prevent all but 1 of that damage."],
            |d, _| d.zones.w4c_dmgmod.mods = ALTISAUR,
        ),
        "Everlasting Torment" => s(
            &[
                "Players can't gain life.",
                "Damage can't be prevented.",
                "All damage is dealt as though its source had wither.",
            ],
            |d, _| {
                d.lp_pb.players_cant_gain_life = true;
                d.gr_pc.damage_cant_be_prevented = true;
                d.zones.w4c_dmgmod.all_damage_withers = true;
            },
        ),
        "Uncivil Unrest" => s(
            &[
                "Nontoken creatures you control have riot.",
                "If a creature you control with a +1/+1 counter on it would deal damage to a permanent or player, it deals double that damage instead.",
            ],
            |d, _| {
                d.your_nontoken_creatures_have_riot = true;
                d.zones.w4c_dmgmod.mods = UNREST;
            },
        ),
        "Thor, Asgard's Avenger" => s(
            &["If another source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 1 instead."],
            |d, _| d.zones.w4c_dmgmod.mods = THOR,
        ),
        "Felothar the Steadfast" => s(
            &[
                "Each creature you control assigns combat damage equal to its toughness rather than its power.",
                "Creatures you control can attack as though they didn't have defender.",
                "{3}, {T}, Sacrifice another creature: Draw cards equal to the sacrificed creature's toughness, then discard cards equal to its power.",
            ],
            |d, _| {
                d.zones.w4c_dmgmod.yours_assign_by_toughness = true;
                d.zones.w4c_dmgmod.yours_attack_despite_defender = true;
                let discard = Effect::LaneW4cDmgmod(Dmg::DiscardVictimPower);
                let n = activated(d, "{3}", true, vec![], vec![Effect::DrawAmount, discard]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].amount_from_victim_toughness = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        "Panther Habit" => s(
            &[
                "If equipped creature would be dealt damage, prevent that damage and put that many +1/+1 counters on it.",
                "Equip {2}",
            ],
            |d, _| {
                d.zones.w4c_dmgmod.mods = HABIT;
                equip(d, "{2}");
            },
        ),
        "Obosh, the Preypiercer" => s(
            &[
                "Companion — Your starting deck contains only cards with odd mana values and land cards.",
                "If a source you control with an odd mana value would deal damage to a permanent or player, it deals double that damage to that permanent or player instead.",
            ],
            // Companion, as Zirda's: a deckbuilding choice; the engine plays it from the deck.
            |d, _| d.zones.w4c_dmgmod.mods = OBOSH,
        ),
        "Indomitable Might" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +3/+3.",
                "Enchanted creature's controller may have it assign its combat damage as though it weren't blocked.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 3, 3, Keywords::NONE);
                d.zones.w4c_dmgmod.attached_may_assign_as_unblocked = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_DMGMOD_SCRIPTED: &[&str] = &[
    "Mechanized Warfare",
    "Tor Wauki the Younger",
    "Angrath's Marauders",
    "Fog Bank",
    "Lightning, Army of One",
    "Inquisitor's Flail",
    "Old Fat Spider Can't See Me",
    "The Wanderer",
    "Temple Altisaur",
    "Everlasting Torment",
    "Uncivil Unrest",
    "Thor, Asgard's Avenger",
    "Felothar the Steadfast",
    "Panther Habit",
    "Obosh, the Preypiercer",
    "Indomitable Might",
];
