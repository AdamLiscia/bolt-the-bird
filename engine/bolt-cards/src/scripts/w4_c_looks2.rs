//! Cards push 4, engine lane looks2: looks at the top cards with something new in or around them
//! (bolt-core's game/w4c_looks2.rs and game/w4c_p4.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_looks2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::W4cC2When;
use bolt_core::game::w3c_a::{
    W3cACount, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{
    W4cLooks2Effect as Looks2, W4cP4Count as N, W4cP4Effect, W4cP4From as From, W4cP4How as How,
    W4cP4HowMany as Many, W4cP4Look, W4cP4Match as M, W4cP4Rest as Rest, W4cP4Take as Take, W4cP4To as To,
    W4cP4When, W4cP4Who as Whose,
};

/// `Effect::LaneW4cP4(Look(..))` of a constant [`W4cP4Look`], as w4_c_p4's.
macro_rules! look {
    ($how:expr, $from:expr, [$($take:expr),*], $rest:expr) => {{
        const TAKES: &[Take] = &[$($take),*];
        const LOOK: &W4cP4Look = &W4cP4Look { who: Whose::You, from: $from, how: $how, takes: TAKES, rest: $rest };
        Effect::LaneW4cP4(W4cP4Effect::Look(LOOK))
    }};
}

const fn looks2(e: Looks2) -> Effect {
    Effect::LaneW4cLooks2(e)
}

fn crew(d: &mut CardDef, n: u8) {
    let i = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[i].crew = n;
}

/// A card with this keyword.
const fn with(k: Keywords) -> M {
    M::Keyword(k)
}

/// Selective Adaptation's list, in its order.
const ADAPTATIONS: &[M] = &[
    with(Keywords::FLYING),
    with(Keywords::FIRST_STRIKE),
    with(Keywords::DOUBLE_STRIKE),
    with(Keywords::DEATHTOUCH),
    with(Keywords::HASTE),
    with(Keywords::HEXPROOF),
    with(Keywords::INDESTRUCTIBLE),
    with(Keywords::LIFELINK),
    with(Keywords::MENACE),
    with(Keywords::REACH),
    with(Keywords::TRAMPLE),
    with(Keywords::VIGILANCE),
];

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "T'Chaka, Venerable King" => s(
            &[
                "When T'Chaka enters, mill three cards, then you may put an artifact or land card from among the milled cards into your hand.",
                "{3}, Exile this card from your graveyard: You become the monarch. Activate only if you control your commander.",
            ],
            |d, _| {
                const FOUND: M = M::AnyOf(&[M::Artifact, M::Land]);
                let three = look!(How::Mill, From::Top(N::Fixed(3)), [Take::new(Many::UpTo(1), FOUND, To::Hand)], Rest::Stay);
                on(d, When::Enters, vec![], vec![three]);
                let n = activated(d, "{3}", false, vec![], vec![Effect::BecomeMonarch]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
                d.activated[n].lpa_only_if = Some(Condition::ControlCommander);
            },
        ),
        "Mole Module" => s(
            &[
                "Whenever this Vehicle deals combat damage to a player, mill four cards. You may put a permanent card from among them onto the battlefield.",
                "Crew 2",
            ],
            |d, _| {
                let four = look!(How::Mill, From::Top(N::Fixed(4)), [Take::new(Many::UpTo(1), M::Permanent, To::Battlefield)], Rest::Stay);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![four]);
                crew(d, 2);
            },
        ),
        "Gamekeeper" => s(
            &["When this creature dies, you may exile it. If you do, reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield and put all other cards revealed this way into your graveyard."],
            |d, _| {
                let dig = look!(How::Reveal, From::Until(M::Creature, N::Fixed(1)), [Take::new(Many::All, M::Creature, To::Battlefield)], Rest::GraveyardButFound);
                may(d, When::Dies, vec![], vec![Effect::ExileSourceFromGraveyardOrStop, dig]);
            },
        ),
        "Ancient Stirrings" => s(
            &["Look at the top five cards of your library. You may reveal a colorless card from among them and put it into your hand. Then put the rest on the bottom of your library in any order."],
            |d, _| {
                let five = look!(How::Look, From::Top(N::Fixed(5)), [Take::new(Many::UpTo(1), M::Colorless, To::Hand)], Rest::BottomAnyOrder);
                spell(d, vec![], vec![five]);
            },
        ),
        // Put back one at a time, each on top of the last.
        "Soothsaying" => s(
            &[
                "{3}{U}{U}: Shuffle your library.",
                "{X}: Look at the top X cards of your library, then put them back in any order.",
            ],
            |d, _| {
                activated(d, "{3}{U}{U}", false, vec![], vec![Effect::LaneLpPb(bolt_core::LpPbEffect::ShuffleYourLibrary)]);
                let top = look!(How::Look, From::Top(N::X), [Take::new(Many::All, M::Any, To::Top)], Rest::Stay);
                activated(d, "{X}", false, vec![], vec![top]);
            },
        ),
        "Sapling of Colfenor" => s(
            &[
                "Whenever Sapling of Colfenor attacks, reveal the top card of your library. If it's a creature card, you gain life equal to that card's toughness, lose life equal to its power, then put it into your hand.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![looks2(Looks2::TopCreatureLifeThenHand)]);
            },
        ),
        "Audacious Reshapers" => s(
            &["{T}, Sacrifice an artifact: Reveal cards from the top of your library until you reveal an artifact card. Put that card onto the battlefield and the rest on the bottom of your library in a random order. This creature deals damage to you equal to the number of cards revealed this way."],
            |d, _| {
                let dig = look!(How::Reveal, From::Until(M::Artifact, N::Fixed(1)), [Take::new(Many::All, M::Artifact, To::Battlefield)], Rest::BottomRandomButFound);
                let n = activated(d, "", true, vec![], vec![dig, looks2(Looks2::DamageYouPerCardSeen)]);
                d.activated[n].sacrifice_artifact = true;
            },
        ),
        "Aspiring Champion" => s(
            &[
                "Ruinous Ascension — When this creature deals combat damage to a player, sacrifice it. If you do, reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield, then shuffle the rest into your library. If that creature is a Demon, it deals damage equal to its power to each opponent.",
            ],
            |d, _| {
                let dig = look!(How::Reveal, From::Until(M::Creature, N::Fixed(1)), [Take::new(Many::All, M::Creature, To::Battlefield)], Rest::Shuffle);
                let demon = looks2(Looks2::IfTakenIsItHitsEachOpponent("Demon"));
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![looks2(Looks2::SacrificeSourceOrStop), dig, demon]);
            },
        ),
        "Industrial Advancement" => s(
            &["At the beginning of your end step, you may sacrifice a creature. If you do, look at the top X cards of your library, where X is that creature's mana value. You may put a creature card from among them onto the battlefield. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let top = look!(How::Look, From::Top(N::SacrificedManaValue), [Take::new(Many::UpTo(1), M::Creature, To::Battlefield)], Rest::BottomRandom);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![looks2(Looks2::MaySacrificeCreature), top]);
            },
        ),
        "Empty the Laboratory" => s(
            &["Sacrifice X Zombies, then reveal cards from the top of your library until you reveal a number of Zombie creature cards equal to the number of Zombies sacrificed this way. Put those cards onto the battlefield and the rest on the bottom of your library in a random order."],
            |d, _| {
                const ZOMBIES: M = M::All(&[M::Creature, M::Subtype("Zombie")]);
                let dig = look!(How::Reveal, From::Until(ZOMBIES, N::SacrificedX), [Take::new(Many::All, ZOMBIES, To::Battlefield)], Rest::BottomRandom);
                spell(d, vec![], vec![looks2(Looks2::SacrificeX("Zombie")), dig]);
            },
        ),
        "Conjurer's Mantle" => s(
            &[
                "Equipped creature gets +1/+1 and has vigilance.",
                "Whenever equipped creature attacks, look at the top six cards of your library. You may reveal a card that shares a creature type with that creature from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::VIGILANCE);
                let six = look!(How::Look, From::Top(N::Fixed(6)), [Take::new(Many::UpTo(1), M::SharesTypeWithSacrificed, To::Hand)], Rest::BottomRandom);
                on(d, When::W4cLooks2EquippedAttacks, vec![], vec![looks2(Looks2::NoteTypesOfAttacker), six]);
                equip(d, "{1}");
            },
        ),
        "For the Ancestors" => s(
            &[
                "Choose a creature type. Look at the top six cards of your library. You may reveal any number of cards of the chosen type from among them and put the revealed cards into your hand. Put the rest on the bottom of your library in a random order.",
                "Flashback {3}{G}",
            ],
            |d, _| {
                let six = look!(How::Look, From::Top(N::Fixed(6)), [Take::new(Many::AnyNumber, M::ChosenType, To::Hand)], Rest::BottomRandom);
                spell(d, vec![], vec![looks2(Looks2::ChooseCreatureType), six]);
                d.flashback = ManaCost::parse("{3}{G}");
            },
        ),
        // Both cards go the same way: one put on top, the other follows it there.
        "Dream Cache" => s(
            &["Draw three cards, then put two cards from your hand both on top of your library or both on the bottom of your library."],
            |d, _| {
                const BOTTOM: Take = Take { when: W4cP4When::NoneChosen, ..Take::new(Many::Exactly(2), M::Any, To::Bottom) };
                let two = look!(How::Look, From::YourHand, [Take::new(Many::ExactlyOrNone(2), M::Any, To::Top), BOTTOM], Rest::Stay);
                spell(d, vec![], vec![draw(3), two]);
            },
        ),
        "Ao, the Dawn Sky" => s(
            &[
                "When Ao dies, choose one —",
                "• Look at the top seven cards of your library. Put any number of nonland permanent cards with total mana value 4 or less from among them onto the battlefield. Put the rest on the bottom of your library in a random order.",
                "• Put two +1/+1 counters on each permanent you control that's a creature or Vehicle.",
            ],
            |d, _| {
                const FOUND: M = M::All(&[M::Permanent, M::Not(&M::Land), M::ManaValueAtMost(N::Fixed(4))]);
                let seven = look!(How::Look, From::Top(N::Fixed(7)), [Take::new(Many::AnyNumberTotalManaValue(4), FOUND, To::Battlefield)], Rest::BottomRandom);
                let two = |what| W3cAEffect::Run(W3cACount::Fixed(2), Do::Counters(On::Each(W::You, what))).effect();
                let vehicles = What { noncreature: true, ..What::sub(&["Vehicle"]) };
                let counters = vec![two(What::CREATURE), two(vehicles)];
                on_modal(d, When::Dies, None, vec![Ability::new(vec![], vec![seven]), Ability::new(vec![], counters)]);
            },
        ),
        "Selective Adaptation" => s(
            &["Reveal the top seven cards of your library. Choose from among them a card with flying, a card with first strike, and so on for double strike, deathtouch, haste, hexproof, indestructible, lifelink, menace, reach, trample, and vigilance. Put one of the chosen cards onto the battlefield, the other chosen cards into your hand, and the rest into your graveyard."],
            |d, _| {
                const ONE_OF_THEM: M = M::All(&[M::Chosen, M::Permanent]);
                let seven = look!(
                    How::Reveal,
                    From::Top(N::Fixed(7)),
                    [
                        Take::new(Many::OneForEachMust(ADAPTATIONS), M::AnyOf(ADAPTATIONS), To::Choose),
                        Take::new(Many::Exactly(1), ONE_OF_THEM, To::Battlefield),
                        Take::new(Many::All, M::Chosen, To::Hand)
                    ],
                    Rest::Graveyard
                );
                spell(d, vec![], vec![seven]);
            },
        ),
        "Gandalf, Westward Voyager" => s(
            &["Whenever you cast a spell with mana value 5 or greater, each opponent reveals the top card of their library. If any of those cards shares a card type with that spell, copy that spell, you may choose new targets for the copy, and each opponent draws a card. Otherwise, you draw a card."],
            |d, _| {
                let copy = looks2(Looks2::CopyThatSpellIfATopCardSharesItsType);
                on(d, When::W4cC2(W4cC2When::YouCastManaValueAtLeast(5)), vec![], vec![copy]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_LOOKS2_SCRIPTED: &[&str] = &[
    "T'Chaka, Venerable King",
    "Mole Module",
    "Gamekeeper",
    "Ancient Stirrings",
    "Soothsaying",
    "Sapling of Colfenor",
    "Audacious Reshapers",
    "Aspiring Champion",
    "Industrial Advancement",
    "Empty the Laboratory",
    "Conjurer's Mantle",
    "For the Ancestors",
    "Dream Cache",
    "Ao, the Dawn Sky",
    "Selective Adaptation",
    "Gandalf, Westward Voyager",
];
