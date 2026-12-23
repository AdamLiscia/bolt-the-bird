//! Push 4 core, lane zonecast2: the next spell you cast has cascade, and more ways to cast cards from
//! hand, library, graveyard and exile, on game/w4c_zonecast2.rs and lane E's game/w3c_e.rs.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_zonecast2.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cAEffect, W3cAMana, W3cAStat, W3cAWhat, W3cAWho};
use bolt_core::{
    LpPdCheck, W3cEAfter, W3cECards, W3cEEffect, W3cEFrom, W3cEMv, W3cEOnce, W3cEPlay, W3cEPool, W3cEThen,
    W3cEUntil, W3cEWay, W3cEWhile, W4cZonecast2Effect, W4zc2Cards, W4zc2From, W4zc2If, W4zc2Spells,
    W4zc2While,
};

fn lane(e: W4cZonecast2Effect) -> Effect {
    Effect::LaneW4cZonecast2(e)
}

/// "The next [such] spell you cast this turn has cascade."
/// `Effect::Cascade` counts {X} as 0 and looks only at the exiled card's own mana value: known
/// faults, for lane bugs. This lane gets the fix with everyone else.
fn next_spell_cascades(d: &mut CardDef, spells: W4zc2Spells) -> Effect {
    let ext = &mut d.mana_ext.w4c_zonecast2;
    ext.on = true;
    ext.cascade = Some(d.triggers.len());
    on(d, When::Never, vec![], vec![Effect::Cascade]);
    lane(W4cZonecast2Effect::NextSpellCascades(spells))
}

/// Ways to cast or play cards, while the permanent is on the battlefield.
fn ways(d: &mut CardDef, ways: Vec<W3cEWay>) {
    d.mana_ext.w4c_zonecast2.on = true;
    d.zones.w3c_e.ways = ways;
}

/// "When this creature enters, target player may put [the partner] into their hand from their
/// library, then shuffle."
fn partner_with(d: &mut CardDef, names: &'static [&'static str]) {
    let find = Effect::SlotPlayerSearches {
        slot: 0,
        what: SearchFor::Named(names),
        to: SearchTo::Hand,
    };
    on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
}

