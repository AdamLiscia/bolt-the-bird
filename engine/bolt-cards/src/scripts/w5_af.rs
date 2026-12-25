//! Cards push 5, lane AF: the next most-used Commander cards (pool round 6), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_af.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};

/// Count on resolution, then do it (lane C_A's counts).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "[scope] get +power/+toughness" as a static ability.
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness) = (power, toughness);
}

/// "Ninjutsu {cost}" (CR 702.49), as Yuffie.
fn ninjutsu(d: &mut CardDef, cost: &str) {
    let ninja = Effect::LaneLpCl(bolt_core::LpClEffect::Ninjutsu);
    let n = activated(d, cost, false, vec![], vec![ninja]);
    d.activated[n].lpcl_ninjutsu = true;
}

const NOTHING: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    ..Filter::ANY
};
const LAND: Filter = Filter {
    lands: true,
    ..NOTHING
};

/// "If `cond`, `then`, otherwise `otherwise`", checked as it resolves (w3_c_b's `when`).
fn branch(cond: bolt_core::W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(bolt_core::W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// "Foretell {cost}", as pre_ra's.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

/// "Cycling {cost}".
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

/// "Enchant creature" plus a static on the enchanted creature.
fn aura(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, power, toughness, keywords);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Batch 1 ----
        // As Bladebrand.
        "Poison the Blade" => s(&["Target creature gains deathtouch until end of turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }, draw(1)]);
        }),
        "Mark of Fury" => s(
            &["Enchant creature", "Enchanted creature has haste.", "At the beginning of the end step, return this Aura to its owner's hand."],
            |d, _| {
                aura(d, 0, 0, Keywords::HASTE);
                on(d, When::EndStep { your_turn_only: false }, vec![], vec![Effect::BounceSelf]);
            },
        ),
        // As Nazgûl's tempt.
        "Rohirrim Lancer" => s(&["When this creature dies, the Ring tempts you."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::Subsystem(bolt_core::effect::SubsystemEffect::RingTempts)]);
        }),
        "Carrier Thrall" => s(
            &["When this creature dies, create a 1/1 colorless Eldrazi Scion creature token. It has \"Sacrifice this token: Add {C}.\""],
            |d, t| {
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi_scion, n: 1 }]);
            },
        ),
        "Mineshaft Spider" => s(&["When this creature enters, you may mill two cards."], |d, _| {
            may(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
        }),
        // Looking at the damaged player's hand is information only (hidden information isn't modelled).
        "Walker of Secret Ways" => s(
            &[
                "Ninjutsu {1}{U}",
                "Whenever this creature deals combat damage to a player, look at that player's hand.",
                "{1}{U}: Return target Ninja you control to its owner's hand. Activate only during your turn.",
            ],
            |d, _| {
                ninjutsu(d, "{1}{U}");
                let ninja = Filter { any_permanent: true, subtype: Some("Ninja"), controller: Controller::You, ..NOTHING };
                let n = activated(d, "{1}{U}", false, vec![ninja], vec![Effect::Bounce(0)]);
                d.activated[n].your_turn_only = true;
            },
        ),
        // As Skilled Battlecarver.
        "Hookblade Veteran" => s(&["During your turn, this creature has flying."], |d, _| {
            static_on(d, Scope::This, true, Keywords::FLYING);
        }),
        "Bhaal's Invoker" => s(&["Scorching Ray \u{2014} {8}: This creature deals 4 damage to each opponent."], |d, _| {
            activated(d, "{8}", false, vec![], vec![damage(4, Recipient::EachOpponent)]);
        }),
        "Aspect of Gorgon" => s(&["Enchant creature", "Enchanted creature gets +1/+3 and has deathtouch."], |d, _| {
            aura(d, 1, 3, Keywords::DEATHTOUCH);
        }),
        // As Iron-Shield Elf's grant.
        "Amaranthine Wall" => s(&["{2}: This creature gains indestructible until end of turn."], |d, _| {
            activated(d, "{2}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]);
        }),
        // `OtherYourSubtype` reads `has_subtype`, so changelings count.
        "Kargan Warleader" => s(&["Other Warriors you control get +1/+1."], |d, _| lord(d, "Warrior")),
        "Chief of the Edge" => s(&["Other Warrior creatures you control get +1/+0."], |d, _| {
            anthem(d, Scope::OtherYourSubtype("Warrior"), 1, 0);
        }),
        // As Danny Pink's mentor.
        "Sunhome Stalwart" => s(&["Mentor"], |d, _| {
            let lesser = Filter { attacking: true, power_less_than_source: true, ..CREATURE };
            on(d, When::Attacks, vec![lesser], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        // ---- Batch 2 ----
        // As Myojin of Night's Reach (the divinity counter is its kind counter).
        "Myojin of Seeing Winds" => s(
            &[
                "Myojin of Seeing Winds enters with a divinity counter on it if you cast it from your hand.",
                "Myojin of Seeing Winds has indestructible as long as it has a divinity counter on it.",
                "Remove a divinity counter from Myojin of Seeing Winds: Draw a card for each permanent you control.",
            ],
            |d, _| {
                d.lp_r.enters_with_kind_counter_if_cast_from_hand = true;
                static_on(d, Scope::This, false, Keywords::INDESTRUCTIBLE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(1));
                let n = activated(d, "", false, vec![], vec![run(N::Permanents(W::You, What::ANY), Do::Draw(W::You))]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        "Reckless Scholar" => s(&["{T}: Target player draws a card, then discards a card."], |d, _| {
            let e = vec![Effect::Draw { who: Who::TargetPlayer(0), n: 1 }, Effect::Discard { who: Who::TargetPlayer(0), n: 1 }];
            activated(d, "", true, vec![Filter::PLAYER], e);
        }),
        // As Starlight Snare.
        "Capture Sphere" => s(
            &["Enchant creature", "When this Aura enters, tap enchanted creature.", "Enchanted creature doesn't untap during its controller's untap step."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![Effect::TapAttached]);
                d.enchanted_doesnt_untap = true;
            },
        ),
        "Retreat to Valakut" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, choose one \u{2014}",
                "\u{2022} Target creature gets +2/+0 until end of turn.",
                "\u{2022} Target creature can't block this turn.",
            ],
            |d, _| {
                let pump = Ability::new(vec![CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }]);
                let cant = Ability::new(vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }]);
                on_modal(d, When::LandYouControlEnters, None, vec![pump, cant]);
            },
        ),
        "Daring Apprentice" => s(&["{T}, Sacrifice this creature: Counter target spell."], |d, _| {
            let n = activated(d, "", true, vec![SPELL], vec![Effect::Counter(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // Partner with as Silvar's: the target player searches their own library.
        "Ley Weaver" => s(&["Partner with Lore Weaver", "{T}: Untap two target lands."], |d, _| {
            let find = Effect::SlotPlayerSearches { slot: 0, what: SearchFor::Named(&["Lore Weaver"]), to: SearchTo::Hand };
            on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
            activated(d, "", true, vec![LAND, LAND], vec![Effect::UntapTarget(0), Effect::UntapTarget(1)]);
        }),
        // The sacrificed Wizard is the player's pick, as Silvar's Human.
        "Voidmage Prodigy" => s(&["{U}{U}, Sacrifice a Wizard: Counter target spell.", "Morph {U}"], |d, _| {
            let n = activated(d, "{U}{U}", false, vec![SPELL], vec![Effect::Counter(0)]);
            d.activated[n].sacrifice_subtype = Some("Wizard");
            d.morph = ManaCost::parse("{U}");
        }),
        // The -1/-1 test as Liliana, Death Wielder's (read without lane W3cH's hooks).
        "Banewhip Punisher" => s(
            &[
                "When this creature enters, you may put a -1/-1 counter on target creature.",
                "{B}, Sacrifice this creature: Destroy target creature that has a -1/-1 counter on it.",
            ],
            |d, _| {
                may(d, When::Enters, vec![CREATURE], vec![Effect::MinusCounter(0)]);
                let withered = Filter { w3ch_counter: Some(bolt_core::W3cHKinds::MINUS), ..CREATURE };
                let n = activated(d, "{B}", false, vec![withered], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Hit-Monkey" => s(&["This spell can't be countered."], |d, _| d.uncounterable = true),
        // Landcycling as Fiery Fall's. Reveal isn't modelled.
        "Dismissive Denial" => s(&["Counter target spell.", "Basic landcycling {2}"], |d, _| {
            spell(d, vec![SPELL], vec![Effect::Counter(0)]);
            let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
        }),
        // t.dinosaur_3 is the plain 3/3 green Dinosaur; forestcycling as Elvish Aberration's. Reveal isn't modelled.
        "Nurturing Bristleback" => s(&["When this creature enters, create a 3/3 green Dinosaur creature token.", "Forestcycling {2}"], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.dinosaur_3, n: 1 }]);
            let forest = SearchFor::LandTypes { types: land_types(&["Forest"]), basic: false };
            let n = activated(d, "{2}", false, vec![], vec![search(forest, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Knightly Valor" => s(
            &[
                "Enchant creature",
                "When this Aura enters, create a 2/2 white Knight creature token with vigilance.",
                "Enchanted creature gets +2/+2 and has vigilance.",
            ],
            |d, t| {
                aura(d, 2, 2, Keywords::VIGILANCE);
                let knight = Effect::CreateToken { who: Who::You, def: t.grown("knight_2_2_white_vigilance"), n: 1 };
                on(d, When::Enters, vec![], vec![knight]);
            },
        ),
        // One target word: the three slots can't repeat a creature.
        "Leo's Guidance" => s(&["Put a +1/+1 counter on each of up to three target creatures. Untap them."], |d, _| {
            let mut e: Vec<Effect> = (0..3).map(|k| Effect::Counters { slot: k, n: 1 }).collect();
            e.extend((0..3).map(Effect::UntapTarget));
            d.spell = Some(up_to(vec![CREATURE; 3], e));
        }),
        // The entering creature rides in a triggering slot, as Trostani's. Cap (the Trostani recipe): the life is the
        // Treefolk's current toughness on resolution, so a Treefolk that has left gives 0, not its last known toughness.
        "Orchard Warden" => s(
            &["Whenever another Treefolk creature you control enters, you may gain life equal to that creature's toughness."],
            |d, _| {
                let it = Filter { triggering: true, subtype: Some("Treefolk"), ..CREATURE };
                may(d, When::AnotherCreatureYouControlEnters, vec![it], vec![Effect::GainLifeEqualSlotToughness(0)]);
            },
        ),
        // ---- Batch 3 ----
        // As Sundering Eruption's.
        "Magmatic Chasm" => s(&["Creatures without flying can't block this turn."], |d, _| {
            spell(d, vec![], vec![Effect::CreaturesWithoutFlyingCantBlockThisTurn]);
        }),
        "Dross Skullbomb" => s(
            &[
                "{1}, Sacrifice this artifact: Draw a card.",
                "{2}{B}, Sacrifice this artifact: Return target creature card from your graveyard to your hand. Draw a card. Activate only as a sorcery.",
            ],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
                let card = graveyard_cards(true, Controller::You);
                let n = activated(d, "{2}{B}", false, vec![card], vec![Effect::Bounce(0), draw(1)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Crew as Knight Paladin's.
        "Aradara Express" => s(&["Crew 4"], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[n].crew = 4;
        }),
        // As Scrapwork Mutt's discard-then-draw.
        "Volatile Wanderglyph" => s(
            &["Whenever this creature becomes tapped, you may discard a card. If you do, draw a card."],
            |d, _| on(d, When::BecomesTapped, vec![], vec![Effect::MayDiscardToDraw]),
        ),
        "Oreskos Sun Guide" => s(&["Inspired \u{2014} Whenever this creature becomes untapped, you gain 2 life."], |d, _| {
            on(d, When::BecomesUntapped, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
        }),
        "Smash" => s(&["Destroy target artifact.", "Draw a card."], |d, _| {
            spell(d, vec![ARTIFACT], vec![Effect::Destroy(0), draw(1)]);
        }),
        "Nest Invader" => s(
            &["When this creature enters, create a 0/1 colorless Eldrazi Spawn creature token. It has \"Sacrifice this token: Add {C}.\""],
            |d, t| on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 }]),
        ),
        "Inspiring Cleric" => s(&["When this creature enters, you gain 4 life."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]);
        }),
        "Bile Urchin" => s(&["Sacrifice this creature: Target player loses 1 life."], |d, _| {
            let n = activated(d, "", false, vec![Filter::PLAYER], vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }]);
            d.activated[n].sacrifice_self = true;
        }),
        "Deadeye Duelist" => s(&["{1}, {T}: This creature deals 1 damage to target opponent."], |d, _| {
            let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
            activated(d, "{1}", true, vec![opponent], vec![damage(1, Recipient::Target(0))]);
        }),
        "Shimmer of Possibility" => s(
            &["Look at the top four cards of your library. Put one of them into your hand and the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                spell(d, vec![], vec![look]);
            },
        ),
        "Fireslinger" => s(&["{T}: This creature deals 1 damage to any target and 1 damage to you."], |d, _| {
            activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0)), damage(1, Recipient::You)]);
        }),
        // Exiling itself is a cost, as renew's.
        "Brittle Effigy" => s(&["{4}, {T}, Exile this artifact: Exile target creature."], |d, _| {
            let n = activated(d, "{4}", true, vec![CREATURE], vec![Effect::Exile(0)]);
            d.activated[n].exile_self = true;
        }),
        // The exile as Selesnya Eulogist's; t.zombie is the black 2/2.
        "Shamble Back" => s(
            &["Exile target creature card from a graveyard. Create a 2/2 black Zombie creature token. You gain 2 life."],
            |d, t| {
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                let e = vec![Effect::Exile(0), zombie, Effect::GainLife { who: Who::You, n: 2 }];
                spell(d, vec![graveyard_cards(true, Controller::Any)], e);
            },
        ),
        // As Render Speechless's pick (the caster picks a nonland card).
        "Pilfering Imp" => s(
            &["{1}{B}, {T}, Sacrifice this creature: Target opponent reveals their hand. You choose a nonland card from it. That player discards that card. Activate only as a sorcery."],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let n = activated(d, "{1}{B}", true, vec![opponent], vec![Effect::ChooseDiscard { slot: 0 }]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Priest of the Blood Rite" => s(
            &["When this creature enters, create a 5/5 black Demon creature token with flying.", "At the beginning of your upkeep, you lose 2 life."],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("demon_5_5_black_flying"), n: 1 }]);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::LoseLife { who: Who::You, n: 2 }]);
            },
        ),
        "Phyrexian Vatmother" => s(&["Infect", "At the beginning of your upkeep, you get a poison counter."], |d, _| {
            d.infect = true; // CR 702.90
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::PoisonCounters { who: Who::You, n: 1 }]);
        }),
        "Bad Deal" => s(&["You draw two cards and each opponent discards two cards. Each player loses 2 life."], |d, _| {
            let e = vec![
                draw(2),
                Effect::Discard { who: Who::EachOpponent, n: 2 },
                Effect::LoseLife { who: Who::You, n: 2 },
                Effect::LoseLife { who: Who::EachOpponent, n: 2 },
            ];
            spell(d, vec![], e);
        }),
        "Woodland Liege" => s(&["Whenever a Beast you control enters, draw a card."], |d, _| {
            on(d, When::SubtypeYouControlEnters("Beast"), vec![], vec![draw(1)]);
        }),
        "Goblin Arsonist" => s(&["When this creature dies, you may have it deal 1 damage to any target."], |d, _| {
            may(d, When::Dies, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        // As Control Magic, with the enchant restriction on the Aura's target.
        "Threads of Disloyalty" => s(&["Enchant creature with mana value 2 or less", "You control enchanted creature."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![Filter { max_mana_value: Some(2), ..CREATURE }], vec![]));
            d.controls_enchanted = true;
        }),
        // The sacrificed artifact is the player's pick, as Trading Post's.
        "Sage of Lat-Nam" => s(&["{T}, Sacrifice an artifact: Draw a card."], |d, _| {
            let n = activated(d, "", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_artifact = true;
        }),
        // "Reveal it" isn't modelled.
        "Ecologist's Terrarium" => s(
            &[
                "When this artifact enters, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "{2}, {T}, Sacrifice this artifact: Put a +1/+1 counter on target creature. Activate only as a sorcery.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                let n = activated(d, "{2}", true, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // As Tethermage's Advantage.
        "High Stride" => s(&["Target creature gets +1/+3 and gains reach until end of turn. Untap it."], |d, _| {
            let e = vec![
                Effect::Pump { slot: 0, power: 1, toughness: 3 },
                Effect::Grant { slot: 0, keywords: Keywords::REACH },
                Effect::UntapTarget(0),
            ];
            spell(d, vec![CREATURE], e);
        }),
        // Fuse as Wear // Tear; Away as Diabolic Edict.
        "Far // Away" => s(
            &["Return target creature to its owner's hand.", "Fuse", "Split: Target player sacrifices a creature of their choice.", "Split: Fuse"],
            |d, _| {
                let edict = |slot| Effect::SacrificeCreatures { who: Who::TargetPlayer(slot), n: 1 };
                spell(d, vec![CREATURE], vec![Effect::Bounce(0)]);
                omen(d, Ability::new(vec![Filter::PLAYER], vec![edict(0)]));
                d.lp_pc.fuse = true;
                d.kicker = ManaCost::parse("{2}{B}");
                d.kicked_spell = Some(Ability::new(vec![CREATURE, Filter::PLAYER], vec![Effect::Bounce(0), edict(1)]));
            },
        ),
        "Galestrike" => s(&["Return target tapped creature to its owner's hand.", "Draw a card."], |d, _| {
            spell(d, vec![Filter { tapped_only: true, ..CREATURE }], vec![Effect::Bounce(0), draw(1)]);
        }),
        // As Ponder's reorder.
        "Index" => s(&["Look at the top five cards of your library, then put them back in any order."], |d, _| {
            spell(d, vec![], vec![Effect::LookTopReorder(5)]);
        }),
        // ---- Batch 4 ----
        "Kaya's Onslaught" => s(&["Target creature gets +1/+1 and gains double strike until end of turn.", "Foretell {W}"], |d, _| {
            let e = vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }, Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }];
            spell(d, vec![CREATURE], e);
            foretell(d, "{W}");
        }),
        "Vengeful Reaper" => s(&["Foretell {1}{B}"], |d, _| foretell(d, "{1}{B}")),
        // Exalted (CR 702.83), as Agents of S.H.I.E.L.D.
        "Goblin Champion" => s(&["Exalted"], |d, _| on(d, When::YouAttack, vec![], vec![Effect::Exalted])),
        "Deputy of Acquittals" => s(
            &["When this creature enters, you may return another target creature you control to its owner's hand."],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                may(d, When::Enters, vec![other], vec![Effect::Bounce(0)]);
            },
        ),
        // As Riddlesmith's loot.
        "Skyswimmer Koi" => s(
            &["Whenever an artifact you control enters, you may draw a card. If you do, discard a card."],
            |d, _| may(d, When::ArtifactYouControlEnters, vec![], vec![draw(1), discard(1)]),
        ),
        // Formidable as Dragon-Scarred Bear's.
        "Atarka Pummeler" => s(
            &["Formidable \u{2014} {3}{R}{R}: Creatures you control gain menace until end of turn. Activate only if creatures you control have total power 8 or greater."],
            |d, _| {
                let n = activated(d, "{3}{R}{R}", false, vec![], vec![Effect::GrantAll { who: Who::You, keywords: Keywords::MENACE }]);
                d.activated[n].lpj_min_total_power = 8;
            },
        ),
        // One target word: the two slots can't repeat a creature.
        "Horses of the Bruinen" => s(
            &["Return up to two target creatures to their owners' hands. Scry 1. The Ring tempts you."],
            |d, _| {
                let e = vec![
                    Effect::Bounce(0),
                    Effect::Bounce(1),
                    Effect::Scry { n: 1 },
                    Effect::Subsystem(bolt_core::effect::SubsystemEffect::RingTempts),
                ];
                d.spell = Some(up_to(vec![CREATURE, CREATURE], e));
            },
        ),
        "Druid of the Anima" => s(&["{T}: Add {R}, {G}, or {W}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Red, Color::Green, Color::White]));
        }),
        "Triumphant Chomp" => s(
            &["Triumphant Chomp deals damage to target creature equal to 2 or the greatest power among Dinosaurs you control, whichever is greater."],
            |d, _| {
                const DINOS: N = N::Greatest(Stat::Power, W::You, What { creature: true, ..What::sub(&["Dinosaur"]) });
                spell(d, vec![CREATURE], vec![run(N::Max(&[N::Fixed(2), DINOS]), Do::Damage(To::Slot(0)))]);
            },
        ),
        // One target word: the two slots can't repeat a creature.
        "Basri's Acolyte" => s(
            &["When this creature enters, put a +1/+1 counter on each of up to two other target creatures you control."],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                let e = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other, other], e) });
            },
        ),
        // As Vizier of Tumbling Sands' cycle trigger; the counter as a keyword counter.
        "Sanctuary Smasher" => s(
            &["Cycling {2}{R}", "When you cycle this card, put a first strike counter on target creature you control."],
            |d, _| {
                cycling(d, "{2}{R}");
                let counter = Effect::KeywordCounter { slot: 0, keywords: Keywords::FIRST_STRIKE };
                on(d, When::YouCycleThis, vec![YOUR_CREATURE], vec![counter]);
            },
        ),
        // Disguise as Nervous Gardener's.
        "Riftburst Hellion" => s(&["Disguise {4}{R/G}{R/G}"], |d, _| {
            d.morph = ManaCost::parse("{4}{R/G}{R/G}");
            d.lp_pc.disguise = true;
        }),
        "Complicate" => s(
            &[
                "Counter target spell unless its controller pays {3}.",
                "Cycling {2}{U}",
                "When you cycle this card, you may counter target spell unless its controller pays {1}.",
            ],
            |d, _| {
                spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 3, 3)]);
                cycling(d, "{2}{U}");
                may(d, When::YouCycleThis, vec![SPELL], vec![Effect::CounterUnlessPays(0, 1, 1)]);
            },
        ),
        "Zhentarim Bandit" => s(
            &["Whenever this creature attacks, you may pay 1 life. If you do, create a Treasure token."],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::Attacks, vec![], vec![Effect::MayPayLife(1), treasure]);
            },
        ),
        // As Sarkhan's Dragons mode: only the active opponent's creatures are offered.
        "Sentinel of the Eternal Watch" => s(
            &["At the beginning of combat on each opponent's turn, tap target creature that player controls."],
            |d, _| {
                let theirs = Filter { mppb_active_player: true, ..Filter::CREATURE.controlled_by(Controller::Opponent) };
                conditional(d, When::BeginCombatEachTurn, Condition::NotYourTurn, vec![theirs], vec![Effect::Tap(0)]);
            },
        ),
        // One trigger for "Spirit or Arcane", as Double Down's cast filter (changeling spells count as Spirits).
        "Haru-Onna" => s(
            &["When this creature enters, draw a card.", "Whenever you cast a Spirit or Arcane spell, you may return this creature to its owner's hand."],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                let spirit_or_arcane = bolt_core::effect::W3cCast {
                    subtypes: &["Spirit", "Arcane"],
                    ..bolt_core::effect::W3cCast::of(bolt_core::effect::W3cKind::Any)
                };
                may(d, When::W3cC(bolt_core::effect::W3cWhen::YouCast(spirit_or_arcane)), vec![], vec![Effect::BounceSelf]);
            },
        ),
        // Exalted as Goblin Champion's; cascade as Into the Time Vortex's.
        "Ardent Plea" => s(&["Exalted", "Cascade"], |d, _| {
            on(d, When::YouAttack, vec![], vec![Effect::Exalted]);
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
        }),
        "Vanguard of Brimaz" => s(
            &["Heroic \u{2014} Whenever you cast a spell that targets this creature, create a 1/1 white Cat Soldier creature token with vigilance."],
            |d, t| {
                let cat = Effect::CreateToken { who: Who::You, def: t.grown("cat_soldier_1_1_white_vigilance"), n: 1 };
                on(d, When::YouCastSpellTargetingThis, vec![], vec![cat]);
            },
        ),
        // As Annex Sentry's exile.
        "Trapjaw Tyrant" => s(
            &["Enrage \u{2014} Whenever this creature is dealt damage, exile target creature an opponent controls until this creature leaves the battlefield."],
            |d, _| on(d, When::DealtDamage, vec![OPP_CREATURE], vec![Effect::ExileUntilSourceLeaves(0)]),
        ),
        // Griffin Aerie's "if you gained 3 or more life this turn", checked as it triggers and resolves.
        "Lone Rider // It That Rides as One" => s(
            &["At the beginning of the end step, if you gained 3 or more life this turn, transform this creature."],
            |d, _| {
                let gained = Condition::LpALifeGainedThisTurnAtLeast(3);
                conditional(d, When::EndStep { your_turn_only: false }, gained, vec![], vec![Effect::TransformSelf]);
            },
        ),
        // Defense 5. The protecting opponent is chosen as Invasion of Theros's is.
        "Invasion of Moag // Bloomwielder Dryads" => s(
            &[
                "When this Siege enters, put a +1/+1 counter on each creature you control.",
                "Back: Ward {2}",
                "Back: At the beginning of your end step, put a +1/+1 counter on target creature you control.",
            ],
            |d, _| {
                siege_battle(d, 5);
                on(d, When::Enters, vec![], vec![run(N::Fixed(1), Do::Counters(On::Each(W::You, What::CREATURE)))]);
                let b = d.back.as_mut().expect("Bloomwielder Dryads");
                b.ward = ManaCost::parse("{2}");
                on(b, When::EndStep { your_turn_only: true }, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // ---- Batch 5 ----
        // The spore counter is its kind counter (as Myojin's divinity counter).
        "Thallid" => s(
            &[
                "At the beginning of your upkeep, put a spore counter on this creature.",
                "Remove three spore counters from this creature: Create a 1/1 green Saproling creature token.",
            ],
            |d, t| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 }]);
                d.activated[n].remove_kind_counters = 3;
            },
        ),
        // Protection as Master of Waves'; "spell that targets you" as Dawn Charm's.
        "Cerulean Drake" => s(&["Protection from red", "Sacrifice this creature: Counter target spell that targets you."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            d.statics.last_mut().expect("just added").protection = [false, false, false, true, false];
            let at_you = Filter { grpd_targets_you: true, ..SPELL };
            let n = activated(d, "", false, vec![at_you], vec![Effect::Counter(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // Exploit as Sidisi, Undead Vizier's (lane W3cF).
        "Vulturous Aven" => s(&["Exploit", "When this creature exploits a creature, you draw two cards and you lose 2 life."], |d, _| {
            on(d, When::W3cFExploitEnters, vec![], vec![Effect::LaneW3cF(bolt_core::W3cFEffect::Exploit)]);
            on(d, When::W3cFExploits, vec![], vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }]);
        }),
        // Two target words: a land creature card may be both (CR 115.3).
        "Crop Sigil" => s(
            &[
                "At the beginning of your upkeep, you may mill a card.",
                "Delirium \u{2014} {2}{G}, Sacrifice this enchantment: Return up to one target creature card and up to one target land card from your graveyard to your hand. Activate only if there are four or more card types among cards in your graveyard.",
            ],
            |d, _| {
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Mill { who: Who::You, n: 1 }]);
                let creature = graveyard_cards(true, Controller::You);
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{2}{G}", false, vec![], vec![]);
                d.activated[n].ability = up_to(vec![creature, land], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].needs_delirium = true;
            },
        ),
        "Stolen Vitality" => s(
            &["Target creature gets +3/+1 until end of turn. If it's your turn, that creature gains trample until end of turn. Otherwise, it gains first strike until end of turn."],
            |d, _| {
                let trample = vec![Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }];
                let first = vec![Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE }];
                let pick = branch(bolt_core::W3cBCond::Holds(Condition::YourTurn), trample, first);
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 1 }, pick]);
            },
        ),
        "Befriending the Moths // Imperial Moth" => s(
            &[
                "I, II \u{2014} Target creature you control gets +1/+1 and gains flying until end of turn.",
                "III \u{2014} Exile this Saga, then return it to the battlefield transformed under your control.",
            ],
            |d, _| {
                for n in [1, 2] {
                    let e = vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }, Effect::Grant { slot: 0, keywords: Keywords::FLYING }];
                    chapter(d, n, Ability::new(vec![YOUR_CREATURE], e));
                }
                chapter(d, 3, Ability::new(vec![], vec![Effect::ExileSelfReturn { transformed: true }]));
            },
        ),
        // ---- Batch 6 ----
        // X is the number of cards discarded, as Channeled Force's. Cap (that recipe): X is at most 12.
        "Sickening Dreams" => s(
            &["As an additional cost to cast this spell, discard X cards.", "Sickening Dreams deals X damage to each creature and each player."],
            |d, _| {
                d.gr_pc.x_is_discard_count = true;
                let e = vec![
                    Effect::DamageX { to: Recipient::EachCreature { without_flying: false } },
                    Effect::DamageX { to: Recipient::EachPlayer },
                ];
                spell(d, vec![], e);
            },
        ),
        // The count is read after the mill, as it resolves; the counters are one event.
        "Grave Strength" => s(
            &["Choose target creature. Mill three cards, then put a +1/+1 counter on that creature for each creature card in your graveyard."],
            |d, _| {
                let grow = run(N::Cards(W::You, What::CREATURE), Do::Counters(On::Slot(0)));
                spell(d, vec![CREATURE], vec![Effect::Mill { who: Who::You, n: 3 }, grow]);
            },
        ),
        // Revolt as lane W3cF's (an intervening if, checked as it triggers and resolves).
        "Renegade Rallier" => s(
            &["Revolt \u{2014} When this creature enters, if a permanent left the battlefield under your control this turn, return target permanent card with mana value 2 or less from your graveyard to the battlefield."],
            |d, _| {
                let card = Filter { permanent_cards: true, max_mana_value: Some(2), ..graveyard_cards(false, Controller::You) };
                conditional(d, When::Enters, Condition::W3cFRevolt, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Roku's Mastery" => s(&["Roku's Mastery deals X damage to target creature. If X is 4 or more, scry 2."], |d, _| {
            let scry = branch(bolt_core::W3cBCond::Holds(Condition::XAtLeast(4)), vec![Effect::Scry { n: 2 }], vec![]);
            spell(d, vec![CREATURE], vec![Effect::DamageX { to: Recipient::Target(0) }, scry]);
        }),
        // As Draconic Lore's discount.
        "Squash" => s(
            &["This spell costs {3} less to cast if you control a Giant.", "Squash deals 6 damage to target creature or planeswalker."],
            |d, _| {
                d.reduction = Some(Reduction::IfYouControl("Giant".into(), 3));
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(6, Recipient::Target(0))]);
            },
        ),
        // Cap: the "while" is checked as it resolves too (a 4-power creature leaving in response
        // stops it). The Adventure as Foulmire Knight's; the counters as Ajani's (1-3 targets).
        "Picnic Ruiner // Stolen Goodies" => s(
            &[
                "Whenever this creature attacks while you control a creature with power 4 or greater, this creature gains double strike until end of turn.",
                "Omen: Distribute three +1/+1 counters among any number of target creatures you control.",
            ],
            |d, _| {
                let fours = Condition::ControlPowerAtLeast(4);
                conditional(d, When::Attacks, fours, vec![], vec![Effect::GrantSelf { keywords: Keywords::DOUBLE_STRIKE }]);
                let mut three = Ability::new(vec![YOUR_CREATURE; 3], vec![Effect::DividedCounters]);
                three.min_targets = Some(1);
                three.divide = 3;
                omen(d, three);
                d.adventure = true;
            },
        ),
        _ => None,
    }
}

