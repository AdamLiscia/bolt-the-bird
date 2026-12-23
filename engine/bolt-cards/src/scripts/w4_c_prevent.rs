//! Push 4 core piece prevent: damage prevented for a turn or by color, and damage that can't be
//! prevented (bolt-core/src/game/w4c_prevent.rs; statics in w4c_dmgmod.rs). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_prevent.rs.

use super::*;
use bolt_core::game::w4c_dmgmod::{DmgChange, DmgKind, DmgMod, DmgRecipient, DmgSource, W4cDmgmodEffect};
use bolt_core::game::w4c_prevent::{
    W4cPreventEffect as Prevent, W4cPreventFrom as From, W4cPreventShield as Shield, W4cPreventTo as To,
};

static EMMARA: &[DmgMod] = &[DmgMod {
    source: DmgSource::Any,
    to: DmgRecipient::W4cPreventYourCreatureTokens,
    kind: DmgKind::Any,
    change: DmgChange::PreventAll,
}];
static FEUD: &[DmgMod] = &[DmgMod {
    source: DmgSource::W4cPreventOfChosenPlayer,
    to: DmgRecipient::W4cPreventOtherChosenPlayerOrTheirs,
    kind: DmgKind::Any,
    change: DmgChange::Times(2),
}];
// Cards that need only piece dmgmod.
static GOMAZOA: &[DmgMod] = &[DmgMod {
    source: DmgSource::Any,
    to: DmgRecipient::This,
    kind: DmgKind::Combat,
    change: DmgChange::PreventAll,
}];
static TOMIK: &[DmgMod] = &[DmgMod {
    source: DmgSource::Yours,
    to: DmgRecipient::OpponentOrTheirs,
    kind: DmgKind::Noncombat,
    change: DmgChange::Plus(1),
}];
static DRUMS: &[DmgMod] = &[DmgMod {
    source: DmgSource::Attached,
    to: DmgRecipient::Anyone,
    kind: DmgKind::Combat,
    change: DmgChange::Times(2),
}];
const UNPREVENTABLE: Effect = Effect::LaneW4cDmgmod(W4cDmgmodEffect::DamageCantBePreventedThisTurn);

const fn combat(from: From, to: To) -> Shield {
    Shield {
        from,
        to,
        combat_only: true,
        you_gain_that_much: false,
    }
}

static HINDERVINES: Shield = combat(From::CreaturesWithoutPlusCounter, To::Anyone);
static PACK_LEADER: Shield = combat(From::Any, To::YourSubtype("Dog"));
static UNICORN: Shield = combat(From::Any, To::YourCreatures);
static CHANT: Shield = Shield {
    from: From::Creatures,
    to: To::Anyone,
    combat_only: false,
    you_gain_that_much: true,
};

