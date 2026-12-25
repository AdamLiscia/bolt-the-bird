//! Cards push 5, lane B: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_b.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{
    GrowPdEffect, W3cHEffect, W3cHFrom, W3cHKinds, W4cP910At as P9At, W4cP910What as P9What,
    W4cP910When as P9When,
};

/// Count on resolution, then do it (lane C_A's counts, game/w3c_a.rs).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Sidisi, Brood Tyrant" => s(
            &[
                "Whenever Sidisi enters or attacks, mill three cards.",
                "Whenever one or more creature cards are put into your graveyard from your library, create a 2/2 black Zombie creature token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                on(d, When::Attacks, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                on(d, When::CreatureCardsMilledToYourGraveyard, vec![], vec![zombie]);
            },
        ),
        "Caustic Caterpillar" => s(&["{1}{G}, Sacrifice this creature: Destroy target artifact or enchantment."], |d, _| {
            let n = activated(d, "{1}{G}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // "Partner" is deck building only (CR 702.124).
        "Tormod, the Desecrator" => s(
            &["Whenever one or more cards leave your graveyard, create a tapped 2/2 black Zombie creature token.", "Partner"],
            |d, t| {
                let zombie = Effect::CreateTokensTapped { def: t.zombie, n: 1 };
                on(d, When::CardsLeaveYourGraveyard, vec![], vec![zombie]);
            },
        ),
        "Geralf's Messenger" => s(
            &["This creature enters tapped.", "When this creature enters, target opponent loses 2 life."],
            |d, _| {
                d.enters_tapped = true;
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opponent], vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 2 }]);
            },
        ),
        "Piranha Marsh" => s(
            &["This land enters tapped.", "When this land enters, target player loses 1 life.", "{T}: Add {B}."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }]);
            },
        ),
        "Petrified Field" => s(
            &["{T}: Add {C}.", "{T}, Sacrifice this land: Return target land card from your graveyard to your hand."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let land_card = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "", true, vec![land_card], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Dark Prophecy" => s(&["Whenever a creature you control dies, you draw a card and you lose 1 life."], |d, _| {
            on(d, When::CreatureYouControlDies, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
        }),
        // "a land enters": a land you control, and a land an opponent controls.
        "Lifegift" => s(&["Whenever a land enters, you may gain 1 life."], |d, _| {
            for when in [When::LandYouControlEnters, When::LandOpponentControlsEnters] {
                may(d, when, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            }
        }),
        "Children of Korlis" => s(&["Sacrifice this creature: You gain life equal to the life you've lost this turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![run(N::LifeLost(W::You), Do::GainLife(W::You))]);
            d.activated[n].sacrifice_self = true;
        }),
        "Dáin of the Ancient Halls" => s(
            &["Whenever Dáin attacks, he deals damage equal to the number of Dwarves you control to each opponent."],
            |d, _| {
                let dwarves = N::Permanents(W::You, What::sub(&["Dwarf"]));
                on(d, When::Attacks, vec![], vec![run(dwarves, Do::Damage(To::Players(W::Opponents)))]);
            },
        ),
        "Blood Divination" => s(&["As an additional cost to cast this spell, sacrifice a creature.", "Draw three cards."], |d, _| {
            d.extra_cost = Some(ExtraCost::SacrificeCreature);
            spell(d, vec![], vec![draw(3)]);
        }),
        "Grasp of Darkness" => s(&["Target creature gets -4/-4 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -4, toughness: -4 }]);
        }),
        "Festering Gulch" => s(
            &["This land enters tapped.", "When this land enters, it deals 1 damage to target opponent.", "{T}: Add {B} or {G}."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opponent], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "Sultai Ascendancy" => s(&["At the beginning of your upkeep, surveil 2."], |d, _| {
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 2 }]);
        }),
        "Refocus" => s(&["Untap target creature.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::UntapTarget(0), draw(1)]);
        }),
        "Crushing Disappointment" => s(&["Each player loses 2 life. You draw two cards."], |d, _| {
            spell(d, vec![], vec![run(N::Fixed(2), Do::LoseLife(W::Everyone)), draw(2)]);
        }),
        "Obliterating Bolt" => s(
            &["Obliterating Bolt deals 4 damage to target creature or planeswalker. If that creature or planeswalker would die this turn, exile it instead."],
            |d, _| {
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::ExileIfDiesThisTurn(0), damage(4, Recipient::Target(0))]);
            },
        ),
        "Hyrax Tower Scout" => s(&["When this creature enters, untap target creature."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![Effect::UntapTarget(0)]);
        }),
        "Breaching Hippocamp" => s(&["When this creature enters, untap another target creature you control."], |d, _| {
            let another = Filter { other: true, ..YOUR_CREATURE };
            on(d, When::Enters, vec![another], vec![Effect::UntapTarget(0)]);
        }),
        "Utopia Tree" => s(&["{T}: Add one mana of any color."], |d, _| d.mana = Some(ManaSource::of(&Color::ALL))),
        "Abzan Banner" => s(&["{T}: Add {W}, {B}, or {G}.", "{W}{B}{G}, {T}, Sacrifice this artifact: Draw a card."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::White, Color::Black, Color::Green]));
            let n = activated(d, "{W}{B}{G}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Boltwing Marauder" => s(&["Whenever another creature you control enters, target creature gets +2/+0 until end of turn."], |d, _| {
            on(d, When::AnotherCreatureYouControlEnters, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }]);
        }),
        "Astarion, the Decadent" => s(
            &[
                "At the beginning of your end step, choose one —",
                "• Feed — Target opponent loses life equal to the amount of life they lost this turn.",
                "• Friends — You gain life equal to the amount of life you gained this turn.",
            ],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let feed = run(N::LifeLost(W::Slot(0)), Do::LoseLife(W::Slot(0)));
                let friends = run(N::LifeGained(W::You), Do::GainLife(W::You));
                on_modal(
                    d,
                    When::EndStep { your_turn_only: true },
                    None,
                    vec![Ability::new(vec![opponent], vec![feed]), Ability::new(vec![], vec![friends])],
                );
            },
        ),
        "Braulios of Pheres Band" => s(
            &[
                "Braulios's power and toughness are each equal to the number of lands you control.",
                "Whenever Braulios attacks, draw a card, then you may put a land card from your hand onto the battlefield.",
            ],
            |d, _| {
                d.pt_lands = true;
                on(d, When::Attacks, vec![], vec![draw(1), Effect::MayPutLandFromHand]);
            },
        ),
        "Fume Spitter" => s(&["Sacrifice this creature: Put a -1/-1 counter on target creature."], |d, _| {
            let n = activated(d, "", false, vec![CREATURE], vec![Effect::MinusCounter(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Unspeakable Symbol" => s(&["Pay 3 life: Put a +1/+1 counter on target creature."], |d, _| {
            let n = activated(d, "", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            d.activated[n].life = 3;
        }),
        "Undying Evil" => s(&["Target creature gains undying until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNDYING }]);
        }),
        // "a land enters": yours (you're its controller) and an opponent's ("that player").
        "Zo-Zu the Punisher" => s(&["Whenever a land enters, Zo-Zu deals 2 damage to that land's controller."], |d, _| {
            on(d, When::LandYouControlEnters, vec![], vec![damage(2, Recipient::You)]);
            on(d, When::LandOpponentControlsEnters, vec![], vec![damage(2, Recipient::OpponentThatPlayer)]);
        }),
        "Herald of Kozilek" => s(&["Devoid", "Colorless spells you cast cost {1} less to cast."], |d, _| {
            d.colors = [false; 5]; // devoid (CR 702.114a)
            d.colorless_spell_discount = 1;
        }),
        "Doctor Doom, Unrivaled" => s(
            &["{T}: You draw a card and lose 1 life. Then if your library has no cards in it, you win the game."],
            |d, _| {
                let effects = vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }, Effect::GrowPd(GrowPdEffect::WinIfLibraryEmpty)];
                activated(d, "", true, vec![], effects);
            },
        ),
        "Grim Affliction" => s(&["Put a -1/-1 counter on target creature, then proliferate."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::MinusCounter(0), Effect::Proliferate]);
        }),
        "Bladestitched Skaab" => s(&["Other Zombies you control get +1/+0."], |d, _| {
            lord(d, "Zombie");
            d.statics.last_mut().expect("just added").toughness = 0;
        }),
        "Ranger's Path" => s(&["Search your library for up to two Forest cards, put them onto the battlefield tapped, then shuffle."], |d, _| {
            let forests = SearchFor::LandTypes { types: land_types(&["Forest"]), basic: false };
            spell(d, vec![], vec![Effect::Search { what: forests, to: SearchTo::Battlefield { tapped: true }, n: 2, kicked_n: None }]);
        }),
        "Princess Irulan Corrino" => s(
            &[
                "Whenever you draw your second card each turn, you gain 2 life.",
                "Whenever an opponent draws their second card each turn, they lose 2 life.",
                "{T}: You and target opponent each draw two cards.",
            ],
            |d, _| {
                on(d, When::YouDrawSecond, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                on(d, When::OpponentDrawsSecond, vec![], vec![Effect::LoseLife { who: Who::OpponentThatPlayer, n: 2 }]);
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                activated(d, "", true, vec![opponent], vec![draw(2), Effect::Draw { who: Who::TargetPlayer(0), n: 2 }]);
            },
        ),
        "Hearthborn Battler" => s(&["Whenever a player casts their second spell each turn, this creature deals 2 damage to target opponent."], |d, _| {
            let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
            on(d, When::PlayerCastsSecondSpell, vec![opponent], vec![damage(2, Recipient::Target(0))]);
        }),
        // The reflexive "when you do" as Cavalier of Night's.
        "Ruthless Lawbringer" => s(
            &["When this creature enters, you may sacrifice another creature. When you do, destroy target nonland permanent."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::MaySacrificeAnother, Effect::Reflexive(1)]);
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                on(d, When::Never, vec![nonland], vec![Effect::Destroy(0)]); // trigger 1: "when you do"
            },
        ),
        "Basim Ibn Ishaq" => s(
            &[
                "Whenever you cast a historic spell, draw a card. Basim Ibn Ishaq can't be blocked this turn. This ability triggers only once each turn.",
                "Whenever Basim Ibn Ishaq deals combat damage to a player, put a +1/+1 counter on it.",
            ],
            |d, _| {
                let effects = vec![Effect::OnlyOnceEachTurn, draw(1), Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }];
                on(d, When::LpPcYouCastHistoric, vec![], effects);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Buried Treasure" => s(
            &[
                "{T}, Sacrifice this artifact: Add one mana of any color.",
                "{5}, Exile this card from your graveyard: Discover 5. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.sac_for_mana = true;
                renew(d, "{5}", vec![], vec![Effect::Discover(5)]);
            },
        ),
        "Bombadil's Song" => s(
            &["Target creature you control gets +1/+1 and gains hexproof until end of turn. The Ring tempts you."],
            |d, _| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF },
                    Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts),
                ];
                spell(d, vec![YOUR_CREATURE], effects);
            },
        ),
        "Generous Pup" => s(
            &["Whenever one or more +1/+1 counters are put on this creature, put a +1/+1 counter on each other creature you control. This ability triggers only once each turn."],
            |d, _| {
                let others = run(N::Fixed(1), Do::Counters(On::Each(W::You, What::CREATURE.other())));
                on(d, When::PlusCountersPutOnThis, vec![], vec![Effect::OnlyOnceEachTurn, others]);
            },
        ),
        "Nut Collector" => s(
            &[
                "At the beginning of your upkeep, you may create a 1/1 green Squirrel creature token.",
                "Threshold \u{2014} All Squirrels get +2/+2 as long as there are seven or more cards in your graveyard.",
            ],
            |d, t| {
                let squirrel = Effect::CreateToken { who: Who::You, def: t.grown("squirrel_1_1_green"), n: 1 };
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![squirrel]);
                threshold(d, 2, 2, Keywords::NONE);
                d.statics.last_mut().expect("just added").scope = Scope::LpJSubtypeCreatures("Squirrel");
            },
        ),
        "Civic Saber" => s(&["Equipped creature gets +1/+0 for each of its colors.", "Equip {1}"], |d, _| {
            static_on(d, Scope::Attached, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness, st.scale) = (1, 0, Some(N::It(Stat::Colors).scale()));
            equip(d, "{1}");
        }),
        // "that creature": the attacker, as core lane p910's attack triggers say (`extra`).
        "Ingris Stingerquill" => s(
            &[
                "Whenever a creature you control attacks, that creature deals 1 damage to each opponent.",
                "{4}: Create a 2/2 colorless Wizard Soldier creature token named Cadet. Then creatures you control gain haste until end of turn.",
            ],
            |d, t| {
                let attacks = P9When::Attacks { yours: true, at: P9At::Anything, what: P9What::Any, another: false };
                let ping = run(N::Fixed(1), Do::DamageBy(On::Extra, To::Players(W::Opponents)));
                on(d, When::W4cP910(attacks), vec![], vec![ping]);
                let cadet = Effect::CreateToken { who: Who::You, def: t.grown("cadet"), n: 1 };
                activated(d, "{4}", false, vec![], vec![cadet, Effect::GrantAll { who: Who::You, keywords: Keywords::HASTE }]);
            },
        ),
        "Crumbling Ashes" => s(&["At the beginning of your upkeep, destroy target creature with a -1/-1 counter on it."], |d, _| {
            d.lp_pb.w3c_h.on = true;
            let withered = Filter { w3ch_counter: Some(W3cHKinds::MINUS), ..CREATURE };
            on(d, When::Upkeep { your_turn_only: true }, vec![withered], vec![Effect::Destroy(0)]);
        }),
        "Mabel, Bitter Recluse" => s(&["When Mabel enters, remove up to three counters from another target creature or planeswalker."], |d, _| {
            d.lp_pb.w3c_h.on = true;
            let other = Filter { other: true, ..CREATURE_OR_PLANESWALKER };
            let strip = Effect::LaneW3cH(W3cHEffect::Remove { from: W3cHFrom::Slot(0), kinds: W3cHKinds::Any, n: 3, up_to: true });
            on(d, When::Enters, vec![other], vec![strip]);
        }),
        "Long-Lost Lances" => s(
            &[
                "Equipped creature gets +2/+0.",
                "During your turn, creatures you control that are equipped have first strike and vigilance.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 0, Keywords::NONE);
                static_on(d, Scope::LpFYourEquippedCreatures, true, Keywords::FIRST_STRIKE.with(Keywords::VIGILANCE));
                equip(d, "{2}");
            },
        ),
        "Perilous Forays" => s(
            &["{1}, Sacrifice a creature: Search your library for a land card with a basic land type, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let land = SearchFor::LandTypes { types: [true; 5], basic: false };
                let n = activated(d, "{1}", false, vec![], vec![search(land, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        _ => None,
    }
}

pub const W5_B_SCRIPTED: &[&str] = &[
    "Sidisi, Brood Tyrant",
    "Caustic Caterpillar",
    "Tormod, the Desecrator",
    "Geralf's Messenger",
    "Piranha Marsh",
    "Petrified Field",
    "Dark Prophecy",
    "Lifegift",
    "Children of Korlis",
    "Dáin of the Ancient Halls",
    "Blood Divination",
    "Grasp of Darkness",
    "Festering Gulch",
    "Sultai Ascendancy",
    "Refocus",
    "Crushing Disappointment",
    "Obliterating Bolt",
    "Hyrax Tower Scout",
    "Breaching Hippocamp",
    "Utopia Tree",
    "Abzan Banner",
    "Boltwing Marauder",
    "Astarion, the Decadent",
    "Braulios of Pheres Band",
    "Fume Spitter",
    "Unspeakable Symbol",
    "Undying Evil",
    "Zo-Zu the Punisher",
    "Herald of Kozilek",
    "Doctor Doom, Unrivaled",
    "Grim Affliction",
    "Bladestitched Skaab",
    "Ranger's Path",
    "Princess Irulan Corrino",
    "Hearthborn Battler",
    "Ruthless Lawbringer",
    "Basim Ibn Ishaq",
    "Buried Treasure",
    "Bombadil's Song",
    "Generous Pup",
    "Nut Collector",
    "Civic Saber",
    "Ingris Stingerquill",
    "Crumbling Ashes",
    "Mabel, Bitter Recluse",
    "Long-Lost Lances",
    "Perilous Forays",
];