pub const W5_AF_SCRIPTED: &[&str] = &[
    "Poison the Blade",
    "Mark of Fury",
    "Rohirrim Lancer",
    "Carrier Thrall",
    "Mineshaft Spider",
    "Walker of Secret Ways",
    "Hookblade Veteran",
    "Bhaal's Invoker",
    "Aspect of Gorgon",
    "Amaranthine Wall",
    "Kargan Warleader",
    "Chief of the Edge",
    "Sunhome Stalwart",
    "Myojin of Seeing Winds",
    "Reckless Scholar",
    "Capture Sphere",
    "Retreat to Valakut",
    "Daring Apprentice",
    "Ley Weaver",
    "Voidmage Prodigy",
    "Banewhip Punisher",
    "Hit-Monkey",
    "Dismissive Denial",
    "Nurturing Bristleback",
    "Knightly Valor",
    "Leo's Guidance",
    "Orchard Warden",
    "Magmatic Chasm",
    "Dross Skullbomb",
    "Aradara Express",
    "Volatile Wanderglyph",
    "Oreskos Sun Guide",
    "Smash",
    "Nest Invader",
    "Inspiring Cleric",
    "Bile Urchin",
    "Deadeye Duelist",
    "Shimmer of Possibility",
    "Fireslinger",
    "Brittle Effigy",
    "Shamble Back",
    "Pilfering Imp",
    "Priest of the Blood Rite",
    "Phyrexian Vatmother",
    "Bad Deal",
    "Woodland Liege",
    "Goblin Arsonist",
    "Threads of Disloyalty",
    "Sage of Lat-Nam",
    "Ecologist's Terrarium",
    "High Stride",
    "Far // Away",
    "Galestrike",
    "Index",
    "Kaya's Onslaught",
    "Vengeful Reaper",
    "Goblin Champion",
    "Deputy of Acquittals",
    "Skyswimmer Koi",
    "Atarka Pummeler",
    "Horses of the Bruinen",
    "Druid of the Anima",
    "Triumphant Chomp",
    "Basri's Acolyte",
    "Sanctuary Smasher",
    "Riftburst Hellion",
    "Complicate",
    "Zhentarim Bandit",
    "Sentinel of the Eternal Watch",
    "Haru-Onna",
    "Ardent Plea",
    "Vanguard of Brimaz",
    "Trapjaw Tyrant",
    "Lone Rider // It That Rides as One",
    "Invasion of Moag // Bloomwielder Dryads",
    "Thallid",
    "Cerulean Drake",
    "Vulturous Aven",
    "Crop Sigil",
    "Stolen Vitality",
    "Befriending the Moths // Imperial Moth",
    "Sickening Dreams",
    "Grave Strength",
    "Renegade Rallier",
    "Roku's Mastery",
    "Squash",
    "Picnic Ruiner // Stolen Goodies",
];
