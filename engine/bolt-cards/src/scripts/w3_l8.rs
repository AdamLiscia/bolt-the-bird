//! Cards push 3, lane L8: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l8.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

/// Foretell (CR 702.143), as week_wa.rs: pay {2} on your turn to exile it from hand, then cast it
/// on a later turn for its foretell cost.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

/// Any permanent ("target permanent"), as Tamiyo's Safekeeping's filter without its controller.
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Silent Arbiter.
        "Dueling Grounds" => s(&["No more than one creature can attack each combat.", "No more than one creature can block each combat."], |d, _| {
            d.one_attacker_one_blocker = true;
        }),
        // Till and Tend as Urban Evolution's extra land.
        "Beorn, Reluctant Host // Till and Tend" => s(&["Omen: You may play an additional land this turn."], |d, _| {
            omen(d, Ability::new(vec![], vec![Effect::ExtraLandThisTurn]));
            d.adventure = true;
        }),
        // Tiered as Tifa's Limit Break; the modes as Tamiyo's Safekeeping and Heroic Intervention.
        "Restoration Magic" => s(
            &[
                "Tiered",
                "• Cure — {0} — Target permanent gains hexproof and indestructible until end of turn.",
                "• Cura — {1} — Target permanent gains hexproof and indestructible until end of turn. You gain 3 life.",
                "• Curaga — {3}{W} — Permanents you control gain hexproof and indestructible until end of turn. You gain 6 life.",
            ],
            |d, _| {
                let k = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                let gain = |n| Effect::GainLife { who: Who::You, n };
                d.modes = vec![
                    Ability::new(vec![PERMANENT], vec![Effect::Grant { slot: 0, keywords: k }]),
                    Ability::new(vec![PERMANENT], vec![Effect::Grant { slot: 0, keywords: k }, gain(3)]),
                    Ability::new(vec![], vec![Effect::GrantAllPermanentsYouControl(k), gain(6)]),
                ];
                d.mode_costs = ["{0}", "{1}", "{3}{W}"].map(|c| ManaCost::parse(c).expect("cost")).to_vec();
            },
        ),
        "Jund Charm" => s(
            &[
                "Choose one —",
                "• Exile target player's graveyard.",
                "• Jund Charm deals 2 damage to each creature.",
                "• Put two +1/+1 counters on target creature.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![Filter::PLAYER], vec![Effect::ExileGraveyard { who: Who::TargetPlayer(0) }]),
                        Ability::new(vec![], vec![damage(2, Recipient::EachCreature { without_flying: false })]),
                        Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]),
                    ],
                );
            },
        ),
        // The -3/-3 as Night Incarnate's.
        "Blight Grenade" => s(&["Destroy target creature.", "All creatures get -3/-3 until end of turn."], |d, _| {
            let effects = vec![
                Effect::Destroy(0),
                Effect::PumpAll { who: Who::You, power: -3, toughness: -3 },
                Effect::PumpAll { who: Who::EachOpponent, power: -3, toughness: -3 },
            ];
            spell(d, vec![CREATURE], effects);
        }),
        "Iron Verdict" => s(&["Iron Verdict deals 5 damage to target tapped creature.", "Foretell {W}"], |d, _| {
            spell(d, vec![Filter { tapped_only: true, ..CREATURE }], vec![damage(5, Recipient::Target(0))]);
            foretell(d, "{W}");
        }),
        // As Reliquary Dragon's colors.
        "Transguild Courier" => s(&["Transguild Courier is all colors."], |d, _| {
            d.colors = [true; 5];
        }),
        // The graveyard ability as Mother Bear's (renew) without the sorcery restriction.
        "Soul of Zendikar" => s(
            &[
                "{3}{G}{G}: Create a 3/3 green Beast creature token.",
                "{3}{G}{G}, Exile this card from your graveyard: Create a 3/3 green Beast creature token.",
            ],
            |d, t| {
                let beast = Effect::CreateToken { who: Who::You, def: t.grown("beast_3_3_green"), n: 1 };
                activated(d, "{3}{G}{G}", false, vec![], vec![beast]);
                let n = activated(d, "{3}{G}{G}", false, vec![], vec![beast]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        "Sanguinary Priest" => s(
            &["Blood Chalice — Whenever another creature you control dies, this creature deals 1 damage to any target."],
            |d, _| {
                on(d, When::AnotherCreatureYouControlDies, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        // As Xyris, the Writhing Storm's second ability.
        "Sergeant John Benton" => s(
            &["Share Intelligence — Whenever Sergeant John Benton deals combat damage to a player, you and that player each draw that many cards."],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::LaneLpPb(LpPbEffect::YouAndDamagedPlayerDrawAmount)]);
            },
        ),
        // The bounce as Chulane's. "A creature you control" as `AnotherCreatureYouControlEnters`
        // (this is a noncreature artifact).
        "Decoction Module" => s(
            &["Whenever a creature you control enters, you get {E} .", "{4}, {T}: Return target creature you control to its owner's hand."],
            |d, _| {
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::Energy(1)]);
                activated(d, "{4}", true, vec![YOUR_CREATURE], vec![Effect::Bounce(0)]);
            },
        ),
        // The copy as Lithoform Engine's; the cost as Grinning Ignus's return-to-hand.
        "Rootha, Mercurial Artist" => s(
            &["{2}, Return Rootha to its owner's hand: Copy target instant or sorcery spell you control. You may choose new targets for the copy."],
            |d, _| {
                let instant = Filter { spell_instant_or_sorcery: true, controller: Controller::You, ..SPELL };
                let n = activated(d, "{2}", false, vec![instant], vec![Effect::CopyTargetSpellYouControl { slot: 0, permanent: false }]);
                d.activated[n].lppb_return_self = true;
            },
        ),
        // "Up to one" as a may with one target: declining is choosing none, and either way the
        // counter comes only with the bounce.
        "Mirkwood Nurturer" => s(
            &["When this creature enters, return up to one other target permanent you control to its owner's hand. If you do, put a +1/+1 counter on this creature."],
            |d, _| {
                let yours = Filter { other: true, controller: Controller::You, ..PERMANENT };
                may(d, When::Enters, vec![yours], vec![Effect::Bounce(0), Effect::CountersSelf { n: 1 }]);
            },
        ),
        _ => None,
    }
}

pub const W3_L8_SCRIPTED: &[&str] = &[
    "Dueling Grounds",
    "Beorn, Reluctant Host // Till and Tend",
    "Restoration Magic",
    "Jund Charm",
    "Blight Grenade",
    "Iron Verdict",
    "Transguild Courier",
    "Soul of Zendikar",
    "Sanguinary Priest",
    "Sergeant John Benton",
    "Decoction Module",
    "Rootha, Mercurial Artist",
    "Mirkwood Nurturer",
];
