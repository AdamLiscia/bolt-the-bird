//! Playgroup decks (Nerd Leagues), lane D2 (the desktop): the cards for the deck in handoff/lanes/d2.json. Conventions:
//! docs/lane-brief.md. Card text: assets/PG_oracle.json (in the CMD pool). Tests: tests/pg_d2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{EntryDoubler, Suppression, TriggerDoubler};

/// Foretell (CR 702.143): "During your turn, you may pay {2} and exile this card from your hand
/// face down. Cast it on a later turn for its foretell cost." The card is exiled face up here
/// (as d1's `foretell` in pg_d1.rs).
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- round 8 (Henrika) ----
        "Warlock Class" => s(
            &[
                "At the beginning of your end step, if a creature died this turn, each opponent loses 1 life.",
                "{1}{B}: Level 2",
                "When this Class becomes level 2, look at the top three cards of your library. Put one of them into your hand and the rest into your graveyard.",
                "{6}{B}: Level 3",
                "At the beginning of your end step, each opponent loses life equal to the life they lost this turn.",
            ],
            |d, _| {
                let end = When::EndStep { your_turn_only: true };
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }];
                conditional(d, end, Condition::CreatureDiedThisTurn, vec![], drain);
                let n = activated(d, "{1}{B}", false, vec![], vec![Effect::ClassLevelUp(2)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 2;
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeOne };
                on(d, When::ClassBecomesLevel(2), vec![], vec![look]);
                let n = activated(d, "{6}{B}", false, vec![], vec![Effect::ClassLevelUp(3)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 3;
                // 1v1: "each opponent" is the one opponent.
                conditional(d, end, Condition::ClassLevelAtLeast(3), vec![], vec![Effect::LoseLifeLostThisTurn(Who::EachOpponent)]);
            },
        ),
        "Duskwatch Recruiter // Krallenhorde Howler" => s(
            &[
                "{2}{G}: Look at the top three cards of your library. You may reveal a creature card from among them and put it into your hand. Put the rest on the bottom of your library in any order.",
                "At the beginning of each upkeep, if no spells were cast last turn, transform this creature.",
                "Back: Creature spells you cast cost {1} less to cast.",
                "Back: At the beginning of each upkeep, if a player cast two or more spells last turn, transform this creature.",
            ],
            |d, _| {
                // "Any order" on the bottom: a random order (hidden cards; it plays the same).
                let creature = Pick::CreatureManaValueAtMost(u32::MAX);
                let look = Effect::LookAtTop { n: 3, pick: creature, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                activated(d, "{2}{G}", false, vec![], vec![look]);
                let each_upkeep = When::Upkeep { your_turn_only: false };
                conditional(d, each_upkeep, Condition::NoSpellsCastLastTurn, vec![], vec![Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Krallenhorde Howler");
                b.creature_spell_discount = 1;
                conditional(b, each_upkeep, Condition::PlayerCastTwoOrMoreSpellsLastTurn, vec![], vec![Effect::TransformSelf]);
            },
        ),
        "Grim Hireling" => s(
            &[
                "Whenever one or more creatures you control deal combat damage to a player, create two Treasure tokens.",
                "{B}, Sacrifice X Treasures: Target creature gets -X/-X until end of turn. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 2 }]);
                let n = activated(d, "{B}", false, vec![CREATURE], vec![Effect::PumpMinusXMinusX(0)]);
                d.activated[n].sacrifice_x_of_subtype = Some("Treasure");
                d.activated[n].sorcery = true;
            },
        ),
        "Henrika Domnathi // Henrika, Infernal Seer" => s(
            &[
                "At the beginning of combat on your turn, choose one that hasn't been chosen \u{2014}",
                "\u{2022} Each player sacrifices a creature of their choice.",
                "\u{2022} You draw a card and you lose 1 life.",
                "\u{2022} Transform Henrika.",
                "Back: {1}{B}{B}: Each creature you control with flying, deathtouch, and/or lifelink gets +1/+0 until end of turn.",
            ],
            |d, _| {
                let each_sacrifices = [Who::ActivePlayer, Who::NonActivePlayers].map(|who| Effect::SacrificeCreatures { who, n: 1 }); // APNAP (CR 101.4)
                let modes = vec![
                    Ability::new(vec![], each_sacrifices.to_vec()),
                    Ability::new(vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]),
                    Ability::new(vec![], vec![Effect::TransformSelf]),
                ];
                on_modal(d, When::BeginCombatYourTurn, None, modes);
                d.modes_once_ever = true;
                let b = d.back.as_mut().expect("Henrika, Infernal Seer");
                let any = Keywords::FLYING.with(Keywords::DEATHTOUCH).with(Keywords::LIFELINK);
                activated(b, "{1}{B}{B}", false, vec![], vec![Effect::PumpYoursWithAnyKeyword { keywords: any, power: 1, toughness: 0 }]);
            },
        ),
        "Liliana, Heretical Healer // Liliana, Defiant Necromancer" => s(
            &[
                "Whenever another nontoken creature you control dies, exile Liliana, Heretical Healer, then return her to the battlefield transformed under her owner's control. If you do, create a 2/2 black Zombie creature token.",
                "Back: +2: Each player discards a card.",
                "Back: \u{2212}X: Return target nonlegendary creature card with mana value X from your graveyard to the battlefield.",
                "Back: \u{2212}8: You get an emblem with \"Whenever a creature dies, return it to the battlefield under your control at the beginning of the next end step.\"",
            ],
            |d, t| {
                // Trigger 0 on both faces: the emblem's ability (it reads the card's current face).
                let it = Filter { triggering: true, ..graveyard_cards(true, Controller::Any) };
                let back = vec![Effect::ReturnSlotAtNextEndStepUnderYourControl(0)];
                on(d, When::Never, vec![it], back.clone());
                let flip = vec![
                    Effect::ExileSelfReturn { transformed: true },
                    Effect::StopUnlessSourceTransformed,
                    Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 },
                ];
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], flip);
                let b = d.back.as_mut().expect("Liliana, Defiant Necromancer");
                on(b, When::Never, vec![it], back);
                let each_discards = [Who::ActivePlayer, Who::NonActivePlayers].map(|who| Effect::Discard { who, n: 1 }); // APNAP (CR 101.4)
                loyalty(b, 2, Ability::new(vec![], each_discards.to_vec()));
                let x_card = Filter { nonlegendary: true, mana_value_is_x: true, ..graveyard_cards(true, Controller::You) };
                loyalty(b, bolt_core::card::LOYALTY_MINUS_X, Ability::new(vec![x_card], vec![Effect::Reanimate(0)]));
                let emblem = EmblemKind::Triggered { when: When::AnotherCreatureDiesIt, trigger: 0 };
                loyalty(b, -8, Ability::new(vec![], vec![Effect::Emblem(emblem)]));
            },
        ),
        "Caretaker's Talent" => s(
            &[
                "Whenever one or more tokens you control enter, draw a card. This ability triggers only once each turn.",
                "{W}: Level 2",
                "When this Class becomes level 2, create a token that's a copy of target token you control.",
                "{3}{W}: Level 3",
                "Creature tokens you control get +2/+2.",
            ],
            |d, _| {
                on(d, When::OneOrMoreTokensYouControlEnterOnceEachTurn, vec![], vec![draw(1)]);
                let n = activated(d, "{W}", false, vec![], vec![Effect::ClassLevelUp(2)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 2;
                let token = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    tokens_only: true,
                    ..Filter::ANY
                };
                on(d, When::ClassBecomesLevel(2), vec![token.controlled_by(Controller::You)], vec![Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false }]);
                let n = activated(d, "{3}{W}", false, vec![], vec![Effect::ClassLevelUp(3)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 3;
                static_on(d, Scope::YourCreatureTokens, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("the static");
                (st.power, st.toughness) = (2, 2);
                st.condition = Some(StaticCondition::ClassLevelAtLeast(3));
            },
        ),
        "Treasure Nabber" => s(
            &["Whenever an opponent taps an artifact for mana, gain control of that artifact until the end of your next turn."],
            |d, _| {
                let that = Filter {
                    triggering: true,
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    artifacts: true,
                    ..Filter::ANY
                };
                on(d, When::OpponentTapsArtifactForMana, vec![that], vec![Effect::GainControlUntilEndOfYourNextTurn(0)]);
            },
        ),
        "Change of Fortune" => s(&["Discard your hand, then draw a card for each card you've discarded this turn."], |d, _| {
            spell(d, vec![], vec![Effect::YouDiscardHand, Effect::DrawPerCardYouDiscardedThisTurn]);
        }),
        // ---- round 8: Bruna and Olivia (DonSpider) ----
        "Dragon Mage" => s(
            &["Whenever this creature deals combat damage to a player, each player discards their hand, then draws seven cards."],
            |d, _| on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::EachPlayerDiscardsHandThenDraws(7)]),
        ),
        "Necropolis Regent" => s(
            &["Whenever a creature you control deals combat damage to a player, put that many +1/+1 counters on it."],
            |d, _| {
                let it = Filter { triggering: true, ..YOUR_CREATURE };
                on(d, When::YourCreatureDealsCombatDamageToPlayerIt, vec![it], vec![Effect::CountersAmount(0)]);
            },
        ),
        "Celestial Mantle" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +3/+3.",
                "Whenever enchanted creature deals combat damage to a player, double its controller's life total.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 3, 3, Keywords::NONE);
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![Effect::DoubleLifeOfAttachedController]);
            },
        ),
        "Olivia's Attendants" => s(
            &["Whenever this creature deals damage, create that many Blood tokens.", "{2}{R}: This creature deals 1 damage to any target."],
            |d, t| {
                on(d, When::DealsDamageAmount, vec![], vec![Effect::CreateTokensAmount { def: t.blood }]);
                activated(d, "{2}{R}", false, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "Twilight Prophet" => s(
            &[
                "Ascend",
                "At the beginning of your upkeep, if you have the city's blessing, reveal the top card of your library and put it into your hand. Each opponent loses X life and you gain X life, where X is that card's mana value.",
            ],
            |d, _| {
                d.ascend = true;
                // 1v1: "each opponent" is the one opponent.
                let upkeep = When::Upkeep { your_turn_only: true };
                conditional(d, upkeep, Condition::YouHaveCitysBlessing, vec![], vec![Effect::RevealTopToHandDrainManaValue]);
            },
        ),
        "Archaeomancer's Map" => s(
            &[
                "When this artifact enters, search your library for up to two basic Plains cards, reveal them, put them into your hand, then shuffle.",
                "Whenever a land an opponent controls enters, if that player controls more lands than you, you may put a land card from your hand onto the battlefield.",
            ],
            |d, _| {
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: true };
                on(d, When::Enters, vec![], vec![Effect::Search { what: plains, to: SearchTo::Hand, n: 2, kicked_n: None }]);
                // 1v1: "that player" is the one opponent.
                conditional(d, When::LandOpponentControlsEnters, Condition::OpponentControlsMoreLands, vec![], vec![Effect::MayPutLandFromHand]);
            },
        ),
        "Invasion of Theros // Ephara, Ever-Sheltering" => s(
            &[
                "When this Siege enters, search your library for an Aura, God, or Demigod card, reveal it, put it into your hand, then shuffle.",
                "Back: Ephara has lifelink and indestructible as long as you control at least three other enchantments.",
                "Back: Whenever another enchantment you control enters, draw a card.",
            ],
            |d, _| {
                siege_battle(d, 4);
                let what = SearchFor::AnySubtype(&["Aura", "God", "Demigod"]);
                on(d, When::Enters, vec![], vec![search(what, SearchTo::Hand)]);
                let b = d.back.as_mut().expect("Ephara, Ever-Sheltering");
                static_on(b, Scope::This, false, Keywords::LIFELINK.with(Keywords::INDESTRUCTIBLE));
                // Three others and Ephara herself.
                b.statics.last_mut().expect("the static").condition = Some(StaticCondition::ControlEnchantmentsAtLeast(4));
                on(b, When::AnotherEnchantmentYouControlEnters, vec![], vec![draw(1)]);
            },
        ),
        "Emperor of Bones" => s(
            &[
                "At the beginning of combat on your turn, exile up to one target card from a graveyard.",
                "{1}{B}: Adapt 2.",
                "Whenever one or more +1/+1 counters are put on this creature, put a creature card exiled with this creature onto the battlefield under your control with a finality counter on it. It gains haste. Sacrifice it at the beginning of the next end step.",
            ],
            |d, _| {
                let card = graveyard_cards(false, Controller::Any);
                d.triggers.push(Trigger {
                    when: When::BeginCombatYourTurn,
                    ability: up_to(vec![card], vec![Effect::ExileCardWithSource(0)]),
                });
                activated(d, "{1}{B}", false, vec![], vec![Effect::AdaptSelf(2)]);
                on(d, When::PlusCountersPutOnThis, vec![], vec![Effect::ExiledWithSourceCreatureToBattlefieldFinality]);
            },
        ),
        "Lavinia, Azorius Renegade" => s(
            &[
                "Each opponent can't cast noncreature spells with mana value greater than the number of lands that player controls.",
                "Whenever an opponent casts a spell, if no mana was spent to cast it, counter that spell.",
            ],
            |d, _| {
                d.opponents_noncreature_mv_at_most_lands = true;
                on(d, When::OpponentCasts, vec![], vec![Effect::CounterTriggeringSpellIfNoManaSpent]);
            },
        ),
        // ---- Saskia and Kokusho (triggers) ----
        "Kediss, Emberclaw Familiar" => s(
            &[
                "Whenever a commander you control deals combat damage to an opponent, it deals that much damage to each other opponent.",
                "Partner",
            ],
            |d, _| {
                // Multiplayer only (game/mp_pa.rs): put on the stack when a commander of yours deals
                // combat damage to an opponent; 1v1 there's never "each other opponent".
                // "Partner" is deck building only (CR 702.124).
                let each_other = bolt_core::MpPaEffect::SlotDealsAmountToEachOtherOpponent(0);
                let it = Filter { triggering: true, ..YOUR_CREATURE };
                on(d, When::Never, vec![it], vec![Effect::LaneMpPa(each_other)]);
                d.mp_pa.commander_damage_each_other_opponent = Some(d.triggers.len() - 1);
            },
        ),
        "Saskia the Unyielding" => s(
            &[
                "As Saskia enters, choose a player.",
                "Whenever a creature you control deals combat damage to a player, it deals that much damage to the chosen player.",
            ],
            |d, _| {
                // 1v1: the chosen player is your opponent (mode 0) or you (mode 1), as
                // `Decision::ChooseEnterMode`; more players: `Decision::ChoosePlayer`, mode 0 being
                // the chosen opponent (game/mp_pa.rs).
                d.enter_modes = true;
                d.mp_pa.choose_player_as_enters = true;
                let it = Filter { triggering: true, ..YOUR_CREATURE };
                for (m, who) in [(0, Who::ChosenPlayer), (1, Who::You)] {
                    conditional(
                        d,
                        When::YourCreatureDealsCombatDamageToPlayerIt,
                        Condition::ChosenMode(m),
                        vec![it],
                        vec![Effect::SlotDealsDamageAmountToPlayer { slot: 0, who }],
                    );
                }
            },
        ),
        "Grave Titan" => s(&["Whenever this creature enters or attacks, create two 2/2 black Zombie creature tokens."], |d, t| {
            for when in [When::Enters, When::Attacks] {
                on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 2 }]);
            }
        }),
        "Junji, the Midnight Sky" => s(
            &[
                "When Junji dies, choose one —",
                "• Each opponent discards two cards and loses 2 life.",
                "• Put target non-Dragon creature card from a graveyard onto the battlefield under your control. You lose 2 life.",
            ],
            |d, _| {
                let card = Filter { not_subtype: Some("Dragon"), ..graveyard_cards(true, Controller::Any) };
                let discard = vec![Effect::Discard { who: Who::EachOpponent, n: 2 }, Effect::LoseLife { who: Who::EachOpponent, n: 2 }];
                let reanimate = vec![Effect::Reanimate(0), Effect::LoseLife { who: Who::You, n: 2 }];
                on_modal(d, When::Dies, None, vec![Ability::new(vec![], discard), Ability::new(vec![card], reanimate)]);
            },
        ),
        "Erebos, Bleak-Hearted" => s(
            &[
                "As long as your devotion to black is less than five, Erebos isn't a creature.",
                "Whenever another creature you control dies, you may pay 2 life. If you do, draw a card.",
                "{1}{B}, Sacrifice another creature: Target creature gets -2/-1 until end of turn.",
            ],
            |d, _| {
                d.creature_unless_devotion = Some(([false, false, true, false, false], 5));
                on(d, When::AnotherCreatureYouControlDies, vec![], vec![Effect::MayPayLife(2), draw(1)]);
                let n = activated(d, "{1}{B}", false, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -1 }]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Phyrexian Obliterator" => s(
            &["Whenever a source deals damage to this creature, that source's controller sacrifices that many permanents of their choice."],
            |d, _| on(d, When::DealtDamage, vec![], vec![Effect::ExtrasControllerSacrificesAmount]),
        ),
        "Veinwitch Coven" => s(
            &["Whenever you gain life, you may pay {B}. If you do, return target creature card from your graveyard to your hand."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{B}").expect("a mana cost"));
                on(d, When::YouGainLife, vec![graveyard_cards(true, Controller::You)], vec![pay, Effect::Bounce(0)]);
            },
        ),
        // ---- Chulane, Kynaios and Tiro, Muldrotha (triggers) ----
        "Chulane, Teller of Tales" => s(
            &[
                "Whenever you cast a creature spell, draw a card, then you may put a land card from your hand onto the battlefield.",
                "{3}, {T}: Return target creature you control to its owner's hand.",
            ],
            |d, _| {
                on(d, When::YouCastCreature, vec![], vec![draw(1), Effect::MayPutLandFromHand]);
                activated(d, "{3}", true, vec![YOUR_CREATURE], vec![Effect::Bounce(0)]);
            },
        ),
        "Ephara, God of the Polis" => s(
            &[
                "As long as your devotion to white and blue is less than seven, Ephara isn't a creature.",
                "At the beginning of each upkeep, if you had another creature enter the battlefield under your control last turn, draw a card.",
            ],
            |d, _| {
                d.creature_unless_devotion = Some(([true, true, false, false, false], 7));
                let last_turn = Condition::CreatureEnteredUnderYourControlLastTurn;
                conditional(d, When::Upkeep { your_turn_only: false }, last_turn, vec![], vec![draw(1)]);
            },
        ),
        "Kynaios and Tiro of Meletis" => s(
            &["At the beginning of your end step, draw a card. Each player may put a land card from their hand onto the battlefield, then each opponent who didn't draws a card."],
            |d, _| {
                let effects = vec![draw(1), Effect::MayPutLandFromHand, Effect::OpponentMayPutLandElseDraws];
                on(d, When::EndStep { your_turn_only: true }, vec![], effects);
            },
        ),
        "Pattern of Rebirth" => s(
            &[
                "Enchant creature",
                "When enchanted creature dies, that creature's controller may search their library for a creature card, put that card onto the battlefield, then shuffle.",
            ],
            |d, _| {
                // "That creature's controller" (as it died) decides; `No` to the search is the "may".
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                let what = SearchFor::CreatureMvAtLeast(0);
                let to = SearchTo::Battlefield { tapped: false };
                let controller = Filter { triggering: true, ..Filter::ANY };
                on(d, When::EnchantedCreatureDies, vec![controller], vec![Effect::SlotPlayerSearches { slot: 0, what, to }]);
            },
        ),
        "Vinebred Brawler" => s(
            &[
                "This creature must be blocked if able.",
                "Whenever this creature attacks, another target Elf you control gets +2/+1 until end of turn.",
            ],
            |d, _| {
                // "Must be blocked if able" matters only while it's attacking: set as it attacks.
                on(d, When::Attacks, vec![], vec![Effect::MustBeBlockedThisTurnSelf]);
                let elf = Filter { subtype: Some("Elf"), other: true, ..YOUR_CREATURE };
                on(d, When::Attacks, vec![elf], vec![Effect::Pump { slot: 0, power: 2, toughness: 1 }]);
            },
        ),
        "Virulent Emissary" => s(&["Whenever another creature you control enters, you gain 1 life."], |d, _| {
            on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }])
        }),
        "Sword of Hearth and Home" => s(
            &[
                "Equipped creature gets +2/+2 and has protection from green and from white.",
                "Whenever equipped creature deals combat damage to a player, exile up to one target creature you own, then search your library for a basic land card. Put both cards onto the battlefield under your control, then shuffle.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [true, false, false, false, true];
                // "Target creature you own", whoever controls it; it returns under your control.
                let land = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: false });
                let yours = Filter { owned_by_you: true, ..CREATURE };
                d.triggers.push(Trigger {
                    when: When::EquippedDealsCombatDamageToPlayer,
                    ability: up_to(vec![yours], vec![Effect::BlinkSlot(0), land]),
                });
                equip(d, "{2}");
            },
        ),
        "Karmic Justice" => s(
            &["Whenever a spell or ability an opponent controls destroys a noncreature permanent you control, you may destroy target permanent that opponent controls."],
            |d, _| {
                // "That opponent": more than two players, the trigger is about the destroying
                // spell's or ability's controller (lane PD's `mp_that_player`).
                let theirs = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, controller: Controller::Opponent, mp_that_player: true, ..Filter::ANY };
                may(d, When::OpponentDestroysYourNoncreature, vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        "Mind's Dilation" => s(
            &["Whenever an opponent casts their first spell each turn, that player exiles the top card of their library. If it's a nonland card, you may cast it without paying its mana cost."],
            |d, _| on(d, When::OpponentCastsFirstSpell, vec![], vec![Effect::ExileTriggeringPlayersTopCastFree]),
        ),
        // ---- Bruna and Olivia (triggers, left over) ----
        "Azra Oddsmaker" => s(
            &["At the beginning of combat on your turn, you may discard a card. If you do, choose a creature. Whenever that creature deals combat damage to a player this turn, you draw two cards."],
            |d, _| {
                // "Choose a creature" isn't a target: any creature, either side; you draw.
                let choose = Effect::ChooseCreatureCombatDamageTrigger { trigger: 1 };
                on(d, When::BeginCombatYourTurn, vec![], vec![Effect::MayDiscardThen, choose]);
                on(d, When::Never, vec![], vec![draw(2)]);
            },
        ),
        "Deep Gnome Terramancer" => s(
            &["Mold Earth — Whenever one or more lands enter under an opponent's control without being played, you may search your library for a Plains card, put it onto the battlefield tapped, then shuffle. Do this only once each turn."],
            |d, _| {
                // Each land fires (a batch asks again), but only the first search each turn happens.
                let plains = search(SearchFor::Subtype("Plains"), SearchTo::Battlefield { tapped: true });
                may(d, When::LandEntersUnderOpponentNotPlayed, vec![], vec![Effect::OnlyOnceEachTurn, plains]);
            },
        ),
        // ---- New pool (triggers) ----
        "Avacyn, Angel of Horror" => s(
            &["Whenever Avacyn or another nontoken creature you control dies, return that card to the battlefield under your control at the beginning of the next end step."],
            |d, _| {
                on(d, When::Dies, vec![], vec![Effect::ReturnSelfAtNextEndStepUnderYourControl]);
                let that = Filter { triggering: true, ..graveyard_cards(true, Controller::You) };
                let back = vec![Effect::ReturnSlotAtNextEndStepUnderYourControl(0)];
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![that], back);
            },
        ),
        "Containment Construct" => s(
            &["Whenever you discard a card, you may exile that card from your graveyard. If you do, you may play that card this turn."],
            |d, _| {
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::YouDiscard, vec![that], vec![Effect::ExileGraveyardCardPlayableThisTurn(0)]);
            },
        ),
        "Moria Marauder" => s(
            &["Whenever a Goblin or Orc you control deals combat damage to a player, exile the top card of your library. You may play that card this turn."],
            |d, _| {
                let when = When::YourCreatureOfSubtypesDealsCombatDamageToPlayer(&["Goblin", "Orc"]);
                on(d, when, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
            },
        ),
        "Twilight Diviner" => s(
            &[
                "When this creature enters, surveil 2.",
                "Whenever one or more other creatures you control enter, if they entered or were cast from a graveyard, create a token that's a copy of one of them. This ability triggers only once each turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
                let when = When::OtherCreaturesYouControlEnterFromGraveyardOnceEachTurn;
                on(d, when, vec![], vec![Effect::TokenCopyOfOneFromGraveyardBatch]);
            },
        ),
        "Rise of the Dread Marn" => s(
            &["Create X 2/2 black Zombie Berserker creature tokens, where X is the number of nontoken creatures that died this turn.", "Foretell {B}"],
            |d, t| {
                spell(d, vec![], vec![Effect::CreateTokenPerNontokenCreatureDiedThisTurn { def: t.zombie_berserker }]);
                foretell(d, "{B}");
            },
        ),
        // ---- Core: triggers, batch 1 (trigger conditions and amounts) ----
        "Lifeblood Hydra" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "When this creature dies, you gain life and draw cards equal to its power.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                on(d, When::Dies, vec![], vec![Effect::GainLifeAndDrawSourcePower]);
            },
        ),
        "Mana Vault" => s(
            &[
                "This artifact doesn't untap during your untap step.",
                "At the beginning of your upkeep, you may pay {4}. If you do, untap this artifact.",
                "At the beginning of your draw step, if this artifact is tapped, it deals 1 damage to you.",
                "{T}: Add {C}{C}{C}.",
            ],
            |d, _| {
                d.doesnt_untap = true;
                let four = ManaCost::parse("{4}").expect("a mana cost");
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::MayPay(four), Effect::UntapSelf]);
                let yours_and_tapped = Condition::Both(Box::new(Condition::YourTurn), Box::new(Condition::SourceTapped));
                conditional(d, When::EachDrawStep, yours_and_tapped, vec![], vec![damage(1, Recipient::You)]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_amount = 3;
            },
        ),
        "Howling Mine" => s(
            &["At the beginning of each player's draw step, if this artifact is untapped, that player draws an additional card."],
            |d, _| conditional(d, When::EachDrawStep, Condition::SourceUntapped, vec![], vec![Effect::ActivePlayerDraws(1)]),
        ),
        "Loyal Drake" => s(
            &["Lieutenant — At the beginning of combat on your turn, if you control your commander, draw a card."],
            |d, _| conditional(d, When::BeginCombatYourTurn, Condition::ControlCommander, vec![], vec![draw(1)]),
        ),
        "Aetherflux Reservoir" => s(
            &[
                "Whenever you cast a spell, you gain 1 life for each spell you've cast this turn.",
                "Pay 50 life: This artifact deals 50 damage to any target.",
            ],
            |d, _| {
                on(d, When::YouCast, vec![], vec![Effect::GainLifePerSpellCastThisTurn]);
                let n = activated(d, "", false, vec![Filter::ANY], vec![damage(50, Recipient::Target(0))]);
                d.activated[n].life = 50;
            },
        ),
        "Hydroid Krasis" => s(
            &[
                "When you cast this spell, you gain half X life and draw half X cards. Round down each time.",
                "This creature enters with X +1/+1 counters on it.",
            ],
            |d, _| {
                on(d, When::CastThisSpell, vec![], vec![Effect::GainAndDrawHalfX]);
                d.enters_with_x_counters = true;
            },
        ),
        "Malakir Rebirth // Malakir Mire" => s(
            &[
                "Choose target creature. You lose 2 life. Until end of turn, that creature gains \"When this creature dies, return it to the battlefield tapped under its owner's control.\"",
                "Back: This land enters tapped.",
                "Back: {T}: Add {B}.",
            ],
            |d, _| {
                // The granted trigger is Fake Your Own Death's (GrantDiesTrigger). Its back face,
                // Malakir Mire, is played as a land instead (a modal double-faced card).
                d.modal_back = true;
                let mire = d.back.as_mut().expect("Malakir Mire");
                mire.enters_tapped = true;
                mire.mana = Some(ManaSource::of(&[Color::Black]));
                spell(
                    d,
                    vec![CREATURE],
                    vec![Effect::LoseLife { who: Who::You, n: 2 }, Effect::GrantDiesTrigger { slot: 0, trigger: 0 }],
                );
                on(d, When::Never, vec![graveyard_cards(true, Controller::Any)], vec![Effect::ReturnTapped(0)]);
            },
        ),
        "Burgeoning" => s(
            &["Whenever an opponent plays a land, you may put a land card from your hand onto the battlefield."],
            |d, _| {
                // A land is played only on its player's own turn: "an opponent plays" is
                // PlayerPlaysLand on a turn that isn't yours.
                conditional(d, When::PlayerPlaysLand, Condition::NotYourTurn, vec![], vec![Effect::MayLandFromHand]);
            },
        ),
        // ---- Core: triggers, batch 2 (life lost and cards drawn by an amount) ----
        "Reanimate" => s(
            &["Put target creature card from a graveyard onto the battlefield under your control. You lose life equal to that card's mana value."],
            |d, _| {
                // The life loss is counted first, while the card is still the target in its graveyard.
                let card = graveyard_cards(true, Controller::Any);
                spell(d, vec![card], vec![Effect::LoseLifeSlotManaValue(0), Effect::Reanimate(0)]);
            },
        ),
        "Feed the Swarm" => s(
            &["Destroy target creature or enchantment an opponent controls. You lose life equal to that permanent's mana value."],
            |d, _| {
                let f = Filter { players: false, planeswalkers: false, enchantments: true, controller: Controller::Opponent, ..Filter::ANY };
                spell(d, vec![f], vec![Effect::LoseLifeSlotManaValue(0), Effect::Destroy(0)]);
            },
        ),
        "Darkstar Augur" => s(
            &[
                "Offspring {B}",
                "At the beginning of your upkeep, reveal the top card of your library and put that card into your hand. You lose life equal to its mana value.",
            ],
            |d, _| {
                d.offspring = ManaCost::parse("{B}");
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::RevealTopToHandLoseManaValue]);
            },
        ),
        "Castle Locthwain" => s(
            &[
                "This land enters tapped unless you control a Swamp.",
                "{T}: Add {B}.",
                "{1}{B}{B}, {T}: Draw a card, then you lose life equal to the number of cards in your hand.",
            ],
            |d, _| {
                d.enters_tapped_unless = Some(["Swamp", "Swamp"]);
                d.mana = Some(ManaSource::of(&[Color::Black]));
                activated(d, "{1}{B}{B}", true, vec![], vec![draw(1), Effect::LoseLifePerCardInHand]);
            },
        ),
        "Eldritch Pact" => s(
            &["Target player draws X cards and loses X life, where X is the number of cards in their graveyard."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![Effect::DrawAndLosePerGraveyardCard(Who::TargetPlayer(0))]),
        ),
        "Dark Deal" => s(
            &["Each player discards all the cards in their hand, then draws that many cards minus one."],
            |d, _| spell(d, vec![], vec![Effect::DiscardHandsDrawThatManyMinusOne]),
        ),
        "Graveborn Muse" => s(
            &["At the beginning of your upkeep, you draw X cards and lose X life, where X is the number of Zombies you control."],
            |d, _| on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::DrawAndLosePerSubtypeYouControl("Zombie")]),
        ),
        "Disciple of Bolas" => s(
            &["When this creature enters, sacrifice another creature. You gain X life and draw X cards, where X is that creature's power."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::SacrificeAnotherGainAndDrawPower]),
        ),
        "Darigaaz's Caldera" => s(
            &[
                "When this land enters, sacrifice it unless you return a non-Lair land you control to its owner's hand.",
                "{T}: Add {B}, {R}, or {G}.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ReturnNonSubtypeLandOrSacrificeSelf("Lair")]);
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Red, Color::Green]));
            },
        ),
        "Breena, the Demagogue" => s(
            &["Whenever a player attacks one of your opponents, if that opponent has more life than another of your opponents, that attacking player draws a card and you put two +1/+1 counters on a creature you control."],
            |d, _| {
                // Multiplayer only (game/mp_pa.rs): put on the stack once for each of your
                // opponents attacked; 1v1 there's never "another of your opponents".
                on(d, When::Never, vec![], vec![Effect::LaneMpPa(bolt_core::MpPaEffect::BreenaDrawAndCounters)]);
                d.mp_pa.player_attacks_your_opponent = Some(d.triggers.len() - 1);
            },
        ),
        // ---- Core: triggers, batch 3 (dies, discard, life and cast emits) ----
        "Sanguine Bond" => s(&["Whenever you gain life, target opponent loses that much life."], |d, _| {
            on(d, When::YouGainLife, vec![opponent_player()], vec![Effect::LoseLifeAmount(Who::TargetPlayer(0))])
        }),
        "Vito, Thorn of the Dusk Rose" => s(
            &[
                "Whenever you gain life, target opponent loses that much life.",
                "{3}{B}{B}: Creatures you control gain lifelink until end of turn.",
            ],
            |d, _| {
                on(d, When::YouGainLife, vec![opponent_player()], vec![Effect::LoseLifeAmount(Who::TargetPlayer(0))]);
                activated(d, "{3}{B}{B}", false, vec![], vec![Effect::GrantAll { who: Who::You, keywords: Keywords::LIFELINK }]);
            },
        ),
        "Defiant Bloodlord" => s(&["Whenever you gain life, target opponent loses that much life."], |d, _| {
            on(d, When::YouGainLife, vec![opponent_player()], vec![Effect::LoseLifeAmount(Who::TargetPlayer(0))])
        }),
        "Pitiless Plunderer" => s(&["Whenever another creature you control dies, create a Treasure token."], |d, t| {
            on(d, When::AnotherCreatureYouControlDies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }])
        }),
        "Elas il-Kor, Sadistic Pilgrim" => s(
            &[
                "Whenever another creature you control enters, you gain 1 life.",
                "Whenever another creature you control dies, each opponent loses 1 life.",
            ],
            |d, _| {
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                on(d, When::AnotherCreatureYouControlDies, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }]);
            },
        ),
        "Undead Augur" => s(
            &["Whenever this creature or another Zombie you control dies, you draw a card and lose 1 life."],
            |d, _| {
                let effects = vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }];
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Zombie"), vec![], effects);
            },
        ),
        "Disciple of the Vault" => s(
            &["Whenever an artifact is put into a graveyard from the battlefield, you may have target opponent lose 1 life."],
            |d, _| {
                let lose = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }];
                may(d, When::ArtifactToGraveyardFromBattlefield, vec![opponent_player()], lose);
            },
        ),
        "Viridian Revel" => s(
            &["Whenever an artifact is put into an opponent's graveyard from the battlefield, you may draw a card."],
            |d, _| may(d, When::ArtifactToOpponentsGraveyardFromBattlefield, vec![], vec![draw(1)]),
        ),
        "Feast of Sanity" => s(
            &["Whenever you discard a card, this enchantment deals 1 damage to any target and you gain 1 life."],
            |d, _| {
                let effects = vec![damage(1, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::YouDiscard, vec![Filter::ANY], effects);
            },
        ),
        "Shadowstorm Vizier" => s(
            &["Whenever you cycle or discard a card, this creature gets +1/+1 until end of turn."],
            |d, _| {
                // Cycling discards the card (CR 702.29a): "cycle or discard" is one discard trigger.
                on(d, When::YouDiscard, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        "Drake Haven" => s(
            &["Whenever you cycle or discard a card, you may pay {1}. If you do, create a 2/2 blue Drake creature token with flying."],
            |d, t| {
                // Cycling discards the card: one discard trigger. The engine's 2/2 flying Drake token
                // (token colors aren't modeled).
                let one = ManaCost::parse("{1}").expect("a mana cost");
                let effects = vec![Effect::MayPay(one), Effect::CreateToken { who: Who::You, def: t.drake, n: 1 }];
                on(d, When::YouDiscard, vec![], effects);
            },
        ),
        "Enchantress's Presence" => s(&["Whenever you cast an enchantment spell, draw a card."], |d, _| {
            on(d, When::YouCastEnchantment, vec![], vec![draw(1)])
        }),
        "Argothian Enchantress" => s(&["Whenever you cast an enchantment spell, draw a card."], |d, _| {
            on(d, When::YouCastEnchantment, vec![], vec![draw(1)])
        }),
        "Satyr Enchanter" => s(&["Whenever you cast an enchantment spell, draw a card."], |d, _| {
            on(d, When::YouCastEnchantment, vec![], vec![draw(1)])
        }),
        "Mesa Enchantress" => s(&["Whenever you cast an enchantment spell, you may draw a card."], |d, _| {
            may(d, When::YouCastEnchantment, vec![], vec![draw(1)])
        }),
        "Verduran Enchantress" => s(&["Whenever you cast an enchantment spell, you may draw a card."], |d, _| {
            may(d, When::YouCastEnchantment, vec![], vec![draw(1)])
        }),
        "Sythis, Harvest's Hand" => s(&["Whenever you cast an enchantment spell, you gain 1 life and draw a card."], |d, _| {
            on(d, When::YouCastEnchantment, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }, draw(1)])
        }),
        "Mirran Spy" => s(&["Whenever you cast an artifact spell, you may untap target creature."], |d, _| {
            may(d, When::YouCastArtifact, vec![CREATURE], vec![Effect::UntapTarget(0)])
        }),
        "Revel in Riches" => s(
            &[
                "Whenever a creature an opponent controls dies, create a Treasure token.",
                "At the beginning of your upkeep, if you control ten or more Treasures, you win the game.",
            ],
            |d, t| {
                on(d, When::OpponentCreatureDies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                let ten = Condition::ControlSubtypeAtLeast("Treasure", 10);
                conditional(d, When::Upkeep { your_turn_only: true }, ten, vec![], vec![Effect::WinTheGame]);
            },
        ),
        "Yahenni, Undying Partisan" => s(
            &[
                "Whenever a creature an opponent controls dies, put a +1/+1 counter on Yahenni.",
                "Sacrifice another creature: Yahenni gains indestructible until end of turn.",
            ],
            |d, _| {
                on(d, When::OpponentCreatureDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Herd Baloth" => s(
            &["Whenever one or more +1/+1 counters are put on this creature, you may create a 4/4 green Beast creature token."],
            |d, t| may(d, When::PlusCountersPutOnThis, vec![], vec![Effect::CreateToken { who: Who::You, def: t.beast_4, n: 1 }]),
        ),
        "Scurry Oak" => s(
            &[
                "Evolve",
                "Whenever one or more +1/+1 counters are put on this creature, you may create a 1/1 green Squirrel creature token.",
            ],
            |d, t| {
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![Effect::Evolve(0)]);
                may(d, When::PlusCountersPutOnThis, vec![], vec![Effect::CreateToken { who: Who::You, def: t.squirrel, n: 1 }]);
            },
        ),
        "Vilis, Broker of Blood" => s(
            &[
                "{B}, Pay 2 life: Target creature gets -1/-1 until end of turn.",
                "Whenever you lose life, draw that many cards.",
            ],
            |d, _| {
                let n = activated(d, "{B}", false, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -1, toughness: -1 }]);
                d.activated[n].life = 2;
                on(d, When::YouLoseLife, vec![], vec![Effect::DrawAmount]);
            },
        ),
        // ---- Core: triggers, batch 4 (suppressed and doubled triggers) ----
        "Hushbringer" => s(&["Creatures entering or dying don't cause abilities to trigger."], |d, _| {
            d.suppresses_triggers = Some(Suppression::CreaturesEnteringOrDying);
        }),
        "Doorkeeper Thrull" => s(&["Artifacts and creatures entering don't cause abilities to trigger."], |d, _| {
            d.suppresses_triggers = Some(Suppression::ArtifactsOrCreaturesEntering);
        }),
        "Elesh Norn, Mother of Machines" => s(
            &[
                "If a permanent entering causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time.",
                "Permanents entering don't cause abilities of permanents your opponents control to trigger.",
            ],
            |d, _| {
                d.entering_triggers_again = Some(EntryDoubler::Permanent);
                d.suppresses_triggers = Some(Suppression::PermanentsEnteringForOpponents);
            },
        ),
        "Harmonic Prodigy" => s(
            &[
                "Prowess",
                "If a triggered ability of a Shaman or another Wizard you control triggers, that ability triggers an additional time.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                d.doubles_triggers_of = Some(TriggerDoubler::ShamanOrOtherWizard);
            },
        ),
        // ---- Core: triggers, batch 5 (sacrifice, enter and life-lost emits) ----
        "Mazirek, Kraul Death Priest" => s(
            &["Whenever a player sacrifices another permanent, put a +1/+1 counter on each creature you control."],
            |d, _| on(d, When::PlayerSacrificesAnother, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]),
        ),
        "Mirkwood Bats" => s(&["Whenever you create or sacrifice a token, each opponent loses 1 life."], |d, _| {
            // A token entering the battlefield is a token being created.
            for when in [When::TokenYouControlEnters, When::YouSacrificeToken] {
                on(d, when, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }]);
            }
        }),
        "Al Bhed Salvagers" => s(
            &["Whenever this creature or another creature or artifact you control dies, target opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::ThisOrAnotherCreatureOrArtifactYouControlDies, vec![opponent_player()], drain);
            },
        ),
        "Altar of the Brood" => s(&["Whenever another permanent you control enters, each opponent mills a card."], |d, _| {
            on(d, When::AnotherPermanentYouControlEnters, vec![], vec![Effect::Mill { who: Who::EachOpponent, n: 1 }])
        }),
        "Ivy Lane Denizen" => s(
            &["Whenever another green creature you control enters, put a +1/+1 counter on target creature."],
            |d, _| on(d, When::AnotherCreatureYouControlEntersWithColor(4), vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
        ),
        "Wound Reflection" => s(
            &["At the beginning of each end step, each opponent loses life equal to the life they lost this turn."],
            |d, _| {
                // 1v1: "each opponent" is the one opponent.
                on(d, When::EndStep { your_turn_only: false }, vec![], vec![Effect::LoseLifeLostThisTurn(Who::EachOpponent)]);
            },
        ),
        // ---- Core: triggers, batch 6 (cast, copy, damage, graveyard and batched emits) ----
        "Witherbloom Apprentice" => s(
            &["Magecraft — Whenever you cast or copy an instant or sorcery spell, each opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::YouCastOrCopyInstantOrSorcery, vec![], drain);
            },
        ),
        "Glimpse of Nature" => s(&["Whenever you cast a creature spell this turn, draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::DelayedThisTurn { when: When::YouCastCreature, trigger: 0 }]);
            // Trigger 0 goes on the stack only from the delayed entry (a sorcery never fires it).
            on(d, When::YouCastCreature, vec![], vec![draw(1)]);
        }),
        "Zenith Chronicler" => s(
            &["Whenever a player casts their first multicolored spell each turn, each other player draws a card."],
            |d, _| {
                // 1v1: "each other player" is the caster's opponent.
                on(d, When::YouCastFirstMulticolored, vec![], vec![Effect::Draw { who: Who::EachOpponent, n: 1 }]);
                on(d, When::OpponentCastsFirstMulticolored, vec![], vec![draw(1)]);
            },
        ),
        "No Mercy" => s(&["Whenever a creature deals damage to you, destroy it."], |d, _| {
            let it = Filter { triggering: true, ..CREATURE };
            on(d, When::CreatureDealsDamageToYou, vec![it], vec![Effect::Destroy(0)]);
        }),
        "Francisco, Fowl Marauder" => s(
            &[
                "Francisco can't block.",
                "Whenever one or more Pirates you control deal damage to a player, Francisco explores.",
                "Partner",
            ],
            |d, _| {
                d.cant_block = true;
                let this = Filter { triggering: true, ..CREATURE };
                on(d, When::YourSubtypeDealDamageToPlayer("Pirate"), vec![this], vec![Effect::Explore(0)]);
            },
        ),
        "Syr Konrad, the Grim" => s(
            &[
                "Whenever another creature dies, or a creature card is put into a graveyard from anywhere other than the battlefield, or a creature card leaves your graveyard, Syr Konrad deals 1 damage to each opponent.",
                "{1}{B}: Each player mills a card.",
            ],
            |d, _| {
                for when in [
                    When::AnotherCreatureDies,
                    When::CreatureCardToGraveyardNotFromBattlefield,
                    When::CreatureCardLeavesYourGraveyard,
                ] {
                    on(d, when, vec![], vec![damage(1, Recipient::EachOpponent)]);
                }
                let mill = vec![Effect::Mill { who: Who::You, n: 1 }, Effect::Mill { who: Who::EachOpponent, n: 1 }];
                activated(d, "{1}{B}", false, vec![], mill);
            },
        ),
        "Species Specialist" => s(
            &["As this creature enters, choose a creature type.", "Whenever a creature of the chosen type dies, you may draw a card."],
            |d, _| {
                d.choose_creature_type = true;
                may(d, When::CreatureOfChosenTypeDies, vec![], vec![draw(1)]);
            },
        ),
        "Bloodchief Ascension" => s(
            &[
                "At the beginning of each end step, if an opponent lost 2 or more life this turn, you may put a quest counter on this enchantment.",
                "Whenever a card is put into an opponent's graveyard from anywhere, if this enchantment has three or more quest counters on it, you may have that player lose 2 life. If you do, you gain 2 life.",
            ],
            |d, _| {
                let mut quest = Ability::new(vec![], vec![Effect::QuestCounterSelf]).optional();
                quest.condition = Some(Condition::OpponentLostLifeAtLeast(2));
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: false }, ability: quest });
                // "That player": the opponent whose graveyard it went to.
                let drain = vec![Effect::LoseLife { who: Who::ThatPlayer, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }];
                let mut drain = Ability::new(vec![], drain).optional();
                drain.condition = Some(Condition::SourceQuestCountersAtLeast(3));
                d.triggers.push(Trigger { when: When::CardToOpponentsGraveyard, ability: drain });
            },
        ),
        "Cryptcaller Chariot" => s(
            &["Whenever you discard one or more cards, create that many tapped 2/2 black Zombie creature tokens.", "Crew 2"],
            |d, t| {
                on(d, When::YouDiscardOneOrMore, vec![], vec![Effect::CreateTokensAmountTapped { def: t.zombie }]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        // ---- Core: triggers, batch 7 ----
        "Ghostly Pilferer" => s(
            &[
                "Whenever this creature becomes untapped, you may pay {2}. If you do, draw a card.",
                "Whenever an opponent casts a spell from anywhere other than their hand, draw a card.",
                "Discard a card: This creature can't be blocked this turn.",
            ],
            |d, _| {
                let two = ManaCost::parse("{2}").expect("a mana cost");
                on(d, When::BecomesUntapped, vec![], vec![Effect::MayPay(two), draw(1)]);
                on(d, When::OpponentCastsNotFromHand, vec![], vec![draw(1)]);
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }]);
                d.activated[n].discard_cost = true;
            },
        ),
        // ---- Core: triggers, batch 9 ----
        "Archmage Emeritus" => s(&["Magecraft — Whenever you cast or copy an instant or sorcery spell, draw a card."], |d, _| {
            on(d, When::YouCastOrCopyInstantOrSorcery, vec![], vec![draw(1)])
        }),
        "Lobber Crew" => s(
            &["{T}: This creature deals 1 damage to each opponent.", "Whenever you cast a multicolored spell, untap this creature."],
            |d, _| {
                activated(d, "", true, vec![], vec![damage(1, Recipient::EachOpponent)]);
                on(d, When::YouCastMulticolored, vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Chandra's Spitfire" => s(
            &["Whenever an opponent is dealt noncombat damage, this creature gets +3/+0 until end of turn."],
            |d, _| on(d, When::OpponentDealtNoncombatDamage, vec![], vec![Effect::PumpSelf { power: 3, toughness: 0 }]),
        ),
        "Curiosity" => s(
            &["Enchant creature", "Whenever enchanted creature deals damage to an opponent, you may draw a card."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                may(d, When::EnchantedDealsDamageToOpponent, vec![], vec![draw(1)]);
            },
        ),
        "Ophidian Eye" => s(
            &["Enchant creature", "Whenever enchanted creature deals damage to an opponent, you may draw a card."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                may(d, When::EnchantedDealsDamageToOpponent, vec![], vec![draw(1)]);
            },
        ),
        // ---- Core: triggers, batch 10 (life and board conditions, enters tapped, nontoken sacrifice) ----
        "Witch of the Moors" => s(
            &["At the beginning of your end step, if you gained life this turn, each opponent sacrifices a creature of their choice and you return up to one target creature card from your graveyard to your hand."],
            |d, _| {
                let mut ability = up_to(
                    vec![graveyard_cards(true, Controller::You)],
                    vec![Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 }, Effect::Bounce(0)],
                );
                ability.condition = Some(Condition::YouGainedLifeThisTurn);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
            },
        ),
        "Felidar Sovereign" => s(&["At the beginning of your upkeep, if you have 40 or more life, you win the game."], |d, _| {
            conditional(d, When::Upkeep { your_turn_only: true }, Condition::LifeAtLeast(40), vec![], vec![Effect::WinTheGame])
        }),
        "Test of Endurance" => s(&["At the beginning of your upkeep, if you have 50 or more life, you win the game."], |d, _| {
            conditional(d, When::Upkeep { your_turn_only: true }, Condition::LifeAtLeast(50), vec![], vec![Effect::WinTheGame])
        }),
        "Pyrohemia" => s(
            &[
                "At the beginning of the end step, if no creatures are on the battlefield, sacrifice this enchantment.",
                "{R}: This enchantment deals 1 damage to each creature and each player.",
            ],
            |d, _| {
                let end = When::EndStep { your_turn_only: false };
                conditional(d, end, Condition::NoCreaturesOnBattlefield, vec![], vec![Effect::SacrificeSource]);
                let each = vec![damage(1, Recipient::EachCreature { without_flying: false }), damage(1, Recipient::EachPlayer)];
                activated(d, "{R}", false, vec![], each);
            },
        ),
        "Vizkopa Guildmage" => s(
            &[
                "{1}{W}{B}: Target creature gains lifelink until end of turn.",
                "{1}{W}{B}: Whenever you gain life this turn, each opponent loses that much life.",
            ],
            |d, _| {
                // Trigger 0: the delayed "whenever you gain life this turn" (the amount is the life gained).
                on(d, When::Never, vec![], vec![Effect::LoseLifeAmount(Who::EachOpponent)]);
                activated(d, "{1}{W}{B}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::LIFELINK }]);
                let delayed = Effect::DelayedThisTurn { when: When::YouGainLife, trigger: 0 };
                activated(d, "{1}{W}{B}", false, vec![], vec![delayed]);
            },
        ),
        "Amulet of Vigor" => s(&["Whenever a permanent you control enters tapped, untap it."], |d, _| {
            let it = Filter {
                triggering: true,
                any_permanent: true,
                players: false,
                creatures: false,
                planeswalkers: false,
                controller: Controller::You,
                ..Filter::ANY
            };
            on(d, When::PermanentYouControlEntersTapped, vec![it], vec![Effect::UntapTarget(0)]);
        }),
        "Skittering Precursor" => s(
            &[
                "Devoid",
                "Whenever you sacrifice a nontoken permanent, create a 0/1 colorless Eldrazi Spawn creature token with \"Sacrifice this token: Add {C}.\"",
            ],
            |d, t| {
                // Devoid: the card's colors are already none (CR 702.114a).
                d.colors = [false; 5];
                let spawn = Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 };
                on(d, When::YouSacrificeNontoken, vec![], vec![spawn]);
            },
        ),
        "It That Betrays" => s(
            &["Annihilator 2", "Whenever an opponent sacrifices a nontoken permanent, put that card onto the battlefield under your control."],
            |d, _| {
                // Annihilator 2: the defending player sacrifices.
                on(d, When::Attacks, vec![], vec![Effect::SacrificePermanents { who: Who::DefendingPlayer, n: 2 }]);
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
                on(d, When::OpponentSacrificesNontoken, vec![that], vec![Effect::Reanimate(0)]);
            },
        ),
        "Glaring Fleshraker" => s(
            &[
                "Whenever you cast a colorless spell, create a 0/1 colorless Eldrazi Spawn creature token with \"Sacrifice this token: Add {C}.\"",
                "Whenever another colorless creature you control enters, this creature deals 1 damage to each opponent.",
            ],
            |d, t| {
                let spawn = Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 };
                on(d, When::YouCastColorless, vec![], vec![spawn]);
                on(d, When::AnotherColorlessCreatureYouControlEnters, vec![], vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        "Aurelia, the Warleader" => s(
            &["Whenever Aurelia attacks for the first time each turn, untap all creatures you control. After this phase, there is an additional combat phase."],
            |d, _| {
                let effects = vec![Effect::UntapCreaturesYouControl, Effect::AdditionalCombatAfterThisPhase];
                on(d, When::AttacksFirstTimeEachTurn, vec![], effects);
            },
        ),
        "Ghyrson Starn, Kelermorph" => s(
            &[
                "Ward {2}",
                "Three Autostubs — Whenever another source you control deals exactly 1 damage to a permanent or player, Ghyrson Starn deals 2 damage to that permanent or player.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                let that = Filter { triggering: true, any_permanent: true, ..Filter::ANY };
                on(d, When::AnotherSourceYouControlDealsExactlyOne, vec![that], vec![damage(2, Recipient::Target(0))]);
            },
        ),
        "Graf Mole" => s(&["Whenever you sacrifice a Clue, you gain 3 life."], |d, _| {
            on(d, When::YouSacrificeSubtype("Clue"), vec![], vec![Effect::GainLife { who: Who::You, n: 3 }])
        }),
        // ---- The Gitrog, Ravenous Ride ----
        "Demonic Tutor" => s(&["Search your library for a card, put that card into your hand, then shuffle."], |d, _| {
            spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Hand)])
        }),
        "Exquisite Blood" => s(&["Whenever an opponent loses life, you gain that much life."], |d, _| {
            on(d, When::OpponentLosesLife, vec![], vec![Effect::GainLifeAmount])
        }),
        "Goldvein Hydra" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "When this creature dies, create a number of tapped Treasure tokens equal to its power.",
            ],
            |d, t| {
                d.enters_with_x_counters = true;
                on(d, When::Dies, vec![], vec![Effect::CreateTokensPowerTapped { def: t.treasure }]);
            },
        ),
        "Grave Pact" => s(
            &["Whenever a creature you control dies, each other player sacrifices a creature of their choice."],
            |d, _| {
                // 1v1: "each other player" is the one opponent.
                on(d, When::CreatureYouControlDies, vec![], vec![Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 }])
            },
        ),
        "Rotting Regisaur" => s(&["At the beginning of your upkeep, discard a card."], |d, _| {
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![discard(1)])
        }),
        "Voracious Hydra" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "When this creature enters, choose one —",
                "• Double the number of +1/+1 counters on this creature.",
                "• This creature fights target creature you don't control.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![], vec![Effect::DoubleCountersSelf]),
                        Ability::new(vec![OPP_CREATURE], vec![Effect::Fight(0)]),
                    ],
                );
            },
        ),
        "Daemogoth Titan" => s(&["Whenever this creature attacks or blocks, sacrifice a creature."], |d, _| {
            for when in [When::Attacks, When::Blocks] {
                on(d, when, vec![], vec![Effect::SacrificeCreatures { who: Who::You, n: 1 }]);
            }
        }),
        "Fleetfeather Sandals" => s(&["Equipped creature has flying and haste.", "Equip {2}"], |d, _| {
            attached(d, false, 0, 0, Keywords::FLYING.with(Keywords::HASTE));
            equip(d, "{2}");
        }),
        "Lantern of the Lost" => s(
            &[
                "When this artifact enters, exile target card from a graveyard.",
                "{1}, {T}, Exile this artifact: Exile all cards from all graveyards, then draw a card.",
            ],
            |d, _| {
                on(d, When::Enters, vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
                let all = vec![
                    Effect::ExileGraveyard { who: Who::You },
                    Effect::ExileGraveyard { who: Who::EachOpponent },
                    draw(1),
                ];
                let n = activated(d, "{1}", true, vec![], all);
                d.activated[n].exile_self = true;
            },
        ),
        // ---- Kaalia of the Vast ----
        "Blood Crypt" => s(SHOCK_LAND, |d, _| shock_land(d, Color::Black, Color::Red)),
        "Sacred Foundry" => s(SHOCK_LAND, |d, _| shock_land(d, Color::Red, Color::White)),
        "Deadly Rollick" => s(&[FREE_WITH_COMMANDER, "Exile target creature."], |d, _| {
            free_with_commander(d);
            spell(d, vec![CREATURE], vec![Effect::Exile(0)]);
        }),
        "Flawless Maneuver" => s(
            &[FREE_WITH_COMMANDER, "Creatures you control gain indestructible until end of turn."],
            |d, _| {
                free_with_commander(d);
                spell(d, vec![], vec![Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE }]);
            },
        ),
        "Fetid Heath" => s(&["{T}: Add {C}.", "{W/B}, {T}: Add {W}{W}, {W}{B}, or {B}{B}."], |d, _| {
            filter_land(d, "{W/B}", Color::White, Color::Black)
        }),
        "Graven Cairns" => s(&["{T}: Add {C}.", "{B/R}, {T}: Add {B}{B}, {B}{R}, or {R}{R}."], |d, _| {
            filter_land(d, "{B/R}", Color::Black, Color::Red)
        }),
        "Dragonskull Summit" => s(&["This land enters tapped unless you control a Swamp or a Mountain.", "{T}: Add {B} or {R}."], |d, _| {
            d.enters_tapped_unless = Some(["Swamp", "Mountain"]);
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
        }),
        "Vampiric Tutor" => s(&["Search your library for a card, then shuffle and put that card on top. You lose 2 life."], |d, _| {
            spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Top), Effect::LoseLife { who: Who::You, n: 2 }])
        }),
        "Luxury Suite" => s(&[BATTLEBOND_LAND, "{T}: Add {B} or {R}."], |d, _| {
            d.mana_ext.enters_tapped_unless_opponents = 2; // living opponents (MP); one in 1v1
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
        }),
        "Spectator Seating" => s(&[BATTLEBOND_LAND, "{T}: Add {R} or {W}."], |d, _| {
            d.mana_ext.enters_tapped_unless_opponents = 2; // living opponents (MP); one in 1v1
            d.mana = Some(ManaSource::of(&[Color::Red, Color::White]));
        }),
        "Talisman of Indulgence" => s(&["{T}: Add {C}.", "{T}: Add {B} or {R}. This artifact deals 1 damage to you."], |d, _| {
            pain_mana(d, Color::Black, Color::Red)
        }),
        "Talisman of Hierarchy" => s(&["{T}: Add {C}.", "{T}: Add {W} or {B}. This artifact deals 1 damage to you."], |d, _| {
            pain_mana(d, Color::White, Color::Black)
        }),
        "Sulfurous Springs" => s(&["{T}: Add {C}.", "{T}: Add {B} or {R}. This land deals 1 damage to you."], |d, _| {
            pain_mana(d, Color::Black, Color::Red)
        }),
        "Mortify" => s(&["Destroy target creature or enchantment."], |d, _| {
            let f = Filter { players: false, planeswalkers: false, enchantments: true, ..Filter::ANY };
            spell(d, vec![f], vec![Effect::Destroy(0)])
        }),
        "Pestilence Demon" => s(&["{B}: This creature deals 1 damage to each creature and each player."], |d, _| {
            let each = vec![damage(1, Recipient::EachCreature { without_flying: false }), damage(1, Recipient::EachPlayer)];
            activated(d, "{B}", false, vec![], each);
        }),
        "Akroma, Angel of Wrath" => s(
            &["Flying, first strike, vigilance, trample, haste, protection from black and from red"],
            |d, _| {
                d.keywords = Keywords::FLYING
                    .with(Keywords::FIRST_STRIKE)
                    .with(Keywords::VIGILANCE)
                    .with(Keywords::TRAMPLE)
                    .with(Keywords::HASTE);
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [false, false, true, true, false];
            },
        ),
        "Flagstones of Trokair" => s(
            &[
                "{T}: Add {W}.",
                "When Flagstones of Trokair is put into a graveyard from the battlefield, you may search your library for a Plains card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::White]));
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: false };
                // `When::Dies` is "put into a graveyard from the battlefield" for any permanent.
                may(d, When::Dies, vec![], vec![search(plains, SearchTo::Battlefield { tapped: true })]);
            },
        ),
        "Shinka, the Bloodsoaked Keep" => s(
            &["{T}: Add {R}.", "{R}, {T}: Target legendary creature gains first strike until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Red]));
                let legend = Filter { legendary_only: true, ..CREATURE };
                activated(d, "{R}", true, vec![legend], vec![Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE }]);
            },
        ),
        // ---- Henrika Domnathi ----
        "Diabolic Intent" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature.",
                "Search your library for a card, put that card into your hand, then shuffle.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
            },
        ),
        "Cordial Vampire" => s(
            &["Whenever this creature or another creature dies, put a +1/+1 counter on each Vampire you control."],
            |d, _| {
                for when in [When::Dies, When::AnotherCreatureDies] {
                    on(d, when, vec![], vec![Effect::CountersOnYourSubtype("Vampire")]);
                }
            },
        ),
        "Sheoldred, the Apocalypse" => s(
            &["Whenever you draw a card, you gain 2 life.", "Whenever an opponent draws a card, they lose 2 life."],
            |d, _| {
                on(d, When::YouDraw, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                // "They": the opponent who drew.
                on(d, When::OpponentDraws, vec![], vec![Effect::LoseLife { who: Who::ThatPlayer, n: 2 }]);
            },
        ),
        "Diabolic Edict" => s(&["Target player sacrifices a creature of their choice."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::SacrificeCreatures { who: Who::TargetPlayer(0), n: 1 }])
        }),
        "Diresight" => s(&["Surveil 2, then draw two cards. You lose 2 life."], |d, _| {
            spell(d, vec![], vec![Effect::Surveil { n: 2 }, draw(2), Effect::LoseLife { who: Who::You, n: 2 }])
        }),
        "Kokusho, the Evening Star" => s(
            &["When Kokusho dies, each opponent loses 5 life. You gain life equal to the life lost this way."],
            |d, _| {
                // The engine has no life-loss replacement effects: the life lost is 5 for each
                // opponent (game/mp_pa.rs).
                let gain = bolt_core::MpPaEffect::GainLifeLostByEachOpponent(5);
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 5 }, Effect::LaneMpPa(gain)];
                on(d, When::Dies, vec![], drain);
            },
        ),
        // ---- Korvold, Fae-Cursed King ----
        "Deserted Temple" => s(&["{T}: Add {C}.", "{1}, {T}: Untap target land."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
            activated(d, "{1}", true, vec![land], vec![Effect::UntapTarget(0)]);
        }),
        "Rakdos Carnarium" => s(
            &[
                "This land enters tapped.",
                "When this land enters, return a land you control to its owner's hand.",
                "{T}: Add {B}{R}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::ReturnLandYouControl]);
                d.paid_mana = Some((ManaCost::default(), [ManaSource::of(&[Color::Black]), ManaSource::of(&[Color::Red])]));
            },
        ),
        "Savage Lands" => s(&["This land enters tapped.", "{T}: Add {B}, {R}, or {G}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Red, Color::Green]));
        }),
        "Shadowblood Ridge" => s(&["{1}, {T}: Add {B}{R}."], |d, _| {
            let br = [ManaSource::of(&[Color::Black]), ManaSource::of(&[Color::Red])];
            d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), br));
        }),
        "Soul's Fire" => s(&["Target creature you control deals damage equal to its power to any target."], |d, _| {
            spell(d, vec![YOUR_CREATURE, Filter::ANY], vec![Effect::DamageEqualSlotPower { from: 0, to: 1 }])
        }),
        "Thrór's Map" => s(
            &[
                "When Thrór's Map enters, search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "{2}, {T}: Draw a card, then discard a card.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                activated(d, "{2}", true, vec![], vec![draw(1), discard(1)]);
            },
        ),
        // ---- Damia, Sage of Stone ----
        "Rejuvenating Springs" => s(&[BATTLEBOND_LAND, "{T}: Add {G} or {U}."], |d, _| {
            d.mana_ext.enters_tapped_unless_opponents = 2; // living opponents (MP); one in 1v1
            d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
        }),
        "Morphic Pool" => s(&[BATTLEBOND_LAND, "{T}: Add {U} or {B}."], |d, _| {
            d.mana_ext.enters_tapped_unless_opponents = 2; // living opponents (MP); one in 1v1
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
        }),
        "Simic Signet" => s(&["{1}, {T}: Add {G}{U}."], |d, _| {
            let gu = [ManaSource::of(&[Color::Green]), ManaSource::of(&[Color::Blue])];
            d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), gu));
        }),
        "Underground River" => s(&["{T}: Add {C}.", "{T}: Add {U} or {B}. This land deals 1 damage to you."], |d, _| {
            pain_mana(d, Color::Blue, Color::Black)
        }),
        "Sunken Ruins" => s(&["{T}: Add {C}.", "{U/B}, {T}: Add {U}{U}, {U}{B}, or {B}{B}."], |d, _| {
            filter_land(d, "{U/B}", Color::Blue, Color::Black)
        }),
        "Leyline of Anticipation" => s(
            &[
                "If this card is in your opening hand, you may begin the game with it on the battlefield.",
                "You may cast spells as though they had flash.",
            ],
            |d, _| {
                d.leyline = true;
                d.grants_flash = true;
            },
        ),
        "Okina, Temple to the Grandfathers" => s(
            &["{T}: Add {G}.", "{G}, {T}: Target legendary creature gets +1/+1 until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let legend = Filter { legendary_only: true, ..CREATURE };
                activated(d, "{G}", true, vec![legend], vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }]);
            },
        ),
        // ---- Raffine, Scheming Seer ----
        "Bitterbloom Bearer" => s(
            &["At the beginning of your upkeep, you lose 1 life and create a 1/1 blue and black Faerie creature token with flying."],
            |d, t| {
                let effects =
                    vec![Effect::LoseLife { who: Who::You, n: 1 }, Effect::CreateToken { who: Who::You, def: t.faerie_ub, n: 1 }];
                // The engine's 1/1 flying Faerie token (token colors aren't modeled).
                on(d, When::Upkeep { your_turn_only: true }, vec![], effects);
            },
        ),
        "Queza, Augur of Agonies" => s(
            &["Whenever you draw a card, target opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let drain = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::YouDraw, vec![opp], drain);
            },
        ),
        "Vault of the Archangel" => s(
            &["{T}: Add {C}.", "{2}{W}{B}, {T}: Creatures you control gain deathtouch and lifelink until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let k = Keywords::DEATHTOUCH.with(Keywords::LIFELINK);
                activated(d, "{2}{W}{B}", true, vec![], vec![Effect::GrantAll { who: Who::You, keywords: k }]);
            },
        ),
        // ---- Core: triggers, batch 12 ----
        "Sefris of the Hidden Ways" => s(
            &[
                "Whenever one or more creature cards are put into your graveyard from anywhere, venture into the dungeon. This ability triggers only once each turn.",
                "Create Undead — Whenever you complete a dungeon, return target creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                let venture = Effect::Subsystem(bolt_core::SubsystemEffect::Venture);
                on(d, When::CreatureCardsToYourGraveyardOnceEachTurn, vec![], vec![venture]);
                on(d, When::YouCompleteDungeon, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
            },
        ),
        "Lunar Convocation" => s(
            &[
                "At the beginning of your end step, if you gained life this turn, each opponent loses 1 life.",
                "At the beginning of your end step, if you gained and lost life this turn, create a 1/1 black Bat creature token with flying.",
                "{1}{B}, Pay 2 life: Draw a card.",
            ],
            |d, t| {
                let end = When::EndStep { your_turn_only: true };
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }];
                conditional(d, end, Condition::YouGainedLifeThisTurn, vec![], drain);
                let both = Condition::Both(Box::new(Condition::YouGainedLifeThisTurn), Box::new(Condition::YouLostLifeThisTurn));
                conditional(d, end, both, vec![], vec![Effect::CreateToken { who: Who::You, def: t.bat, n: 1 }]);
                let n = activated(d, "{1}{B}", false, vec![], vec![draw(1)]);
                d.activated[n].life = 2;
            },
        ),
        "Saffi Eriksdotter" => s(
            &["Sacrifice Saffi Eriksdotter: When target creature is put into your graveyard this turn, return that card to the battlefield."],
            |d, _| {
                let trigger = d.triggers.len();
                let delayed = Effect::DelayedWhenSlotToYourGraveyardThisTurn { slot: 0, trigger };
                let n = activated(d, "", false, vec![Filter::CREATURE], vec![delayed]);
                d.activated[n].sacrifice_self = true;
                // Only from the delayed entry: "that card", in your graveyard, back under your control.
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
                on(d, When::SlotCreatureToYourGraveyardThisTurn, vec![that], vec![Effect::Reanimate(0)]);
            },
        ),
        // ---- Core: triggers, batch 13 ----
        "Sheoldred, Whispering One" => s(
            &[
                "At the beginning of your upkeep, return target creature card from your graveyard to the battlefield.",
                "At the beginning of each opponent's upkeep, that player sacrifices a creature of their choice.",
            ],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                on(d, When::Upkeep { your_turn_only: true }, vec![card], vec![Effect::Reanimate(0)]);
                // An opponent's upkeep is one that isn't yours; "that player" is the active player.
                let sac = vec![Effect::SacrificeCreatures { who: Who::ActivePlayer, n: 1 }];
                conditional(d, When::Upkeep { your_turn_only: false }, Condition::NotYourTurn, vec![], sac);
            },
        ),
        "Necropotence" => s(
            &[
                "Skip your draw step.",
                "Whenever you discard a card, exile that card from your graveyard.",
                "Pay 1 life: Exile the top card of your library face down. Put that card into your hand at the beginning of your next end step.",
            ],
            |d, _| {
                d.skip_draw_step = true;
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::YouDiscard, vec![that], vec![Effect::Exile(0)]);
                let n = activated(d, "", false, vec![], vec![Effect::ExileTopFaceDownToHandAtYourNextEndStep]);
                d.activated[n].life = 1;
            },
        ),
        // ---- Core: triggers, batch 14 ----
        "Pact of Negation" => s(
            &[
                "Counter target spell.",
                "At the beginning of your next upkeep, pay {3}{U}{U}. If you don't, you lose the game.",
            ],
            |d, _| {
                let trigger = d.triggers.len();
                spell(d, vec![SPELL], vec![Effect::Counter(0), Effect::DelayedAtYourNextUpkeep { trigger }]);
                // Only from the delayed entry.
                let cost = ManaCost::parse("{3}{U}{U}").expect("a mana cost");
                on(d, When::Never, vec![], vec![Effect::PayOrLoseGame(cost)]);
            },
        ),
        "Sigil of the Empty Throne" => s(
            &["Whenever you cast an enchantment spell, create a 4/4 white Angel creature token with flying."],
            |d, t| on(d, When::YouCastEnchantment, vec![], vec![Effect::CreateToken { who: Who::You, def: t.angel_4, n: 1 }]),
        ),
        "Summoning Station" => s(
            &[
                "{T}: Create a 2/2 colorless Pincher creature token.",
                "Whenever an artifact is put into a graveyard from the battlefield, you may untap this artifact.",
            ],
            |d, t| {
                activated(d, "", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.pincher, n: 1 }]);
                on(d, When::ArtifactToGraveyardFromBattlefield, vec![], vec![Effect::UntapSelf]);
                let n = d.triggers.len() - 1;
                d.triggers[n].ability.optional = true;
            },
        ),
        // ---- Core: triggers, batch 15 (Lonis: "whenever you sacrifice a Clue") ----
        "Ulvenwald Mysteries" => s(
            &[
                "Whenever a nontoken creature you control dies, investigate.",
                "Whenever you sacrifice a Clue, create a 1/1 white Human Soldier creature token.",
            ],
            |d, t| {
                // The source is an enchantment, so "another" nontoken creature is every one.
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
                // The engine's 1/1 Human Soldier token (token colors aren't modeled).
                on(d, When::YouSacrificeSubtype("Clue"), vec![], vec![Effect::CreateToken { who: Who::You, def: t.human_soldier, n: 1 }]);
            },
        ),
        "Fleeting Memories" => s(
            &["When this enchantment enters, investigate.", "Whenever you sacrifice a Clue, target player mills three cards."],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
                on(d, When::YouSacrificeSubtype("Clue"), vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
            },
        ),
        // ---- Core: triggers, batch 16 (a subtype you control attacks; pay X up to the life gained) ----
        "Utvara Hellkite" => s(
            &["Whenever a Dragon you control attacks, create a 6/6 red Dragon creature token with flying."],
            |d, t| {
                on(d, When::SubtypeYouControlAttacks("Dragon"), vec![], vec![Effect::CreateToken { who: Who::You, def: t.dragon_6_6, n: 1 }]);
            },
        ),
        "Well of Lost Dreams" => s(
            &["Whenever you gain life, you may pay {X}, where X is less than or equal to the amount of life you gained. If you do, draw X cards."],
            |d, _| {
                on(d, When::YouGainLife, vec![], vec![Effect::MayPayXUpToAmountDrawX]);
            },
        ),
        "Hullbreaker Horror" => s(
            &[
                "This spell can't be countered.",
                "Whenever you cast a spell, choose up to one —",
                "• Return target spell you don't control to its owner's hand.",
                "• Return target nonland permanent to its owner's hand.",
            ],
            |d, _| {
                d.uncounterable = true;
                // 1v1: a spell you don't control is the opponent's.
                let their_spell = Filter { players: false, creatures: false, planeswalkers: false, spells: true, controller: Controller::Opponent, ..Filter::ANY };
                let nonland = Filter { players: false, creatures: false, planeswalkers: false, nonland_permanents: true, ..Filter::ANY };
                // "Up to one": the last mode is choosing none.
                on_modal(
                    d,
                    When::YouCast,
                    None,
                    vec![
                        Ability::new(vec![their_spell], vec![Effect::BounceSpellOrPermanent(0)]),
                        Ability::new(vec![nonland], vec![Effect::BounceSpellOrPermanent(0)]),
                        Ability::new(vec![], vec![]),
                    ],
                );
            },
        ),
        "Call of the Ring" => s(
            &[
                "At the beginning of your upkeep, the Ring tempts you.",
                "Whenever you choose a creature as your Ring-bearer, you may pay 2 life. If you do, draw a card.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Subsystem(bolt_core::effect::SubsystemEffect::RingTempts)]);
                on(d, When::YouChooseRingBearer, vec![], vec![Effect::MayPayLife(2), draw(1)]);
            },
        ),
        // ---- Core: triggers, batch 17 (constellation's land or creature from hand) ----
        "Composer of Spring" => s(
            &["Constellation — Whenever an enchantment you control enters, you may put a land card from your hand onto the battlefield tapped. If you control six or more enchantments, instead you may put a creature or land card from your hand onto the battlefield tapped."],
            |d, _| {
                on(d, When::EnchantmentYouControlEnters, vec![], vec![Effect::MayPutLandOrCreatureFromHandTapped { enchantments: 6 }]);
            },
        ),
        // ---- Core: triggers, batch 18 (an upkeep trigger from the command zone; Angel of Destiny) ----
        "Oloro, Ageless Ascetic" => s(
            &[
                "At the beginning of your upkeep, you gain 2 life.",
                "Whenever you gain life, you may pay {1}. If you do, draw a card and each opponent loses 1 life.",
                "At the beginning of your upkeep, if Oloro is in the command zone, you gain 2 life.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                let one = ManaCost::parse("{1}").expect("a mana cost");
                on(d, When::YouGainLife, vec![], vec![Effect::MayPay(one), draw(1), Effect::LoseLife { who: Who::EachOpponent, n: 1 }]);
                on(d, When::YourUpkeepInCommandZone, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        "Angel of Destiny" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, you and that player each gain that much life.",
                "At the beginning of your end step, if you have at least 15 life more than your starting life total, each player this creature attacked this turn loses the game.",
            ],
            |d, _| {
                on(d, When::YourCreatureDealsCombatDamageToPlayerAmount, vec![], vec![Effect::GainLifeAmount, Effect::OpponentGainsLifeAmount]);
                conditional(d, When::EndStep { your_turn_only: true }, Condition::LifeAtLeastStartingPlus(15), vec![], vec![Effect::OpponentLosesIfSourceAttackedThisTurn]);
            },
        ),
        // ---- Core: triggers, batch 19 (a delayed cast trigger for any player; LKI artifacts) ----
        "Bonus Round" => s(
            &["Until end of turn, whenever a player casts an instant or sorcery spell, that player copies it and may choose new targets for the copy."],
            |d, _| {
                d.spell = Some(Ability::new(vec![], vec![Effect::DelayedThisTurn { when: When::PlayerCastsInstantOrSorceryThisTurn, trigger: 0 }]));
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
            },
        ),
        // ---- Ygra, Eater of All (Grande): d1's ward, d3's Food artifacts, lane B's grant, d2's trigger ----
        "Ygra, Eater of All" => s(
            &[
                "Ward\u{2014}Sacrifice a Food.",
                "Other creatures are Food artifacts in addition to their other types and have \"{2}, {T}, Sacrifice this permanent: You gain 3 life.\"",
                "Whenever a Food is put into a graveyard from the battlefield, put two +1/+1 counters on Ygra.",
            ],
            |d, _| {
                d.ward_sacrifice = 1;
                d.mana_ext.ward_sacrifice_subtype = Some("Food");
                d.other_creatures_are_food_artifacts = true;
                // A static, so it's among the static sources `ygra_food` checks.
                d.statics.push(Static {
                    scope: Scope::This,
                    your_turn_only: false,
                    condition: None,
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: None,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::NONE,
                    set_colors: None,
                    becomes_land: false,
                });
                d.other_creatures_have = vec![Activated {
                    mana: ManaCost::parse("{2}").expect("a mana cost"),
                    tap: true,
                    sacrifice_self: true,
                    ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]),
                    ..Activated::default()
                }];
                on(d, When::SubtypeToGraveyardFromBattlefield("Food"), vec![], vec![Effect::CountersSelf { n: 2 }]);
            },
        ),
        // ---- Core: triggers, batch 21 (a permanent becomes untapped; the Spirit Cleric, token 107) ----
        "Mesmeric Orb" => s(&["Whenever a permanent becomes untapped, that permanent's controller mills a card."], |d, _| {
            let that = Filter { triggering: true, any_permanent: true, ..Filter::default() };
            on(d, When::PermanentBecomesUntapped, vec![that], vec![Effect::Mill { who: Who::ControllerOf(0), n: 1 }]);
        }),
        "Hallowed Haunting" => s(
            &[
                "As long as you control seven or more enchantments, creatures you control have flying and vigilance.",
                "Whenever you cast an enchantment spell, create a white Spirit Cleric creature token with \"This token's power and toughness are each equal to the number of Spirits you control.\"",
            ],
            |d, t| {
                d.statics.push(Static {
                    scope: Scope::YourCreatures,
                    your_turn_only: false,
                    condition: Some(StaticCondition::ControlEnchantmentsAtLeast(7)),
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: None,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::FLYING.with(Keywords::VIGILANCE),
                    set_colors: None,
                    becomes_land: false,
                });
                on(d, When::YouCastEnchantment, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit_cleric, n: 1 }]);
            },
        ),
        // ---- Core: triggers, batch 22 (an end-step trigger with the opponent's choice) ----
        "Palant\u{ed}r of Orthanc" => s(
            &["At the beginning of your end step, put an influence counter on Palant\u{ed}r of Orthanc and scry 2. Then target opponent may have you draw a card. If that player doesn't, you mill X cards, where X is the number of influence counters on Palant\u{ed}r of Orthanc, and that player loses life equal to the total mana value of those cards."],
            |d, _| {
                on(
                    d,
                    When::EndStep { your_turn_only: true },
                    vec![opponent_player()],
                    vec![Effect::KindCounterSelf(1), Effect::Scry { n: 2 }, Effect::TargetMayLetYouDrawElseMillKindCounters(0)],
                );
            },
        ),
        // ---- Core: triggers, batch 23 (an artifact or creature entering triggers again; Lonis) ----
        "Panharmonicon" => s(
            &["If an artifact or creature entering causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time."],
            |d, _| d.entering_triggers_again = Some(EntryDoubler::ArtifactOrCreature),
        ),
        "Daring Sleuth // Bearer of Overwhelming Truths" => s(
            &[
                "When you sacrifice a Clue, transform this creature.",
                "Back: Prowess",
                "Back: Whenever this creature deals combat damage to a player, investigate.",
            ],
            |d, t| {
                on(d, When::YouSacrificeSubtype("Clue"), vec![], vec![Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Bearer of Overwhelming Truths");
                on(b, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                on(b, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
            },
        ),
        // ---- Core: triggers, batch 24 (a discard exiles the card with the source; token 108) ----
        "Currency Converter" => s(
            &[
                "Whenever you discard a card, you may exile that card from your graveyard.",
                "{2}, {T}: Draw a card, then discard a card.",
                "{T}: Put a card exiled with this artifact into its owner's graveyard. If it's a land card, create a Treasure token. If it's a nonland card, create a 2/2 black Rogue creature token.",
            ],
            |d, t| {
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::YouDiscard, vec![that], vec![Effect::ExileCardWithSource(0)]);
                activated(d, "{2}", true, vec![], vec![draw(1), discard(1)]);
                activated(d, "{0}", true, vec![], vec![Effect::ExiledWithSourceToGraveyardToken { land: t.treasure, nonland: t.rogue_2 }]);
            },
        ),
        // ---- Core: triggers, batch 25 (counters put: All Will Be One; adapt) ----
        "All Will Be One" => s(
            &["Whenever you put one or more counters on a permanent or player, this enchantment deals that much damage to target opponent, creature an opponent controls, or planeswalker an opponent controls."],
            |d, _| {
                on(d, When::YouPutCounters, vec![Filter::ANY.controlled_by(Controller::Opponent)], vec![Effect::DamageAmountToAny(0)]);
            },
        ),
        "Basking Broodscale" => s(
            &[
                "Devoid",
                "{1}{G}: Adapt 1.",
                "Whenever one or more +1/+1 counters are put on this creature, you may create a 0/1 colorless Eldrazi Spawn creature token with \"Sacrifice this token: Add {C}.\"",
            ],
            |d, t| {
                // Devoid: the card's colors are already none (CR 702.114a).
                d.colors = [false; 5];
                activated(d, "{1}{G}", false, vec![], vec![Effect::AdaptSelf(1)]);
                may(d, When::PlusCountersPutOnThis, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 }]);
            },
        ),
        // ---- Core: triggers, batch 26 (a discard exiles the card to play until your next turn) ----
        "Moonstone, Harsh Mistress" => s(
            &["Whenever you discard a card, you may exile that card from your graveyard. If you do, until the end of your next turn, you may play that card."],
            |d, _| {
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::YouDiscard, vec![that], vec![Effect::ExileGraveyardCardPlayableUntilYourNextTurn(0)]);
            },
        ),
        "The Ozolith" => s(
            &[
                "Whenever a creature you control leaves the battlefield, if it had counters on it, put those counters on The Ozolith.",
                "At the beginning of combat on your turn, if The Ozolith has counters on it, you may move all counters from The Ozolith onto target creature.",
            ],
            |d, _| {
                // Every kind, with its name (game/w4c_kwcounters2.rs, game/w4c_fill9.rs).
                d.lp_pb.w4c_fill9.on = true;
                d.lp_pb.w4c_counters2.on = true;
                let left = When::W3cH(bolt_core::W3cHWhen::CreatureYouControlLeavesWithCounters);
                on(d, left, vec![], vec![Effect::LaneW4cKwcounters2(bolt_core::W4cKwcounters2Effect::PutThoseOnSource)]);
                let hand_over = Effect::LaneW4cKwcounters2(bolt_core::W4cKwcounters2Effect::MoveAllFromSource { slot: 0 });
                let mut a = Ability::new(vec![CREATURE], vec![hand_over]).optional();
                let any = bolt_core::W3cHCount::OnSource(bolt_core::W3cHKinds::Any);
                a.condition = Some(Condition::W3cHAtLeast(any, 1));
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability: a });
            },
        ),
        // ---- Core: triggers, batch 27 (demo decks: Oloro, Raggadragga, Atla, Ral, Henrika, Animar, Zinnia) ----
        "Enduring Tenacity" => s(
            &[
                "Whenever you gain life, target opponent loses that much life.",
                "When Enduring Tenacity dies, if it was a creature, return it to the battlefield under its owner's control. It's an enchantment.",
            ],
            |d, _| {
                on(d, When::YouGainLife, vec![opponent_player()], vec![Effect::LoseLifeAmount(Who::TargetPlayer(0))]);
                on(d, When::Dies, vec![], vec![Effect::ReturnSelfAsEnchantment]);
            },
        ),
        "Enduring Courage" => s(
            &[
                "Whenever another creature you control enters, it gets +2/+0 and gains haste until end of turn.",
                "When Enduring Courage dies, if it was a creature, return it to the battlefield under its owner's control. It's an enchantment.",
            ],
            |d, _| {
                let it = Filter { triggering: true, ..CREATURE };
                on(
                    d,
                    When::AnotherCreatureYouControlEnters,
                    vec![it],
                    vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::HASTE }],
                );
                on(d, When::Dies, vec![], vec![Effect::ReturnSelfAsEnchantment]);
            },
        ),
        "Field of the Dead" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {C}.",
                "Whenever this land or another land you control enters, if you control seven or more lands with different names, create a 2/2 black Zombie creature token.",
            ],
            |d, t| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                conditional(
                    d,
                    When::LandYouControlEnters,
                    Condition::ControlLandsWithDifferentNamesAtLeast(7),
                    vec![],
                    vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 }],
                );
            },
        ),
        "Mystic Sanctuary" => s(
            &[
                "This land enters tapped unless you control three or more other Islands.",
                "When this land enters untapped, you may put target instant or sorcery card from your graveyard on top of your library.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                d.mana_ext.enters_tapped_unless_other_subtype = Some(("Island", 3));
                let spell = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::EntersUntapped, vec![spell], vec![Effect::ToLibrary(0, true)]);
            },
        ),
        "Bontu the Glorified" => s(
            &[
                "Bontu can't attack or block unless a creature died under your control this turn.",
                "{1}{B}, Sacrifice another creature: Scry 1. Each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                d.fights_only_if_creature_died = true;
                let n = activated(
                    d,
                    "{1}{B}",
                    false,
                    vec![],
                    vec![Effect::Scry { n: 1 }, Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }],
                );
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Mana Drain" => s(
            &["Counter target spell. At the beginning of your next main phase, add an amount of {C} equal to that spell's mana value."],
            |d, _| spell(d, vec![SPELL], vec![Effect::CounterThenColorlessAtYourNextMain(0)]),
        ),
        // ---- Core: triggers, batch 28 (Zinnia, Ghyrson) ----
        "Beza, the Bounding Spring" => s(
            &["When Beza enters, create a Treasure token if an opponent controls more lands than you. You gain 4 life if an opponent has more life than you. Create two 1/1 blue Fish creature tokens if an opponent controls more creatures than you. Draw a card if an opponent has more cards in hand than you."],
            |d, t| on(d, When::Enters, vec![], vec![Effect::BezaCatchUp { treasure: t.treasure, fish: t.fish }]),
        ),
        "Tandem Lookout" => s(
            &[
                "Soulbond",
                "As long as Tandem Lookout is paired with another creature, each of those creatures has \"Whenever this creature deals damage to an opponent, draw a card.\"",
            ],
            |d, _| {
                // Soulbond: pair as it enters, or as another creature enters while it's unpaired.
                may(d, When::Enters, vec![], vec![Effect::SoulbondPairOnEnter]);
                let it = Filter { triggering: true, ..CREATURE };
                may(d, When::AnotherCreatureYouControlEnters, vec![it], vec![Effect::SoulbondPairWith(0)]);
                d.soulbond_damage_draw = true;
                on(d, When::PairedDealsDamageToOpponent, vec![], vec![draw(1)]);
            },
        ),
        "Rose Room Treasurer" => s(
            &["Alliance — Whenever another creature you control enters, create a Treasure token if this is the first or second time this ability has resolved this turn. Otherwise, you may pay {X}. When you do, this creature deals X damage to any target."],
            |d, t| {
                // The damage's target is chosen as the trigger goes on the stack.
                on(d, When::AnotherCreatureYouControlEnters, vec![Filter::ANY], vec![Effect::TreasureTwiceThenPayXDamage { treasure: t.treasure, slot: 0 }]);
            },
        ),
        "Sabotender" => s(&["Landfall — Whenever a land you control enters, this creature deals 1 damage to each opponent."], |d, _| {
            on(d, When::LandYouControlEnters, vec![], vec![damage(1, Recipient::EachOpponent)]);
        }),
        "Tannuk, Memorial Ensign" => s(
            &["Landfall — Whenever a land you control enters, Tannuk deals 1 damage to each opponent. If this is the second time this ability has resolved this turn, draw a card."],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![], vec![damage(1, Recipient::EachOpponent), Effect::DrawIfSecondResolutionThisTurn(1)]);
            },
        ),
        // ---- Sefris (d3's batch 30 pieces) ----
        "Seasoned Dungeoneer" => s(
            &[
                "When this creature enters, you take the initiative.",
                "Whenever you attack, target attacking Cleric, Rogue, Warrior, or Wizard gains protection from creatures until end of turn. It explores.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Subsystem(bolt_core::effect::SubsystemEffect::TakeInitiative)]);
                let party = Filter { attacking: true, subtypes_any: &["Cleric", "Rogue", "Warrior", "Wizard"], ..CREATURE };
                on(d, When::YouAttack, vec![party], vec![Effect::ProtectionFromCardTypeEot { slot: Some(0), kind: 1 }, Effect::Explore(0)]);
            },
        ),
        // ---- Core: triggers, batch 30 (idea decks: Sephiroth, Tifa) ----
        "Greedy Freebooter" => s(&["When this creature dies, scry 1 and create a Treasure token."], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::Scry { n: 1 }, Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
        }),
        "Bitterblossom" => s(
            &["At the beginning of your upkeep, you lose 1 life and create a 1/1 black Faerie Rogue creature token with flying."],
            |d, t| {
                let effects = vec![Effect::LoseLife { who: Who::You, n: 1 }, Effect::CreateToken { who: Who::You, def: t.faerie_rogue, n: 1 }];
                on(d, When::Upkeep { your_turn_only: true }, vec![], effects);
            },
        ),
        "Jadar, Ghoulcaller of Nephalia" => s(
            &["At the beginning of your end step, if you control no creatures with decayed, create a 2/2 black Zombie creature token with decayed."],
            |d, t| {
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie_decayed, n: 1 };
                conditional(d, When::EndStep { your_turn_only: true }, Condition::ControlNoCreatureWithDecayed, vec![], vec![zombie]);
            },
        ),
        "Ophiomancer" => s(
            &["At the beginning of each upkeep, if you control no Snakes, create a 1/1 black Snake creature token with deathtouch."],
            |d, t| {
                let snake = Effect::CreateToken { who: Who::You, def: t.snake_deathtouch, n: 1 };
                conditional(d, When::Upkeep { your_turn_only: false }, Condition::ControlNoSubtype("Snake"), vec![], vec![snake]);
            },
        ),
        "Forsaken Miner" => s(
            &[
                "This creature can't block.",
                "Whenever you commit a crime, you may pay {B}. If you do, return this card from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.cant_block = true;
                let b = ManaCost::parse("{B}").expect("a mana cost");
                let back = vec![Effect::MayPay(b), Effect::ReturnSelfFromGraveyard];
                conditional(d, When::YouCommitCrime, Condition::SourceInGraveyardOrExile, vec![], back);
            },
        ),
        "Tifa Lockhart" => s(
            &["Landfall — Whenever a land you control enters, double Tifa Lockhart's power until end of turn."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![Effect::DoublePowerSelf]),
        ),
        "Bristly Bill, Spine Sower" => s(
            &[
                "Landfall — Whenever a land you control enters, put a +1/+1 counter on target creature.",
                "{3}{G}{G}: Double the number of +1/+1 counters on each creature you control.",
            ],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                activated(d, "{3}{G}{G}", false, vec![], vec![Effect::DoubleCountersEachYours]);
            },
        ),
        "Mightform Harmonizer" => s(
            &[
                "Landfall — Whenever a land you control enters, double the power of target creature you control until end of turn.",
                "Warp {2}{G}",
            ],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![YOUR_CREATURE], vec![Effect::DoublePower(0)]);
                d.warp = ManaCost::parse("{2}{G}");
            },
        ),
        "Skyclave Pick-Axe" => s(
            &[
                "When this Equipment enters, attach it to target creature you control.",
                "Landfall — Whenever a land you control enters, equipped creature gets +2/+2 until end of turn.",
                "Equip {2}{G}",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpAttached { power: 2, toughness: 2 }]);
                equip(d, "{2}{G}");
            },
        ),
        "Staff of Titania" => s(
            &[
                "Equipped creature gets +X/+X, where X is the number of Forests you control.",
                "Whenever equipped creature attacks, create a 1/1 green Forest Dryad land creature token.",
                "Equip {3}",
            ],
            |d, t| {
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: Some(Scale::PerYouControlSubtype("Forest")),
                    scope: Scope::Attached,
                    your_turn_only: false,
                    condition: None,
                    power: 1,
                    toughness: 1,
                    keywords: Keywords::NONE,
                    set_colors: None,
                    becomes_land: false,
                });
                on(d, When::EquippedAttacks, vec![], vec![Effect::CreateToken { who: Who::You, def: t.forest_dryad, n: 1 }]);
                equip(d, "{3}");
            },
        ),
        // ---- Core: triggers, batch 31 (Bello, Ghyrson, Tifa, Sephiroth) ----
        "Grothama, All-Devouring" => s(
            &[
                "Other creatures have \"Whenever this creature attacks, you may have it fight Grothama, All-Devouring.\"",
                "When Grothama leaves the battlefield, each player draws cards equal to the amount of damage dealt to Grothama this turn by sources they controlled.",
            ],
            |d, _| {
                may(d, When::OtherCreatureAttacksGranted, vec![], vec![Effect::ExtraFightsSource]);
                on(d, When::LeavesBattlefield, vec![], vec![Effect::EachPlayerDrawsDamageDealtToSourceThisTurn]);
            },
        ),
        "Ral, Storm Conduit" => s(
            &[
                "Whenever you cast or copy an instant or sorcery spell, Ral deals 1 damage to target opponent or planeswalker.",
                "+2: Scry 1.",
                "\u{2212}2: When you next cast an instant or sorcery spell this turn, copy that spell. You may choose new targets for the copy.",
            ],
            |d, _| {
                // 1v1: the opponent or a planeswalker they control.
                let opp_or_pw = Filter { creatures: false, ..Filter::ANY }.controlled_by(Controller::Opponent);
                on(d, When::YouCastOrCopyInstantOrSorcery, vec![opp_or_pw], vec![damage(1, Recipient::Target(0))]);
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
                loyalty(d, 2, Ability::new(vec![], vec![Effect::Scry { n: 1 }]));
                loyalty(d, -2, Ability::new(vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(1)]));
            },
        ),
        "Scythecat Cub" => s(
            &["Landfall — Whenever a land you control enters, put a +1/+1 counter on target creature you control. If this is the second time this ability has resolved this turn, double the number of +1/+1 counters on that creature instead."],
            |d, _| on(d, When::LandYouControlEnters, vec![YOUR_CREATURE], vec![Effect::CounterOrDoubleOnSecondResolution(0)]),
        ),
        "Claim the Kingdom" => s(
            &[
                "Landfall — Whenever a land you control enters, put a +1/+1 counter on target creature you control and a plan counter on this enchantment.",
                "When the fourth plan counter is put on this enchantment, sacrifice it. When you do, put an indestructible counter on target creature you control.",
            ],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::KindCounterSelf(1)]);
                on(d, When::KindCountersReachOnThis(4), vec![], vec![Effect::SacrificeSource, Effect::Reflexive(2)]);
                let indestructible = Effect::KeywordCounter { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                on(d, When::Never, vec![YOUR_CREATURE], vec![indestructible]);
            },
        ),
        "Sephiroth, Fabled SOLDIER // Sephiroth, One-Winged Angel" => s(
            &[
                "Whenever Sephiroth enters or attacks, you may sacrifice another creature. If you do, draw a card.",
                "Whenever another creature dies, target opponent loses 1 life and you gain 1 life. If this is the fourth time this ability has resolved this turn, transform Sephiroth.",
                "Back: Super Nova — As this creature transforms into Sephiroth, One-Winged Angel, you get an emblem with \"Whenever a creature dies, target opponent loses 1 life and you gain 1 life.\"",
                "Back: Whenever Sephiroth attacks, you may sacrifice any number of other creatures. If you do, draw that many cards.",
            ],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                // Trigger 0 on both faces: the Super Nova emblem's ability (it reads the card's
                // current face).
                on(d, When::Never, vec![opponent_player()], drain.clone());
                let sac_draw = vec![Effect::MaySacrificeAnother, draw(1)];
                on(d, When::Enters, vec![], sac_draw.clone());
                on(d, When::Attacks, vec![], sac_draw);
                let mut fourth = drain.clone();
                fourth.extend([
                    Effect::StopUnlessNthResolutionThisTurn(4),
                    Effect::TransformSelf,
                    // Super Nova: it transforms only this way, so the emblem comes with it.
                    Effect::Emblem(EmblemKind::Triggered { when: When::AnotherCreatureDies, trigger: 0 }),
                ]);
                on(d, When::AnotherCreatureDies, vec![opponent_player()], fourth);
                let b = d.back.as_mut().expect("Sephiroth, One-Winged Angel");
                on(b, When::Never, vec![opponent_player()], drain);
                // "Any number": one more creature at a time, each drawing a card, until you stop.
                let mut any = Vec::new();
                for _ in 0..20 {
                    any.extend([Effect::MaySacrificeAnother, draw(1)]);
                }
                on(b, When::Attacks, vec![], any);
            },
        ),
        // ---- Core: triggers, batch 32 (Atla Palani; tokens 116-118) ----
        "Atla Palani, Nest Tender" => s(
            &[
                "{2}, {T}: Create a 0/1 green Egg creature token with defender.",
                "Whenever an Egg you control dies, reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield and the rest on the bottom of your library in a random order.",
            ],
            |d, t| {
                activated(d, "{2}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.egg, n: 1 }]);
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Egg"), vec![], vec![Effect::RevealUntilCreatureOntoBattlefield]);
            },
        ),
        "Palani's Hatcher" => s(
            &[
                "Other Dinosaurs you control have haste.",
                "When this creature enters, create two 0/1 green Dinosaur Egg creature tokens.",
                "At the beginning of combat on your turn, if you control one or more Eggs, sacrifice an Egg, then create a 3/3 green Dinosaur creature token.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourSubtype("Dinosaur"), false, Keywords::HASTE);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.dinosaur_egg, n: 2 }]);
                let hatch = vec![Effect::SacrificeYourSubtype("Egg"), Effect::CreateToken { who: Who::You, def: t.dinosaur_3, n: 1 }];
                conditional(d, When::BeginCombatYourTurn, Condition::ControlSubtypeAtLeast("Egg", 1), vec![], hatch);
            },
        ),
        "Moonstone Eulogist" => s(
            &[
                "Whenever a creature an opponent controls dies, you create a Blood token.",
                "Whenever you sacrifice an artifact, put a +1/+1 counter on this creature and you gain 1 life.",
            ],
            |d, t| {
                on(d, When::OpponentCreatureDies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.blood, n: 1 }]);
                on(d, When::YouSacrificeArtifact, vec![], vec![Effect::CountersSelf { n: 1 }, Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        "Simic Ascendancy" => s(
            &[
                "{1}{G}{U}: Put a +1/+1 counter on target creature you control.",
                "Whenever one or more +1/+1 counters are put on a creature you control, put that many growth counters on this enchantment.",
                "At the beginning of your upkeep, if this enchantment has twenty or more growth counters on it, you win the game.",
            ],
            |d, _| {
                activated(d, "{1}{G}{U}", false, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                on(d, When::PlusCountersOnYourCreature, vec![], vec![Effect::KindCountersSelfAmount]);
                let twenty = Condition::SourceKindCountersAtLeast(20);
                conditional(d, When::Upkeep { your_turn_only: true }, twenty, vec![], vec![Effect::WinTheGame]);
            },
        ),
        // ---- Core: triggers, batch 33 (Zurgo: Kinbinding, on d3's scale; token 112) ----
        "Kinbinding" => s(
            &[
                "Creatures you control get +X/+X, where X is the number of creatures that entered the battlefield under your control this turn.",
                "At the beginning of combat on your turn, create a 1/1 green and white Kithkin creature token.",
            ],
            |d, t| {
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: Some(Scale::PerCreatureEnteredUnderYourControlThisTurn),
                    scope: Scope::YourCreatures,
                    your_turn_only: false,
                    condition: None,
                    power: 1,
                    toughness: 1,
                    keywords: Keywords::NONE,
                    set_colors: None,
                    becomes_land: false,
                });
                on(d, When::BeginCombatYourTurn, vec![], vec![Effect::CreateToken { who: Who::You, def: t.kithkin, n: 1 }]);
            },
        ),
        // ---- Batch 34 (idea decks: Kenrith, Sephiroth, Tifa) ----
        "Kenrith, the Returned King" => s(
            &[
                "{R}: All creatures gain trample and haste until end of turn.",
                "{1}{G}: Put a +1/+1 counter on target creature.",
                "{2}{W}: Target player gains 5 life.",
                "{3}{U}: Target player draws a card.",
                "{4}{B}: Put target creature card from a graveyard onto the battlefield under its owner's control.",
            ],
            |d, _| {
                let k = Keywords::TRAMPLE.with(Keywords::HASTE);
                let all = vec![Effect::GrantAll { who: Who::You, keywords: k }, Effect::GrantAll { who: Who::EachOpponent, keywords: k }];
                activated(d, "{R}", false, vec![], all);
                activated(d, "{1}{G}", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                activated(d, "{2}{W}", false, vec![Filter::PLAYER], vec![Effect::GainLife { who: Who::TargetPlayer(0), n: 5 }]);
                activated(d, "{3}{U}", false, vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 1 }]);
                let card = graveyard_cards(true, Controller::Any);
                activated(d, "{4}{B}", false, vec![card], vec![Effect::ReanimateUnderOwner(0)]);
            },
        ),
        "Imperial Seal" => s(&["Search your library for a card, then shuffle and put that card on top. You lose 2 life."], |d, _| {
            spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Top), Effect::LoseLife { who: Who::You, n: 2 }])
        }),
        "Gamble" => s(
            &["Search your library for a card, put that card into your hand, discard a card at random, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Hand), Effect::DiscardAtRandom { who: Who::You, n: 1 }]),
        ),
        "Wheel of Fortune" => s(&["Each player discards their hand, then draws seven cards."], |d, _| {
            spell(d, vec![], vec![Effect::EachPlayerDiscardsHandThenDraws(7)])
        }),
        "Summoner's Pact" => s(
            &[
                "Search your library for a green creature card, reveal it, put it into your hand, then shuffle.",
                "At the beginning of your next upkeep, pay {2}{G}{G}. If you don't, you lose the game.",
            ],
            |d, _| {
                let trigger = d.triggers.len();
                let green = search(SearchFor::ColoredCreatureMvAtMost(4, u32::MAX), SearchTo::Hand);
                spell(d, vec![], vec![green, Effect::DelayedAtYourNextUpkeep { trigger }]);
                let cost = ManaCost::parse("{2}{G}{G}").expect("a mana cost");
                on(d, When::Never, vec![], vec![Effect::PayOrLoseGame(cost)]);
            },
        ),
        "Overprotect" => s(
            &["Target creature you control gets +3/+3 and gains trample, hexproof, and indestructible until end of turn."],
            |d, _| {
                let k = Keywords::TRAMPLE.with(Keywords::HEXPROOF).with(Keywords::INDESTRUCTIBLE);
                spell(d, vec![YOUR_CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 3 }, Effect::Grant { slot: 0, keywords: k }]);
            },
        ),
        "Tamiyo's Safekeeping" => s(
            &["Target permanent you control gains hexproof and indestructible until end of turn. You gain 2 life."],
            |d, _| {
                let yours = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let k = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                spell(d, vec![yours], vec![Effect::Grant { slot: 0, keywords: k }, Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        "Tyvar's Stand" => s(
            &["Target creature you control gets +X/+X and gains hexproof and indestructible until end of turn."],
            |d, _| {
                let k = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                spell(d, vec![YOUR_CREATURE], vec![Effect::PumpXXAndGrant { slot: 0, keywords: k }]);
            },
        ),
        // ---- Batch 35 (idea decks: Kenrith, Tifa, Sephiroth) ----
        "Thassa's Oracle" => s(
            &["When this creature enters, look at the top X cards of your library, where X is your devotion to blue. Put up to one of them on top of your library and the rest on the bottom of your library in a random order. If X is greater than or equal to the number of cards in your library, you win the game."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::LookTopDevotionToBlueWinIfAtLeastLibrary]),
        ),
        "Springbloom Druid" => s(
            &["When this creature enters, you may sacrifice a land. If you do, search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| {
                let two = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Battlefield { tapped: true }, n: 2, kicked_n: None };
                on(d, When::Enters, vec![], vec![Effect::MaySacrificeLand, two]);
            },
        ),
        "Demonic Consultation" => s(
            &["Choose a card name. Exile the top six cards of your library, then reveal cards from the top of your library until you reveal a card with the chosen name. Put that card into your hand and exile all other cards revealed this way."],
            |d, _| spell(d, vec![], vec![Effect::DemonicConsultation]),
        ),
        "Ravenous Squirrel" => s(
            &[
                "Whenever you sacrifice an artifact or creature, put a +1/+1 counter on this creature.",
                "{1}{B}{G}, Sacrifice an artifact or creature: You gain 1 life and draw a card.",
            ],
            |d, _| {
                on(d, When::YouSacrificeArtifactOrCreature, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let n = activated(d, "{1}{B}{G}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }, draw(1)]);
                d.activated[n].sacrifice_artifact_or_creature = true;
            },
        ),
        "Delney, Streetwise Lookout" => s(
            &[
                "Creatures you control with power 2 or less can't be blocked by creatures with power 3 or greater.",
                "If a triggered ability of a creature you control with power 2 or less triggers, that ability triggers an additional time.",
            ],
            |d, _| {
                d.mana_ext.small_creatures_evade_big = true;
                d.doubles_triggers_of = Some(TriggerDoubler::CreaturePowerAtMost(2));
            },
        ),
        "Horizon Explorer" => s(
            &["Lands you control enter untapped.", "Whenever you attack a player, create a Lander token."],
            |d, t| {
                d.mana_ext.your_lands_enter_untapped = true;
                on(d, When::YouAttack, vec![], vec![Effect::CreateToken { who: Who::You, def: t.lander, n: 1 }]);
                // Once for each player attacked (multiplayer, game/mp_pa.rs).
                d.mp_pa.attack_a_player_trigger = Some(d.triggers.len() - 1);
            },
        ),
        // ---- Core: triggers, batch 37 ----
        "Vanquisher's Banner" => s(
            &[
                "As this artifact enters, choose a creature type.",
                "Creatures you control of the chosen type get +1/+1.",
                "Whenever you cast a creature spell of the chosen type, draw a card.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                static_on(d, Scope::YourCreaturesOfChosenType, false, Keywords::NONE);
                let n = d.statics.len() - 1;
                d.statics[n].power = 1;
                d.statics[n].toughness = 1;
                on(d, When::YouCastCreatureOfChosenType, vec![], vec![draw(1)]);
            },
        ),
        // ---- Core: triggers, batch 38 ----
        "Case of the Ransacked Lab" => s(
            &[
                "Instant and sorcery spells you cast cost {1} less to cast.",
                "To solve \u{2014} You've cast four or more instant and sorcery spells this turn.",
                "Solved \u{2014} Whenever you cast an instant or sorcery spell, draw a card.",
            ],
            |d, _| {
                d.mana_ext.instant_sorcery_discount = 1;
                let to_solve = Condition::Both(
                    Box::new(Condition::CaseUnsolved),
                    Box::new(Condition::InstantsSorceriesCastThisTurnAtLeast(4)),
                );
                conditional(d, When::EndStep { your_turn_only: true }, to_solve, vec![], vec![Effect::SolveCase]);
                conditional(d, When::YouCastInstantOrSorcery, Condition::CaseSolved, vec![], vec![draw(1)]);
            },
        ),
        "Briarbridge Patrol" => s(
            &[
                "Whenever this creature deals damage to one or more creatures, investigate.",
                "At the beginning of each end step, if you sacrificed three or more Clues this turn, you may put a creature card from your hand onto the battlefield.",
            ],
            |d, t| {
                on(d, When::DealsDamageToOneOrMoreCreatures, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
                conditional(
                    d,
                    When::EndStep { your_turn_only: false },
                    Condition::SacrificedCluesThisTurnAtLeast(3),
                    vec![],
                    vec![Effect::MayPutCreatureFromHand],
                );
            },
        ),
        "Raggadragga, Goreguts Boss" => s(
            &[
                "Each creature you control with a mana ability gets +2/+2.",
                "Whenever a creature you control with a mana ability attacks, untap it.",
                "Whenever you cast a spell, if at least seven mana was spent to cast it, untap target creature. It gets +7/+7 and gains trample until end of turn.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreaturesWithManaAbility, false, Keywords::NONE);
                let n = d.statics.len() - 1;
                d.statics[n].power = 2;
                d.statics[n].toughness = 2;
                on(d, When::CreatureYouControlWithManaAbilityAttacks, vec![], vec![Effect::UntapExtra]);
                conditional(
                    d,
                    When::YouCast,
                    Condition::ManaSpentToCastAtLeast(7),
                    vec![CREATURE],
                    vec![
                        Effect::UntapTarget(0),
                        Effect::Pump { slot: 0, power: 7, toughness: 7 },
                        Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                    ],
                );
            },
        ),
        // ---- Core: triggers, batch 39 ----
        "End-Blaze Epiphany" => s(
            &["End-Blaze Epiphany deals X damage to target creature. When that creature dies this turn, exile a number of cards from the top of your library equal to its power, then choose a card exiled this way. Until the end of your next turn, you may play that card."],
            |d, _| {
                let n = d.triggers.len();
                spell(
                    d,
                    vec![CREATURE],
                    vec![
                        Effect::DamageX { to: Recipient::Target(0) },
                        Effect::DelayedWhenSlotDiesThisTurn { slot: 0, trigger: n },
                    ],
                );
                on(d, When::Never, vec![], vec![Effect::ExileTopAmountChooseOnePlayableUntilYourNextTurn]);
            },
        ),
        // ---- Core: triggers, batch 40 (idea decks: artifact and enchantment casts, artifact combat damage, color-gated grants, deaths) ----
        "Cathars' Crusade" => s(
            &["Whenever a creature you control enters, put a +1/+1 counter on each creature you control."],
            // An enchantment: "a creature you control" is always another permanent.
            |d, _| on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]),
        ),
        "Juniper Order Ranger" => s(
            &["Whenever another creature you control enters, put a +1/+1 counter on that creature and a +1/+1 counter on this creature."],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                on(
                    d,
                    When::AnotherCreatureYouControlEnters,
                    vec![that],
                    vec![Effect::Counters { slot: 0, n: 1 }, Effect::CountersSelf { n: 1 }],
                );
            },
        ),
        "Adeline, Resplendent Cathar" => s(
            &[
                "Adeline's power is equal to the number of creatures you control.",
                "Whenever you attack, for each opponent, create a 1/1 white Human creature token that's tapped and attacking that player or a planeswalker they control.",
            ],
            |d, t| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.scale = Some(Scale::PerCreatureYouControl);
                // One Human for each opponent, attacking them (game/mp_pa.rs; 1v1: one).
                let humans = bolt_core::MpPaEffect::TokenAttackingEachOpponent(t.human);
                on(d, When::YouAttack, vec![], vec![Effect::LaneMpPa(humans)]);
            },
        ),
        "Alela, Artful Provocateur" => s(
            &[
                "Other creatures you control with flying get +1/+0.",
                "Whenever you cast an artifact or enchantment spell, create a 1/1 blue Faerie creature token with flying.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourFliers, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").power = 1;
                on(d, When::YouCastArtifactOrEnchantment, vec![], vec![Effect::CreateToken { who: Who::You, def: t.faerie, n: 1 }]);
            },
        ),
        "Sharding Sphinx" => s(
            &["Whenever an artifact creature you control deals combat damage to a player, you may create a 1/1 blue Thopter artifact creature token with flying."],
            |d, t| {
                let thopter = Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 };
                may(d, When::YourArtifactCreatureDealsCombatDamageToPlayer, vec![], vec![thopter]);
            },
        ),
        "Thopter Spy Network" => s(
            &[
                "At the beginning of your upkeep, if you control an artifact, create a 1/1 colorless Thopter artifact creature token with flying.",
                "Whenever one or more artifact creatures you control deal combat damage to a player, draw a card.",
            ],
            |d, t| {
                let thopter = Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 };
                let upkeep = When::Upkeep { your_turn_only: true };
                conditional(d, upkeep, Condition::ControlArtifactsAtLeast(1), vec![], vec![thopter]);
                on(d, When::YourArtifactCreaturesDealCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        "Helm of the Ghastlord" => s(
            &[
                "Enchant creature",
                "As long as enchanted creature is blue, it gets +1/+1 and has \"Whenever this creature deals damage to an opponent, draw a card.\"",
                "As long as enchanted creature is black, it gets +1/+1 and has \"Whenever this creature deals damage to an opponent, that player discards a card.\"",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                for color in [1, 2] {
                    attached(d, false, 1, 1, Keywords::NONE);
                    d.statics.last_mut().expect("just added").condition = Some(StaticCondition::AttachedIsColor(color));
                }
                // The granted triggers, controlled by the creature's controller (see the When).
                on(d, When::EnchantedOfColorDealsDamageToOpponent(1), vec![], vec![draw(1)]);
                let discard = Effect::Discard { who: Who::ThatPlayer, n: 1 }; // the player it damaged
                on(d, When::EnchantedOfColorDealsDamageToOpponent(2), vec![], vec![discard]);
            },
        ),
        "Lifeline" => s(
            &["Whenever a creature dies, if another creature is on the battlefield, return the first card to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                let it = Filter { triggering: true, ..graveyard_cards(true, Controller::Any) };
                conditional(
                    d,
                    When::AnotherCreatureDiesIt,
                    Condition::CreatureOnBattlefield,
                    vec![it],
                    vec![Effect::ReturnSlotAtNextEndStep(0)],
                );
            },
        ),
        // ---- Core: triggers, batch 41 (idea decks: Sythis, Ratadrabik, Baylen; the Ring) ----
        "Nazgûl" => s(
            &[
                "When this creature enters, the Ring tempts you.",
                "Whenever the Ring tempts you, put a +1/+1 counter on each Wraith you control.",
                "A deck can have up to nine cards named Nazgûl.",
            ],
            |d, _| {
                // The deck-building line does nothing in a game.
                on(d, When::Enters, vec![], vec![Effect::Subsystem(bolt_core::effect::SubsystemEffect::RingTempts)]);
                on(d, When::RingTemptsYou, vec![], vec![Effect::CountersOnYourSubtype("Wraith")]);
            },
        ),
        "Boromir, Warden of the Tower" => s(
            &[
                "Whenever an opponent casts a spell, if no mana was spent to cast it, counter that spell.",
                "Sacrifice Boromir: Creatures you control gain indestructible until end of turn. The Ring tempts you.",
            ],
            |d, _| {
                on(d, When::OpponentCastsWithNoManaSpent, vec![], vec![Effect::CounterExtra]);
                let effects = vec![Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE }, Effect::Subsystem(bolt_core::effect::SubsystemEffect::RingTempts)];
                let n = activated(d, "", false, vec![], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Gleaming Splendor" => s(
            &[
                "Whenever an opponent draws their second card each turn, you create a Treasure token.",
                "{2}{W}: Two target players each draw a card.",
            ],
            |d, t| {
                on(d, When::OpponentDrawsSecond, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                // 1v1: two different target players are both players (untargeted, as before).
                let both = vec![Effect::Draw { who: Who::You, n: 1 }, Effect::Draw { who: Who::EachOpponent, n: 1 }];
                let n = activated(d, "{2}{W}", false, vec![], both);
                // More than two players: two different target players (lane PD's per-player
                // slots), each draws (`CardDef::mp_mb`).
                let player = Filter { lp_pd_slot: bolt_core::LpPdSlot::Each, ..Filter::PLAYER };
                let draws = vec![Effect::Draw { who: Who::TargetPlayer(0), n: 1 }, Effect::Draw { who: Who::TargetPlayer(1), n: 1 }];
                let mut mp = d.activated[n].clone();
                mp.ability = Ability::new(vec![player, player], draws);
                d.mp_mb.activated = vec![mp];
            },
        ),
        "Cruel Celebrant" => s(
            &["Whenever this creature or another creature or planeswalker you control dies, each opponent loses 1 life and you gain 1 life."],
            |d, _| {
                for when in [When::Dies, When::AnotherCreatureYouControlDies, When::PlaneswalkerYouControlDies] {
                    on(d, when, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }]);
                }
            },
        ),
        "Lotho, Corrupt Shirriff" => s(
            &["Whenever a player casts their second spell each turn, you lose 1 life and create a Treasure token."],
            |d, t| {
                let effects = vec![Effect::LoseLife { who: Who::You, n: 1 }, Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }];
                on(d, When::PlayerCastsSecondSpell, vec![], effects);
            },
        ),
        "Cadira, Caller of the Small" => s(
            &["Whenever Cadira deals combat damage to a player, for each token you control, create a 1/1 white Rabbit creature token."],
            |d, t| on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateTokensPerTokenYouControl { def: t.rabbit }]),
        ),
        "Knuckles the Echidna" => s(
            &[
                "Whenever one or more creatures you control deal combat damage to a player, create a Treasure token.",
                "Treasure Hunter — At the beginning of your upkeep, if you control thirty or more artifacts, you win the game.",
            ],
            |d, t| {
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                let upkeep = When::Upkeep { your_turn_only: true };
                conditional(d, upkeep, Condition::ControlArtifactsAtLeast(30), vec![], vec![Effect::WinTheGame]);
            },
        ),
        "Rosie Cotton of South Lane" => s(
            &[
                "When Rosie Cotton enters, create a Food token.",
                "Whenever you create a token, put a +1/+1 counter on target creature you control other than Rosie Cotton.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                // Each token you create enters under your control.
                let other = Filter { other: true, ..YOUR_CREATURE };
                on(d, When::TokenYouControlEnters, vec![other], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // ---- Batch 42 (idea decks: Rocco, Y'shtola, Tymna + Tana, Alela; existing pieces) ----
        "Starscape Cleric" => s(
            &["Offspring {2}{B}", "This creature can't block.", "Whenever you gain life, each opponent loses 1 life."],
            |d, _| {
                d.offspring = ManaCost::parse("{2}{B}");
                d.cant_block = true;
                on(d, When::YouGainLife, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }]);
            },
        ),
        "Mai, Scornful Striker" => s(&["Whenever a player casts a noncreature spell, they lose 2 life."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::LoseLife { who: Who::You, n: 2 }]);
            on(d, When::OpponentCastsNoncreature, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }]);
        }),
        "Kambal, Consul of Allocation" => s(
            &["Whenever an opponent casts a noncreature spell, that player loses 2 life and you gain 2 life."],
            |d, _| {
                let effects = vec![Effect::LoseLife { who: Who::ThatPlayer, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }];
                on(d, When::OpponentCastsNoncreature, vec![], effects);
            },
        ),
        "Luminarch Aspirant" => s(
            &["At the beginning of combat on your turn, put a +1/+1 counter on target creature you control."],
            |d, _| on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
        ),
        "Tana, the Bloodsower" => s(
            &["Whenever Tana deals combat damage to a player, create that many 1/1 green Saproling creature tokens.", "Partner"],
            |d, t| on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateTokensAmount { def: t.saproling }]),
        ),
        "Reconnaissance Mission" => s(
            &["Whenever a creature you control deals combat damage to a player, you may draw a card.", "Cycling {2}"],
            |d, _| {
                may(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                cycling(d, "{2}");
            },
        ),
        "Tymna the Weaver" => s(
            &[
                "At the beginning of each of your postcombat main phases, you may pay X life, where X is the number of opponents that were dealt combat damage this turn. If you do, draw X cards.",
                "Partner",
            ],
            |d, _| {
                // 1v1: X is 1 when the opponent was dealt combat damage this turn, else the trigger
                // does nothing.
                let dealt = Condition::OpponentDealtCombatDamageThisTurn;
                conditional(d, When::PostcombatMainYourTurn, dealt, vec![], vec![Effect::MayPayLife(1), draw(1)]);
            },
        ),
        "Lifecrafter's Bestiary" => s(
            &[
                "At the beginning of your upkeep, scry 1.",
                "Whenever you cast a creature spell, you may pay {G}. If you do, draw a card.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Scry { n: 1 }]);
                let pay = Effect::MayPay(ManaCost::parse("{G}").expect("a mana cost"));
                on(d, When::YouCastCreature, vec![], vec![pay, draw(1)]);
            },
        ),
        // ---- Core: triggers, batch 43 (idea decks: Y'shtola, Rocco, Alela, Prosper, Dakkon; batched token entries) ----
        "Y'shtola, Night's Blessed" => s(
            &[
                "At the beginning of each end step, if a player lost 4 or more life this turn, you draw a card.",
                "Whenever you cast a noncreature spell with mana value 3 or greater, Y'shtola deals 2 damage to each opponent and you gain 2 life.",
            ],
            |d, _| {
                let lost = Condition::PlayerLostLifeThisTurnAtLeast(4);
                conditional(d, When::EndStep { your_turn_only: false }, lost, vec![], vec![draw(1)]);
                let drain = vec![damage(2, Recipient::EachOpponent), Effect::GainLife { who: Who::You, n: 2 }];
                on(d, When::YouCastNoncreatureMvAtLeast(3), vec![], drain);
            },
        ),
        "Uncover the Moon-Letters" => s(
            &["Whenever you cast a noncreature spell, you may draw X cards, where X is the amount of mana spent to cast that spell. If you do, discard two cards."],
            |d, _| may(d, When::YouCastNoncreatureManaSpent, vec![], vec![Effect::DrawAmount, discard(2)]),
        ),
        "Thopter Assembly" => s(
            &["At the beginning of your upkeep, if you control no Thopters other than this creature, return this creature to its owner's hand and create five 1/1 colorless Thopter artifact creature tokens with flying."],
            |d, t| {
                let alone = Condition::ControlNoOtherSubtype("Thopter");
                let effects = vec![Effect::BounceSelf, Effect::CreateToken { who: Who::You, def: t.thopter, n: 5 }];
                conditional(d, When::Upkeep { your_turn_only: true }, alone, vec![], effects);
            },
        ),
        "Nihil Spellbomb" => s(
            &[
                "{T}, Sacrifice this artifact: Exile target player's graveyard.",
                "When this artifact is put into a graveyard from the battlefield, you may pay {B}. If you do, draw a card.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![Filter::PLAYER], vec![Effect::ExileGraveyard { who: Who::TargetPlayer(0) }]);
                d.activated[n].sacrifice_self = true;
                let pay = Effect::MayPay(ManaCost::parse("{B}").expect("a mana cost"));
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![pay, draw(1)]);
            },
        ),
        "Crime Novelist" => s(
            &["Whenever you sacrifice an artifact, put a +1/+1 counter on this creature and add {R}."],
            |d, _| {
                let effects = vec![Effect::CountersSelf { n: 1 }, Effect::AddMana { color: Color::Red, n: 1 }];
                on(d, When::YouSacrificeArtifact, vec![], effects);
            },
        ),
        "Smaug, Wicked Worm" => s(
            &[
                "When Smaug enters, create X tapped Treasure tokens, where X is the number of artifacts your opponents control.",
                "Whenever you cast a spell, if mana from a Treasure was spent to cast it, you draw a card and lose 1 life.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateTappedTokensPerOpponentArtifact { def: t.treasure }]);
                let effects = vec![Effect::StopUnlessTreasureManaSpentOnExtra, draw(1), Effect::LoseLife { who: Who::You, n: 1 }];
                on(d, When::YouCast, vec![], effects);
            },
        ),
        "Twilight Drover" => s(
            &[
                "Whenever a creature token leaves the battlefield, put a +1/+1 counter on this creature.",
                "{2}{W}, Remove a +1/+1 counter from this creature: Create two 1/1 white Spirit creature tokens with flying.",
            ],
            |d, t| {
                on(d, When::CreatureTokenLeavesBattlefield, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let n = activated(d, "{2}{W}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 2 }]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        // ---- Core: triggers, batch 44 (idea decks: Sythis, Baylen, Y'shtola, Prosper; tokens 126, 128-130) ----
        "Soaring Lightbringer" => s(
            &[
                "Other enchantment creatures you control have flying.",
                "Whenever you attack a player, create a 1/1 white Glimmer enchantment creature token that's tapped and attacking that player.",
            ],
            |d, t| {
                // Flying on a noncreature enchantment does nothing, so "your other enchantments" is the same.
                static_on(d, Scope::OtherYourEnchantments, false, Keywords::FLYING);
                // Once for each player attacked, the Glimmer attacking them (game/mp_pa.rs).
                on(d, When::YouAttack, vec![], vec![Effect::CreateTokensTappedAndAttacking { def: t.glimmer, n: 1 }]);
                d.mp_pa.attack_a_player_trigger = Some(d.triggers.len() - 1);
            },
        ),
        "Hermes, Overseer of Elpis" => s(
            &[
                "Whenever you cast a noncreature spell, create a 1/1 blue Bird creature token with flying and vigilance.",
                "Whenever you attack with one or more Birds, scry 2.",
            ],
            |d, t| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::CreateToken { who: Who::You, def: t.bird_flying_vigilance, n: 1 }]);
                on(d, When::YouAttackWithSubtype("Bird"), vec![], vec![Effect::Scry { n: 2 }]);
            },
        ),
        "Charismatic Conqueror" => s(
            &["Whenever an artifact or creature an opponent controls enters untapped, they may tap that permanent. If they don't, you create a 1/1 white Vampire creature token with lifelink."],
            |d, t| {
                let ask = Effect::ExtrasControllerMayTapElseToken { def: t.vampire_lifelink };
                on(d, When::ArtifactOrCreatureOpponentControlsEntersUntapped, vec![], vec![ask]);
            },
        ),
        "Laelia, the Blade Reforged" => s(
            &[
                "Whenever Laelia attacks, exile the top card of your library. You may play that card this turn.",
                "Whenever one or more cards are put into exile from your library and/or your graveyard, put a +1/+1 counter on Laelia.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
                on(d, When::CardsExiledFromYourLibraryOrGraveyard, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // ---- Core: triggers, batch 45 (Vaevictis handbacks from d3) ----
        "Goldspan Dragon" => s(
            &[
                "Whenever this creature attacks or becomes the target of a spell, create a Treasure token.",
                "Treasures you control have \"{T}, Sacrifice this artifact: Add two mana of any one color.\"",
            ],
            |d, t| {
                for when in [When::Attacks, When::BecomesTargetOfSpell] {
                    on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                }
                d.mana_ext.treasures_add_two_at_level = 1; // d1's two-mana Treasures, always
            },
        ),
        // ---- Core: triggers, batch 46 (idea decks: Y'shtola, Rocco) ----
        "G'raha Tia, Scion Reborn" => s(
            &["Throw Wide the Gates — Whenever you cast a noncreature spell, you may pay X life, where X is that spell's mana value. If you do, create a 1/1 colorless Hero creature token and put X +1/+1 counters on it. Do this only once each turn."],
            |d, t| {
                let effects = vec![
                    Effect::StopIfDoneThisTurn,
                    Effect::MayPayLifeAmount,
                    Effect::MarkDoneThisTurn,
                    Effect::CreateTokenWithCountersAmount { def: t.hero },
                ];
                on(d, When::YouCastNoncreatureMv, vec![], effects);
            },
        ),
        "Fecundity" => s(
            &["Whenever a creature dies, that creature's controller may draw a card."],
            |d, _| on(d, When::AnotherCreatureDiesIt, vec![], vec![Effect::ExtrasControllerMayDraw]),
        ),
        "Angelic Renewal" => s(
            &["Whenever a creature is put into your graveyard from the battlefield, you may sacrifice this enchantment. If you do, return that card to the battlefield."],
            |d, _| {
                let it = Filter { triggering: true, ..graveyard_cards(true, Controller::Any) };
                may(d, When::CreatureToYourGraveyardFromBattlefieldIt, vec![it], vec![Effect::SacrificeSource, Effect::Reanimate(0)]);
            },
        ),
        // ---- Core: triggers, batch 47 (discover) ----
        "Dinosaur Egg" => s(
            &[
                "Evolve",
                "When this creature dies, you may discover X, where X is its toughness.",
            ],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![Effect::Evolve(0)]);
                may(d, When::Dies, vec![], vec![Effect::DiscoverSourceToughness]);
            },
        ),
        "Fandaniel, Telophoroi Ascian" => s(
            &[
                "Whenever you cast an instant or sorcery spell, surveil 1.",
                "At the beginning of your end step, each opponent may sacrifice a nontoken creature of their choice. Each opponent who doesn't loses 2 life for each instant and sorcery card in your graveyard.",
            ],
            |d, _| {
                on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::Surveil { n: 1 }]);
                let end = When::EndStep { your_turn_only: true };
                on(d, end, vec![], vec![Effect::OpponentMaySacrificeNontokenCreatureElseLose { per: 2 }]);
            },
        ),
        "Passionate Archaeologist" => s(
            &["Commander creatures you own have \"Whenever you cast a spell from exile, this creature deals damage equal to that spell's mana value to target opponent.\""],
            |d, _| {
                on(d, When::YouCastSpellFromExile, vec![opponent_player()], vec![Effect::DamageEqualExtrasManaValue(0)]);
                d.subsystems.commanders_have_trigger = Some(d.triggers.len() - 1);
            },
        ),
        "Wizard's Staff" => s(
            &[
                "Equipped creature has prowess.",
                "If a triggered ability of equipped creature triggers, that ability triggers an additional time.",
                "Equip Wizard {1}",
                "Equip {3}",
            ],
            |d, _| {
                // Prowess as the Equipment's trigger on the attached creature (a no-op unattached).
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpAttached { power: 1, toughness: 1 }]);
                d.doubles_triggers_of = Some(TriggerDoubler::EquippedCreature);
                let wizard = Filter { subtype: Some("Wizard"), ..YOUR_CREATURE };
                let n = activated(d, "{1}", false, vec![wizard], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
                equip(d, "{3}");
            },
        ),
        "Talion, the Kindly Lord" => s(
            &[
                "As Talion enters, choose a number between 1 and 10.",
                "Whenever an opponent casts a spell with mana value, power, or toughness equal to the chosen number, that player loses 2 life and you draw a card.",
            ],
            |d, _| {
                d.choose_number = Some((1, 10));
                let lose = Effect::LoseLife { who: Who::ThatPlayer, n: 2 };
                on(d, When::OpponentCastsChosenNumber, vec![], vec![lose, draw(1)]);
            },
        ),
        // ---- Core: triggers, batch 49 (battles: Sieges, defense counters, attacking a battle) ----
        "Invasion of Arcavios // Invocation of the Founders" => s(
            &[
                "When this Siege enters, search your library, graveyard, and/or outside the game for an instant or sorcery card you own, reveal it, and put it into your hand. If you search your library this way, shuffle.",
                "Back: Whenever you cast an instant or sorcery spell from your hand, you may copy that spell. You may choose new targets for the copy.",
            ],
            |d, _| {
                siege_battle(d, 7);
                // Nothing is outside the game in a Bolt game: the library or the graveyard.
                on(d, When::Enters, vec![], vec![Effect::SearchLibraryOrGraveyardInstantOrSorcery]);
                let b = d.back.as_mut().expect("Invocation of the Founders");
                may(b, When::YouCastInstantOrSorceryFromHand, vec![], vec![Effect::CopySpellNewTargets]);
            },
        ),
        // ---- round 7: Atla and Raggadragga ----
        "Irregular Cohort" => s(
            &["Changeling", "When this creature enters, create a 2/2 colorless Shapeshifter creature token with changeling."],
            |d, t| {
                d.changeling = true;
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.shapeshifter_changeling_2, n: 1 }]);
            },
        ),
        "Invasion of Ikoria // Zilortha, Apex of Ikoria" => s(
            &[
                "When this Siege enters, search your library and/or graveyard for a non-Human creature card with mana value X or less and put it onto the battlefield. If you search your library this way, shuffle.",
                "Back: For each non-Human creature you control, you may have that creature assign its combat damage as though it weren't blocked.",
            ],
            |d, _| {
                siege_battle(d, 6);
                on(d, When::Enters, vec![], vec![Effect::NonHumanCreatureFromLibraryOrGraveyardMvAtMostSourceX]);
                let b = d.back.as_mut().expect("Zilortha, Apex of Ikoria");
                b.zones.nonhuman_assign_as_unblocked = true;
            },
        ),
        "Spawning Pit" => s(
            &[
                "Sacrifice a creature: Put a charge counter on this artifact.",
                "{1}, Remove two charge counters from this artifact: Create a 2/2 colorless Spawn artifact creature token.",
            ],
            |d, t| {
                let n = activated(d, "", false, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].sacrifice_creature = true;
                let spawn = Effect::CreateToken { who: Who::You, def: t.spawn_artifact_2, n: 1 };
                let n = activated(d, "{1}", false, vec![], vec![spawn]);
                d.activated[n].remove_kind_counters = 2;
            },
        ),
        "Turntimber Symbiosis // Turntimber, Serpentine Wood" => s(
            &[
                "Look at the top seven cards of your library. You may put a creature card from among them onto the battlefield. If that card has mana value 3 or less, it enters with three additional +1/+1 counters on it. Put the rest on the bottom of your library in a random order.",
                "Back: As this land enters, you may pay 3 life. If you don't, it enters tapped.",
                "Back: {T}: Add {G}.",
            ],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 7,
                    pick: Pick::CreaturePowerAtMost(i32::MAX),
                    chosen_to: LookTo::BattlefieldThreeCountersIfMvAtMost3,
                    rest_to: LookRest::BottomRandom,
                };
                spell(d, vec![], vec![look]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Turntimber, Serpentine Wood");
                b.shock_land = true;
                b.zones.shock_life = 3;
                b.mana = Some(ManaSource::of(&[Color::Green]));
            },
        ),
        _ => None,
    }
}

