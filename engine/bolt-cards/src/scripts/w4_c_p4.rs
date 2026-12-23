//! Cards push 4, engine lane p4: looking at, revealing and milling the top cards of a library
//! (bolt-core's game/w4c_p4.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_p4.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    W4cP4Count as N, W4cP4Effect, W4cP4From as From, W4cP4How as How, W4cP4HowMany as Many, W4cP4If,
    W4cP4Look, W4cP4Match as M, W4cP4Rest as Rest, W4cP4Take as Take, W4cP4To as To, W4cP4When as Only,
    W4cP4Who as Whose,
};

/// `Effect::LaneW4cP4(Look(..))` of a constant [`W4cP4Look`].
macro_rules! look {
    ($how:expr, $from:expr, [$($take:expr),*], $rest:expr) => {
        look!(Whose::You, $how, $from, [$($take),*], $rest)
    };
    ($who:expr, $how:expr, $from:expr, [$($take:expr),*], $rest:expr) => {{
        const TAKES: &[Take] = &[$($take),*];
        const LOOK: &W4cP4Look = &W4cP4Look { who: $who, from: $from, how: $how, takes: TAKES, rest: $rest };
        Effect::LaneW4cP4(W4cP4Effect::Look(LOOK))
    }};
}

const fn p4(e: W4cP4Effect) -> Effect {
    Effect::LaneW4cP4(e)
}

/// Station (CR 702.184), as w3_s8's.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

fn you_gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// "Reveal cards from the top of your library until you reveal two land cards. Put those land cards
/// onto the battlefield tapped and the rest on the bottom of your library in a random order."
fn two_lands() -> Effect {
    look!(
        How::Reveal,
        From::Until(M::Land, N::Fixed(2)),
        [Take::new(Many::All, M::Land, To::BattlefieldTapped)],
        Rest::BottomRandom
    )
}

