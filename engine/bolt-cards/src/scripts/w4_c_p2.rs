//! Cards push 4, lane C_P2: cards unlocked by this lane's piece: giving other permanents, and cards in
//! hand, abilities (bolt-core game/w4c_p2.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_p2.rs.
#![allow(unused_imports)]

use std::sync::Arc;

use super::*;
use bolt_core::{LpPbEffect, MpPbEffect, W4cP2Effect, W4cP2Gives, W4cP2To, W4cP2Until, W4cP2Who};

/// Melee (CR 702.121a): "Whenever this creature attacks, it gets +1/+1 until end of turn for each
/// opponent you attacked this combat."
fn melee() -> Arc<W4cP2Gives> {
    let grow = Effect::LaneLpPb(LpPbEffect::GrowMelee);
    W4cP2Gives::trigger(When::Attacks, vec![], vec![grow])
}

/// Extort (CR 702.101a), as pg_lp_v's: "Whenever you cast a spell, you may pay {W/B}. If you do, each
/// opponent loses 1 life and you gain that much life."
fn extort() -> Arc<W4cP2Gives> {
    let drain = vec![
        Effect::MayPay(ManaCost::parse("{W/B}").expect("cost")),
        // More than two players: the total, in place of the next two (game/mp_pb.rs).
        Effect::MpPb(MpPbEffect::ExtortDrain),
        Effect::LoseLife {
            who: Who::EachOpponent,
            n: 1,
        },
        Effect::GainLife { who: Who::You, n: 1 },
    ];
    W4cP2Gives::trigger(When::YouCast, vec![], drain)
}

/// Exalted (CR 702.83a).
fn exalted() -> Arc<W4cP2Gives> {
    W4cP2Gives::trigger(When::YouAttack, vec![], vec![Effect::Exalted])
}

/// "[Cost]: [effect]", an ability to give.
fn gives_activated(cost: &str, tap: bool, targets: Vec<Filter>, effects: Vec<Effect>) -> Activated {
    Activated {
        mana: ManaCost::parse(cost).expect("cost"),
        tap,
        ability: Ability::new(targets, effects),
        ..Activated::default()
    }
}

/// The card's own copy of an ability it also gives to others.
fn has(d: &mut CardDef, g: Arc<W4cP2Gives>) {
    if let W4cP2Gives::Trigger(t) = &*g {
        d.triggers.push((**t).clone());
    }
}

fn grant(d: &mut CardDef, who: W4cP2Who, g: Arc<W4cP2Gives>) {
    d.mana_ext.w4c_p2.grant(who, g);
}

/// "[These] gain [ability]", as an effect of this card (`key`: the card's name).
fn gain(d: &mut CardDef, key: &'static str, g: Arc<W4cP2Gives>, to: W4cP2To, until: W4cP2Until) -> Effect {
    d.mana_ext.w4c_p2.gifts.push((key, g));
    Effect::LaneW4cP2(W4cP2Effect::Give { to, gift: key, until })
}

