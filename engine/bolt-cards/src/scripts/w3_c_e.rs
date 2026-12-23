//! Push 3 core, lane E: cards cast or played from a graveyard or exile, on game/w3c_e.rs.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_e.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    LpPaEffect, W3cEAfter, W3cECards, W3cEEffect, W3cEFrom, W3cEGrant, W3cEGranted, W3cEMana, W3cEMv, W3cEN,
    W3cEOnce, W3cEPlay, W3cEPool, W3cEThen, W3cEUntil, W3cEWay, W3cEWhen, W3cEWhile, W3cEWho,
};

fn lane(e: W3cEEffect) -> Effect {
    Effect::LaneW3cE(e)
}

/// Exile the top `n` cards of `who`'s library; you may play or cast them.
fn exile_top(who: Who, n: u8, play: W3cEPlay) -> Effect {
    exile_top_of(W3cEWho::Who(who), n, play)
}

fn exile_top_of(who: W3cEWho, n: u8, play: W3cEPlay) -> Effect {
    lane(W3cEEffect::ExileTop {
        who,
        n: W3cEN::Fixed(n),
        play: Some(play),
        link: false,
        face_down: false,
    })
}

/// "You may cast a spell from among ... without paying its mana cost" as the ability resolves.
fn cast_free(pool: W3cEPool, cards: W3cECards, mv: W3cEMv, after: W3cEAfter) -> Effect {
    lane(W3cEEffect::CastNow {
        pool,
        cards,
        mv,
        one: true,
        free: true,
        any_type: false,
        after,
        rest_to_bottom: false,
        then: W3cEThen::Nothing,
    })
}