const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};
const LEGENDARY_CREATURE: Filter = Filter {
    legendary_only: true,
    ..CREATURE
};
const TAPPED_CREATURE: Filter = Filter {
    tapped_only: true,
    ..CREATURE
};
const YOUR_CREATURE_OR_PLANESWALKER: Filter = Filter {
    controller: Controller::You,
    ..CREATURE_OR_PLANESWALKER
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Goblin Ringleader" => s(
            &["When this creature enters, reveal the top four cards of your library. Put all Goblin cards revealed this way into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let goblins = look!(How::Reveal, From::Top(N::Fixed(4)), [Take::new(Many::All, M::Subtype("Goblin"), To::Hand)], Rest::BottomAnyOrder);
                on(d, When::Enters, vec![], vec![goblins]);
            },
        ),
        "Sylvan Messenger" => s(
            &["When this creature enters, reveal the top four cards of your library. Put all Elf cards revealed this way into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let elves = look!(How::Reveal, From::Top(N::Fixed(4)), [Take::new(Many::All, M::Subtype("Elf"), To::Hand)], Rest::BottomAnyOrder);
                on(d, When::Enters, vec![], vec![elves]);
            },
        ),
        "Cantankerous Keepers" => s(
            &[
                "Affinity for Elves",
                "When this creature enters, mill four cards, then put all Elf cards from among them into your hand.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerYouControl("Elf"));
                let elves = look!(How::Mill, From::Top(N::Fixed(4)), [Take::new(Many::All, M::Subtype("Elf"), To::Hand)], Rest::Stay);
                on(d, When::Enters, vec![], vec![elves]);
            },
        ),
        "Proteus Staff" => s(
            &["{2}{U}, {T}: Put target creature on the bottom of its owner's library. That creature's controller reveals cards from the top of their library until they reveal a creature card. The player puts that card onto the battlefield and the rest on the bottom of their library in any order. Activate only as a sorcery."],
            |d, _| {
                let dig = look!(Whose::ItsController, How::Reveal, From::Until(M::Creature, N::Fixed(1)), [Take::new(Many::All, M::Creature, To::Battlefield)], Rest::BottomAnyOrder);
                let n = activated(d, "{2}{U}", true, vec![CREATURE], vec![p4(W4cP4Effect::PutOnBottomOfLibrary(0)), dig]);
                d.activated[n].sorcery = true;
            },
        ),
        "Synthetic Destiny" => s(
            &["Exile all creatures you control. At the beginning of the next end step, reveal cards from the top of your library until you reveal that many creature cards, put all creature cards revealed this way onto the battlefield, then shuffle the rest of the revealed cards into your library."],
            |d, _| {
                spell(d, vec![], vec![p4(W4cP4Effect::ExileYourCreaturesThenAtEndStep { trigger: 0 })]);
                let dig = look!(How::Reveal, From::Until(M::Creature, N::Amount), [Take::new(Many::All, M::Creature, To::Battlefield)], Rest::Shuffle);
                on(d, When::Never, vec![], vec![dig]);
            },
        ),
        "Explorer's Scope" => s(
            &[
                "Whenever equipped creature attacks, look at the top card of your library. If it's a land card, you may put it onto the battlefield tapped.",
                "Equip {1}",
            ],
            |d, _| {
                let top = look!(How::Look, From::Top(N::Fixed(1)), [Take::new(Many::UpTo(1), M::Land, To::BattlefieldTapped)], Rest::Stay);
                on(d, When::EquippedAttacks, vec![], vec![top]);
                equip(d, "{1}");
            },
        ),
        "Planar Genesis" => s(
            &["Look at the top four cards of your library. You may put a land card from among them onto the battlefield tapped. If you don't, put a card from among them into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let top = look!(How::Look, From::Top(N::Fixed(4)), [Take::new(Many::UpTo(1), M::Land, To::BattlefieldTapped), Take::otherwise(Many::Exactly(1), M::Any, To::Hand)], Rest::BottomRandom);
                spell(d, vec![], vec![top]);
            },
        ),
        "Risen Reef" => s(
            &["Whenever this creature or another Elemental you control enters, look at the top card of your library. If it's a land card, you may put it onto the battlefield tapped. If you don't put the card onto the battlefield, put it into your hand."],
            |d, _| {
                let top = look!(How::Look, From::Top(N::Fixed(1)), [Take::new(Many::UpTo(1), M::Land, To::BattlefieldTapped), Take::otherwise(Many::Exactly(1), M::Any, To::Hand)], Rest::Stay);
                on(d, When::Enters, vec![], vec![top]);
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Elemental"]), vec![], vec![top]);
            },
        ),
        "Dovin, Grand Arbiter" => s(
            &[
                "+1: Until end of turn, whenever a creature you control deals combat damage to a player, put a loyalty counter on Dovin.",
                "−1: Create a 1/1 colorless Thopter artifact creature token with flying. You gain 1 life.",
                "−7: Look at the top ten cards of your library. Put three of them into your hand and the rest on the bottom of your library in a random order.",
            ],
            |d, t| {
                on(d, When::Never, vec![], vec![p4(W4cP4Effect::LoyaltyCounterOnSource)]);
                loyalty(d, 1, Ability::new(vec![], vec![p4(W4cP4Effect::WheneverYoursHitThisTurn { trigger: 0 })]));
                let thopter = Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 };
                loyalty(d, -1, Ability::new(vec![], vec![thopter, you_gain(1)]));
                let ten = look!(How::Look, From::Top(N::Fixed(10)), [Take::new(Many::Exactly(3), M::Any, To::Hand)], Rest::BottomRandom);
                loyalty(d, -7, Ability::new(vec![], vec![ten]));
            },
        ),
        "Through the Forest Gate" => s(
            &["Look at the top twenty cards of your library, put any number of land cards from among them onto the battlefield tapped, then shuffle. You gain 8 life."],
            |d, _| {
                let top = look!(How::Look, From::Top(N::Fixed(20)), [Take::new(Many::AnyNumber, M::Land, To::BattlefieldTapped)], Rest::Shuffle);
                spell(d, vec![], vec![top, you_gain(8)]);
            },
        ),
        "Songbirds' Blessing" => s(
            &[
                "Enchant creature",
                "Whenever enchanted creature attacks, reveal cards from the top of your library until you reveal an Aura card. You may put that card onto the battlefield. If you don't, put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                let dig = look!(How::Reveal, From::Until(M::Subtype("Aura"), N::Fixed(1)), [Take::new(Many::UpTo(1), M::Subtype("Aura"), To::Battlefield), Take::otherwise(Many::All, M::Subtype("Aura"), To::Hand)], Rest::BottomRandom);
                on(d, When::EnchantedAttacks, vec![], vec![dig]);
            },
        ),
        "Descendants' Fury" => s(
            &["Whenever one or more creatures you control deal combat damage to a player, you may sacrifice one of them. If you do, reveal cards from the top of your library until you reveal a creature card that shares a creature type with the sacrificed creature. Put that card onto the battlefield and the rest on the bottom of your library in a random order."],
            |d, _| {
                const KIN: M = M::All(&[M::Creature, M::SharesTypeWithSacrificed]);
                let dig = look!(How::Reveal, From::Until(KIN, N::Fixed(1)), [Take::new(Many::All, KIN, To::Battlefield)], Rest::BottomRandom);
                on(d, When::W4cP4YourCreaturesHitPlayer, vec![], vec![p4(W4cP4Effect::MaySacrificeOneThatHit), dig]);
            },
        ),
        "Cream of the Crop" => s(
            &["Whenever a creature you control enters, you may look at the top X cards of your library, where X is that creature's power. If you do, put one of those cards on top of your library and the rest on the bottom of your library in any order."],
            |d, _| {
                let top = look!(How::Look, From::Top(N::EnteringPower), [Take::new(Many::Exactly(1), M::Any, To::Top)], Rest::BottomAnyOrder);
                may(d, When::W4cP4CreatureYouControlEnters, vec![], vec![top]);
            },
        ),
        "Gishath, Sun's Avatar" => s(
            &["Whenever Gishath deals combat damage to a player, reveal that many cards from the top of your library. Put any number of Dinosaur creature cards from among them onto the battlefield and the rest on the bottom of your library in a random order."],
            |d, _| {
                const DINOSAUR: M = M::All(&[M::Creature, M::Subtype("Dinosaur")]);
                let top = look!(How::Reveal, From::Top(N::Amount), [Take::new(Many::AnyNumber, DINOSAUR, To::Battlefield)], Rest::BottomRandom);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![top]);
            },
        ),
        "Nissa, Steward of Elements" => s(
            &[
                "+2: Scry 2.",
                "0: Look at the top card of your library. If it's a land card or a creature card with mana value less than or equal to the number of loyalty counters on Nissa, you may put that card onto the battlefield.",
                "−6: Untap up to two target lands you control. They become 5/5 Elemental creatures with flying and haste until end of turn. They're still lands.",
            ],
            |d, _| {
                d.loyalty = Some(0);
                d.mana_ext.w4c_p4.enters_with_x_loyalty = true;
                loyalty(d, 2, Ability::new(vec![], vec![Effect::Scry { n: 2 }]));
                const FITS: M = M::AnyOf(&[M::Land, M::All(&[M::Creature, M::ManaValueAtMost(N::SourceLoyalty)])]);
                let top = look!(How::Look, From::Top(N::Fixed(1)), [Take::new(Many::UpTo(1), FITS, To::Battlefield)], Rest::Stay);
                loyalty(d, 0, Ability::new(vec![], vec![top]));
                let wake = |slot| Effect::SlotBecomesCreatureUntilEot { slot, power: 5, toughness: 5, subtype: "Elemental", keywords: Keywords::FLYING.with(Keywords::HASTE) };
                let lands = vec![Effect::UntapTarget(0), Effect::UntapTarget(1), wake(0), wake(1)];
                loyalty(d, -6, up_to(vec![YOUR_LAND; 2], lands));
            },
        ),
        "Dihada, Binder of Wills" => s(
            &[
                "+2: Up to one target legendary creature gains vigilance, lifelink, and indestructible until your next turn.",
                "−3: Reveal the top four cards of your library. Put any number of legendary cards from among them into your hand and the rest into your graveyard. Create a Treasure token for each card put into your graveyard this way.",
                "−11: Gain control of all nonland permanents until end of turn. Untap them. They gain haste until end of turn.",
                "Dihada, Binder of Wills can be your commander.",
            ],
            |d, t| {
                // "can be your commander": a deckbuilding permission; the engine takes any commander.
                let keywords = Keywords::VIGILANCE.with(Keywords::LIFELINK).with(Keywords::INDESTRUCTIBLE);
                let grant = p4(W4cP4Effect::GrantUntilYourNextTurn { slot: 0, keywords });
                loyalty(d, 2, up_to(vec![LEGENDARY_CREATURE], vec![grant]));
                let four = look!(How::Reveal, From::Top(N::Fixed(4)), [Take::new(Many::AnyNumber, M::Legendary, To::Hand)], Rest::Graveyard);
                loyalty(d, -3, Ability::new(vec![], vec![four, p4(W4cP4Effect::TokenPerCardBinned(t.treasure))]));
                loyalty(d, -11, Ability::new(vec![], vec![p4(W4cP4Effect::ControlNonlandsUntapHaste)]));
            },
        ),
        "Icon of Ancestry" => s(
            &[
                "As this artifact enters, choose a creature type.",
                "Creatures you control of the chosen type get +1/+1.",
                "{3}, {T}: Look at the top three cards of your library. You may reveal a creature card of the chosen type from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                static_on(d, Scope::YourCreaturesOfChosenType, false, Keywords::NONE);
                let anthem = d.statics.last_mut().expect("the anthem");
                (anthem.power, anthem.toughness) = (1, 1);
                const CHOSEN: M = M::All(&[M::Creature, M::SourceChosenType]);
                let three = look!(How::Look, From::Top(N::Fixed(3)), [Take::new(Many::UpTo(1), CHOSEN, To::Hand)], Rest::BottomRandom);
                activated(d, "{3}", true, vec![], vec![three]);
            },
        ),
        "Ajani, Outland Chaperone" => s(
            &[
                "+1: Create a 1/1 green and white Kithkin creature token.",
                "−2: Ajani deals 4 damage to target tapped creature.",
                "−8: Look at the top X cards of your library, where X is your life total. You may put any number of nonland permanent cards with mana value 3 or less from among them onto the battlefield. Then shuffle.",
            ],
            |d, t| {
                let kithkin = Effect::CreateToken { who: Who::You, def: t.kithkin, n: 1 };
                loyalty(d, 1, Ability::new(vec![], vec![kithkin]));
                loyalty(d, -2, Ability::new(vec![TAPPED_CREATURE], vec![damage(4, Recipient::Target(0))]));
                const SMALL: M = M::All(&[M::Permanent, M::Not(&M::Land), M::ManaValueAtMost(N::Fixed(3))]);
                let top = look!(How::Look, From::Top(N::YourLife), [Take::new(Many::AnyNumber, SMALL, To::Battlefield)], Rest::Shuffle);
                loyalty(d, -8, Ability::new(vec![], vec![top]));
            },
        ),
        "Consult the Star Charts" => s(
            &[
                "Kicker {1}{U}",
                "Look at the top X cards of your library, where X is the number of lands you control. Put one of those cards into your hand. If this spell was kicked, put two of those cards into your hand instead. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{1}{U}");
                let top = look!(How::Look, From::Top(N::YourLands), [Take::new(Many::ExactlyOrKicked(1, 2), M::Any, To::Hand)], Rest::BottomRandom);
                spell(d, vec![], vec![top]);
            },
        ),
        "Eerie Gravestone" => s(
            &[
                "When this artifact enters, draw a card.",
                "{1}{B}, Sacrifice this artifact: Mill four cards. You may put a creature card from among them into your hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                let four = look!(How::Mill, From::Top(N::Fixed(4)), [Take::new(Many::UpTo(1), M::Creature, To::Hand)], Rest::Stay);
                let n = activated(d, "{1}{B}", false, vec![], vec![four]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Identity Echo" => s(
            &["{3}{R}: Exile target creature or planeswalker you control. Reveal cards from the top of your library until you reveal a creature or planeswalker card. Put that card onto the battlefield and the rest on the bottom of your library in a random order. Activate only as a sorcery."],
            |d, _| {
                const FOUND: M = M::AnyOf(&[M::Creature, M::Planeswalker]);
                let dig = look!(How::Reveal, From::Until(FOUND, N::Fixed(1)), [Take::new(Many::All, FOUND, To::Battlefield)], Rest::BottomRandom);
                let n = activated(d, "{3}{R}", false, vec![YOUR_CREATURE_OR_PLANESWALKER], vec![Effect::Exile(0), dig]);
                d.activated[n].sorcery = true;
            },
        ),
        "Pictures of Spider-Man" => s(
            &[
                "When this artifact enters, look at the top five cards of your library. You may reveal up to two creature cards from among them and put them into your hand. Put the rest on the bottom of your library in a random order.",
                "{1}, {T}, Sacrifice this artifact: Create a Treasure token.",
            ],
            |d, t| {
                let five = look!(How::Look, From::Top(N::Fixed(5)), [Take::new(Many::UpTo(2), M::Creature, To::Hand)], Rest::BottomRandom);
                on(d, When::Enters, vec![], vec![five]);
                let n = activated(d, "{1}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Pulsar Squadron Ace" => s(
            &["When this creature enters, look at the top five cards of your library. You may reveal a Spacecraft card from among them and put it into your hand. Put the rest on the bottom of your library in a random order. If you didn't put a card into your hand this way, put a +1/+1 counter on this creature."],
            |d, _| {
                let five = look!(How::Look, From::Top(N::Fixed(5)), [Take::new(Many::UpTo(1), M::Subtype("Spacecraft"), To::Hand)], Rest::BottomRandom);
                on(d, When::Enters, vec![], vec![five, p4(W4cP4Effect::OnlyIf(W4cP4If::TookNone)), Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Rick Jones, Destined Sidekick" => s(
            &["{3}, {T}: Mill four cards. You may put a Hero or enchantment card from among those cards into your hand."],
            |d, _| {
                const FOUND: M = M::AnyOf(&[M::Subtype("Hero"), M::Enchantment]);
                let four = look!(How::Mill, From::Top(N::Fixed(4)), [Take::new(Many::UpTo(1), FOUND, To::Hand)], Rest::Stay);
                activated(d, "{3}", true, vec![], vec![four]);
            },
        ),
        "Seismic Sense" => s(
            &["Look at the top X cards of your library, where X is the number of lands you control. You may reveal a creature or land card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                const FOUND: M = M::AnyOf(&[M::Creature, M::Land]);
                let top = look!(How::Look, From::Top(N::YourLands), [Take::new(Many::UpTo(1), FOUND, To::Hand)], Rest::BottomRandom);
                spell(d, vec![], vec![top]);
            },
        ),
        "Sidequest: Catch a Fish // Cooking Campsite" => s(
            &[
                "At the beginning of your upkeep, look at the top card of your library. If it's an artifact or creature card, you may reveal it and put it into your hand. If you put a card into your hand this way, create a Food token and transform this enchantment.",
                "Back: {T}: Add {W}.",
                "Back: {3}, {T}, Sacrifice an artifact: Put a +1/+1 counter on each creature you control. Activate only as a sorcery.",
            ],
            |d, t| {
                const FOUND: M = M::AnyOf(&[M::Artifact, M::Creature]);
                let top = look!(How::Look, From::Top(N::Fixed(1)), [Take::new(Many::UpTo(1), FOUND, To::Hand)], Rest::Stay);
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                let took = p4(W4cP4Effect::OnlyIf(W4cP4If::Took(M::Any)));
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![top, took, food, Effect::TransformSelf]);
                let b = d.back.as_deref_mut().expect("Cooking Campsite");
                b.mana = Some(ManaSource::of(&[Color::White]));
                let n = activated(b, "{3}", true, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
                b.activated[n].sacrifice_artifact = true;
                b.activated[n].sorcery = true;
            },
        ),
        "Skyserpent Seeker" => s(
            &["Exhaust — {4}: Reveal cards from the top of your library until you reveal two land cards. Put those land cards onto the battlefield tapped and the rest on the bottom of your library in a random order. Put a +1/+1 counter on this creature."],
            |d, _| {
                let n = activated(d, "{4}", false, vec![], vec![two_lands(), Effect::CountersSelf { n: 1 }]);
                d.activated[n].exhaust = true;
            },
        ),
        "Town Greeter" => s(
            &["When this creature enters, mill four cards. You may put a land card from among them into your hand. If you put a Town card into your hand this way, you gain 2 life."],
            |d, _| {
                let four = look!(How::Mill, From::Top(N::Fixed(4)), [Take::new(Many::UpTo(1), M::Land, To::Hand)], Rest::Stay);
                let town = p4(W4cP4Effect::OnlyIf(W4cP4If::Took(M::Subtype("Town"))));
                on(d, When::Enters, vec![], vec![four, town, you_gain(2)]);
            },
        ),
        "U.S.S. Voyager, Lone Wanderer" => s(
            &[
                "When U.S.S. Voyager enters, reveal cards from the top of your library until you reveal two land cards. Put those land cards onto the battlefield tapped and the rest on the bottom of your library in a random order.",
                "Station",
                "8+ | Flying, vigilance",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![two_lands()]);
                station(d, 8);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::VIGILANCE);
            },
        ),
        "Open the Way" => s(
            &[
                "X can't be greater than the number of players in the game.",
                "Reveal cards from the top of your library until you reveal X land cards. Put those land cards onto the battlefield tapped and the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.mana_ext.w4c_p4.x_at_most_players = true;
                let dig = look!(How::Reveal, From::Until(M::Land, N::X), [Take::new(Many::All, M::Land, To::BattlefieldTapped)], Rest::BottomRandom);
                spell(d, vec![], vec![dig]);
            },
        ),
        "Green Sun's Twilight" => s(
            &["Reveal the top X plus one cards of your library. Choose a creature card and/or a land card from among them. Put those cards into your hand and the rest on the bottom of your library in a random order. If X is 5 or more, instead put the chosen cards onto the battlefield or into your hand and the rest on the bottom of your library in a random order."],
            |d, _| {
                // Ruling (2023-02-04): both chosen cards go to the same place. So with X at least 5, first
                // which cards go onto the battlefield; choosing none there means they go to the hand.
                const KINDS: &[M] = &[M::Creature, M::Land];
                const EITHER: M = M::AnyOf(KINDS);
                const FIELD: Take = Take {
                    when: Only::XAtLeast(5),
                    ..Take::new(Many::OneForEach { kinds: KINDS, least: 0 }, EITHER, To::Battlefield)
                };
                const HAND: Take = Take {
                    when: Only::NoneChosen,
                    ..Take::new(Many::OneForEach { kinds: KINDS, least: 1 }, EITHER, To::Hand)
                };
                let top = look!(How::Reveal, From::Top(N::XPlusOne), [FIELD, HAND], Rest::BottomRandom);
                spell(d, vec![], vec![top]);
            },
        ),
        "Leyline Dowser" => s(
            &[
                "{1}, {T}: Mill a card. You may put an instant or sorcery card milled this way into your hand.",
                "Tap an untapped legendary creature you control: Untap this artifact.",
            ],
            |d, _| {
                const FOUND: M = M::AnyOf(&[M::Instant, M::Sorcery]);
                let one = look!(How::Mill, From::Top(N::Fixed(1)), [Take::new(Many::UpTo(1), FOUND, To::Hand)], Rest::Stay);
                activated(d, "{1}", true, vec![], vec![one]);
                // The player picks the creature (`tap_untapped_legendary` would pick it for them).
                let n = activated(d, "", false, vec![], vec![Effect::UntapSelf]);
                d.activated[n].tap_named_permanent = Some(Filter { legendary_only: true, ..YOUR_CREATURE });
            },
        ),
        "Kaalia, Zenith Seeker" => s(
            &["When Kaalia enters, look at the top six cards of your library. You may reveal an Angel card, a Demon card, and/or a Dragon card from among them and put them into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                const KINDS: &[M] = &[M::Subtype("Angel"), M::Subtype("Demon"), M::Subtype("Dragon")];
                let six = look!(How::Look, From::Top(N::Fixed(6)), [Take::new(Many::OneForEach { kinds: KINDS, least: 0 }, M::AnyOf(KINDS), To::Hand)], Rest::BottomRandom);
                on(d, When::Enters, vec![], vec![six]);
            },
        ),
        "Vastlands Scavenger // Bind to Life" => s(&["This creature enters prepared."], |d, _| {
            d.prepare.card = true;
            d.prepare.enters_prepared = true;
            let seven = look!(How::Mill, From::Top(N::Fixed(7)), [Take::new(Many::Exactly(1), M::Creature, To::Battlefield)], Rest::Stay);
            d.omen = Some(bolt_core::Omen {
                name: "Bind to Life".into(),
                cost: ManaCost::parse("{4}{G}").expect("cost"),
                instant: true,
                spell: Ability::new(vec![], vec![seven]),
            });
        }),
        _ => None,
    }
}

pub const W4_C_P4_SCRIPTED: &[&str] = &[
    "Goblin Ringleader",
    "Sylvan Messenger",
    "Cantankerous Keepers",
    "Proteus Staff",
    "Synthetic Destiny",
    "Explorer's Scope",
    "Planar Genesis",
    "Risen Reef",
    "Dovin, Grand Arbiter",
    "Through the Forest Gate",
    "Songbirds' Blessing",
    "Descendants' Fury",
    "Cream of the Crop",
    "Gishath, Sun's Avatar",
    "Nissa, Steward of Elements",
    "Dihada, Binder of Wills",
    "Icon of Ancestry",
    "Ajani, Outland Chaperone",
    "Consult the Star Charts",
    "Eerie Gravestone",
    "Identity Echo",
    "Pictures of Spider-Man",
    "Pulsar Squadron Ace",
    "Rick Jones, Destined Sidekick",
    "Seismic Sense",
    "Sidequest: Catch a Fish // Cooking Campsite",
    "Skyserpent Seeker",
    "Town Greeter",
    "U.S.S. Voyager, Lone Wanderer",
    "Open the Way",
    "Green Sun's Twilight",
    "Leyline Dowser",
    "Kaalia, Zenith Seeker",
    "Vastlands Scavenger // Bind to Life",
];
