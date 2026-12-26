//! Cards push 5, round 2, lane zone2: the parked cards core lane zone2's pieces (bolt-core
//! game/w5c_zone2.rs) unlock, with lane E's (game/w3c_e.rs) where those already fit: casting and
//! playing from the top of a library, a graveyard or exile, suspend from other zones, and exile
//! until a nonland card. Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests:
//! tests/w5_zone2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cAWhat, W3cAWho};
use bolt_core::game::w3c_e::{
    W3cEAfter, W3cECards, W3cEEffect, W3cEFrom, W3cEGrant, W3cEMana, W3cEMv, W3cEN, W3cEPlay, W3cEPool,
    W3cEThen, W3cEUntil, W3cEWay, W3cEWhile, W3cEWho,
};
use bolt_core::game::w4c_zonecast2::W4zc2While;
use bolt_core::W5cSmallCond;
use bolt_core::{W5cZ2Bound, W5cZ2Hold, W5cZ2Top, W5cZone2Effect};

fn lane(e: W5cZone2Effect) -> Effect {
    Effect::LaneW5cZone2(e)
}

fn lane_e(e: W3cEEffect) -> Effect {
    Effect::LaneW3cE(e)
}

/// "You may cast [target card] ..." as the ability resolves (lane E's `CastNow`, one card).
fn cast_slot(cards: W3cECards, free: bool, any_type: bool, after: W3cEAfter) -> Effect {
    lane_e(W3cEEffect::CastNow {
        pool: W3cEPool::Slot(0),
        cards,
        mv: W3cEMv::Any,
        one: true,
        free,
        any_type,
        after,
        rest_to_bottom: false,
        then: W3cEThen::Nothing,
    })
}

/// A card in a graveyard (`controller`: whose).
const fn grave_card(controller: Controller) -> Filter {
    Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(false),
        controller,
        ..Filter::ANY
    }
}

/// An instant or sorcery card in a graveyard.
const fn grave_instant_or_sorcery(controller: Controller) -> Filter {
    Filter {
        instant_or_sorcery: true,
        ..grave_card(controller)
    }
}

