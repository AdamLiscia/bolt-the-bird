//! Cards push 4, core lane atktrig: cards unlocked by attack triggers that know the attacking
//! creature and the attacking and defending players (bolt-core game/w4c_atktrig.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_atktrig.rs.

use super::*;
use bolt_core::{
    GrowPcEffect, LpOEffect, LpPdCheck, T8Effect, W4cAtktrigAfter, W4cAtktrigAttackers, W4cAtktrigCount,
    W4cAtktrigEffect, W4cAtktrigWhen, W4cAtktrigWho, W4cAtktrigWhose,
};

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

/// "Whenever a creature you control attacks alone".
const YOURS_ATTACKS_ALONE: When = When::W4cAtktrig(W4cAtktrigWhen::CreatureAttacks(ALONE));
const ALONE: W4cAtktrigWho = W4cAtktrigWho {
    attackers: W4cAtktrigAttackers::One,
    ..W4cAtktrigWho::YOURS
};

/// "Whenever this creature attacks", knowing its defending player.
const THIS_ATTACKS: When = When::W4cAtktrig(W4cAtktrigWhen::CreatureAttacks(W4cAtktrigWho {
    whose: W4cAtktrigWhose::This,
    ..W4cAtktrigWho::YOURS
}));

fn gains(power: i32, toughness: i32, keywords: Keywords) -> Effect {
    a(W4cAtktrigEffect::ItGetsAndGains {
        power,
        toughness,
        keywords,
    })
}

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