const ANY_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Melee, myriad, extort, exalted, fabricate ----
        "Adriana, Captain of the Guard" => s(&["Melee", "Other creatures you control have melee."], |d, _| {
            has(d, melee());
            grant(d, W4cP2Who::YOUR_OTHER_CREATURES, melee());
        }),
        "Titania, Proud Pummeler" => s(
            &["First strike", "Melee", "Other creatures you control have melee."],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FIRST_STRIKE);
                has(d, melee());
                grant(d, W4cP2Who::YOUR_OTHER_CREATURES, melee());
            },
        ),
        "Skyhunter Strike Force" => s(
            &[
                "Flying",
                "Melee",
                "Lieutenant — As long as you control your commander, other creatures you control have melee.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                has(d, melee());
                grant(d, W4cP2Who::YOUR_OTHER_CREATURES, melee());
                let g = d.mana_ext.w4c_p2.grants.last_mut().expect("just added");
                g.if_you_control_your_commander = true;
            },
        ),
        "Legion Loyalty" => s(&["Creatures you control have myriad."], |d, _| {
            grant(d, W4cP2Who::YOUR_CREATURES, Arc::new(W4cP2Gives::Myriad));
        }),
        "Mass of Mysteries" => s(
            &[
                "First strike, vigilance, trample",
                "At the beginning of combat on your turn, another target Elemental you control gains myriad until end of turn.",
            ],
            |d, _| {
                for k in [Keywords::FIRST_STRIKE, Keywords::VIGILANCE, Keywords::TRAMPLE] {
                    d.keywords = d.keywords.with(k);
                }
                // "Elemental", not "Elemental creature": any permanent of the type.
                let it = Filter { subtype: Some("Elemental"), other: true, controller: Controller::You, ..ANY_PERMANENT };
                let myriad = gain(d, "Mass of Mysteries", Arc::new(W4cP2Gives::Myriad), W4cP2To::Slot(0), W4cP2Until::EndOfTurn);
                on(d, When::BeginCombatYourTurn, vec![it], vec![myriad]);
            },
        ),
        "Pontiff of Blight" => s(&["Extort", "Other creatures you control have extort."], |d, _| {
            has(d, extort());
            grant(d, W4cP2Who::YOUR_OTHER_CREATURES, extort());
        }),
        "Merchant of Truth" => s(
            &["Flying", "Whenever a nontoken creature you control dies, investigate.", "Clues you control have exalted."],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                let clue = Effect::Investigate { def: t.clue, n: 1 };
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![clue]);
                // Itself too, unless it's a token (a copy).
                conditional(d, When::Dies, Condition::W4cP2SourceIsntToken, vec![], vec![clue]);
                grant(d, W4cP2Who::yours("Clue"), exalted());
            },
        ),
        "Cayth, Famed Mechanist" => s(
            &[
                "Fabricate 1",
                "Other nontoken creatures you control have fabricate 1.",
                "{2}, {T}: Choose one —",
                "• Populate.",
                "• Proliferate.",
            ],
            |d, t| {
                let fabricate = W4cP2Gives::trigger(When::Enters, vec![], vec![Effect::Fabricate { n: 1, servo: t.servo }]);
                has(d, fabricate.clone());
                let who = W4cP2Who { nontoken: true, ..W4cP2Who::YOUR_OTHER_CREATURES };
                grant(d, who, fabricate);
                // The mode is chosen as it's activated (CR 700.2): one ability per mode, with the whole cost.
                activated(d, "{2}", true, vec![], vec![Effect::Populate]);
                activated(d, "{2}", true, vec![], vec![Effect::Proliferate]);
            },
        ),
        // ---- Slivers: everyone's, and each one's controller activates it (CR 109.5) ----
        "Necrotic Sliver" => s(
            &["All Slivers have \"{3}, Sacrifice this permanent: Destroy target permanent.\""],
            |d, _| {
                let mut a = gives_activated("{3}", false, vec![ANY_PERMANENT], vec![Effect::Destroy(0)]);
                a.sacrifice_self = true;
                grant(d, W4cP2Who::all("Sliver"), W4cP2Gives::activated(a));
            },
        ),
        "Crypt Sliver" => s(&["All Slivers have \"{T}: Regenerate target Sliver.\""], |d, _| {
            let sliver = Filter { subtype: Some("Sliver"), ..ANY_PERMANENT };
            let a = gives_activated("", true, vec![sliver], vec![Effect::Regenerate(0)]);
            grant(d, W4cP2Who::all("Sliver"), W4cP2Gives::activated(a));
        }),
        "Hibernation Sliver" => s(
            &["All Slivers have \"Pay 2 life: Return this permanent to its owner's hand.\""],
            |d, _| {
                let mut a = gives_activated("", false, vec![], vec![Effect::LaneW4cP2(W4cP2Effect::ReturnSource)]);
                a.life = 2;
                grant(d, W4cP2Who::all("Sliver"), W4cP2Gives::activated(a));
            },
        ),
        // ---- Others ----
        "Folk Hero" => s(
            &["Commander creatures you own have \"Whenever you cast a spell that shares a creature type with this creature, draw a card. This ability triggers only once each turn.\""],
            |d, _| {
                let g = W4cP2Gives::trigger(When::W4cP2YouCastSharingTypeOnceEachTurn, vec![], vec![draw(1)]);
                grant(d, W4cP2Who::YOUR_COMMANDER_CREATURES, g);
            },
        ),
        "Rhet-Tomb Mystic" => s(&["Flying", "Each creature card in your hand has cycling {1}{U}."], |d, _| {
            d.keywords = d.keywords.with(Keywords::FLYING);
            let mut cycling = gives_activated("{1}{U}", false, vec![], vec![draw(1)]);
            cycling.from_hand_discard = true;
            grant(d, W4cP2Who::CREATURE_CARDS_IN_YOUR_HAND, W4cP2Gives::activated(cycling));
        }),
        "Tectonic Reformation" => s(&["Each land card in your hand has cycling {R}.", "Cycling {2}"], |d, _| {
            let mut cycling = gives_activated("{R}", false, vec![], vec![draw(1)]);
            cycling.from_hand_discard = true;
            grant(d, W4cP2Who::LAND_CARDS_IN_YOUR_HAND, W4cP2Gives::activated(cycling));
            let own = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[own].from_hand_discard = true;
        }),
        "Summon: Primal Odin" => s(
            &[
                "I — Gungnir — Destroy target creature an opponent controls.",
                "II — Zantetsuken — This creature gains \"Whenever this creature deals combat damage to a player, that player loses the game.\"",
                "III — Hall of Sorrow — Draw two cards. Each player loses 2 life.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![OPP_CREATURE], vec![Effect::Destroy(0)]));
                let lose = Effect::LaneW4cP2(W4cP2Effect::LoseGame(Who::DefendingPlayer));
                let g = W4cP2Gives::trigger(When::DealsCombatDamageToPlayer, vec![], vec![lose]);
                let gains = gain(d, "Summon: Primal Odin", g, W4cP2To::Source, W4cP2Until::Forever);
                chapter(d, 2, Ability::new(vec![], vec![gains]));
                let lose = [Who::You, Who::EachOpponent].map(|who| Effect::LoseLife { who, n: 2 });
                chapter(d, 3, Ability::new(vec![], vec![draw(2), lose[0], lose[1]]));
            },
        ),
        "Song of Freyalise" => s(
            &[
                "I, II — Until your next turn, creatures you control gain \"{T}: Add one mana of any color.\"",
                "III — Put a +1/+1 counter on each creature you control. Those creatures gain vigilance, trample, and indestructible until end of turn.",
            ],
            |d, _| {
                let to = W4cP2To::Each(W4cP2Who::YOUR_CREATURES);
                let mana = gain(d, "Song of Freyalise", W4cP2Gives::any_color(), to, W4cP2Until::YourNextTurn);
                for n in [1, 2] {
                    chapter(d, n, Ability::new(vec![], vec![mana]));
                }
                let keywords = Keywords::VIGILANCE.with(Keywords::TRAMPLE).with(Keywords::INDESTRUCTIBLE);
                let grow = Effect::CountersAll { who: Who::You, n: 1 };
                chapter(d, 3, Ability::new(vec![], vec![grow, Effect::GrantAll { who: Who::You, keywords }]));
            },
        ),
        "Snake Umbra" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1 and has \"Whenever this creature deals damage to an opponent, you may draw a card.\"",
                "Umbra armor",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::NONE);
                // "You" is the creature's controller (CR 109.5).
                let ability = Ability::new(vec![], vec![draw(1)]).optional();
                let t = Trigger { when: When::DealsDamageToOpponent, ability };
                grant(d, W4cP2Who::ATTACHED, Arc::new(W4cP2Gives::Trigger(Box::new(t))));
                d.umbra_armor = true;
            },
        ),
        "Cauldron of Souls" => s(
            &["{T}: Choose any number of target creatures. Each of those creatures gains persist until end of turn."],
            |d, _| {
                let persist = W4cP2Gives::trigger(When::Dies, vec![], vec![Effect::Persist]);
                let gains = gain(d, "Cauldron of Souls", persist, W4cP2To::AllSlots, W4cP2Until::EndOfTurn);
                let n = activated(d, "", true, vec![], vec![]);
                // More slots than a board has creatures to choose.
                d.activated[n].ability = up_to(vec![CREATURE; 60], vec![gains]);
            },
        ),
        "A Realm Reborn" => s(&["Other permanents you control have \"{T}: Add one mana of any color.\""], |d, _| {
            let others = W4cP2Who { creature: false, ..W4cP2Who::YOUR_OTHER_CREATURES };
            grant(d, others, W4cP2Gives::any_color());
        }),
        "Strength of Will" => s(
            &["Until end of turn, target creature you control gains indestructible and \"Whenever this creature is dealt damage, put that many +1/+1 counters on it.\""],
            |d, _| {
                let g = W4cP2Gives::trigger(When::DealtDamage, vec![], vec![Effect::CountersSelfAmount]);
                let grow = gain(d, "Strength of Will", g, W4cP2To::Slot(0), W4cP2Until::EndOfTurn);
                let hard = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                spell(d, vec![YOUR_CREATURE], vec![hard, grow]);
            },
        ),
        "Biorganic Carapace" => s(
            &[
                "When this Equipment enters, attach it to target creature you control.",
                "Equipped creature gets +2/+2 and has \"Whenever this creature deals combat damage to a player, draw a card for each modified creature you control.\"",
                "Equip {2}",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 2, 2, Keywords::NONE);
                let cards = Effect::LaneW4cP2(W4cP2Effect::DrawPerModified);
                let g = W4cP2Gives::trigger(When::DealsCombatDamageToPlayer, vec![], vec![cards]);
                grant(d, W4cP2Who::ATTACHED, g);
                equip(d, "{2}");
            },
        ),
        "Vulture, Scheming Scavenger" => s(
            &["Flying", "Whenever Vulture attacks, other Villains you control gain flying until end of turn."],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                let who = W4cP2Who { other: true, ..W4cP2Who::yours("Villain") };
                on(d, When::Attacks, vec![], vec![pump(W4cP2To::Each(who), 0, Keywords::FLYING)]);
            },
        ),
        "Organic Avulsion Unit" => s(&["{2}: Artifact creatures you control gain menace until end of turn."], |d, _| {
            let who = W4cP2Who { artifact: true, ..W4cP2Who::YOUR_CREATURES };
            activated(d, "{2}", false, vec![], vec![pump(W4cP2To::Each(who), 0, Keywords::MENACE)]);
        }),
        "Haunted One" => s(
            &["Commander creatures you own have \"Whenever this creature becomes tapped, it and other creatures you control that share a creature type with it each get +2/+0 and gain undying until end of turn.\""],
            |d, _| {
                let e = Effect::LaneW4cP2(W4cP2Effect::PumpSharingType { power: 2, keywords: Keywords::UNDYING });
                grant(d, W4cP2Who::YOUR_COMMANDER_CREATURES, W4cP2Gives::trigger(When::BecomesTapped, vec![], vec![e]));
            },
        ),
        "Pestilent Spirit" => s(
            &["Menace, deathtouch", "Instant and sorcery spells you control have deathtouch."],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::MENACE).with(Keywords::DEATHTOUCH);
                d.mana_ext.w4c_p2.spells_have_deathtouch = true;
            },
        ),
        "Smoldering Stagecoach" => s(
            &[
                "Smoldering Stagecoach's power is equal to the number of instant and sorcery cards in your graveyard.",
                "Whenever this Vehicle attacks, the next instant spell and the next sorcery spell you cast this turn each have cascade.",
                "Crew 2",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE); // CR 604.3
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (1, Some(Scale::LpPaInstantSorceryInYourGraveyard));
                d.mana_ext.w4c_p2.gifts.push(("Smoldering Stagecoach", W4cP2Gives::trigger(When::CastThisSpell, vec![], vec![Effect::Cascade])));
                on(d, When::Attacks, vec![], vec![Effect::LaneW4cP2(W4cP2Effect::NextInstantAndSorceryCascade)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Fallen Ideal" => s(
            &[
                "Enchant creature",
                "Enchanted creature has flying and \"Sacrifice a creature: This creature gets +2/+1 until end of turn.\"",
                "When this Aura is put into a graveyard from the battlefield, return it to its owner's hand.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::FLYING);
                let big = W4cP2Effect::Pump { to: W4cP2To::Source, power: 2, toughness: 1, keywords: Keywords::NONE };
                let mut a = gives_activated("", false, vec![], vec![Effect::LaneW4cP2(big)]);
                a.sacrifice_creature = true;
                grant(d, W4cP2Who::ATTACHED, W4cP2Gives::activated(a));
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Gemcutter Buccaneer" => s(
            &[
                "Whenever this creature or another Pirate you control enters, create a tapped Treasure token.",
                "Treasures you control are Equipment in addition to their other types and have \"Equipped creature gets +2/+0,\" equip Pirate {1}, and equip {3}.",
            ],
            |d, t| {
                // It is a Pirate itself.
                on(d, When::SubtypeYouControlEnters("Pirate"), vec![], vec![Effect::CreateTokensTapped { def: t.treasure, n: 1 }]);
                let treasures = W4cP2Who::yours("Treasure");
                grant(d, treasures, Arc::new(W4cP2Gives::Subtype("Equipment")));
                let mut of = d.clone();
                of.statics.clear();
                attached(&mut of, false, 2, 0, Keywords::NONE);
                grant(d, treasures, Arc::new(W4cP2Gives::Static(of.statics[0])));
                for (cost, subtype) in [("{1}", Some("Pirate")), ("{3}", None)] {
                    let who = Filter { subtype, ..YOUR_CREATURE };
                    let mut a = gives_activated(cost, false, vec![who], vec![Effect::Attach { slot: 0 }]);
                    a.sorcery = true; // CR 702.6a
                    grant(d, treasures, W4cP2Gives::activated(a));
                }
            },
        ),
        "Ragost, Deft Gastronaut" => s(
            &[
                "Artifacts you control are Foods in addition to their other types and have \"{2}, {T}, Sacrifice this artifact: You gain 3 life.\"",
                "{1}, {T}, Sacrifice a Food: Ragost deals 3 damage to each opponent.",
                "At the beginning of each end step, if you gained life this turn, untap Ragost.",
            ],
            |d, _| {
                let artifacts = W4cP2Who { creature: false, artifact: true, ..W4cP2Who::YOUR_CREATURES };
                grant(d, artifacts, Arc::new(W4cP2Gives::Subtype("Food")));
                let mut a = gives_activated("{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                a.sacrifice_self = true;
                grant(d, artifacts, W4cP2Gives::activated(a));
                let n = activated(d, "{1}", true, vec![], vec![damage(3, Recipient::EachOpponent)]);
                d.activated[n].sacrifice_subtype = Some("Food");
                let when = When::EndStep { your_turn_only: false };
                conditional(d, when, Condition::YouGainedLifeThisTurn, vec![], vec![Effect::UntapSelf]);
            },
        ),
        _ => None,
    }
}

/// "[These] get +N/+0 and gain [keywords] until end of turn."
fn pump(to: W4cP2To, power: i32, keywords: Keywords) -> Effect {
    Effect::LaneW4cP2(W4cP2Effect::Pump {
        to,
        power,
        toughness: 0,
        keywords,
    })
}

pub const W4_C_P2_SCRIPTED: &[&str] = &[
    "Adriana, Captain of the Guard",
    "Titania, Proud Pummeler",
    "Skyhunter Strike Force",
    "Legion Loyalty",
    "Mass of Mysteries",
    "Pontiff of Blight",
    "Merchant of Truth",
    "Cayth, Famed Mechanist",
    "Necrotic Sliver",
    "Crypt Sliver",
    "Hibernation Sliver",
    "Folk Hero",
    "Rhet-Tomb Mystic",
    "Tectonic Reformation",
    "Summon: Primal Odin",
    "Song of Freyalise",
    "Snake Umbra",
    "Cauldron of Souls",
    "A Realm Reborn",
    "Strength of Will",
    "Biorganic Carapace",
    "Vulture, Scheming Scavenger",
    "Organic Avulsion Unit",
    "Haunted One",
    "Pestilent Spirit",
    "Smoldering Stagecoach",
    "Fallen Ideal",
    "Gemcutter Buccaneer",
    "Ragost, Deft Gastronaut",
];