/// "Cycling {cost}": "{cost}, Discard this card: Draw a card." from your hand.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

/// "target opponent"
fn opponent_player() -> Filter {
    Filter::PLAYER.controlled_by(Controller::Opponent)
}

const SHOCK_LAND: &[&str] = &["As this land enters, you may pay 2 life. If you don't, it enters tapped."];

/// A shock land: taps for either of its two basic types' colors.
fn shock_land(d: &mut CardDef, a: Color, b: Color) {
    d.mana = Some(ManaSource::of(&[a, b]));
    d.shock_land = true;
}

const FREE_WITH_COMMANDER: &str =
    "If you control a commander, you may cast this spell without paying its mana cost.";

fn free_with_commander(d: &mut CardDef) {
    d.alt_cost = Some((ManaCost::default(), 0));
    d.alt_cost_needs_commander = true;
}

/// "{T}: Add {C}." and "{A/B}, {T}: Add {A}{A}, {A}{B}, or {B}{B}." (the filter lands)
fn filter_land(d: &mut CardDef, cost: &str, a: Color, b: Color) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
    let ab = [a, b];
    d.paid_mana = Some((
        ManaCost::parse(cost).expect("a mana cost"),
        [ManaSource::of(&ab), ManaSource::of(&ab)],
    ));
}