fn this_turn(shield: &'static Shield) -> Effect {
    Effect::LaneW4cPrevent(Prevent::ThisTurn(shield))
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Emmara Tandris" => s(
            &["Prevent all damage that would be dealt to creature tokens you control."],
            |d, _| d.zones.w4c_dmgmod.mods = EMMARA,
        ),
        // The choice as Sower of Discord (pg_b).
        "Bitter Feud" => s(
            &[
                "As this enchantment enters, choose two players.",
                "If a source controlled by one of the chosen players would deal damage to the other chosen player or a permanent that player controls, that source deals double that damage to that player or permanent instead.",
            ],
            |d, _| {
                d.mp_pc.role = bolt_core::MpPcRole::ChooseTwoPlayers;
                d.zones.w4c_dmgmod.mods = FEUD;
            },
        ),
        "Hindervines" => s(
            &["Prevent all combat damage that would be dealt this turn by creatures with no +1/+1 counters on them."],
            |d, _| spell(d, vec![], vec![this_turn(&HINDERVINES)]),
        ),
        "Pack Leader" => s(
            &[
                "Other Dogs you control get +1/+1.",
                "Whenever this creature attacks, prevent all combat damage that would be dealt this turn to Dogs you control.",
            ],
            |d, _| {
                lord(d, "Dog");
                on(d, When::Attacks, vec![], vec![this_turn(&PACK_LEADER)]);
            },
        ),
        "Loyal Unicorn" => s(
            &["Lieutenant — At the beginning of combat on your turn, if you control your commander, prevent all combat damage that would be dealt to creatures you control this turn. Other creatures you control gain vigilance until end of turn."],
            |d, _| {
                let vigilance = bolt_core::G9Effect::GrantOthersPowerAtLeast(i32::MIN, Keywords::VIGILANCE);
                conditional(
                    d,
                    When::BeginCombatYourTurn,
                    Condition::ControlCommander,
                    vec![],
                    vec![this_turn(&UNICORN), Effect::LaneLpPb(bolt_core::LpPbEffect::G9(vigilance))],
                );
            },
        ),
        "Chant of Vitu-Ghazi" => s(
            &[
                "Convoke",
                "Prevent all damage that would be dealt by creatures this turn. You gain life equal to the damage prevented this way.",
            ],
            |d, _| {
                d.mana_ext.convoke = true;
                spell(d, vec![], vec![this_turn(&CHANT)]);
            },
        ),
        "Urza's Rage" => s(
            &[
                "Kicker {8}{R}",
                "This spell can't be countered.",
                "Urza's Rage deals 3 damage to any target. If this spell was kicked, instead it deals 10 damage to that permanent or player and the damage can't be prevented.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{8}{R}");
                d.uncounterable = true;
                let rage = Prevent::DamageUnpreventableIfKicked {
                    slot: 0,
                    n: 3,
                    kicked: 10,
                };
                spell(d, vec![Filter::ANY], vec![Effect::LaneW4cPrevent(rage)]);
            },
        ),
        "Seht's Tiger" => s(
            &["When this creature enters, you gain protection from the color of your choice until end of turn."],
            |d, _| {
                let protection = Effect::LaneW4cPrevent(Prevent::YouGainProtectionFromColorOfYourChoice);
                on(d, When::Enters, vec![], vec![protection]);
            },
        ),
        // The rest need only piece dmgmod.
        "Guard Gomazoa" => s(
            &["Prevent all combat damage that would be dealt to this creature."],
            |d, _| d.zones.w4c_dmgmod.mods = GOMAZOA,
        ),
        "Tomik, Izzet Sparkmage" => s(
            &[
                "Prowess",
                "If a source you control would deal noncombat damage to an opponent or a permanent an opponent controls, it deals that much damage plus 1 instead.",
            ],
            |d, _| {
                d.zones.w4c_dmgmod.mods = TOMIK;
                let pump = Effect::PumpSelf { power: 1, toughness: 1 };
                on(d, When::YouCastNoncreature, vec![], vec![pump]); // prowess
            },
        ),
        // The Aura as Coercive Impetus (w3_d16), without the bonus.
        "The Sound of Drums" => s(
            &[
                "Enchant creature",
                "Enchanted creature is goaded.",
                "If enchanted creature would deal combat damage to a permanent or player, it deals double that damage instead.",
                "{2}{R}: Return this card from your graveyard to your hand.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.goads_enchanted = true;
                d.zones.w4c_dmgmod.mods = DRUMS;
                let n = activated(d, "{2}{R}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
            },
        ),
        "Impractical Joke" => s(
            &["Damage can't be prevented this turn. Impractical Joke deals 3 damage to up to one target creature or planeswalker."],
            |d, _| {
                let effects = vec![UNPREVENTABLE, damage(3, Recipient::Target(0))];
                d.spell = Some(up_to(vec![CREATURE_OR_PLANESWALKER], effects));
            },
        ),
        "Pyrewood Gearhulk" => s(
            &["When this creature enters, other creatures you control get +2/+2 and gain vigilance and menace until end of turn. Damage can't be prevented this turn."],
            |d, _| {
                let pump = Effect::PumpOthersAndGrant {
                    power: 2,
                    toughness: 2,
                    keywords: Keywords::VIGILANCE.with(Keywords::MENACE),
                };
                on(d, When::Enters, vec![], vec![pump, UNPREVENTABLE]);
            },
        ),
        // Parked: Prismatic Strands. Its flashback cost needs piece addcost (`flashback_objects`),
        // which isn't in this tree. The rest works; ready to use once addcost is merged:
        // "Prismatic Strands" => s(
        //     &[
        //         "Prevent all damage that sources of the color of your choice would deal this turn.",
        //         "Flashback—Tap an untapped white creature you control.",
        //     ],
        //     |d, _| {
        //         spell(d, vec![], vec![Effect::LaneW4cPrevent(Prevent::ColorOfYourChoiceThisTurn)]);
        //         d.flashback = Some(ManaCost::default());
        //         d.mana_ext.w4c_addcost.flashback_objects = Some(W4cObjects::new(
        //             W4cPay::Tap(W4cPermanents::CreatureOfColor(Color::White as u8)),
        //             1,
        //         ));
        //     },
        // ),
        _ => None,
    }
}

pub const W4_C_PREVENT_SCRIPTED: &[&str] = &[
    "Emmara Tandris",
    "Bitter Feud",
    "Hindervines",
    "Pack Leader",
    "Loyal Unicorn",
    "Chant of Vitu-Ghazi",
    "Urza's Rage",
    "Seht's Tiger",
    "Guard Gomazoa",
    "Tomik, Izzet Sparkmage",
    "The Sound of Drums",
    "Impractical Joke",
    "Pyrewood Gearhulk",
];