/// Scriv's grown token `contract`: "a white Aura enchantment token named Contract", with "enchant
/// creature" and "Whenever enchanted creature attacks, it gets +2/+0 until end of turn if it's
/// attacking one of your opponents. Otherwise, its controller loses 2 life." Not a Role.
#[inline(never)]
pub(super) fn contract_token() -> Option<CardDef> {
    let mut d = CardDef {
        name: "Contract".to_string(),
        subtypes: vec!["Aura".to_string()],
        colors: [true, false, false, false, false],
        token: true,
        ..CardDef::default()
    };
    d.types.enchantment = true;
    aura_on_creature(&mut d);
    let e = W4cAtktrigEffect::ItGetsOrItsControllerLoses {
        power: 2,
        toughness: 0,
        life: 2,
    };
    on(&mut d, ATTACHED_ATTACKS, vec![], vec![a(e)]);
    Some(d)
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
        // ---- Attacks alone, or with others ----
        "Altar of the Goyf" => s(
            &[
                "Whenever a creature you control attacks alone, it gets +X/+X until end of turn, where X is the number of card types among cards in all graveyards.",
                "Lhurgoyf creatures you control have trample.",
            ],
            |d, _| {
                let types = W4cAtktrigEffect::ItGetsPer(W4cAtktrigCount::GraveyardCardTypes);
                on(d, YOURS_ATTACKS_ALONE, vec![], vec![a(types)]);
                // The Altar isn't a creature: the "other" Lhurgoyf creatures are all of them.
                static_on(d, Scope::OtherYourSubtype("Lhurgoyf"), false, Keywords::TRAMPLE);
            },
        ),
        "Thoughtweft Imbuer" => s(
            &["Whenever a creature you control attacks alone, it gets +X/+X until end of turn, where X is the number of Kithkin you control."],
            |d, _| {
                let kithkin = W4cAtktrigEffect::ItGetsPer(W4cAtktrigCount::YourSubtype("Kithkin"));
                on(d, YOURS_ATTACKS_ALONE, vec![], vec![a(kithkin)]);
            },
        ),
        "Team Avatar" => s(
            &[
                "Whenever a creature you control attacks alone, it gets +X/+X until end of turn, where X is the number of creatures you control.",
                "{2}{W}, Discard this card: It deals damage equal to the number of creatures you control to target creature.",
            ],
            |d, _| {
                let count = W4cAtktrigCount::YourCreatures;
                on(d, YOURS_ATTACKS_ALONE, vec![], vec![a(W4cAtktrigEffect::ItGetsPer(count))]);
                let hit = W4cAtktrigEffect::DamagePerToSlot { count, slot: 0 };
                let n = activated(d, "{2}{W}", false, vec![CREATURE], vec![a(hit)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Agent 13, Sharon Carter" => s(&["Whenever a creature you control attacks alone, investigate."], |d, t| {
            on(d, YOURS_ATTACKS_ALONE, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        "Black Widow, Double Agent" => s(
            &["Whenever a creature you control attacks alone, it gains first strike and menace until end of turn."],
            |d, _| {
                let both = Keywords::FIRST_STRIKE.with(Keywords::MENACE);
                on(d, YOURS_ATTACKS_ALONE, vec![], vec![gains(0, 0, both)]);
            },
        ),
        "Luke Cage, Power Man" => s(
            &["Unbreakable Skin — Whenever Luke Cage attacks alone, he gets +2/+0 and gains indestructible until end of turn."],
            |d, _| {
                let this = W4cAtktrigWho { whose: W4cAtktrigWhose::This, ..ALONE };
                let alone = When::W4cAtktrig(W4cAtktrigWhen::CreatureAttacks(this));
                on(d, alone, vec![], vec![gains(2, 0, Keywords::INDESTRUCTIBLE)]);
            },
        ),
        "Spider-Man Noir" => s(
            &["Whenever a creature you control attacks alone, put a +1/+1 counter on it. Then surveil X, where X is the number of counters on it."],
            |d, _| {
                let counter = a(W4cAtktrigEffect::ItGetsCounters(1));
                on(d, YOURS_ATTACKS_ALONE, vec![], vec![counter, a(W4cAtktrigEffect::SurveilPerItsCounters)]);
            },
        ),
        "Sokka, Lateral Strategist" => s(&["Whenever Sokka and at least one other creature attack, draw a card."], |d, _| {
            let with_others = W4cAtktrigWho {
                whose: W4cAtktrigWhose::This,
                attackers: W4cAtktrigAttackers::TwoOrMore,
                ..W4cAtktrigWho::YOURS
            };
            let attack = When::W4cAtktrig(W4cAtktrigWhen::OneOrMoreAttack(with_others));
            on(d, attack, vec![], vec![draw(1)]);
        }),
        // ---- Which creatures attack, and whom ----
        "Mavren Fein, Dusk Apostle" => s(
            &["Whenever one or more nontoken Vampires you control attack, create a 1/1 white Vampire creature token with lifelink."],
            |d, t| {
                let vampires = W4cAtktrigWho {
                    subtype: Some("Vampire"),
                    nontoken: true,
                    ..W4cAtktrigWho::YOURS
                };
                let attack = When::W4cAtktrig(W4cAtktrigWhen::OneOrMoreAttack(vampires));
                let token = Effect::CreateToken { who: Who::You, def: t.vampire_lifelink, n: 1 };
                on(d, attack, vec![], vec![token]);
            },
        ),
        "Attuma, Atlantean Warlord" => s(
            &[
                "Other Merfolk you control get +1/+1.",
                "Whenever one or more Merfolk you control attack a player, draw a card.",
            ],
            |d, _| {
                lord(d, "Merfolk");
                let merfolk = W4cAtktrigWho { subtype: Some("Merfolk"), ..W4cAtktrigWho::YOURS };
                let attack = When::W4cAtktrig(W4cAtktrigWhen::SomeAttackAPlayer { at_least: 1, who: merfolk });
                on(d, attack, vec![], vec![draw(1)]);
            },
        ),
        "Killian, Decisive Mentor" => s(
            &[
                "Whenever an enchantment you control enters, tap up to one target creature and goad it.",
                "Whenever one or more creatures that are enchanted by an Aura you control attack, draw a card.",
            ],
            |d, _| {
                d.triggers.push(Trigger {
                    when: When::EnchantmentYouControlEnters,
                    ability: up_to(vec![CREATURE], vec![Effect::Tap(0), Effect::Goad(0)]),
                });
                let enchanted = W4cAtktrigWho {
                    whose: W4cAtktrigWhose::EnchantedByYourAura,
                    ..W4cAtktrigWho::YOURS
                };
                let attack = When::W4cAtktrig(W4cAtktrigWhen::OneOrMoreAttack(enchanted));
                on(d, attack, vec![], vec![draw(1)]);
            },
        ),
        "J. Jonah Jameson" => s(
            &[
                "When J. Jonah Jameson enters, suspect up to one target creature.",
                "Whenever a creature you control with menace attacks, create a Treasure token.",
            ],
            |d, t| {
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![CREATURE], vec![Effect::LaneLpO(LpOEffect::Suspect(0))]),
                });
                let menace = W4cAtktrigWho { keywords: Keywords::MENACE, ..W4cAtktrigWho::YOURS };
                let attacks = When::W4cAtktrig(W4cAtktrigWhen::CreatureAttacks(menace));
                on(d, attacks, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
            },
        ),
        "Shadow Puppeteers" => s(
            &[
                "Flying, ward {2}",
                "When this creature enters, create two 1/1 black Faerie Rogue creature tokens with flying.",
                "Whenever a creature you control with flying attacks, you may have it become a red Dragon with base power and toughness 4/4 in addition to its other colors and types until end of turn.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{2}");
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.faerie_rogue, n: 2 }]);
                let flier = W4cAtktrigWho { keywords: Keywords::FLYING, ..W4cAtktrigWho::YOURS };
                let dragon = W4cAtktrigEffect::ItBecomes {
                    color: Color::Red as u8,
                    subtypes: &["Dragon"],
                    power: 4,
                    toughness: 4,
                };
                let attacks = When::W4cAtktrig(W4cAtktrigWhen::CreatureAttacks(flier));
                may(d, attacks, vec![], vec![a(dragon)]);
            },
        ),
        "Tegan Jovanka" => s(
            &[
                "Brave Heart — Whenever you attack, target attacking historic creature gets +1/+1 and gains indestructible until end of turn.",
                "Doctor's companion",
            ],
            |d, _| {
                // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
                let historic = Filter {
                    attacking: true,
                    lp_pd_check: LpPdCheck::W4cAtktrigHistoric,
                    ..CREATURE
                };
                let pump = Effect::Pump { slot: 0, power: 1, toughness: 1 };
                let grant = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                on(d, When::YouAttack, vec![historic], vec![pump, grant]);
            },
        ),
        "The Spear of Bashenga" => s(
            &[
                "When The Spear of Bashenga enters, if there is no monarch, you become the monarch.",
                "Equipped creature gets +2/+2 and has vigilance.",
                "Whenever equipped creature attacks the monarch, destroy target tapped nonland permanent that player controls.",
                "Equip {2}",
            ],
            |d, _| {
                on_if(d, Condition::W4cAtktrigNoMonarch, vec![], vec![Effect::BecomeMonarch]);
                attached(d, false, 2, 2, Keywords::VIGILANCE);
                let theirs = Filter {
                    tapped_only: true,
                    lppa_about_controls: true,
                    controller: Controller::Any,
                    ..OPP_NONLAND
                };
                let monarch = When::W4cAtktrig(W4cAtktrigWhen::AttachedAttacksMonarch);
                on(d, monarch, vec![theirs], vec![Effect::Destroy(0)]);
                equip(d, "{2}");
            },
        ),
        "Landroval, Horizon Witness" => s(
            &["Whenever two or more creatures you control attack a player, target attacking creature without flying gains flying until end of turn."],
            |d, _| {
                let two = W4cAtktrigWhen::SomeAttackAPlayer { at_least: 2, who: W4cAtktrigWho::YOURS };
                let walker = Filter { attacking: true, creature_without_flying: true, ..CREATURE };
                let flying = Effect::Grant { slot: 0, keywords: Keywords::FLYING };
                on(d, When::W4cAtktrig(two), vec![walker], vec![flying]);
            },
        ),
        "Mirkwood Trapper" => s(
            &[
                "Whenever a player attacks you, target attacking creature gets -2/-0 until end of turn.",
                "Whenever a player attacks, if they aren't attacking you, that player chooses an attacking creature. It gets +2/+0 until end of turn.",
            ],
            |d, _| {
                let attacker = Filter { attacking: true, ..CREATURE };
                let shrink = Effect::Pump { slot: 0, power: -2, toughness: 0 };
                on(d, When::W4cAtktrig(W4cAtktrigWhen::APlayerAttacksYou), vec![attacker], vec![shrink]);
                let grow = W4cAtktrigEffect::TheyPumpAnAttacker { power: 2, toughness: 0 };
                on(d, When::W4cAtktrig(W4cAtktrigWhen::APlayerDoesntAttackYou), vec![], vec![a(grow)]);
            },
        ),
        "Vulpine Harvester" => s(
            &["Whenever one or more Phyrexians you control attack, return target artifact card from your graveyard to the battlefield if its mana value is less than or equal to their total power."],
            |d, _| {
                let phyrexians = W4cAtktrigWho { subtype: Some("Phyrexian"), ..W4cAtktrigWho::YOURS };
                let attack = When::W4cAtktrig(W4cAtktrigWhen::OneOrMoreAttack(phyrexians));
                let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, attack, vec![card], vec![a(W4cAtktrigEffect::ReanimateIfTheirPower(0))]);
            },
        ),
        "Kangee, Sky Warden" => s(
            &[
                "Whenever Kangee attacks, attacking creatures with flying get +2/+0 until end of turn.",
                "Whenever Kangee blocks, blocking creatures with flying get +0/+2 until end of turn.",
            ],
            |d, _| {
                let attackers = W4cAtktrigEffect::AttackingFliersGet { power: 2, toughness: 0 };
                on(d, When::Attacks, vec![], vec![a(attackers)]);
                let blockers = W4cAtktrigEffect::BlockingFliersGet { power: 0, toughness: 2 };
                on(d, When::Blocks, vec![], vec![a(blockers)]);
            },
        ),
        "Noxious Assault" => s(
            &["Creatures you control get +2/+2 until end of turn. Whenever a creature blocks this turn, its controller gets a poison counter."],
            |d, _| {
                let pump = Effect::PumpAll { who: Who::You, power: 2, toughness: 2 };
                spell(d, vec![], vec![pump, a(W4cAtktrigEffect::WheneverACreatureBlocksThisTurn(0))]);
                on(d, When::Never, vec![], vec![a(W4cAtktrigEffect::ItsControllerGetsPoison(1))]);
            },
        ),
        // ---- Lanes pc12 and pc13's parked cards ----
        "Genestealer Locus" => s(
            &[
                "Neurotraumal Rod — Whenever a creature attacks you, it gets -1/-0 until end of turn.",
                "Whenever a creature attacks one of your opponents, it gets +0/+1 until end of turn.",
            ],
            |d, _| {
                let who = W4cAtktrigWho { whose: W4cAtktrigWhose::Anyones, ..W4cAtktrigWho::YOURS };
                for (you, power, toughness) in [(true, -1, 0), (false, 0, 1)] {
                    let attacks = When::W4cAtktrig(W4cAtktrigWhen::CreatureAttacksAPlayer { who, you });
                    on(d, attacks, vec![], vec![a(W4cAtktrigEffect::ItGets { power, toughness })]);
                }
            },
        ),
        "Triarch Stalker" => s(
            &[
                "Targeting Relay — At the beginning of combat on your turn, choose an opponent.",
                "Creatures attacking the last chosen player have menace.",
            ],
            |d, _| {
                let choose = W4cAtktrigEffect::ChooseWhoseAttackersHaveMenace;
                on(d, When::BeginCombatYourTurn, vec![], vec![a(choose)]);
            },
        ),
        "Grazilaxx, Illithid Scholar" => s(
            &[
                "Whenever a creature you control becomes blocked, you may return it to its owner's hand.",
                "Whenever one or more creatures you control deal combat damage to a player, draw a card.",
            ],
            |d, _| {
                let blocked = When::W4cAtktrig(W4cAtktrigWhen::YoursBecomesBlocked);
                may(d, blocked, vec![], vec![a(W4cAtktrigEffect::ReturnItToHand)]);
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        "Death Kiss" => s(
            &[
                "Whenever a creature an opponent controls attacks one of your opponents, double its power until end of turn.",
                "{X}{X}{R}: Monstrosity X.",
                "When this creature becomes monstrous, goad up to X target creatures your opponents control.",
            ],
            |d, _| {
                let who = W4cAtktrigWho { whose: W4cAtktrigWhose::Opponents, ..W4cAtktrigWho::YOURS };
                let attacks = When::W4cAtktrig(W4cAtktrigWhen::CreatureAttacksAPlayer { who, you: false });
                on(d, attacks, vec![], vec![a(W4cAtktrigEffect::DoubleItsPower)]);
                activated(d, "{X}{X}{R}", false, vec![], vec![a(W4cAtktrigEffect::MonstrosityXForTargets)]);
                // "Up to X" as Nyssa's, at most twelve.
                const UP_TO: u8 = 12;
                let creature = Filter { up_to_x: true, ..OPP_CREATURE };
                let goad = up_to(vec![creature; UP_TO as usize], (0..UP_TO).map(Effect::Goad).collect());
                d.triggers.push(Trigger { when: When::LpHBecomesMonstrous, ability: goad });
            },
        ),
        "Loot Dispute" => s(
            &[
                "When this enchantment enters, you take the initiative and create a Treasure token.",
                "Whenever you attack the player who has the initiative, create a Treasure token.",
                "Loud Ruckus — Whenever you complete a dungeon, create a 5/5 red Dragon creature token with flying.",
            ],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                let take = Effect::Subsystem(bolt_core::effect::SubsystemEffect::TakeInitiative);
                on(d, When::Enters, vec![], vec![take, treasure]);
                let attack = When::W4cAtktrig(W4cAtktrigWhen::YouAttackInitiativeHolder);
                on(d, attack, vec![], vec![treasure]);
                let dragon = Effect::CreateToken { who: Who::You, def: t.red_dragon_5, n: 1 };
                on(d, When::YouCompleteDungeon, vec![], vec![dragon]);
            },
        ),
        "Unquenchable Fury" => s(
            &[
                "Enchant creature",
                "Enchanted creature has \"Whenever this creature attacks, it deals X damage to defending player, where X is the number of cards in their hand.\"",
                "When this Aura is put into your graveyard from the battlefield, return it to your hand.",
            ],
            |d, _| {
                aura_on_creature(d);
                on(d, HAS_ATTACKS, vec![], vec![a(W4cAtktrigEffect::ItDealsDefendersHand)]);
                let dies = When::ThisPutIntoGraveyardFromBattlefield;
                let yours = Condition::W4cAtktrigYouOwnIt;
                conditional(d, dies, yours, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Zurzoth, Chaos Rider" => s(
            &[
                "Whenever an opponent draws their first card each turn, if it's not their turn, you create a 1/1 red Devil creature token with \"When this token dies, it deals 1 damage to any target.\"",
                "Whenever one or more Devils you control attack one or more players, you and those players each draw a card, then discard a card at random.",
            ],
            |d, t| {
                let def = t.grown("devil_1_1_red_dies_damage");
                let devil = Effect::CreateToken { who: Who::You, def, n: 1 };
                on(d, When::W4cAtktrig(W4cAtktrigWhen::OpponentsFirstDrawOffTurn), vec![], vec![devil]);
                let devils = W4cAtktrigWho { subtype: Some("Devil"), ..W4cAtktrigWho::YOURS };
                let attack = When::W4cAtktrig(W4cAtktrigWhen::OneOrMoreAttackPlayers(devils));
                let discard = a(W4cAtktrigEffect::YouAndThoseDiscardAtRandom);
                on(d, attack, vec![], vec![a(W4cAtktrigEffect::YouAndThoseDraw), discard]);
            },
        ),
        "Scriv, the Obligator" => s(
            &[
                "Whenever Scriv enters or attacks, create a white Aura enchantment token named Contract attached to target creature an opponent controls. The token has enchant creature and \"Whenever enchanted creature attacks, it gets +2/+0 until end of turn if it's attacking one of your opponents. Otherwise, its controller loses 2 life.\"",
            ],
            |d, t| {
                let contract = W4cAtktrigEffect::AuraTokenAttached { def: t.grown("contract"), slot: 0 };
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![OPP_CREATURE], vec![a(contract)]);
                }
            },
        ),
        // ---- Onto the battlefield attacking ----
        "Inquisitorial Rosette" => s(
            &[
                "Inquisition Agents — Whenever equipped creature attacks, create a 2/2 white Astartes Warrior creature token with vigilance that's attacking. Then attacking creatures gain menace until end of turn.",
                "Equip {3}",
            ],
            |d, t| {
                let def = t.grown("astartes_warrior_2_2_white_vigilance");
                let warrior = a(W4cAtktrigEffect::TokensAttackingUntapped { def, n: 1 });
                let menace = a(W4cAtktrigEffect::AttackersGain(Keywords::MENACE));
                on(d, ATTACHED_ATTACKS, vec![], vec![warrior, menace]);
                equip(d, "{3}");
            },
        ),
        "Parhelion II" => s(
            &[
                "Whenever Parhelion II attacks, create two 4/4 white Angel creature tokens with flying and vigilance that are attacking.",
                "Crew 4",
            ],
            |d, t| {
                let angels = W4cAtktrigEffect::TokensAttackingUntapped { def: t.angel_4_vigilance, n: 2 };
                on(d, When::Attacks, vec![], vec![a(angels)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 4;
            },
        ),
        // Aftermath as Never // Return's (pre_rc).
        "Indulge // Excess" => s(
            &[
                "Whenever a creature you control attacks this turn, create a 1/1 green and white Citizen creature token that's tapped and attacking.",
                "Split: Aftermath",
                "Split: Create a Treasure token for each creature you controlled that dealt combat damage to a player this turn.",
            ],
            |d, t| {
                spell(d, vec![], vec![a(W4cAtktrigEffect::WheneverYoursAttackThisTurn(0))]);
                let citizen = W4cAtktrigEffect::TokenAttacking { def: t.citizen, after: W4cAtktrigAfter::Stays };
                on(d, When::Never, vec![], vec![a(citizen)]);
                let treasures = W4cAtktrigEffect::TokenPerCombatDamager { def: t.treasure };
                omen(d, Ability::new(vec![], vec![a(treasures)]));
                d.aftermath = true;
            },
        ),
        "Infantry Shield" => s(
            &["Equipped creature has menace and mobilize X, where X is its power.", "Equip {2}"],
            |d, t| {
                attached(d, false, 0, 0, Keywords::MENACE);
                let warriors = W4cAtktrigEffect::TokensAttackingPerItsPower {
                    def: t.warrior,
                    after: W4cAtktrigAfter::SacrificeAtNextEndStep,
                };
                on(d, HAS_ATTACKS, vec![], vec![a(warriors)]);
                equip(d, "{2}");
            },
        ),
        "Kari Zev, Skyship Raider" => s(
            &["Whenever Kari Zev attacks, create Ragavan, a legendary 2/1 red Monkey creature token. Ragavan enters tapped and attacking. Exile that token at end of combat."],
            |d, t| {
                let ragavan = W4cAtktrigEffect::TokenAttacking {
                    def: t.grown("ragavan"),
                    after: W4cAtktrigAfter::ExileAtEndOfCombat,
                };
                on(d, When::Attacks, vec![], vec![a(ragavan)]);
            },
        ),
        "Geist of Saint Traft" => s(
            &["Whenever Geist of Saint Traft attacks, create a 4/4 white Angel creature token with flying that's tapped and attacking. Exile that token at end of combat."],
            |d, t| {
                let angel = W4cAtktrigEffect::TokenAttacking {
                    def: t.angel_4,
                    after: W4cAtktrigAfter::ExileAtEndOfCombat,
                };
                on(d, When::Attacks, vec![], vec![a(angel)]);
            },
        ),
        "Zara, Renegade Recruiter" => s(
            &["Whenever Zara attacks, look at defending player's hand. You may put a creature card from it onto the battlefield under your control tapped and attacking that player or a planeswalker they control. Return that creature to its owner's hand at the beginning of the next end step."],
            |d, _| on(d, THIS_ATTACKS, vec![], vec![a(W4cAtktrigEffect::CreatureFromDefendersHand)]),
        ),
        // ---- Sacrifice, then "when you do" ----
        "Nyssa of Traken" => s(
            &[
                "You have no maximum hand size.",
                "Sonic Booster — Whenever Nyssa of Traken attacks, sacrifice any number of artifacts. When you sacrifice one or more artifacts this way, tap up to that many target creatures and draw that many cards.",
                "Doctor's companion",
            ],
            |d, _| {
                // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
                d.no_max_hand_size = true;
                on(d, When::Attacks, vec![], vec![a(W4cAtktrigEffect::SacrificeArtifactsThen(1))]);
                // Trigger 1: "up to that many" as Striding Shotcaller's "up to X", at most twelve.
                const UP_TO: u8 = 12;
                let creature = Filter { up_to_x: true, ..CREATURE };
                let mut tap = up_to(vec![creature; UP_TO as usize], (0..UP_TO).map(Effect::Tap).collect());
                tap.effects.push(Effect::DrawX);
                d.triggers.push(Trigger { when: When::Never, ability: tap });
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
    "Altar of the Goyf",
    "Thoughtweft Imbuer",
    "Team Avatar",
    "Agent 13, Sharon Carter",
    "Black Widow, Double Agent",
    "Luke Cage, Power Man",
    "Spider-Man Noir",
    "Sokka, Lateral Strategist",
    "Mavren Fein, Dusk Apostle",
    "Attuma, Atlantean Warlord",
    "Killian, Decisive Mentor",
    "J. Jonah Jameson",
    "Shadow Puppeteers",
    "Tegan Jovanka",
    "The Spear of Bashenga",
    "Infantry Shield",
    "Kari Zev, Skyship Raider",
    "Geist of Saint Traft",
    "Zara, Renegade Recruiter",
    "Nyssa of Traken",
    "Landroval, Horizon Witness",
    "Mirkwood Trapper",
    "Vulpine Harvester",
    "Kangee, Sky Warden",
    "Noxious Assault",
    "Genestealer Locus",
    "Triarch Stalker",
    "Grazilaxx, Illithid Scholar",
    "Death Kiss",
    "Loot Dispute",
    "Unquenchable Fury",
    "Zurzoth, Chaos Rider",
    "Inquisitorial Rosette",
    "Parhelion II",
    "Indulge // Excess",
    "Scriv, the Obligator",
];