const BATTLEBOND_LAND: &str = "This land enters tapped unless you have two or more opponents.";

/// "{T}: Add {C}." and "{T}: Add {A} or {B}. This deals 1 damage to you." (pain lands, Talismans)
fn pain_mana(d: &mut CardDef, a: Color, b: Color) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::of(&[a, b])
    });
    d.pain_colored = true;
}

/// This lane's scripted playgroup cards (checked against their text in `lib.rs`).
pub const PG_D2_SCRIPTED: &[&str] = &[
    // Core: triggers, batch 1
    "Lifeblood Hydra",
    "Mana Vault",
    "Howling Mine",
    "Loyal Drake",
    "Aetherflux Reservoir",
    "Hydroid Krasis",
    "Malakir Rebirth // Malakir Mire",
    "Breena, the Demagogue",
    "Burgeoning",
    // Core: triggers, batch 2
    "Reanimate",
    "Feed the Swarm",
    "Darkstar Augur",
    "Castle Locthwain",
    "Eldritch Pact",
    "Dark Deal",
    "Graveborn Muse",
    "Disciple of Bolas",
    "Darigaaz's Caldera",
    // Core: triggers, batch 3
    "Sanguine Bond",
    "Vito, Thorn of the Dusk Rose",
    "Defiant Bloodlord",
    "Pitiless Plunderer",
    "Elas il-Kor, Sadistic Pilgrim",
    "Undead Augur",
    "Disciple of the Vault",
    "Viridian Revel",
    "Feast of Sanity",
    "Shadowstorm Vizier",
    "Drake Haven",
    "Enchantress's Presence",
    "Argothian Enchantress",
    "Satyr Enchanter",
    "Mesa Enchantress",
    "Verduran Enchantress",
    "Sythis, Harvest's Hand",
    "Mirran Spy",
    "Revel in Riches",
    "Yahenni, Undying Partisan",
    "Herd Baloth",
    "Scurry Oak",
    "Vilis, Broker of Blood",
    // Core: triggers, batch 4
    "Hushbringer",
    "Doorkeeper Thrull",
    "Elesh Norn, Mother of Machines",
    "Harmonic Prodigy",
    // Core: triggers, batch 5
    "Mazirek, Kraul Death Priest",
    "Mirkwood Bats",
    "Al Bhed Salvagers",
    "Altar of the Brood",
    "Ivy Lane Denizen",
    "Wound Reflection",
    // Core: triggers, batch 6
    "Witherbloom Apprentice",
    "Glimpse of Nature",
    "Zenith Chronicler",
    "No Mercy",
    "Francisco, Fowl Marauder",
    "Syr Konrad, the Grim",
    "Species Specialist",
    "Bloodchief Ascension",
    "Cryptcaller Chariot",
    // Core: triggers, batch 7
    "Ghostly Pilferer",
    // Core: triggers, batch 9
    "Archmage Emeritus",
    "Lobber Crew",
    "Chandra's Spitfire",
    "Curiosity",
    "Ophidian Eye",
    // Core: triggers, batch 10
    "Witch of the Moors",
    "Felidar Sovereign",
    "Test of Endurance",
    "Pyrohemia",
    "Vizkopa Guildmage",
    "Amulet of Vigor",
    "Skittering Precursor",
    "It That Betrays",
    "Glaring Fleshraker",
    "Aurelia, the Warleader",
    "Ghyrson Starn, Kelermorph",
    "Graf Mole",
    // Core: triggers, batch 12
    "Sefris of the Hidden Ways",
    "Lunar Convocation",
    "Saffi Eriksdotter",
    // Core: triggers, batch 13
    "Sheoldred, Whispering One",
    "Necropotence",
    // Core: triggers, batch 14
    "Pact of Negation",
    "Sigil of the Empty Throne",
    "Summoning Station",
    // Core: triggers, batch 15
    "Ulvenwald Mysteries",
    "Fleeting Memories",
    // The Gitrog, Ravenous Ride
    "Demonic Tutor",
    "Exquisite Blood",
    "Goldvein Hydra",
    "Grave Pact",
    "Rotting Regisaur",
    "Voracious Hydra",
    "Daemogoth Titan",
    "Fleetfeather Sandals",
    "Lantern of the Lost",
    // Kaalia of the Vast
    "Blood Crypt",
    "Sacred Foundry",
    "Deadly Rollick",
    "Flawless Maneuver",
    "Fetid Heath",
    "Graven Cairns",
    "Dragonskull Summit",
    "Vampiric Tutor",
    "Luxury Suite",
    "Spectator Seating",
    "Talisman of Indulgence",
    "Talisman of Hierarchy",
    "Sulfurous Springs",
    "Mortify",
    "Pestilence Demon",
    "Akroma, Angel of Wrath",
    "Flagstones of Trokair",
    "Shinka, the Bloodsoaked Keep",
    // Henrika Domnathi
    "Diabolic Intent",
    "Cordial Vampire",
    "Sheoldred, the Apocalypse",
    "Diabolic Edict",
    "Diresight",
    "Kokusho, the Evening Star",
    // Korvold, Fae-Cursed King
    "Deserted Temple",
    "Rakdos Carnarium",
    "Savage Lands",
    "Shadowblood Ridge",
    "Soul's Fire",
    "Thrór's Map",
    // Damia, Sage of Stone
    "Rejuvenating Springs",
    "Morphic Pool",
    "Simic Signet",
    "Underground River",
    "Sunken Ruins",
    "Leyline of Anticipation",
    "Okina, Temple to the Grandfathers",
    // Raffine, Scheming Seer
    "Bitterbloom Bearer",
    "Queza, Augur of Agonies",
    "Vault of the Archangel",
    // Core: triggers, batch 16
    "Utvara Hellkite",
    "Well of Lost Dreams",
    "Hullbreaker Horror",
    "Call of the Ring",
    "Composer of Spring",
    "Oloro, Ageless Ascetic",
    "Angel of Destiny",
    "Bonus Round",
    "Ygra, Eater of All",
    "Mesmeric Orb",
    "Hallowed Haunting",
    "Palant\u{ed}r of Orthanc",
    "Panharmonicon",
    "Daring Sleuth // Bearer of Overwhelming Truths",
    "Currency Converter",
    "All Will Be One",
    "Basking Broodscale",
    "Moonstone, Harsh Mistress",
    "The Ozolith",
    "Enduring Tenacity",
    "Enduring Courage",
    "Field of the Dead",
    "Mystic Sanctuary",
    "Bontu the Glorified",
    "Mana Drain",
    "Beza, the Bounding Spring",
    "Tandem Lookout",
    "Rose Room Treasurer",
    "Sabotender",
    "Tannuk, Memorial Ensign",
    "Seasoned Dungeoneer",
    // Core: triggers, batch 30
    "Greedy Freebooter",
    "Bitterblossom",
    "Jadar, Ghoulcaller of Nephalia",
    "Ophiomancer",
    "Forsaken Miner",
    "Tifa Lockhart",
    "Bristly Bill, Spine Sower",
    "Mightform Harmonizer",
    "Skyclave Pick-Axe",
    "Staff of Titania",
    // Core: triggers, batch 31
    "Grothama, All-Devouring",
    "Ral, Storm Conduit",
    "Scythecat Cub",
    "Claim the Kingdom",
    "Sephiroth, Fabled SOLDIER // Sephiroth, One-Winged Angel",
    // Core: triggers, batch 32
    "Atla Palani, Nest Tender",
    "Palani's Hatcher",
    "Moonstone Eulogist",
    "Simic Ascendancy",
    // Core: triggers, batch 33
    "Kinbinding",
    // Batch 34
    "Kenrith, the Returned King",
    "Imperial Seal",
    "Gamble",
    "Wheel of Fortune",
    "Summoner's Pact",
    "Overprotect",
    "Tamiyo's Safekeeping",
    "Tyvar's Stand",
    // Batch 35
    "Thassa's Oracle",
    "Springbloom Druid",
    "Demonic Consultation",
    "Ravenous Squirrel",
    "Delney, Streetwise Lookout",
    "Horizon Explorer",
    // Core: triggers, batch 37
    "Vanquisher's Banner",
    // Core: triggers, batch 38
    "Case of the Ransacked Lab",
    "Briarbridge Patrol",
    "Raggadragga, Goreguts Boss",
    // Core: triggers, batch 39
    "End-Blaze Epiphany",
    // Core: triggers, batch 40
    "Cathars' Crusade",
    "Juniper Order Ranger",
    "Adeline, Resplendent Cathar",
    "Alela, Artful Provocateur",
    "Sharding Sphinx",
    "Thopter Spy Network",
    "Helm of the Ghastlord",
    "Lifeline",
    // Core: triggers, batch 41
    "Nazgûl",
    "Boromir, Warden of the Tower",
    "Gleaming Splendor",
    "Cruel Celebrant",
    "Lotho, Corrupt Shirriff",
    "Cadira, Caller of the Small",
    "Knuckles the Echidna",
    "Rosie Cotton of South Lane",
    // Batch 42
    "Starscape Cleric",
    "Mai, Scornful Striker",
    "Kambal, Consul of Allocation",
    "Luminarch Aspirant",
    "Tana, the Bloodsower",
    "Reconnaissance Mission",
    "Tymna the Weaver",
    "Lifecrafter's Bestiary",
    // Core: triggers, batch 43
    "Y'shtola, Night's Blessed",
    "Uncover the Moon-Letters",
    "Thopter Assembly",
    "Nihil Spellbomb",
    "Crime Novelist",
    "Smaug, Wicked Worm",
    "Twilight Drover",
    // Core: triggers, batch 44
    "Soaring Lightbringer",
    "Hermes, Overseer of Elpis",
    "Charismatic Conqueror",
    "Laelia, the Blade Reforged",
    // Core: triggers, batch 45
    "Goldspan Dragon",
    // Core: triggers, batch 46
    "G'raha Tia, Scion Reborn",
    "Fecundity",
    "Angelic Renewal",
    // Core: triggers, batch 47
    "Dinosaur Egg",
    "Fandaniel, Telophoroi Ascian",
    "Talion, the Kindly Lord",
    "Passionate Archaeologist",
    "Wizard's Staff",
    // Core: triggers, batch 49
    "Invasion of Arcavios // Invocation of the Founders",
    // round 7
    "Irregular Cohort",
    "Spawning Pit",
    "Invasion of Ikoria // Zilortha, Apex of Ikoria",
    "Turntimber Symbiosis // Turntimber, Serpentine Wood",
    // round 8
    "Warlock Class",
    "Duskwatch Recruiter // Krallenhorde Howler",
    "Rise of the Dread Marn",
    "Grim Hireling",
    "Henrika Domnathi // Henrika, Infernal Seer",
    "Liliana, Heretical Healer // Liliana, Defiant Necromancer",
    "Caretaker's Talent",
    "Treasure Nabber",
    "Change of Fortune",
    "Dragon Mage",
    "Necropolis Regent",
    "Celestial Mantle",
    "Olivia's Attendants",
    "Twilight Prophet",
    "Archaeomancer's Map",
    "Invasion of Theros // Ephara, Ever-Sheltering",
    "Emperor of Bones",
    "Lavinia, Azorius Renegade",
    // Saskia and Kokusho
    "Kediss, Emberclaw Familiar",
    "Saskia the Unyielding",
    "Grave Titan",
    "Junji, the Midnight Sky",
    "Erebos, Bleak-Hearted",
    "Phyrexian Obliterator",
    "Veinwitch Coven",
    // Chulane, Kynaios and Tiro, Muldrotha
    "Chulane, Teller of Tales",
    "Ephara, God of the Polis",
    "Kynaios and Tiro of Meletis",
    "Pattern of Rebirth",
    "Vinebred Brawler",
    "Virulent Emissary",
    "Sword of Hearth and Home",
    "Karmic Justice",
    "Mind's Dilation",
    // Bruna and Olivia
    "Azra Oddsmaker",
    "Deep Gnome Terramancer",
    // New pool
    "Avacyn, Angel of Horror",
    "Containment Construct",
    "Moria Marauder",
    "Twilight Diviner",
];
