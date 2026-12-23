//! pool-grow round 1, lane PA: the first half (alphabetically) of the cards grown into the CMD pool
//! (assets/CMD_oracle_ext.json; grow_rounds.json round 1). Tests: tests/pg_grow_r1_pa.rs. Engine
//! pieces: bolt-core/src/game/lp_pa.rs (`LpPaEffect`, `LpPaState`).
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

/// "[Halfling]cycling {cost}" (CR 702.29e): discard it from your hand to search for a `sub` card.
fn typecycling(d: &mut CardDef, cost: &str, sub: &'static str) {
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![search(SearchFor::Subtype(sub), SearchTo::Hand)],
    );
    d.activated[n].from_hand_discard = true;
    d.activated[n].cycling = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Glorious Anthem" => s(&["Creatures you control get +1/+1."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::NONE);
            let n = d.statics.len() - 1;
            d.statics[n].power = 1;
            d.statics[n].toughness = 1;
        }),
        "Krark-Clan Ironworks" => s(&["Sacrifice an artifact: Add {C}{C}."], |d, _| {
            // A mana ability (CR 605.3a), activated at priority; the automatic payer never sacrifices.
            let n = activated(d, "", false, vec![], vec![Effect::AddColorless(2)]);
            d.activated[n].sacrifice_artifact = true;
        }),
        "Chatter of the Squirrel" => s(&["Create a 1/1 green Squirrel creature token.", "Flashback {1}{G}"], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.squirrel, n: 1 }]);
            d.flashback = ManaCost::parse("{1}{G}");
        }),
        "Dream Fracture" => s(&["Counter target spell. Its controller draws a card.", "Draw a card."], |d, _| {
            // The spell's controller is read as it's countered (the draw comes first in the list).
            spell(d, vec![SPELL], vec![Effect::Draw { who: Who::ControllerOf(0), n: 1 }, Effect::Counter(0), draw(1)]);
        }),
        "Misthollow Griffin" => s(&["You may cast this card from exile."], |d, _| d.zones.cast_from_exile = true),
        "Patchwork Banner" => s(
            &[
                "As this artifact enters, choose a creature type.",
                "Creatures you control of the chosen type get +1/+1.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                static_on(d, Scope::YourCreaturesOfChosenType, false, Keywords::NONE);
                let n = d.statics.len() - 1;
                d.statics[n].power = 1;
                d.statics[n].toughness = 1;
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Hobbit Hole" => s(
            &[
                "{T}, Sacrifice this land: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "Halflingcycling {4}",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
                typecycling(d, "{4}", "Halfling");
            },
        ),
        "Alchemist's Refuge" => s(
            &["{T}: Add {C}.", "{G}{U}, {T}: You may cast spells this turn as though they had flash."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{G}{U}", true, vec![], vec![lane(LpPaEffect::FlashThisTurn)]);
            },
        ),
        "Hangarback Walker" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "When this creature dies, create a 1/1 colorless Thopter artifact creature token with flying for each +1/+1 counter on this creature.",
                "{1}, {T}: Put a +1/+1 counter on this creature.",
            ],
            |d, t| {
                d.enters_with_x_counters = true;
                on(d, When::Dies, vec![], vec![Effect::CreateTokensPerLastCounters { def: t.thopter }]);
                activated(d, "{1}", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Evolution Witness" => s(
            &[
                "{1}{G}: Adapt 2.",
                "Whenever one or more +1/+1 counters are put on this creature, return target permanent card from your graveyard to your hand.",
            ],
            |d, _| {
                activated(d, "{1}{G}", false, vec![], vec![Effect::AdaptSelf(2)]);
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::PlusCountersPutOnThis, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Nin, the Pain Artist" => s(
            &["{X}{U}{R}, {T}: Nin deals X damage to target creature. That creature's controller draws X cards."],
            |d, _| {
                let e = vec![Effect::DamageX { to: Recipient::Target(0) }, lane(LpPaEffect::SlotControllerDrawsX(0))];
                activated(d, "{X}{U}{R}", true, vec![CREATURE], e);
            },
        ),
        "Kolaghan's Command" => s(
            &[
                "Choose two \u{2014}",
                "\u{2022} Return target creature card from your graveyard to your hand.",
                "\u{2022} Target player discards a card.",
                "\u{2022} Destroy target artifact.",
                "\u{2022} Kolaghan's Command deals 2 damage to any target.",
            ],
            |d, _| {
                let part = |i: usize, slot: u8| -> (Filter, Effect) {
                    match i {
                        0 => (graveyard_cards(true, Controller::You), Effect::Bounce(slot)),
                        1 => (Filter::PLAYER, Effect::Discard { who: Who::TargetPlayer(slot), n: 1 }),
                        2 => (ARTIFACT, Effect::Destroy(slot)),
                        _ => (Filter::ANY, damage(2, Recipient::Target(slot))),
                    }
                };
                // Each pair of modes is one mode (as Kozilek's Command).
                let mut pairs = Vec::new();
                for a in 0..4 {
                    for b in a + 1..4 {
                        let (f1, e1) = part(a, 0);
                        let (f2, e2) = part(b, 1);
                        pairs.push(Ability::new(vec![f1, f2], vec![e1, e2]));
                    }
                }
                modes(d, pairs);
            },
        ),
        "Dockside Extortionist" => s(
            &["When this creature enters, create X Treasure tokens, where X is the number of artifacts and enchantments your opponents control."],
            |d, t| on(d, When::Enters, vec![], vec![lane(LpPaEffect::TokensPerOpponentArtifactOrEnchantment(t.treasure))]),
        ),
        "Acolyte Hybrid" => s(
            &["Heavy Rock Cutter \u{2014} Whenever this creature attacks, destroy up to one target artifact. If an artifact is destroyed this way, its controller draws a card."],
            |d, _| {
                let ability = up_to(vec![ARTIFACT], vec![lane(LpPaEffect::DestroySlotControllerDrawsIfDestroyed(0))]);
                d.triggers.push(Trigger { when: When::Attacks, ability });
            },
        ),
        "Goldlust Triad" => s(
            &["Myriad", "Whenever this creature deals combat damage to a player, create a Treasure token."],
            |d, t| {
                // Myriad copies attack each opponent other than the defending player: none in a
                // two-player game (multiplayer: game/seats.rs).
                d.mana_ext.myriad = 1;
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
            },
        ),
        "Juri, Master of the Revue" => s(
            &[
                "Whenever you sacrifice a permanent, put a +1/+1 counter on Juri.",
                "When Juri dies, it deals damage equal to its power to any target.",
            ],
            |d, _| {
                on(d, When::YouSacrifice, vec![], vec![Effect::CountersSelf { n: 1 }]);
                on(d, When::Dies, vec![Filter::ANY], vec![lane(LpPaEffect::DamageSourcePowerAnyTarget(0))]);
            },
        ),
        "Enduring Innocence" => s(
            &[
                "Whenever one or more other creatures you control with power 2 or less enter, draw a card. This ability triggers only once each turn.",
                "When Enduring Innocence dies, if it was a creature, return it to the battlefield under its owner's control. It's an enchantment.",
            ],
            |d, _| {
                on(d, When::LpVOtherCreaturesPowerAtMostEnterOnceEachTurn(2), vec![], vec![draw(1)]);
                on(d, When::Dies, vec![], vec![Effect::ReturnSelfAsEnchantment]);
            },
        ),
        "Necklace of Girion" => s(
            &[
                "Whenever you cast a green spell and whenever a Forest you control enters, put a +1/+1 counter on target creature you control.",
                "{T}: Add {G}.",
            ],
            |d, _| {
                let counter = vec![Effect::Counters { slot: 0, n: 1 }];
                on(d, When::YouCastColor(4), vec![YOUR_CREATURE], counter.clone());
                on(d, When::LpPaForestYouControlEnters, vec![YOUR_CREATURE], counter);
                d.mana = Some(ManaSource::of(&[Color::Green]));
            },
        ),
        "Magda, Brazen Outlaw" => s(
            &[
                "Other Dwarves you control get +1/+0.",
                "Whenever a Dwarf you control becomes tapped, create a Treasure token.",
                "Sacrifice five Treasures: Search your library for an artifact or Dragon card, put that card onto the battlefield, then shuffle.",
            ],
            |d, t| {
                lord(d, "Dwarf");
                d.statics.last_mut().expect("just added").toughness = 0;
                d.lp_pa.subtype_tapped_trigger = Some(("Dwarf", d.triggers.len()));
                on(d, When::Never, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                let found = search(SearchFor::LpPaArtifactOrSubtype("Dragon"), SearchTo::Battlefield { tapped: false });
                let n = activated(d, "", false, vec![], vec![found]);
                d.activated[n].sacrifice_subtype = Some("Treasure");
                d.activated[n].sacrifice_subtype_count = 5;
            },
        ),
        "Chandra's Ignition" => s(
            &["Target creature you control deals damage equal to its power to each other creature and each opponent."],
            |d, _| spell(d, vec![YOUR_CREATURE], vec![lane(LpPaEffect::SlotPowerToEachOtherCreatureAndOpponent(0))]),
        ),
        "Aether Vial" => s(
            &[
                "At the beginning of your upkeep, you may put a charge counter on this artifact.",
                "{T}: You may put a creature card with mana value equal to the number of charge counters on this artifact from your hand onto the battlefield.",
            ],
            |d, _| {
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::KindCounterSelf(1)]);
                activated(d, "", true, vec![], vec![lane(LpPaEffect::MayPutCreatureFromHandMvChargeCounters)]);
            },
        ),
        "Leader's Talent" => s(
            &[
                "Whenever you attack, put a +1/+1 counter on target attacking creature.",
                "{2}{W}: Level 2",
                "Whenever a creature you control leaves the battlefield, if it had a counter on it, you gain 2 life.",
                "{3}{W}: Level 3",
                "Whenever you cast a spell, put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                let attacking = Filter { attacking: true, ..CREATURE };
                on(d, When::YouAttack, vec![attacking], vec![Effect::Counters { slot: 0, n: 1 }]);
                let n = activated(d, "{2}{W}", false, vec![], vec![Effect::ClassLevelUp(2)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 2;
                let mut gain = Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                gain.condition = Some(Condition::ClassLevelAtLeast(2));
                d.triggers.push(Trigger { when: When::CreatureYouControlLeavesBattlefield, ability: gain });
                d.lp_pa.leaves_if_had_counter = true; // the intervening "if" (game/lp_pa.rs)
                let n = activated(d, "{3}{W}", false, vec![], vec![Effect::ClassLevelUp(3)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 3;
                let mut grow = Ability::new(vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
                grow.condition = Some(Condition::ClassLevelAtLeast(3));
                d.triggers.push(Trigger { when: When::YouCast, ability: grow });
            },
        ),
        "Master Chef" => s(
            &["Commander creatures you own have \"This creature enters with an additional +1/+1 counter on it\" and \"Other creatures you control enter with an additional +1/+1 counter on them.\""],
            |d, _| d.lp_pa.commanders_enter_counters = true, // "Choose a Background" is deck building
        ),
        "Krang, the All-Powerful" => s(
            &[
                "If a player drawing a card causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time.",
                "Whenever a player draws their second card each turn, put a +1/+1 counter on Krang.",
            ],
            |d, _| {
                d.lp_pa.draw_triggers_twice = true;
                on(d, When::YouDrawSecond, vec![], vec![Effect::CountersSelf { n: 1 }]);
                on(d, When::OpponentDrawsSecond, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Kess, Dissident Mage" => s(
            &["Once during each of your turns, you may cast an instant or sorcery spell from your graveyard. If a spell cast this way would be put into your graveyard, exile it instead."],
            |d, _| d.lp_pa.kess = true,
        ),
        _ => None,
    }
}

pub const PG_GROW_R1_PA_SCRIPTED: &[&str] = &[
    "Glorious Anthem",
    "Krark-Clan Ironworks",
    "Chatter of the Squirrel",
    "Dream Fracture",
    "Misthollow Griffin",
    "Patchwork Banner",
    "Hobbit Hole",
    "Alchemist's Refuge",
    "Hangarback Walker",
    "Evolution Witness",
    "Nin, the Pain Artist",
    "Kolaghan's Command",
    "Dockside Extortionist",
    "Acolyte Hybrid",
    "Goldlust Triad",
    "Juri, Master of the Revue",
    "Enduring Innocence",
    "Necklace of Girion",
    "Magda, Brazen Outlaw",
    "Chandra's Ignition",
    "Aether Vial",
    "Leader's Talent",
    "Master Chef",
    "Krang, the All-Powerful",
    "Kess, Dissident Mage",
];