fn cost(s: &str) -> ManaCost {
    ManaCost::parse(s).expect("cost")
}

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};
/// A card in your graveyard.
const YOUR_CARD: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    graveyard: Some(false),
    controller: Controller::You,
    ..Filter::ANY
};
const ANY_SPELL: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    spells: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ----- Permissions for exiled cards -----
        "Lidless Gaze" => s(
            &[
                "Exile the top card of each player's library. Until the end of your next turn, you may play those cards, and mana of any type can be spent to cast those spells.",
                "Flashback {2}{B}{R}",
            ],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::YourNextTurn).mana(W3cEMana::AnyType);
                spell(d, vec![], vec![exile_top_of(W3cEWho::EachPlayer, 1, play)]);
                d.flashback = ManaCost::parse("{2}{B}{R}");
            },
        ),
        "Stolen Strategy" => s(
            &["At the beginning of your upkeep, exile the top card of each opponent's library. Until end of turn, you may cast spells from among those exiled cards, and you may spend mana as though it were mana of any color to cast those spells."],
            |d, _| {
                let play = W3cEPlay::cast(W3cEUntil::EndOfTurn).mana(W3cEMana::AnyColor);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![exile_top(Who::EachOpponent, 1, play)]);
            },
        ),
        "Savvy Trader" => s(
            &[
                "When this creature enters, exile target permanent card from your graveyard. You may play that card for as long as it remains exiled.",
                "Spells you cast from anywhere other than your hand cost {1} less to cast.",
            ],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::WhileExiled);
                let card = Filter { permanent_cards: true, ..YOUR_CARD };
                on(d, When::Enters, vec![card], vec![lane(W3cEEffect::ExileSlot { slot: 0, play })]);
                d.mana_ext.not_from_hand_discount = Some((0, 1));
            },
        ),
        "Bruse Tarl, Roving Rancher" => s(
            &[
                "Oxen you control have double strike.",
                "Whenever Bruse Tarl enters or attacks, exile the top card of your library. If it's a land card, create a 2/2 white Ox creature token. Otherwise, you may cast it until the end of your next turn.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourSubtype("Ox"), false, Keywords::DOUBLE_STRIKE);
                let play = W3cEPlay::cast(W3cEUntil::YourNextTurn);
                let exile = lane(W3cEEffect::ExileTopTokenIfLand { def: t.grown("ox_2_2_white"), play });
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![exile]);
                }
            },
        ),
        "Heartless Conscription" => s(
            &["Exile all creatures. For each card exiled this way, you may play that card for as long as it remains exiled, and mana of any type can be spent to cast that spell. Exile Heartless Conscription."],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::WhileExiled).mana(W3cEMana::AnyType);
                spell(d, vec![], vec![lane(W3cEEffect::ExileAllCreatures { play }), Effect::ExileSourceSpell]);
            },
        ),
        "Gonti, Lord of Luxury" => s(
            &["When Gonti enters, look at the top four cards of target opponent's library, exile one of them face down, then put the rest on the bottom of that library in a random order. You may cast that card for as long as it remains exiled, and mana of any type can be spent to cast that spell."],
            |d, _| {
                let play = W3cEPlay::cast(W3cEUntil::WhileExiled).mana(W3cEMana::AnyType).face_down();
                on(d, When::Enters, vec![OPPONENT], vec![lane(W3cEEffect::LookExileOne { slot: 0, n: 4, play })]);
            },
        ),
        "Siphon Insight" => s(
            &[
                "Look at the top two cards of target opponent's library. Exile one of them face down and put the other on the bottom of that library. You may play the exiled card for as long as it remains exiled, and you may spend mana as though it were mana of any color to cast that spell.",
                "Flashback {1}{U}{B}",
            ],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::WhileExiled).mana(W3cEMana::AnyColor).face_down();
                spell(d, vec![OPPONENT], vec![lane(W3cEEffect::LookExileOne { slot: 0, n: 2, play })]);
                d.flashback = ManaCost::parse("{1}{U}{B}");
            },
        ),
        "Klaw, Master of Sound" => s(
            &[
                "Whenever you play a card from exile, Klaw gains indestructible until end of turn.",
                "Whenever Klaw deals combat damage to a player, look at the top card of that player's library, then exile it face down. You may play it for as long as it remains exiled. Mana of any type can be spent to cast a spell this way.",
            ],
            |d, _| {
                let keywords = Keywords::INDESTRUCTIBLE;
                on(d, When::YouPlayCardFromExile, vec![], vec![Effect::GrantSelf { keywords }]);
                let play = W3cEPlay::play(W3cEUntil::WhileExiled).mana(W3cEMana::AnyType).face_down();
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![exile_top_of(W3cEWho::DamagedPlayer, 1, play)]);
            },
        ),
        "Narset, Enlightened Master" => s(
            &["Whenever Narset attacks, exile the top four cards of your library. Until end of turn, you may cast noncreature spells from among those cards without paying their mana costs."],
            |d, _| {
                let play = W3cEPlay::cast(W3cEUntil::EndOfTurn).mana(W3cEMana::Free).only(W3cECards::Noncreature);
                on(d, When::Attacks, vec![], vec![exile_top(Who::You, 4, play)]);
            },
        ),
        "Magus of the Mind" => s(
            &["{U}, {T}, Sacrifice this creature: Shuffle your library, then exile the top X cards, where X is one plus the number of spells cast this turn. Until end of turn, you may play lands and cast spells from among cards exiled this way without paying their mana costs."],
            |d, _| {
                let exile = lane(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::PlusSpellsCastThisTurn(1),
                    play: Some(W3cEPlay::play(W3cEUntil::EndOfTurn).mana(W3cEMana::Free)),
                    link: false,
                    face_down: false,
                });
                let n = activated(d, "{U}", true, vec![], vec![lane(W3cEEffect::Shuffle), exile]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Thranduil's Decree" => s(
            &["Counter target spell. If a permanent spell is countered this way, exile it instead of putting it into its owner's graveyard. You may cast that card without paying its mana cost for as long as it remains exiled."],
            |d, _| {
                let play = W3cEPlay::cast(W3cEUntil::WhileExiled).mana(W3cEMana::Free);
                spell(d, vec![ANY_SPELL], vec![lane(W3cEEffect::CounterExilePermanent { slot: 0, play })]);
            },
        ),
        "Chiss-Goria, Forge Tyrant" => s(
            &[
                "Affinity for artifacts",
                "Whenever Chiss-Goria attacks, exile the top five cards of your library. You may cast an artifact spell from among them this turn. If you do, it has affinity for artifacts.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                let play = W3cEPlay::cast(W3cEUntil::EndOfTurn).only(W3cECards::Artifact).one();
                on(d, When::Attacks, vec![], vec![exile_top(Who::You, 5, W3cEPlay { affinity: true, ..play })]);
            },
        ),
        // ----- Ways to cast from a graveyard -----
        "Titania, Nature's Force" => s(
            &[
                "You may play Forests from your graveyard.",
                "Whenever a Forest you control enters, create a 5/3 green Elemental creature token.",
                "Whenever an Elemental you control dies, you may mill three cards.",
            ],
            |d, t| {
                d.zones.w3c_e.ways = vec![W3cEWay { cards: W3cECards::Subtype("Forest"), lands: true, ..W3cEWay::NONE }];
                let token = Effect::CreateToken { who: Who::You, def: t.elemental_5_3_green, n: 1 };
                on(d, When::LpPaForestYouControlEnters, vec![], vec![token]);
                let dies = When::ThisOrAnotherYouControlDiesWithSubtype("Elemental");
                may(d, dies, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
            },
        ),
        "Squee, Dubious Monarch" => s(
            &[
                "Whenever Squee attacks, create a 1/1 red Goblin creature token that's tapped and attacking.",
                "You may cast this card from your graveyard by paying {3}{R} and exiling four other cards from your graveyard rather than paying its mana cost.",
            ],
            |d, t| {
                let goblin = Effect::CreateTokensTappedAndAttacking { def: t.grown("goblin_1_1_red"), n: 1 };
                on(d, When::Attacks, vec![], vec![goblin]);
                d.zones.w3c_e.ways = vec![W3cEWay {
                    from: W3cEFrom::ThisCard,
                    mana: Some(cost("{3}{R}")),
                    alternative: true,
                    exile: 4,
                    ..W3cEWay::NONE
                }];
            },
        ),
        "Demonic Embrace" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +3/+1, has flying, and is a Demon in addition to its other types.",
                "You may cast this card from your graveyard by paying 3 life and discarding a card in addition to paying its other costs.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 3, 1, Keywords::FLYING);
                d.statics.last_mut().expect("just added").subtype = Some("Demon");
                d.zones.w3c_e.ways = vec![W3cEWay { from: W3cEFrom::ThisCard, life: 3, discard: 1, ..W3cEWay::NONE }];
            },
        ),
        "Helbrute" => s(
            &["Sarcophagus — You may cast this card from your graveyard by exiling another creature card from your graveyard in addition to paying its other costs."],
            |d, _| {
                let from = W3cEFrom::ThisCard;
                d.zones.w3c_e.ways = vec![W3cEWay { from, exile: 1, exile_creatures: true, ..W3cEWay::NONE }];
            },
        ),
        "Haakon, Stromgald Scourge" => s(
            &[
                "You may cast this card from your graveyard, but not from anywhere else.",
                "As long as Haakon is on the battlefield, you may cast Knight spells from your graveyard.",
                "When Haakon dies, you lose 2 life.",
            ],
            |d, _| {
                d.zones.w3c_e.only_from_graveyard = true;
                d.zones.w3c_e.ways = vec![
                    W3cEWay { from: W3cEFrom::ThisCard, ..W3cEWay::NONE },
                    W3cEWay { cards: W3cECards::Subtype("Knight"), ..W3cEWay::NONE },
                ];
                on(d, When::Dies, vec![], vec![Effect::LoseLife { who: Who::You, n: 2 }]);
            },
        ),
        "Marang River Prowler" => s(
            &[
                "This creature can't block and can't be blocked.",
                "You may cast this card from your graveyard as long as you control a black or green permanent.",
            ],
            |d, _| {
                d.cant_block = true;
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                let while_ = W3cEWhile::YouControlColor([false, false, true, false, true]);
                d.zones.w3c_e.ways = vec![W3cEWay { from: W3cEFrom::ThisCard, while_, ..W3cEWay::NONE }];
            },
        ),
        "The Indomitable" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, draw a card.",
                "Crew 3",
                "You may cast this card from your graveyard as long as you control three or more tapped Pirates and/or Vehicles.",
            ],
            |d, _| {
                on(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 3;
                let while_ = W3cEWhile::TappedSubtypes(3, &["Pirate", "Vehicle"]);
                d.zones.w3c_e.ways = vec![W3cEWay { from: W3cEFrom::ThisCard, while_, ..W3cEWay::NONE }];
            },
        ),
        "Chemister's Insight" => s(&["Draw two cards.", "Jump-start"], |d, _| {
            spell(d, vec![], vec![draw(2)]);
            d.zones.w3c_e.ways = vec![W3cEWay::JUMP_START];
        }),
        "Lier, Disciple of the Drowned" => s(
            &[
                "Spells can't be countered.",
                "Each instant and sorcery card in your graveyard has flashback. The flashback cost is equal to that card's mana cost.",
            ],
            |d, _| {
                d.zones.w3c_e.spells_uncounterable = true;
                d.zones.w3c_e.ways = vec![W3cEWay { cards: W3cECards::InstantOrSorcery, ..W3cEWay::flashback(None) }];
            },
        ),
        "Liliana, Untouched by Death" => s(
            &[
                "+1: Mill three cards. If at least one Zombie card is milled this way, each opponent loses 2 life and you gain 2 life.",
                "−2: Target creature gets -X/-X until end of turn, where X is the number of Zombies you control.",
                "−3: You may cast Zombie spells from your graveyard this turn.",
            ],
            |d, _| {
                let mill = lane(W3cEEffect::MillThenDrain { n: 3, sub: "Zombie", life: 2 });
                loyalty(d, 1, Ability::new(vec![], vec![mill]));
                let shrink = lane(W3cEEffect::MinusPerSubtype { slot: 0, sub: "Zombie" });
                loyalty(d, -2, Ability::new(vec![CREATURE], vec![shrink]));
                let zombies = lane(W3cEEffect::PermitThisTurn { cards: W3cECards::Subtype("Zombie"), one: false });
                loyalty(d, -3, Ability::new(vec![], vec![zombies]));
            },
        ),
        "The Eighth Doctor" => s(
            &[
                "When The Eighth Doctor enters, mill three cards.",
                "Once during each of your turns, you may play a historic land or cast a historic permanent spell from your graveyard. If you do, it gains \"If this permanent would leave the battlefield, exile it instead of putting it anywhere else.\"",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                d.zones.w3c_e.ways = vec![W3cEWay {
                    cards: W3cECards::HistoricPermanent,
                    lands: true,
                    once: W3cEOnce::EachYourTurn,
                    exile_if_leaves: true,
                    ..W3cEWay::NONE
                }];
            },
        ),
        // ----- Triggers and riders -----
        "Secrets of the Dead" => s(&["Whenever you cast a spell from your graveyard, draw a card."], |d, _| {
            on(d, When::LaneW3cE(W3cEWhen::YouCastFromYourGraveyard), vec![], vec![draw(1)]);
        }),
        "Plunder the Trollshaws" => s(
            &["Draw a card. If this spell was cast from a graveyard, draw two cards instead.", "Flashback {3}{U}"],
            |d, _| {
                spell(d, vec![], vec![lane(W3cEEffect::DrawMoreFromGraveyard { n: 1, from_graveyard: 2 })]);
                d.flashback = ManaCost::parse("{3}{U}");
            },
        ),
        "Increasing Devotion" => s(
            &[
                "Create five 1/1 white Human creature tokens. If this spell was cast from a graveyard, create ten of those tokens instead.",
                "Flashback {7}{W}{W}",
            ],
            |d, t| {
                let humans = W3cEEffect::TokensMoreFromGraveyard { def: t.human, n: 5, from_graveyard: 10 };
                spell(d, vec![], vec![lane(humans)]);
                d.flashback = ManaCost::parse("{7}{W}{W}");
            },
        ),
        // ----- Granted graveyard abilities -----
        "Solemn Doomguide" => s(
            &["Each creature card in your graveyard that's a Cleric, Rogue, Warrior, and/or Wizard has unearth {1}{B}."],
            |d, _| {
                let party = W3cECards::CreatureOfSubtypes(&["Cleric", "Rogue", "Warrior", "Wizard"]);
                d.zones.w3c_e.graveyard_abilities = vec![(party, W3cEGranted::Unearth(cost("{1}{B}")))];
            },
        ),
        "Young Deathclaws" => s(
            &["Each creature card in your graveyard has scavenge. The scavenge cost is equal to its mana cost."],
            |d, _| d.zones.w3c_e.graveyard_abilities = vec![(W3cECards::Creature, W3cEGranted::Scavenge)],
        ),
        // ----- Casts during a resolution -----
        "Torrential Gearhulk" => s(
            &["When this creature enters, you may cast target instant card from your graveyard without paying its mana cost. If that spell would be put into your graveyard, exile it instead."],
            |d, _| {
                let instant = Filter { w3ce: W3cECards::Instant, ..YOUR_CARD };
                let cast = cast_free(W3cEPool::Slot(0), W3cECards::Instant, W3cEMv::Any, W3cEAfter::Exile);
                on(d, When::Enters, vec![instant], vec![cast]);
            },
        ),
        "Spectral Arcanist" => s(
            &["When this creature enters, you may cast an instant or sorcery spell with mana value less than or equal to the number of Spirits you control from a graveyard without paying its mana cost. If that spell would be put into a graveyard, exile it instead."],
            |d, _| {
                let mv = W3cEMv::AtMostSubtypeYouControl("Spirit");
                let cast = cast_free(W3cEPool::AnyGraveyard, W3cECards::InstantOrSorcery, mv, W3cEAfter::Exile);
                on(d, When::Enters, vec![], vec![cast]);
            },
        ),
        "Counterpoint" => s(
            &["Counter target spell. You may cast a creature, instant, sorcery, or planeswalker spell from your graveyard with mana value less than or equal to that spell's mana value without paying its mana cost."],
            |d, _| {
                let cards = W3cECards::CreatureInstantSorceryOrPlaneswalker;
                let cast = cast_free(W3cEPool::YourGraveyard, cards, W3cEMv::AtMostNoted, W3cEAfter::Graveyard);
                spell(d, vec![ANY_SPELL], vec![lane(W3cEEffect::CounterNoting(0)), cast]);
            },
        ),
        "Villainous Wealth" => s(
            &["Target opponent exiles the top X cards of their library. You may cast any number of spells with mana value X or less from among them without paying their mana costs."],
            |d, _| {
                let exile = lane(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::TargetPlayer(0)),
                    n: W3cEN::X,
                    play: None,
                    link: false,
                    face_down: false,
                });
                let cast = lane(W3cEEffect::CastNow {
                    pool: W3cEPool::JustExiled,
                    cards: W3cECards::Any,
                    mv: W3cEMv::AtMostX,
                    one: false,
                    free: true,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: false,
                    then: W3cEThen::Nothing,
                });
                spell(d, vec![OPPONENT], vec![exile, cast]);
            },
        ),
        "Herald of Amity" => s(
            &[
                "When this creature enters, exile the top eight cards of your library. You may cast an Aura spell from among them without paying its mana cost. Then put the rest on the bottom of your library in a random order.",
                "Whenever this creature attacks, it gets +X/+X until end of turn, where X is the number of Auras you control.",
            ],
            |d, _| {
                let exile = lane(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::Fixed(8),
                    play: None,
                    link: false,
                    face_down: false,
                });
                let cast = lane(W3cEEffect::CastNow {
                    pool: W3cEPool::JustExiled,
                    cards: W3cECards::Subtype("Aura"),
                    mv: W3cEMv::Any,
                    one: true,
                    free: true,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: true,
                    then: W3cEThen::Nothing,
                });
                on(d, When::Enters, vec![], vec![exile, cast]);
                on(d, When::Attacks, vec![], vec![lane(W3cEEffect::PumpSelfPerSubtype("Aura"))]);
            },
        ),
        "Jeleva, Nephalia's Scourge" => s(
            &[
                "When Jeleva enters, each player exiles the top X cards of their library, where X is the amount of mana spent to cast Jeleva.",
                "Whenever Jeleva attacks, you may cast an instant or sorcery spell from among cards exiled with Jeleva without paying its mana cost.",
            ],
            |d, _| {
                let exile = lane(W3cEEffect::ExileTop {
                    who: W3cEWho::EachPlayer,
                    n: W3cEN::ManaSpent,
                    play: None,
                    link: true,
                    face_down: false,
                });
                on(d, When::Enters, vec![], vec![exile]);
                let pool = W3cEPool::ExiledWithSource;
                let cast = cast_free(pool, W3cECards::InstantOrSorcery, W3cEMv::Any, W3cEAfter::Graveyard);
                on(d, When::Attacks, vec![], vec![cast]);
            },
        ),
        "Kayla's Music Box" => s(
            &[
                "{W}, {T}: Look at the top card of your library, then exile it face down.",
                "{T}: Until end of turn, you may play cards you own exiled with Kayla's Music Box.",
            ],
            |d, _| {
                activated(d, "{W}", true, vec![], vec![lane(W3cEEffect::LookExileWithSource { may: false })]);
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn);
                activated(d, "", true, vec![], vec![lane(W3cEEffect::PlayExiledWithSource { play, yours: true })]);
            },
        ),
        "Urianger Augurelt" => s(
            &[
                "Whenever you play a land from exile or cast a spell from exile, you gain 2 life.",
                "Draw Arcanum — {T}: Look at the top card of your library. You may exile it face down.",
                "Play Arcanum — {T}: Until end of turn, you may play cards exiled with Urianger Augurelt. Spells you cast this way cost {2} less to cast.",
            ],
            |d, _| {
                on(d, When::YouPlayCardFromExile, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                activated(d, "", true, vec![], vec![lane(W3cEEffect::LookExileWithSource { may: true })]);
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn).less(2);
                activated(d, "", true, vec![], vec![lane(W3cEEffect::PlayExiledWithSource { play, yours: false })]);
            },
        ),
        "Hedonist's Trove" => s(
            &[
                "When this enchantment enters, exile target opponent's graveyard.",
                "You may play lands from among cards exiled with this enchantment.",
                "You may cast spells from among cards exiled with this enchantment. You can't cast more than one spell this way each turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPPONENT], vec![lane(W3cEEffect::ExileGraveyardWithSource { slot: 0 })]);
                let from = W3cEFrom::ExiledWith;
                d.zones.w3c_e.ways = vec![
                    W3cEWay { from, cards: W3cECards::Land, lands: true, ..W3cEWay::NONE },
                    W3cEWay { from, once: W3cEOnce::EachTurn, ..W3cEWay::NONE },
                ];
            },
        ),
        "Rooting Moloch" => s(
            &[
                "When this creature enters, exile target card with a cycling ability from your graveyard. Until the end of your next turn, you may play that card.",
                "Cycling {2}",
            ],
            |d, _| {
                let card = Filter { w3ce: W3cECards::Cycling, ..YOUR_CARD };
                let play = W3cEPlay::play(W3cEUntil::YourNextTurn);
                on(d, When::Enters, vec![card], vec![lane(W3cEEffect::ExileSlot { slot: 0, play })]);
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
            },
        ),
        "Desdemona, Freedom's Edge" => s(
            &["Whenever Desdemona attacks, target creature card in your graveyard that's an artifact or that has mana value 3 or less gains escape until end of turn. The escape cost is equal to its mana cost plus exile two other cards from your graveyard."],
            |d, _| {
                let card = Filter { w3ce: W3cECards::CreatureArtifactOrMvAtMost(3), ..YOUR_CARD };
                let grant = W3cEGrant::Way(W3cEWay::escape(2));
                on(d, When::Attacks, vec![card], vec![lane(W3cEEffect::GrantSlot { slot: 0, grant })]);
            },
        ),
        "Helmut Zemo, Mastermind" => s(
            &["Whenever Helmut Zemo attacks, you may cast target instant or sorcery card with mana value less than or equal to his power from your graveyard. If that spell would be put into your graveyard, exile it instead. If you cast a spell this way, put a +1/+1 counter on Helmut Zemo."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, mana_value_at_most_source_power: true, ..YOUR_CARD };
                let cast = lane(W3cEEffect::CastNow {
                    pool: W3cEPool::Slot(0),
                    cards: W3cECards::InstantOrSorcery,
                    mv: W3cEMv::Any,
                    one: true,
                    free: false,
                    any_type: false,
                    after: W3cEAfter::Exile,
                    rest_to_bottom: false,
                    then: W3cEThen::CounterOnSource,
                });
                on(d, When::Attacks, vec![card], vec![cast]);
            },
        ),
        // ----- Second batch -----
        "Abandoned Sarcophagus" => s(
            &[
                "You may cast spells that have a cycling ability from your graveyard.",
                "If a card that has a cycling ability would be put into your graveyard from anywhere and it wasn't cycled, exile it instead.",
            ],
            |d, _| {
                d.zones.w3c_e.ways = vec![W3cEWay { cards: W3cECards::Cycling, ..W3cEWay::NONE }];
                d.zones.w3c_e.exiles_uncycled = true;
            },
        ),
        "Thalia's Geistcaller" => s(
            &[
                "Whenever you cast a spell from your graveyard, create a 1/1 white Spirit creature token with flying.",
                "Sacrifice a Spirit: This creature gains indestructible until end of turn.",
            ],
            |d, t| {
                let spirit = Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 };
                on(d, When::LaneW3cE(W3cEWhen::YouCastFromYourGraveyard), vec![], vec![spirit]);
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]);
                d.activated[n].sacrifice_subtype = Some("Spirit");
            },
        ),
        "Poxwalkers" => s(
            &["Curse of the Walking Pox — Whenever you cast a spell from anywhere other than your hand, return this card from your graveyard to the battlefield tapped."],
            |d, _| {
                let when = When::LaneW3cE(W3cEWhen::InGraveyardYouCastNotFromHand);
                on(d, when, vec![], vec![Effect::ReturnSelfTapped]);
            },
        ),
        "Raul, Trouble Shooter" => s(
            &[
                "Once during each of your turns, you may cast a spell from among cards in your graveyard that were milled this turn.",
                "{T}: Each player mills a card.",
            ],
            |d, _| {
                let once = W3cEOnce::EachYourTurn;
                d.zones.w3c_e.ways = vec![W3cEWay { cards: W3cECards::MilledThisTurn, once, ..W3cEWay::NONE }];
                let mill = |who| Effect::Mill { who, n: 1 };
                activated(d, "", true, vec![], vec![mill(Who::You), mill(Who::EachOpponent)]);
            },
        ),
        "Skyclave Shade" => s(
            &[
                "Kicker {2}{B}",
                "This creature can't block.",
                "If this creature was kicked, it enters with two +1/+1 counters on it.",
                "Landfall — Whenever a land you control enters, if this card is in your graveyard and it's your turn, you may cast it from your graveyard this turn.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{2}{B}");
                d.cant_block = true;
                d.enters_counters = Some((2, Condition::Kicked));
                d.gr_pc.graveyard_triggers = true;
                let grant = W3cEGrant::Way(W3cEWay::NONE);
                let when = When::GrPcGraveyardLandYouControlEnters;
                conditional(d, when, Condition::YourTurn, vec![], vec![lane(W3cEEffect::GrantSource { grant })]);
            },
        ),
        "Smirking Spelljacker" => s(
            &[
                "When this creature enters, exile target spell an opponent controls.",
                "Whenever this creature attacks, if a card is exiled with it, you may cast the exiled card without paying its mana cost.",
            ],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..ANY_SPELL };
                on(d, When::Enters, vec![theirs], vec![lane(W3cEEffect::ExileSpellWithSource(0))]);
                let cast = cast_free(W3cEPool::ExiledWithSource, W3cECards::Any, W3cEMv::Any, W3cEAfter::Graveyard);
                on(d, When::Attacks, vec![], vec![cast]);
            },
        ),
        "Dazzling Sphinx" => s(
            &["Whenever this creature deals combat damage to a player, that player exiles cards from the top of their library until they exile an instant or sorcery card. You may cast that card without paying its mana cost. Then that player puts the exiled cards that weren't cast this way on the bottom of their library in a random order."],
            |d, _| {
                let cards = W3cECards::InstantOrSorcery;
                let exile = lane(W3cEEffect::ExileUntil { who: W3cEWho::DamagedPlayer, cards });
                let cast = lane(W3cEEffect::CastNow {
                    pool: W3cEPool::JustExiled,
                    cards,
                    mv: W3cEMv::Any,
                    one: true,
                    free: true,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: true,
                    then: W3cEThen::Nothing,
                });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![exile, cast]);
            },
        ),
        "Aven Interrupter" => s(
            &[
                "When this creature enters, exile target spell. It becomes plotted.",
                "Spells your opponents cast from graveyards or from exile cost {2} more to cast.",
            ],
            |d, _| {
                on(d, When::Enters, vec![ANY_SPELL], vec![lane(W3cEEffect::PlotSpell(0))]);
                d.zones.w3c_e.opponents_graveyard_exile_tax = 2;
            },
        ),
        "Gonti, Canny Acquisitor" => s(
            &[
                "Spells you cast but don't own cost {1} less to cast.",
                "Whenever one or more creatures you control deal combat damage to a player, look at the top card of that player's library, then exile it face down. You may play that card for as long as it remains exiled, and mana of any type can be spent to cast that spell.",
            ],
            |d, _| {
                d.zones.w3c_e.not_owned_less = 1;
                let play = W3cEPlay::play(W3cEUntil::WhileExiled).mana(W3cEMana::AnyType).face_down();
                let exile = exile_top_of(W3cEWho::DamagedPlayer, 1, play);
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![exile]);
            },
        ),
        "Florian, Voldaren Scion" => s(
            &["At the beginning of each of your postcombat main phases, look at the top X cards of your library, where X is the total amount of life your opponents lost this turn. Exile one of those cards and put the rest on the bottom of your library in a random order. You may play the exiled card this turn."],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn);
                let look = lane(W3cEEffect::LookExileOneOpponentsLifeLost { play });
                on(d, When::PostcombatMainYourTurn, vec![], vec![look]);
            },
        ),
        "Devil's Play" => s(&["Devil's Play deals X damage to any target.", "Flashback {X}{R}{R}{R}"], |d, _| {
            spell(d, vec![Filter::ANY], vec![Effect::DamageX { to: Recipient::Target(0) }]);
            let flashback = W3cEWay::flashback(Some(cost("{X}{R}{R}{R}")));
            d.zones.w3c_e.ways = vec![W3cEWay { from: W3cEFrom::ThisCard, ..flashback }];
        }),
        "Stella Lee, Wild Card" => s(
            &[
                "Whenever you cast your second spell each turn, exile the top card of your library. Until the end of your next turn, you may play that card.",
                "{T}: Copy target instant or sorcery spell you control. You may choose new targets for the copy. Activate only if you've cast three or more spells this turn.",
            ],
            |d, _| {
                let exile = exile_top(Who::You, 1, W3cEPlay::play(W3cEUntil::YourNextTurn));
                on(d, When::YouCastSecondSpell, vec![], vec![exile]);
                let yours = Filter { controller: Controller::You, spell_instant_or_sorcery: true, ..ANY_SPELL };
                let copy = Effect::CopyTargetSpellYouControl { slot: 0, permanent: false };
                let n = activated(d, "", true, vec![yours], vec![copy]);
                d.activated[n].lpa_only_if = Some(Condition::W3cESpellsCastThisTurnAtLeast(3));
            },
        ),
        "Cosmic Cube" => s(
            &[
                "Ward {2}",
                "Whenever you attack, look at the top six cards of your library. You may cast a spell from among them with mana value less than or equal to the greatest power among attacking creatures you control without paying its mana cost. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                let mv = W3cEMv::AtMostGreatestAttackingPower;
                let cast = cast_free(W3cEPool::TopOfLibrary(6), W3cECards::Any, mv, W3cEAfter::Graveyard);
                on(d, When::YouAttack, vec![], vec![cast]);
            },
        ),
        "Knowledge Pool" => s(
            &[
                "Imprint — When this artifact enters, each player exiles the top three cards of their library.",
                "Whenever a player casts a spell from their hand, that player exiles it. If the player does, they may cast a spell from among other cards exiled with this artifact without paying its mana cost.",
            ],
            |d, _| {
                let exile = lane(W3cEEffect::ExileTop {
                    who: W3cEWho::EachPlayer,
                    n: W3cEN::Fixed(3),
                    play: None,
                    link: true,
                    face_down: false,
                });
                on(d, When::Enters, vec![], vec![exile]);
                let when = When::LaneW3cE(W3cEWhen::PlayerCastsFromHand);
                on(d, when, vec![], vec![lane(W3cEEffect::ExileSpellCastAnother)]);
            },
        ),
        "The Master of Keys" => s(
            &[
                "When The Master of Keys enters, put X +1/+1 counters on it and mill twice X cards.",
                "Each enchantment card in your graveyard has escape. The escape cost is equal to the card's mana cost plus exile three other cards from your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![lane(W3cEEffect::CountersAndMillTwiceX)]);
                d.zones.w3c_e.ways = vec![W3cEWay { cards: W3cECards::Enchantment, ..W3cEWay::escape(3) }];
            },
        ),
        "Scarlet Witch, Chaotic Avenger" => s(
            &["Whenever Scarlet Witch deals combat damage to a player, look at the top two cards of your library, then exile them face down. Then you may cast a Hero or noncreature spell from among cards exiled with Scarlet Witch without paying its mana cost."],
            |d, _| {
                let exile = lane(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::Fixed(2),
                    play: None,
                    link: true,
                    face_down: true,
                });
                let cards = W3cECards::SubtypeOrNoncreature("Hero");
                let cast = cast_free(W3cEPool::ExiledWithSource, cards, W3cEMv::Any, W3cEAfter::Graveyard);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![exile, cast]);
            },
        ),
        "Riveteers Charm" => s(
            &[
                "Choose one —",
                "• Target opponent sacrifices a creature or planeswalker they control with the greatest mana value among creatures and planeswalkers they control.",
                "• Exile the top three cards of your library. Until your next end step, you may play those cards.",
                "• Exile target player's graveyard.",
            ],
            |d, _| {
                let sacrifice = lane(W3cEEffect::SacrificesGreatestMv { slot: 0 });
                let exile = exile_top(Who::You, 3, W3cEPlay::play(W3cEUntil::YourNextEndStep));
                modes(
                    d,
                    vec![
                        Ability::new(vec![OPPONENT], vec![sacrifice]),
                        Ability::new(vec![], vec![exile]),
                        Ability::new(vec![Filter::PLAYER], vec![Effect::ExileGraveyard { who: Who::TargetPlayer(0) }]),
                    ],
                );
            },
        ),
        "Banon, the Returners' Leader" => s(
            &[
                "Pray — Once during each of your turns, you may cast a creature spell from among cards in your graveyard that were put there from anywhere other than the battlefield this turn.",
                "Whenever you attack, you may pay {1} and discard a card. If you do, draw a card.",
            ],
            |d, _| {
                let cards = W3cECards::CreatureNotFromBattlefieldThisTurn;
                d.zones.w3c_e.ways = vec![W3cEWay { cards, once: W3cEOnce::EachYourTurn, ..W3cEWay::NONE }];
                let rummage = vec![
                    lane(W3cEEffect::StopUnlessCardInHand),
                    Effect::MayPay(cost("{1}")),
                    Effect::DiscardThenDraw(1),
                ];
                on(d, When::YouAttack, vec![], rummage);
            },
        ),
        "Faldorn, Dread Wolf Herald" => s(
            &[
                "Whenever you cast a spell from exile or a land you control enters from exile, create a 2/2 green Wolf creature token.",
                "{1}, {T}, Discard a card: Exile the top card of your library. You may play it this turn.",
            ],
            |d, t| {
                let wolf = Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 1 };
                on(d, When::YouCastSpellFromExile, vec![], vec![wolf]);
                let land = When::LaneW3cE(W3cEWhen::LandYouControlEntersFromExile);
                on(d, land, vec![], vec![wolf]);
                let exile = exile_top(Who::You, 1, W3cEPlay::play(W3cEUntil::EndOfTurn));
                let n = activated(d, "{1}", true, vec![], vec![exile]);
                d.activated[n].discard_cost = true;
            },
        ),
        _ => None,
    }
}