/// The top-of-library permission.
fn top(d: &mut CardDef, lands: bool, cards: W3cECards, if_attacked: bool) {
    d.lp_pb.w5c_zone2.top = Some(W5cZ2Top {
        lands,
        cards,
        if_attacked,
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- suspend from other zones ----
        // "Each card exiled this way that doesn't have suspend gains suspend": a card in exile with
        // time counters is suspended (its owner's upkeep). The target is chosen as it triggers.
        "Sinister Concierge" => s(
            &["When this creature dies, you may exile it and put three time counters on it. If you do, exile up to one target creature and put three time counters on it. Each card exiled this way that doesn't have suspend gains suspend."],
            |d, _| {
                let ability = up_to(vec![CREATURE], vec![lane(W5cZone2Effect::SuspendSelfThenSlot { slot: 0, n: 3 })]);
                d.triggers.push(Trigger {
                    when: When::Dies,
                    ability: ability.optional(),
                });
            },
        ),
        "Doom's Time Platform" => s(
            &["Whenever you attack, exile target nonland card from your graveyard with two time counters on it. If it doesn't have suspend, it gains suspend."],
            |d, _| {
                let card = Filter { nonland_cards: true, ..grave_card(Controller::You) };
                on(d, When::YouAttack, vec![card], vec![lane(W5cZone2Effect::SuspendSlot { slot: 0, n: 2 })]);
            },
        ),
        "Kang Prime" => s(
            &["Whenever Kang Prime enters or attacks, exile cards from the top of your library until you exile a nonland card. Put two time counters on that card. If it doesn't have suspend, it gains suspend."],
            |d, _| {
                let suspend = lane(W5cZone2Effect::SuspendUntilNonland(2));
                on(d, When::Enters, vec![], vec![suspend]);
                on(d, When::Attacks, vec![], vec![suspend]);
            },
        ),
        // ---- exiled cards to play ----
        // Blitz as Night Clubber's (w5_aa): the granted "when this dies, draw a card" is trigger 1.
        "Mezzio Mugger" => s(
            &[
                "Whenever this creature attacks, exile the top card of each player's library. You may play those cards this turn, and you may spend mana as though it were mana of any color to cast those spells.",
                "Blitz {2}{R}",
            ],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn).mana(W3cEMana::AnyColor);
                let exile = lane_e(W3cEEffect::ExileTop {
                    who: W3cEWho::EachPlayer,
                    n: W3cEN::Fixed(1),
                    play: Some(play),
                    link: false,
                    face_down: false,
                });
                on(d, When::Attacks, vec![], vec![exile]);
                on(d, When::Never, vec![], vec![draw(1)]);
                d.alt_cost = Some((ManaCost::parse("{2}{R}").expect("cost"), 0));
                d.blitz = Some(1);
            },
        ),
        "Extract Power" => s(
            &["Look at the top card of each player's library, then exile those cards face down. You may play them without paying their mana costs for as long as they remain exiled."],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::WhileExiled).mana(W3cEMana::Free).face_down();
                let exile = lane_e(W3cEEffect::ExileTop {
                    who: W3cEWho::EachPlayer,
                    n: W3cEN::Fixed(1),
                    play: Some(play),
                    link: false,
                    face_down: true,
                });
                spell(d, vec![], vec![exile]);
            },
        ),
        // "Their library": the damaged player's (`W3cEWho::DamagedPlayer`, the trigger's `about` at
        // more than two players).
        "Dream-Thief's Bandana" => s(
            &[
                "Whenever equipped creature deals combat damage to a player, look at the top card of their library, then exile it face down. For as long as it remains exiled, you may play it, and mana of any type can be spent to cast that spell.",
                "Equip {1}",
            ],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::WhileExiled).mana(W3cEMana::AnyType).face_down();
                let exile = lane_e(W3cEEffect::ExileTop {
                    who: W3cEWho::DamagedPlayer,
                    n: W3cEN::Fixed(1),
                    play: Some(play),
                    link: false,
                    face_down: true,
                });
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![exile]);
                equip(d, "{1}");
            },
        ),
        // Exiled "with Raphael" (linked); "a card": the first one played ends it for the others.
        "Raphael, Most Attitude" => s(
            &[
                "Alliance \u{2014} Whenever another creature you control enters, you may exile the top card of your library.",
                "Whenever Raphael attacks, until end of turn, you may play a card exiled with Raphael.",
            ],
            |d, _| {
                let exile = lane_e(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::Fixed(1),
                    play: None,
                    link: true,
                    face_down: false,
                });
                may(d, When::AnotherCreatureYouControlEnters, vec![], vec![exile]);
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn).one();
                on(d, When::Attacks, vec![], vec![lane_e(W3cEEffect::PlayExiledWithSource { play, yours: false })]);
            },
        ),
        "Lightning, Security Sergeant" => s(
            &["Whenever Lightning deals combat damage to a player, exile the top card of your library. You may play that card for as long as you control Lightning."],
            |d, _| {
                let exile = lane(W5cZone2Effect::ExileTopHeld(W5cZ2Hold::ControlSource));
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![exile]);
            },
        ),
        // "This creature or another Kavu you control": a Kavu you control (it's a Kavu itself).
        "Possibility Technician" => s(
            &[
                "Whenever this creature or another Kavu you control enters, exile the top card of your library. For as long as that card remains exiled, you may play it if you control a Kavu.",
                "Warp {1}{R}",
            ],
            |d, _| {
                let exile = lane(W5cZone2Effect::ExileTopHeld(W5cZ2Hold::IfYouControlSubtype("Kavu")));
                on(d, When::SubtypeYouControlEnters("Kavu"), vec![], vec![exile]);
                d.warp = ManaCost::parse("{1}{R}");
            },
        ),
        "Superior Foes of Spider-Man" => s(
            &["Whenever you cast a spell with mana value 4 or greater, you may exile the top card of your library. If you do, you may play that card until you exile another card with this creature."],
            |d, _| {
                let exile = lane(W5cZone2Effect::ExileTopHeld(W5cZ2Hold::UntilAnotherWithSource));
                may(d, When::LpPbYouCastMvAtLeast(4), vec![], vec![exile]);
            },
        ),
        "Territorial Bruntar" => s(
            &["Landfall \u{2014} Whenever a land you control enters, exile cards from the top of your library until you exile a nonland card. You may cast that card this turn."],
            |d, _| {
                let play = W3cEPlay::cast(W3cEUntil::EndOfTurn);
                on(d, When::LandYouControlEnters, vec![], vec![lane(W5cZone2Effect::ExileFromTopUntilNonlandPlay(play))]);
            },
        ),
        "Dream Harvest" => s(
            &["Each opponent exiles cards from the top of their library until they have exiled cards with total mana value 5 or greater this way. Until end of turn, you may cast cards exiled this way without paying their mana costs."],
            |d, _| spell(d, vec![], vec![lane(W5cZone2Effect::OpponentsExileFromTopUntilTotalMv(5))]),
        ),
        // ---- exile until a nonland card, free within a bound ----
        "Bre of Clan Stoutarm" => s(
            &[
                "{1}{W}, {T}: Another target creature you control gains flying and lifelink until end of turn.",
                "At the beginning of your end step, if you gained life this turn, exile cards from the top of your library until you exile a nonland card. You may cast that card without paying its mana cost if the spell's mana value is less than or equal to the amount of life you gained this turn. Otherwise, put it into your hand.",
            ],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                let keywords = Keywords::FLYING.with(Keywords::LIFELINK);
                activated(d, "{1}{W}", true, vec![other], vec![Effect::Grant { slot: 0, keywords }]);
                let reveal = lane(W5cZone2Effect::ExileUntilNonlandFreeIf(W5cZ2Bound::LifeGainedThisTurn));
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::YouGainedLifeThisTurn, vec![], vec![reveal]);
            },
        ),
        "Solstice Revelations" => s(
            &[
                "Exile cards from the top of your library until you exile a nonland card. You may cast that card without paying its mana cost if the spell's mana value is less than the number of Mountains you control. If you don't cast that card this way, put it into your hand.",
                "Flashback {6}{R}",
            ],
            |d, _| {
                let reveal = lane(W5cZone2Effect::ExileUntilNonlandFreeIf(W5cZ2Bound::LessThanYourSubtype("Mountain")));
                spell(d, vec![], vec![reveal]);
                d.flashback = ManaCost::parse("{6}{R}");
            },
        ),
        // ---- the top of your library ----
        // Looking at the top card any time is information only (as Vizier of the Menagerie).
        "Mikey & Don, Party Planners" => s(
            &[
                "Ward {2}",
                "You may look at the top card of your library any time.",
                "You may play lands and cast Mutant, Ninja, or Turtle spells from the top of your library. If you cast a creature spell this way, that creature enters with an additional +1/+1 counter on it.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                top(d, true, W3cECards::SubtypesAny(&["Mutant", "Ninja", "Turtle"]), false);
                d.lp_pb.w5c_zone2.top_creature_counter = true;
            },
        ),
        "Madame Web, Clairvoyant" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may cast Spider spells and noncreature spells from the top of your library.",
                "Whenever you attack, you may mill a card.",
            ],
            |d, _| {
                top(d, false, W3cECards::SubtypeOrNoncreature("Spider"), false);
                may(d, When::YouAttack, vec![], vec![Effect::Mill { who: Who::You, n: 1 }]);
            },
        ),
        "The Lunar Whale" => s(
            &[
                "You may look at the top card of your library any time.",
                "As long as The Lunar Whale attacked this turn, you may play the top card of your library.",
                "Crew 1",
            ],
            |d, _| {
                top(d, true, W3cECards::Any, true);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 1;
            },
        ),
        // ---- your graveyard ----
        "Oathsworn Vampire" => s(
            &[
                "This creature enters tapped.",
                "You may cast this card from your graveyard if you gained life this turn.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.lp_pb.w5c_zone2.graveyard_cast_if_gained_life = true;
            },
        ),
        "Deeproot Historian" => s(&["Merfolk and Druid cards in your graveyard have retrace."], |d, _| {
            d.lp_pb.w5c_zone2.retrace_subtypes = &["Merfolk", "Druid"];
        }),
        // Lane E's way with a life cost (cast as `CastFromGraveyardAs`); the finality counter is
        // this lane's.
        "Noctis, Prince of Lucis" => s(
            &["You may cast artifact spells from your graveyard by paying 3 life in addition to paying their other costs. If you cast a spell this way, that artifact enters with a finality counter on it."],
            |d, _| {
                d.zones.w3c_e.ways = vec![W3cEWay { cards: W3cECards::Artifact, life: 3, ..W3cEWay::NONE }];
                d.lp_pb.w5c_zone2.finality_way = true;
            },
        ),
        // Jump-start's way without "then exile it".
        "Alien Symbiosis" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1, has menace, and is a Symbiote in addition to its other types.",
                "You may cast this card from your graveyard by discarding a card in addition to paying its other costs.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::MENACE);
                d.statics.last_mut().expect("just added").subtype = Some("Symbiote");
                d.zones.w3c_e.ways = vec![W3cEWay { from: W3cEFrom::ThisCard, discard: 1, ..W3cEWay::NONE }];
            },
        ),
        // Lane E's granted escape, as Desdemona's.
        "Confession Dial" => s(
            &[
                "When this artifact enters, surveil 3.",
                "{T}: Target legendary creature card in your graveyard gains escape until end of turn. The escape cost is equal to its mana cost plus exile three other cards from your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 3 }]);
                let card = Filter { legendary_only: true, ..graveyard_cards(true, Controller::You) };
                let grant = W3cEGrant::Way(W3cEWay::escape(3));
                activated(d, "", true, vec![card], vec![lane_e(W3cEEffect::GrantSlot { slot: 0, grant })]);
            },
        ),
        "Horde of Notions" => s(
            &["{W}{U}{B}{R}{G}: You may play target Elemental card from your graveyard without paying its mana cost."],
            |d, _| {
                let card = Filter { subtype: Some("Elemental"), ..grave_card(Controller::You) };
                let cast = cast_slot(W3cECards::Subtype("Elemental"), true, false, W3cEAfter::Graveyard);
                activated(d, "{W}{U}{B}{R}{G}", false, vec![card], vec![cast]);
            },
        ),
        "Seifer Almasy" => s(
            &[
                "Whenever a creature you control attacks alone, it gains double strike until end of turn.",
                "Fire Cross \u{2014} Whenever Seifer Almasy deals combat damage to a player, you may cast target instant or sorcery card with mana value 3 or less from your graveyard without paying its mana cost. If that spell would be put into your graveyard, exile it instead.",
            ],
            |d, _| {
                // The lone attacker as Rafiq of the Many's (w5_ah).
                let alone = When::W4cP910(bolt_core::W4cP910When::AttacksAlone {
                    what: bolt_core::W4cP910What::Any,
                    or_this: false,
                });
                let it = Filter { triggering: true, ..CREATURE };
                on(d, alone, vec![it], vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]);
                let card = Filter { max_mana_value: Some(3), ..grave_instant_or_sorcery(Controller::You) };
                let cast = cast_slot(W3cECards::InstantOrSorcery, true, false, W3cEAfter::Exile);
                on(d, When::DealsCombatDamageToPlayer, vec![card], vec![cast]);
            },
        ),
        "Quistis Trepe" => s(
            &["Blue Magic \u{2014} When Quistis Trepe enters, you may cast target instant or sorcery card from a graveyard, and mana of any type can be spent to cast that spell. If that spell would be put into a graveyard, exile it instead."],
            |d, _| {
                let card = grave_instant_or_sorcery(Controller::Any);
                let cast = cast_slot(W3cECards::InstantOrSorcery, false, true, W3cEAfter::Exile);
                on(d, When::Enters, vec![card], vec![cast]);
            },
        ),
        "Long-Range Sensor" => s(
            &[
                "Whenever you attack a player, put a charge counter on this artifact.",
                "{1}, Remove two charge counters from this artifact: Discover 4. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![Effect::KindCounterSelf(1)]);
                // Once for each player attacked (multiplayer, game/mp_pa.rs).
                d.mp_pa.attack_a_player_trigger = Some(d.triggers.len() - 1);
                let n = activated(d, "{1}", false, vec![], vec![Effect::Discover(4)]);
                d.activated[n].remove_counters_self = 2;
                d.activated[n].sorcery = true;
            },
        ),
        "From Father to Son" => s(
            &[
                "Search your library for a Vehicle card, reveal it, and put it into your hand. If this spell was cast from a graveyard, put that card onto the battlefield instead. Then shuffle.",
                "Flashback {4}{W}{W}{W}",
            ],
            |d, _| {
                let search = lane(W5cZone2Effect::SearchToBattlefieldIfFromGraveyard(SearchFor::Subtype("Vehicle")));
                spell(d, vec![], vec![search]);
                d.flashback = ManaCost::parse("{4}{W}{W}{W}");
            },
        ),
        // ---- batch 2 ----
        // "That player": the damaged player; those not cast go to the bottom of their owner's
        // library in a random order (lane E's `rest_to_bottom`).
        "Gr\u{ed}ma, Saruman's Footman" => s(
            &[
                "Gr\u{ed}ma can't be blocked.",
                "Whenever Gr\u{ed}ma deals combat damage to a player, that player exiles cards from the top of their library until they exile an instant or sorcery card. You may cast that card without paying its mana cost. Then that player puts the exiled cards that weren't cast this way on the bottom of their library in a random order.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                let exile = lane_e(W3cEEffect::ExileUntil {
                    who: W3cEWho::DamagedPlayer,
                    cards: W3cECards::InstantOrSorcery,
                });
                let cast = lane_e(W3cEEffect::CastNow {
                    pool: W3cEPool::JustExiled,
                    cards: W3cECards::InstantOrSorcery,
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
        // Disappear's record is Rat King, Verminister's (`g13_disappear`).
        "Krang & Shredder" => s(
            &[
                "Whenever Krang & Shredder enter or attack, each opponent exiles cards from the top of their library until they exile a nonland card.",
                "Disappear \u{2014} At the beginning of your end step, if a permanent left the battlefield under your control this turn, you may cast a card exiled with Krang & Shredder without paying its mana cost.",
            ],
            |d, _| {
                let exile = lane(W5cZone2Effect::EachOpponentExileFromTopUntilNonlandWithSource);
                on(d, When::Enters, vec![], vec![exile]);
                on(d, When::Attacks, vec![], vec![exile]);
                let cast = lane(W5cZone2Effect::DisappearCastExiledWithSourceFree);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![cast]);
                d.lp_pb.g13_disappear = true;
            },
        ),
        "Triple Triad" => s(
            &["At the beginning of your upkeep, each player exiles the top card of their library. Until end of turn, you may play the card you own exiled this way and each other card exiled this way with lesser mana value than it without paying their mana costs."],
            |d, _| {
                let upkeep = When::Upkeep { your_turn_only: true };
                on(d, upkeep, vec![], vec![lane(W5cZone2Effect::EachExileTopPlayYoursAndLesserFree)]);
            },
        ),
        // Hideaway as Mosswort Bridge's (pg_c).
        "Clive's Hideaway" => s(
            &[
                "Hideaway 4",
                "{T}: Add {C}.",
                "{2}, {T}: You may play the exiled card without paying its mana cost if you control four or more legendary creatures.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Hideaway(4)]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{2}", true, vec![], vec![lane(W5cZone2Effect::PlayHideawayIfLegendaryCreatures(4))]);
            },
        ),
        // The back: lane E's way (lands too) during your turn, and Necrodominance's replacement.
        "Emet-Selch, Unsundered // Hades, Sorcerer of Eld" => s(
            &[
                "Whenever Emet-Selch enters or attacks, draw a card, then discard a card.",
                "At the beginning of your upkeep, if there are fourteen or more cards in your graveyard, you may transform Emet-Selch.",
                "Back: Echo of the Lost \u{2014} During your turn, you may play cards from your graveyard.",
                "Back: If a card or token would be put into your graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1), discard(1)]);
                on(d, When::Attacks, vec![], vec![draw(1), discard(1)]);
                static GRAVEYARD: W3cACount = W3cACount::Cards(W3cAWho::You, W3cAWhat::ANY);
                let mut a = Ability::new(vec![], vec![Effect::TransformSelf]).optional();
                a.condition = Some(Condition::W5cSmall(W5cSmallCond::CountAtLeast(&GRAVEYARD, 14)));
                d.triggers.push(Trigger {
                    when: When::Upkeep { your_turn_only: true },
                    ability: a,
                });
                let b = d.back.as_mut().expect("Hades, Sorcerer of Eld");
                b.keywords = b.keywords.with(Keywords::VIGILANCE);
                b.zones.w3c_e.ways = vec![W3cEWay {
                    lands: true,
                    while_: W3cEWhile::W4zc2(W4zc2While::YourTurn),
                    ..W3cEWay::NONE
                }];
                b.gr_pc.own_graveyard_exiled = true;
            },
        ),
        _ => None,
    }
}

/// The cards this lane scripts.
pub const W5_ZONE2_SCRIPTED: &[&str] = &[
    "Sinister Concierge",
    "Doom's Time Platform",
    "Kang Prime",
    "Mezzio Mugger",
    "Extract Power",
    "Dream-Thief's Bandana",
    "Raphael, Most Attitude",
    "Lightning, Security Sergeant",
    "Possibility Technician",
    "Superior Foes of Spider-Man",
    "Territorial Bruntar",
    "Dream Harvest",
    "Bre of Clan Stoutarm",
    "Solstice Revelations",
    "Mikey & Don, Party Planners",
    "Madame Web, Clairvoyant",
    "The Lunar Whale",
    "Oathsworn Vampire",
    "Deeproot Historian",
    "Noctis, Prince of Lucis",
    "Alien Symbiosis",
    "Confession Dial",
    "Horde of Notions",
    "Seifer Almasy",
    "Quistis Trepe",
    "Long-Range Sensor",
    "From Father to Son",
    "Gr\u{ed}ma, Saruman's Footman",
    "Krang & Shredder",
    "Triple Triad",
    "Clive's Hideaway",
    "Emet-Selch, Unsundered // Hades, Sorcerer of Eld",
];