/// "Ninjutsu {cost}" (CR 702.49), as Yuffie.
fn ninjutsu(d: &mut CardDef, cost: &str) {
    let ninja = Effect::LaneLpCl(bolt_core::LpClEffect::Ninjutsu);
    let n = activated(d, cost, false, vec![], vec![ninja]);
    d.activated[n].lpcl_ninjutsu = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ----- The next spell you cast -----
        // Planeswalking does nothing outside a Planechase game (its rulings).
        "TARDIS" => s(
            &["Whenever this Vehicle attacks, if you control a Time Lord, the next spell you cast this turn has cascade and you may planeswalk.", "Crew 2"],
            |d, _| {
                let next = next_spell_cascades(d, W4zc2Spells::Any);
                // "Lord", because the loader splits the creature type "Time Lord" into two words (no other
                // type has either). Make it "Time Lord" once the loader is fixed.
                conditional(d, When::Attacks, Condition::ControlSubtypeAtLeast("Lord", 1), vec![], vec![next]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Dark Apostle" => s(&["Gift of Chaos — {3}, {T}: The next noncreature spell you cast this turn has cascade."], |d, _| {
            let next = next_spell_cascades(d, W4zc2Spells::Noncreature);
            activated(d, "{3}", true, vec![], vec![next]);
        }),
        "Sloppity Bilepiper" => s(
            &["Jolly Gutpipes — {2}, {T}, Sacrifice a creature: The next creature spell you cast this turn has cascade."],
            |d, _| {
                let next = next_spell_cascades(d, W4zc2Spells::Creature);
                let n = activated(d, "{2}", true, vec![], vec![next]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        // ----- Ways -----
        "One with the Multiverse" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may play lands and cast spells from the top of your library.",
                "Once during each of your turns, you may cast a spell from your hand or the top of your library without paying its mana cost.",
            ],
            |d, _| {
                d.lands_from_top = true; // looking at the top card is information only
                d.top_spells_min_mana_value = Some(0);
                let free = W3cEWay {
                    from: W3cEFrom::W4zc2(W4zc2From::HandOrTop),
                    once: W3cEOnce::EachYourTurn,
                    alternative: true,
                    free: true,
                    ..W3cEWay::NONE
                };
                ways(d, vec![free]);
            },
        ),
        "Exploration Broodship" => s(
            &[
                "Station",
                "3+ | You may play an additional land on each of your turns.",
                "8+ | Flying",
                "Once during each of your turns, you may cast a permanent spell from your graveyard by sacrificing a land in addition to paying its other costs.",
            ],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                // 8+: an artifact creature; flying is printed, and only matters while it's one.
                d.station_creature_at = 8;
                d.keywords = d.keywords.with(Keywords::FLYING);
                let way = W3cEWay {
                    cards: W3cECards::Permanent,
                    once: W3cEOnce::EachYourTurn,
                    while_: W3cEWhile::W4zc2(W4zc2While::SourceKindCounters(8)),
                    sacrifice_land: true,
                    ..W3cEWay::NONE
                };
                ways(d, vec![way]);
                d.mana_ext.w4c_zonecast2.extra_land_at = Some(3);
            },
        ),
        "Coram, the Undertaker" => s(
            &[
                "Coram gets +X/+0, where X is the greatest power among creature cards in all graveyards.",
                "Whenever Coram attacks, each player mills a card.",
                "During each of your turns, you may play a land and cast a spell from among cards in graveyards that were put there from libraries this turn.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.scale = Some(N::GreatestCard(W3cAStat::Power, W3cAWho::Everyone, W3cAWhat::CREATURE).scale());
                let mill = W3cAEffect::Run(N::Fixed(1), bolt_core::game::w3c_a::W3cADo::Mill(W3cAWho::Everyone));
                on(d, When::Attacks, vec![], vec![mill.effect()]);
                let any_graveyard = W3cEWay {
                    from: W3cEFrom::AnyGraveyard,
                    once: W3cEOnce::EachYourTurn,
                    ..W3cEWay::NONE
                };
                let land = W3cEWay {
                    cards: W3cECards::W4zc2(W4zc2Cards::LandMilledThisTurn),
                    lands: true,
                    ..any_graveyard
                };
                let spell = W3cEWay {
                    cards: W3cECards::MilledThisTurn,
                    ..any_graveyard
                };
                ways(d, vec![land, spell]);
            },
        ),
        "Eye of Duskmantle" => s(
            &["You may play lands and cast spells from among cards in your graveyard you've surveilled this turn. If you cast a spell this way, you pay life equal to its mana value rather than paying its mana cost."],
            |d, _| {
                let way = W3cEWay {
                    cards: W3cECards::W4zc2(W4zc2Cards::SurveilledThisTurn),
                    lands: true,
                    alternative: true,
                    life_for_mana: true,
                    ..W3cEWay::NONE
                };
                ways(d, vec![way]);
            },
        ),
        "Whispersteel Dagger" => s(
            &[
                "Equipped creature gets +2/+0.",
                "Whenever equipped creature deals combat damage to a player, you may cast a creature spell from that player's graveyard this turn, and you may spend mana as though it were mana of any color to cast that spell.",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 2, 0, Keywords::NONE);
                let cast = W4cZonecast2Effect::CreatureSpellFromDamagedPlayersGraveyard;
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![lane(cast)]);
                equip(d, "{3}");
            },
        ),
        "Haldan, Avid Arcanist" => s(
            &[
                "Partner with Pako, Arcane Retriever",
                "You may play lands and cast noncreature spells from among cards you exiled that have fetch counters on them, and you may spend mana as though it were mana of any color to cast those spells.",
            ],
            |d, _| {
                partner_with(d, &["Pako, Arcane Retriever"]);
                let way = W3cEWay {
                    from: W3cEFrom::W4zc2(W4zc2From::Fetched),
                    cards: W3cECards::W4zc2(W4zc2Cards::LandOrNoncreature),
                    lands: true,
                    any_color: true,
                    ..W3cEWay::NONE
                };
                ways(d, vec![way]);
            },
        ),
        "Pako, Arcane Retriever" => s(
            &[
                "Partner with Haldan, Avid Arcanist",
                "Whenever Pako attacks, exile the top card of each player's library and put a fetch counter on each of them. Put a +1/+1 counter on Pako for each noncreature card exiled this way.",
            ],
            |d, _| {
                partner_with(d, &["Haldan, Avid Arcanist"]);
                on(d, When::Attacks, vec![], vec![lane(W4cZonecast2Effect::FetchTopOfEachLibrary)]);
            },
        ),
        "Xander's Pact" => s(
            &[
                "Casualty 2",
                "Each opponent exiles the top card of their library. You may cast spells from among those cards this turn. If you cast a spell this way, pay life equal to that spell's mana value rather than pay its mana cost.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::Casualty(2));
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellIfCasualty]);
                spell(d, vec![], vec![lane(W4cZonecast2Effect::CastOpponentsTopsForLife)]);
            },
        ),
        // ----- Casts during a resolution -----
        "West Coast Expansion" => s(
            &["Draw X cards. If X is 5 or more, you may cast a Hero spell from your hand without paying its mana cost."],
            |d, _| {
                let cast = W4cZonecast2Effect::CastFromHandFreeIfX { at_least: 5, sub: "Hero" };
                spell(d, vec![], vec![Effect::DrawX, lane(cast)]);
            },
        ),
        "Summon: Esper Valigarmanda" => s(
            &[
                "I — Exile an instant or sorcery card from each graveyard.",
                "II, III, IV — Add {R} for each lore counter on this Saga. You may cast an instant or sorcery card exiled with this Saga, and mana of any type can be spent to cast that spell.",
            ],
            |d, _| {
                let exile = lane(W4cZonecast2Effect::ExileInstantOrSorceryFromEachGraveyard);
                chapter(d, 1, Ability::new(vec![], vec![exile]));
                let red = W3cAEffect::Mana(N::Source(W3cAStat::LoreCounters), W3cAMana::Color(3));
                let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                    pool: W3cEPool::ExiledWithSource,
                    cards: W3cECards::InstantOrSorcery,
                    mv: W3cEMv::Any,
                    one: true,
                    free: false,
                    any_type: true,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: false,
                    then: W3cEThen::Nothing,
                });
                for n in [2, 3, 4] {
                    chapter(d, n, Ability::new(vec![], vec![red.effect(), cast]));
                }
            },
        ),
        "Amped Raptor" => s(
            &["When this creature enters, you get {E}{E} . Then if you cast it from your hand, exile cards from the top of your library until you exile a nonland card. You may cast that card by paying an amount of {E} equal to its mana value rather than paying its mana cost."],
            |d, _| {
                d.mana_ext.w4c_zonecast2.on = true; // notes a cast from hand
                let cast = lane(W4cZonecast2Effect::ExileUntilNonlandCastForEnergy);
                on(d, When::Enters, vec![], vec![Effect::Energy(2), cast]);
            },
        ),
        "Blue Mage's Cane" => s(
            &[
                "Job select",
                "Equipped creature gets +0/+2, is a Wizard in addition to its other types, and has \"Whenever this creature attacks, exile up to one target instant or sorcery card from defending player's graveyard. If you do, copy it. You may cast the copy by paying {3} rather than paying its mana cost.\"",
                "Spirit of the Whalaqee — Equip {2}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::LaneLpB(bolt_core::LpBEffect::CreateTokenAttachSource(t.hero))]);
                attached(d, false, 0, 2, Keywords::NONE);
                d.lp_b.equipped_subtype = Some("Wizard");
                // The equipped creature's granted trigger, kept on the Equipment (as Black Mage's Rod).
                let card = Filter {
                    mp_that_player: true,
                    w3ce: W3cECards::InstantOrSorcery,
                    ..graveyard_cards(false, Controller::Opponent)
                };
                let cast = lane(W4cZonecast2Effect::ExileCastCopyFor { slot: 0, generic: 3 });
                on(d, When::EquippedAttacks, vec![card], vec![cast]);
                d.triggers.last_mut().expect("just added").ability.min_targets = Some(0);
                equip(d, "{2}");
            },
        ),
        "Ryan Sinclair" => s(
            &[
                "Whenever Ryan attacks, exile cards from the top of your library until you exile a nonland card. You may cast the exiled card without paying its mana cost if it's a spell with mana value less than or equal to Ryan's power. Put the exiled cards not cast this way on the bottom of your library in a random order.",
                "Doctor's companion",
            ],
            |d, _| {
                // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
                on(d, When::Attacks, vec![], vec![lane(W4cZonecast2Effect::ExileUntilNonlandFreeUpToPower)]);
            },
        ),
        "The Ur-Sphinx" => s(
            &[
                "Eminence — As long as The Ur-Sphinx is in the command zone or on the battlefield, other Sphinx spells you cast cost {1} less to cast.",
                "Whenever one or more Sphinxes you control attack, each player mills that many cards. For each player, you may cast a card that player milled this way without paying its mana cost.",
            ],
            |d, _| {
                d.lp_u.eminence_subtype_discount = Some(("Sphinx", 1));
                let mill = lane(W4cZonecast2Effect::EachPlayerMillsCastOneOfEach);
                on(d, When::LpUYourSubtypeAttackCount("Sphinx"), vec![], vec![mill]);
            },
        ),
        "Djinn of Wishes" => s(
            &[
                "This creature enters with three wish counters on it.",
                "{2}{U}{U}, Remove a wish counter from this creature: Reveal the top card of your library. You may play that card without paying its mana cost. If you don't, exile it.",
            ],
            |d, _| {
                d.zones.enters_with_kind_counters = 3;
                let n = activated(d, "{2}{U}{U}", false, vec![], vec![lane(W4cZonecast2Effect::PlayTopFreeOrExile)]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        "Cmdr. Troi, Outgoing Empath" => s(
            &["{T}: Target opponent whose turn it is may cast a spell from their hand without paying its mana cost. If they do, you copy that spell. You may choose new targets for the copy. If they don't, you draw a card."],
            |d, _| {
                let whose_turn = Filter { mppb_active_player: true, ..Filter::PLAYER.controlled_by(Controller::Opponent) };
                let cast = lane(W4cZonecast2Effect::TargetCastsFreeYouCopyOrDraw { slot: 0 });
                activated(d, "", true, vec![whose_turn], vec![cast]);
            },
        ),
        // ----- Permissions -----
        "Neriv, Crackling Vanguard" => s(
            &[
                "When Neriv enters, create two 1/1 red Goblin creature tokens.",
                "Whenever Neriv attacks, exile a number of cards from the top of your library equal to the number of differently named tokens you control. During any turn you attacked with a commander, you may play those cards.",
            ],
            |d, t| {
                d.mana_ext.w4c_zonecast2.on = true; // notes attacks with a commander
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.goblin, n: 2 }]);
                on(d, When::Attacks, vec![], vec![lane(W4cZonecast2Effect::ExilePerTokenNamePlayOnCommanderTurns)]);
            },
        ),
        "Cunning Rhetoric" => s(
            &["Whenever an opponent attacks you and/or one or more planeswalkers you control, exile the top card of that player's library. You may play that card for as long as it remains exiled, and you may spend mana as though it were mana of any color to cast it."],
            |d, _| {
                let ext = &mut d.mana_ext.w4c_zonecast2;
                ext.on = true;
                ext.attacked = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![lane(W4cZonecast2Effect::ExileThatPlayersTopToPlay)]);
            },
        ),
        "Fiend of the Shadows" => s(
            &[
                "Whenever this creature deals combat damage to a player, that player exiles a card from their hand. You may play that card for as long as it remains exiled.",
                "Sacrifice a Human: Regenerate this creature.",
            ],
            |d, _| {
                let exile = lane(W4cZonecast2Effect::DamagedPlayerExilesFromHandToPlay);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![exile]);
                let n = activated(d, "", false, vec![], vec![Effect::RegenerateSelf]);
                d.activated[n].sacrifice_subtype = Some("Human");
            },
        ),
        // ----- Cards other lanes parked -----
        "Hostage Taker" => s(
            &["When this creature enters, exile another target creature or artifact until this creature leaves the battlefield. You may cast that card for as long as it remains exiled, and mana of any type can be spent to cast that spell."],
            |d, _| {
                d.mana_ext.w4c_zonecast2.on = true; // a card cast isn't given back
                let other = Filter { other: true, artifacts: true, ..CREATURE };
                let cast = lane(W4cZonecast2Effect::CastExiledUntilSourceLeaves { slot: 0 });
                on(d, When::Enters, vec![other], vec![Effect::ExileUntilSourceLeaves(0), cast]);
            },
        ),
        "Nashi, Moon Sage's Scion" => s(
            &[
                "Ninjutsu {3}{B}",
                "Whenever Nashi deals combat damage to a player, exile the top card of each player's library. Until end of turn, you may play one of those cards. If you cast a spell this way, pay life equal to its mana value rather than paying its mana cost.",
            ],
            |d, _| {
                ninjutsu(d, "{3}{B}");
                let play = lane(W4cZonecast2Effect::PlayOneTopOfEachForLife);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![play]);
            },
        ),
        "Silent-Blade Oni" => s(
            &[
                "Ninjutsu {4}{U}{B}",
                "Whenever this creature deals combat damage to a player, look at that player's hand. You may cast a spell from among those cards without paying its mana cost.",
            ],
            |d, _| {
                ninjutsu(d, "{4}{U}{B}");
                let cast = lane(W4cZonecast2Effect::CastFromDamagedPlayersHand);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![cast]);
            },
        ),
        "Stolen Goods" => s(
            &["Target opponent exiles cards from the top of their library until they exile a nonland card. Until end of turn, you may cast that card without paying its mana cost."],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                spell(d, vec![opponent], vec![lane(W4cZonecast2Effect::TargetExilesUntilNonlandToCastFree { slot: 0 })]);
            },
        ),
        "Arcade Gannon" => s(
            &[
                "{T}: Draw a card, then discard a card. Put a quest counter on Arcade Gannon.",
                "For Auld Lang Syne — Once during each of your turns, you may cast an artifact or Human spell from your graveyard with mana value less than or equal to the number of quest counters on Arcade Gannon.",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![draw(1), discard(1), Effect::QuestCounterSelf]);
                let way = W3cEWay {
                    from: W3cEFrom::W4zc2(W4zc2From::QuestGraveyard),
                    once: W3cEOnce::EachYourTurn,
                    ..W3cEWay::NONE
                };
                ways(d, vec![way]);
            },
        ),
        "Return the Past" => s(
            &["During your turn, each instant and sorcery card in your graveyard has flashback. Its flashback cost is equal to its mana cost."],
            |d, _| {
                let way = W3cEWay {
                    cards: W3cECards::InstantOrSorcery,
                    while_: W3cEWhile::W4zc2(W4zc2While::YourTurn),
                    ..W3cEWay::flashback(None)
                };
                ways(d, vec![way]);
            },
        ),
        "River Song's Diary" => s(
            &[
                "Imprint — Whenever a player casts an instant or sorcery spell from their hand, exile it instead of putting it into a graveyard as it resolves.",
                "At the beginning of your upkeep, if there are four or more cards exiled with this artifact, choose one of them at random. You may cast it without paying its mana cost.",
            ],
            |d, _| {
                let ext = &mut d.mana_ext.w4c_zonecast2;
                ext.on = true;
                ext.from_hand = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![lane(W4cZonecast2Effect::ExileSpellAsItResolves)]);
                let four = Condition::W4cZonecast2(W4zc2If::ExiledWithAtLeast(4));
                let cast = lane(W4cZonecast2Effect::CastRandomExiledWithSource);
                conditional(d, When::Upkeep { your_turn_only: true }, four, vec![], vec![cast]);
            },
        ),
        "The Day of the Doctor" => s(
            &[
                "I, II, III — Exile cards from the top of your library until you exile a legendary card. You may play that card for as long as this Saga remains on the battlefield. Put the rest of those exiled cards on the bottom of your library in a random order.",
                "IV — Choose up to three Doctors. You may exile all other creatures. If you do, this Saga deals 13 damage to you.",
            ],
            |d, _| {
                d.mana_ext.w4c_zonecast2.on = true; // sees it leave
                let exile = lane(W4cZonecast2Effect::ExileUntilLegendaryPlayWhileSourceRemains);
                for n in [1, 2, 3] {
                    chapter(d, n, Ability::new(vec![], vec![exile]));
                }
                chapter(d, 4, Ability::new(vec![], vec![lane(W4cZonecast2Effect::ChooseDoctorsExileOthers)]));
            },
        ),
        "Skyway Robber" => s(
            &[
                "Escape—{3}{U}, Exile five other cards from your graveyard.",
                "This creature escapes with \"Whenever this creature deals combat damage to a player, you may cast an artifact, instant, or sorcery spell from among cards exiled with this creature without paying its mana cost.\"",
            ],
            |d, _| {
                // Lane E's escape, which knows the cards it exiled (as an escape another card grants does).
                let escape = W3cEWay {
                    from: W3cEFrom::ThisCard,
                    mana: ManaCost::parse("{3}{U}"),
                    ..W3cEWay::escape(5)
                };
                ways(d, vec![escape]);
                let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                    pool: W3cEPool::ExiledWithSource,
                    cards: W3cECards::W4zc2(W4zc2Cards::ArtifactInstantOrSorcery),
                    mv: W3cEMv::Any,
                    one: true,
                    free: true,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: false,
                    then: W3cEThen::Nothing,
                });
                let escaped = Condition::W4cZonecast2(W4zc2If::Escaped);
                conditional(d, When::DealsCombatDamageToPlayer, escaped, vec![], vec![cast]);
            },
        ),
        "The Ruinous Powers" => s(
            &["At the beginning of your upkeep, choose an opponent at random. Exile the top card of that player's library. Until end of turn, you may play that card and you may spend mana as though it were mana of any color to cast it. When you cast a spell this way, its owner loses life equal to its mana value."],
            |d, _| {
                let exile = lane(W4cZonecast2Effect::RandomOpponentsTopToPlay);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![exile]);
                let ext = &mut d.mana_ext.w4c_zonecast2;
                ext.on = true;
                ext.cast_this_way = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![lane(W4cZonecast2Effect::OwnerLosesLife)]);
            },
        ),
        "Durnan of the Yawning Portal" => s(
            &[
                "Whenever Durnan attacks, look at the top four cards of your library. You may exile a creature card from among them. Put the rest on the bottom of your library in any order. For as long as that card remains exiled, you may cast it. That spell has undaunted.",
                "Choose a Background",
            ],
            |d, _| {
                // Choose a Background is a deck-building rule (`commander_deck_problems_for`).
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::CreaturePowerAtMost(i32::MAX), // any creature card
                    chosen_to: LookTo::PlayFromExile,          // the last effect sets how long
                    rest_to: LookRest::LpGuBottomAnyOrder,
                };
                let before = lane(W4cZonecast2Effect::NoteExile);
                let after = lane(W4cZonecast2Effect::CastExiledWithUndaunted);
                on(d, When::Attacks, vec![], vec![before, look, after]);
            },
        ),
        "Audacious Swap" => s(
            &[
                "Casualty 2",
                "The owner of target nonenchantment permanent shuffles it into their library, then exiles the top card of their library. If it's a land card, they put it onto the battlefield. Otherwise, they may cast it without paying its mana cost.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::Casualty(2));
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellIfCasualty]);
                let nonenchantment = Filter {
                    any_permanent: true,
                    lp_pd_check: LpPdCheck::W4zc2Nonenchantment,
                    ..CREATURE
                };
                spell(d, vec![nonenchantment], vec![lane(W4cZonecast2Effect::SwapForTopCard { slot: 0 })]);
            },
        ),
        "Sarevok's Tome" => s(
            &[
                "When this artifact enters, you take the initiative.",
                "{T}: Add {C}. If you have the initiative, add {C}{C} instead.",
                "{3}, {T}: Exile cards from the top of your library until you exile a nonland card. You may cast that card without paying its mana cost. Activate only if you've completed a dungeon.",
            ],
            |d, _| {
                let initiative = Effect::Subsystem(bolt_core::SubsystemEffect::TakeInitiative);
                on(d, When::Enters, vec![], vec![initiative]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let ext = &mut d.mana_ext.w4c_zonecast2;
                ext.on = true;
                ext.two_with_initiative = true;
                let cast = lane(W4cZonecast2Effect::ExileUntilNonlandCastFree);
                let n = activated(d, "{3}", true, vec![], vec![cast]);
                d.activated[n].lpa_only_if = Some(Condition::CompletedDungeon);
            },
        ),
        "Primeval Spawn" => s(
            &[
                "If this creature would enter and it wasn't cast or no mana was spent to cast it, exile it instead.",
                "When this creature leaves the battlefield, exile the top ten cards of your library. You may cast any number of spells with total mana value 10 or less from among them without paying their mana costs.",
            ],
            |d, _| {
                let ext = &mut d.mana_ext.w4c_zonecast2;
                ext.on = true;
                ext.enters_only_for_mana = true;
                let cast = lane(W4cZonecast2Effect::ExileTopCastFreeUpTo { cards: 10, mv: 10 });
                on(d, When::LeavesBattlefield, vec![], vec![cast]);
            },
        ),
        "Great Intelligence's Plan" => s(
            &["Draw three cards. Then target opponent faces a villainous choice — They discard three cards, or you may cast a spell from your hand without paying its mana cost."],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                spell(d, vec![opponent], vec![draw(3), lane(W4cZonecast2Effect::VillainousDiscardOrCastFree)]);
            },
        ),
        "Aminatou's Augury" => s(
            &["Exile the top eight cards of your library. You may put a land card from among them onto the battlefield. Until end of turn, for each nonland card type, you may cast a spell of that type from among the exiled cards without paying its mana cost."],
            |d, _| spell(d, vec![], vec![lane(W4cZonecast2Effect::ExileTopCastOneOfEachType(8))]),
        ),
        "Tlincalli Hunter // Retrieve Prey" => s(
            &[
                "Once each turn, you may pay {0} rather than pay the mana cost for a creature spell you cast from exile.",
                "Omen: Exile target creature card from your graveyard. Until the end of your next turn, you may cast that card.",
            ],
            |d, _| {
                let way = W3cEWay {
                    from: W3cEFrom::W4zc2(W4zc2From::PlayableFromExile),
                    cards: W3cECards::Creature,
                    once: W3cEOnce::EachTurn,
                    alternative: true,
                    free: true,
                    ..W3cEWay::NONE
                };
                ways(d, vec![way]);
                let card = Filter { w3ce: W3cECards::Creature, ..graveyard_cards(false, Controller::You) };
                let play = W3cEPlay::cast(W3cEUntil::YourNextTurn);
                omen(d, Ability::new(vec![card], vec![Effect::LaneW3cE(W3cEEffect::ExileSlot { slot: 0, play })]));
                d.adventure = true;
            },
        ),
        _ => None,
    }
}