pub const W3_C_E_SCRIPTED: &[&str] = &[
    "Lidless Gaze",
    "Stolen Strategy",
    "Savvy Trader",
    "Bruse Tarl, Roving Rancher",
    "Heartless Conscription",
    "Gonti, Lord of Luxury",
    "Siphon Insight",
    "Klaw, Master of Sound",
    "Narset, Enlightened Master",
    "Magus of the Mind",
    "Thranduil's Decree",
    "Chiss-Goria, Forge Tyrant",
    "Titania, Nature's Force",
    "Squee, Dubious Monarch",
    "Demonic Embrace",
    "Helbrute",
    "Haakon, Stromgald Scourge",
    "Marang River Prowler",
    "The Indomitable",
    "Chemister's Insight",
    "Lier, Disciple of the Drowned",
    "Liliana, Untouched by Death",
    "The Eighth Doctor",
    "Secrets of the Dead",
    "Plunder the Trollshaws",
    "Increasing Devotion",
    "Solemn Doomguide",
    "Young Deathclaws",
    "Torrential Gearhulk",
    "Spectral Arcanist",
    "Counterpoint",
    "Villainous Wealth",
    "Herald of Amity",
    "Jeleva, Nephalia's Scourge",
    "Kayla's Music Box",
    "Urianger Augurelt",
    "Hedonist's Trove",
    "Rooting Moloch",
    "Desdemona, Freedom's Edge",
    "Helmut Zemo, Mastermind",
    "Abandoned Sarcophagus",
    "Thalia's Geistcaller",
    "Poxwalkers",
    "Raul, Trouble Shooter",
    "Skyclave Shade",
    "Smirking Spelljacker",
    "Dazzling Sphinx",
    "Aven Interrupter",
    "Gonti, Canny Acquisitor",
    "Florian, Voldaren Scion",
    "Devil's Play",
    "Stella Lee, Wild Card",
    "Cosmic Cube",
    "Knowledge Pool",
    "The Master of Keys",
    "Scarlet Witch, Chaotic Avenger",
    "Riveteers Charm",
    "Banon, the Returners' Leader",
    "Faldorn, Dread Wolf Herald",
];
