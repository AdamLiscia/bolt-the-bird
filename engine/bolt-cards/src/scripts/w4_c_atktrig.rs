//! Cards push 4, core lane atktrig: cards unlocked by attack triggers that know the attacking
//! creature and the attacking and defending players (bolt-core game/w4c_atktrig.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_atktrig.rs.

use super::*;
use bolt_core::{GrowPcEffect, T8Effect, W4cAtktrigEffect, W4cAtktrigWhen};

/// One of this lane's effects.
fn a(e: W4cAtktrigEffect) -> Effect {
    Effect::LaneW4cAtktrig(e)
}

/// "Whenever equipped / enchanted creature attacks", the Equipment's or Aura's own ability.
const ATTACHED_ATTACKS: When = When::W4cAtktrig(W4cAtktrigWhen::AttachedAttacks {
    granted: false,
    alone: false,
});

/// "Equipped / enchanted creature has 'Whenever this creature attacks, ...'".
const HAS_ATTACKS: When = When::W4cAtktrig(W4cAtktrigWhen::AttachedAttacks {
    granted: true,
    alone: false,
});

fn aura_on_creature(d: &mut CardDef) {
    d.aura = true;
    spell(d, vec![CREATURE], vec![]);
}

/// "Enchant player / Whenever enchanted player is attacked, `e`."
fn curse(d: &mut CardDef, e: W4cAtktrigEffect) {
    d.aura = true;
    spell(d, vec![Filter::PLAYER], vec![]);
    on(
        d,
        When::W4cAtktrig(W4cAtktrigWhen::EnchantedPlayerAttacked),
        vec![],
        vec![a(e)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Defending player ----
        "Acquired Mutation" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +2/+2 and is goaded.",
                "Whenever enchanted creature attacks, defending player gets two rad counters.",
            ],
            |d, _| {
                aura_on_creature(d);
                attached(d, false, 2, 2, Keywords::NONE);
                d.goads_enchanted = true;
                let rad = W4cAtktrigEffect::DefendingPlayerGetsRad { n: 2, trigger: 1 };
                on(d, ATTACHED_ATTACKS, vec![], vec![a(rad)]);
                // Trigger 1: the rad trigger each player with rad counters gets.
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
            },
        ),
        "Lothlórien Blade" => s(
            &[
                "Whenever equipped creature attacks, it deals damage equal to its power to target creature defending player controls.",
                "Equip Elf {2}",
                "Equip {5}",
            ],
            |d, _| {
                let theirs = Filter { lppa_about_controls: true, ..CREATURE };
                on(d, ATTACHED_ATTACKS, vec![theirs], vec![a(W4cAtktrigEffect::ItDealsItsPowerToSlot(0))]);
                let elf = Filter { subtype: Some("Elf"), ..YOUR_CREATURE };
                let n = activated(d, "{2}", false, vec![elf], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
                equip(d, "{5}");
            },
        ),
        "Mage Slayer" => s(
            &[
                "Whenever equipped creature attacks, it deals damage equal to its power to the player or planeswalker it's attacking.",
                "Equip {3}",
            ],
            |d, _| {
                on(d, ATTACHED_ATTACKS, vec![], vec![a(W4cAtktrigEffect::ItDealsItsPowerToWhatItAttacks)]);
                equip(d, "{3}");
            },
        ),
        // ---- "Has 'whenever this creature attacks'" and "attacks alone" ----
        "Animal Friend" => s(
            &[
                "Enchant creature",
                "Enchanted creature has \"Whenever this creature attacks, create a 1/1 green Squirrel creature token. Put a +1/+1 counter on that token for each Aura and Equipment attached to this creature other than Animal Friend.\"",
            ],
            |d, t| {
                aura_on_creature(d);
                let squirrel = W4cAtktrigEffect::TokenWithCountersPerOtherAttachment { def: t.squirrel };
                on(d, HAS_ATTACKS, vec![], vec![a(squirrel)]);
            },
        ),
        "Hunter's Axe" => s(
            &[
                "Equipped creature gets +2/+0 and has \"Whenever this creature attacks, it gains your choice of trample or deathtouch until end of turn.\"",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 0, Keywords::NONE);
                on(d, HAS_ATTACKS, vec![], vec![a(W4cAtktrigEffect::ItGainsTrampleOrDeathtouch)]);
                equip(d, "{2}");
            },
        ),
        "S.H.I.E.L.D. Spy Kit" => s(
            &[
                "Equipped creature gets +1/+1.",
                "Whenever equipped creature attacks alone, untap it and scry 1.",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::NONE);
                let alone = W4cAtktrigWhen::AttachedAttacks { granted: false, alone: true };
                on(d, When::W4cAtktrig(alone), vec![], vec![a(W4cAtktrigEffect::UntapIt), Effect::Scry { n: 1 }]);
                equip(d, "{1}");
            },
        ),
        // ---- The attacking player ----
        "Curse of Chaos" => s(
            &[
                "Enchant player",
                "Whenever a player attacks enchanted player with one or more creatures, that attacking player may discard a card. If the player does, they draw a card.",
            ],
            |d, _| curse(d, W4cAtktrigEffect::AttackerMayDiscardThenDraw),
        ),
        "Curse of Shallow Graves" => s(
            &[
                "Enchant player",
                "Whenever a player attacks enchanted player with one or more creatures, that attacking player may create a tapped 2/2 black Zombie creature token.",
            ],
            |d, t| curse(d, W4cAtktrigEffect::AttackerMayCreateTapped { def: t.zombie }),
        ),
        "Curse of Bounty" => s(
            &[
                "Enchant player",
                "Whenever enchanted player is attacked, untap all nonland permanents you control. Each opponent attacking that player untaps all nonland permanents they control.",
            ],
            |d, _| curse(d, W4cAtktrigEffect::YouAndAttackingOpponentUntapNonlands),
        ),
        // ---- Your attackers ----
        "Inniaz, the Gale Force" => s(
            &[
                "{2}{W/U}: Attacking creatures with flying get +1/+1 until end of turn.",
                "Whenever three or more creatures you control with flying attack, each player gains control of a nonland permanent of your choice controlled by the player to their right.",
            ],
            |d, _| {
                let pump = W4cAtktrigEffect::AttackingFliersGet { power: 1, toughness: 1 };
                activated(d, "{2}{W/U}", false, vec![], vec![a(pump)]);
                let fliers = When::W4cAtktrig(W4cAtktrigWhen::YourFliersAttack(3));
                on(d, fliers, vec![], vec![a(W4cAtktrigEffect::EachPlayerTakesFromTheRight)]);
            },
        ),
        "Janice Rand, Essential Aide" => s(
            &[
                "Whenever a commander you control enters or attacks, put a +1/+1 counter on it, then reveal cards from the top of your library until you reveal a land card. Put that card onto the battlefield tapped and the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                let land = Effect::GrowPc(GrowPcEffect::RevealUntilOntoBattlefield { creature: false });
                let commander = When::W4cAtktrig(W4cAtktrigWhen::YourCommanderEntersOrAttacks);
                on(d, commander, vec![], vec![a(W4cAtktrigEffect::ItGetsCounters(1)), land]);
            },
        ),
        // ---- "Attacks and isn't blocked" ----
        "Stinkdrinker Bandit" => s(
            &[
                "Prowl {1}{B}",
                "Whenever a Rogue you control attacks and isn't blocked, it gets +2/+1 until end of turn.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{1}{B}").expect("cost"), 0));
                d.mana_ext.prowl = true; // its own creature types: Goblin or Rogue
                let rogue = When::W4cAtktrig(W4cAtktrigWhen::YourSubtypeUnblocked("Rogue"));
                on(d, rogue, vec![], vec![a(W4cAtktrigEffect::ItGets { power: 2, toughness: 1 })]);
            },
        ),
        "Cybermat" => s(
            &[
                "Skulk",
                "Whenever this creature attacks and isn't blocked, it gets +X/+0 until end of turn, where X is the number of attacking artifact creatures.",
            ],
            |d, _| {
                d.lp_pb.w4c_atktrig.skulk = true;
                let unblocked = When::W4cAtktrig(W4cAtktrigWhen::ThisUnblocked);
                on(d, unblocked, vec![], vec![a(W4cAtktrigEffect::ItGetsPerAttackingArtifactCreature)]);
            },
        ),
        "Guiltfeeder" => s(
            &["Whenever this creature attacks and isn't blocked, defending player loses 1 life for each card in their graveyard."],
            |d, _| {
                let unblocked = When::W4cAtktrig(W4cAtktrigWhen::ThisUnblocked);
                on(d, unblocked, vec![], vec![a(W4cAtktrigEffect::DefendingPlayerLosesPerGraveyardCard)]);
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts.
pub const W4_C_ATKTRIG_SCRIPTED: &[&str] = &[
    "Acquired Mutation",
    "Lothlórien Blade",
    "Mage Slayer",
    "Animal Friend",
    "Hunter's Axe",
    "S.H.I.E.L.D. Spy Kit",
    "Curse of Chaos",
    "Curse of Shallow Graves",
    "Curse of Bounty",
    "Inniaz, the Gale Force",
    "Janice Rand, Essential Aide",
    "Stinkdrinker Bandit",
    "Cybermat",
    "Guiltfeeder",
];