/// The cards this module scripts.
pub const W4_C_ZONECAST2_SCRIPTED: &[&str] = &[
    "TARDIS",
    "Dark Apostle",
    "Sloppity Bilepiper",
    "One with the Multiverse",
    "Exploration Broodship",
    "Coram, the Undertaker",
    "Eye of Duskmantle",
    "Whispersteel Dagger",
    "Haldan, Avid Arcanist",
    "Pako, Arcane Retriever",
    "Xander's Pact",
    "West Coast Expansion",
    "Summon: Esper Valigarmanda",
    "Amped Raptor",
    "Blue Mage's Cane",
    "Ryan Sinclair",
    "The Ur-Sphinx",
    "Djinn of Wishes",
    "Cmdr. Troi, Outgoing Empath",
    "Neriv, Crackling Vanguard",
    "Cunning Rhetoric",
    "Fiend of the Shadows",
    "Hostage Taker",
    "Nashi, Moon Sage's Scion",
    "Silent-Blade Oni",
    "Stolen Goods",
    "Arcade Gannon",
    "Return the Past",
    "River Song's Diary",
    "The Day of the Doctor",
    "Skyway Robber",
    "The Ruinous Powers",
    "Durnan of the Yawning Portal",
    "Audacious Swap",
    "Sarevok's Tome",
    "Primeval Spawn",
    "Great Intelligence's Plan",
    "Aminatou's Augury",
    "Tlincalli Hunter // Retrieve Prey",
];
