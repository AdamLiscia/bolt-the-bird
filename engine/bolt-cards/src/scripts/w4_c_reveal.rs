//! Cards push 4, engine lane reveal: "reveal until", and what happens with the rest (bolt-core's
//! game/w4c_reveal.rs and game/w4c_p4.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_reveal.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cCEffect, W3cSpell, W3cTimes};
use bolt_core::game::w3c_a::{
    W3cACount, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{
    LpPdSlot, W4cP4Count as N, W4cP4Effect, W4cP4From as From, W4cP4How as How, W4cP4HowMany as Many,
    W4cP4Look, W4cP4Match as M, W4cP4Rest as Rest, W4cP4Take as Take, W4cP4To as To, W4cP4Who as Whose,
    W4cRevealEffect as Reveal,
};

/// `Effect::LaneW4cP4(Look(..))` of a constant [`W4cP4Look`], as w4_c_p4's.
macro_rules! look {
    ($how:expr, $from:expr, [$($take:expr),*], $rest:expr) => {{
        const TAKES: &[Take] = &[$($take),*];
        const LOOK: &W4cP4Look = &W4cP4Look { who: Whose::You, from: $from, how: $how, takes: TAKES, rest: $rest };
        Effect::LaneW4cP4(W4cP4Effect::Look(LOOK))
    }};
}

const fn reveal(e: Reveal) -> Effect {
    Effect::LaneW4cReveal(e)
}

const PERMANENT_YOU_OWN: Filter = Filter {
    players: false,
    any_permanent: true,
    owned_by_you: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Shifting Shadow" => s(
            &[
                "Enchant creature",
                "Enchanted creature has haste and \"At the beginning of your upkeep, destroy this creature. Reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield and attach Shifting Shadow to it, then put all other cards revealed this way on the bottom of your library in a random order.\"",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                attached(d, false, 0, 0, Keywords::HASTE);
                on(d, When::W4cRevealHostsUpkeep, vec![], vec![reveal(Reveal::DestroyHostAndMoveToNext)]);
            },
        ),
        "Curse of Unbinding" => s(
            &[
                "Enchant player",
                "At the beginning of enchanted player's upkeep, that player reveals cards from the top of their library until they reveal a creature card. Put that card onto the battlefield under your control. That player puts the rest of the revealed cards into their graveyard.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let take = reveal(Reveal::ThatPlayersCreatureUnderYourControl);
                on(d, When::W4cRevealEnchantedPlayersUpkeep, vec![], vec![take]);
            },
        ),
        "Chaos Mutation" => s(
            &["Exile any number of target creatures controlled by different players. For each creature exiled this way, its controller reveals cards from the top of their library until they reveal a creature card, puts that card onto the battlefield, then puts the rest on the bottom of their library in a random order."],
            |d, _| {
                let targets = per_player(CREATURE, LpPdSlot::EachDifferentPlayer);
                d.spell = Some(up_to(targets, vec![reveal(Reveal::ExileTargetsForNextCreatures)]));
            },
        ),
        "Reality Scramble" => s(
            &[
                "Put target permanent you own on the bottom of your library. Reveal cards from the top of your library until you reveal a card that shares a card type with that permanent. Put that card onto the battlefield and the rest on the bottom of your library in a random order.",
                "Retrace",
            ],
            |d, _| {
                const SHARES: M = M::SharesCardTypeWithBottomed;
                // An instant or sorcery card that's kindred can't enter the battlefield (CR 304.4).
                const CAN_ENTER: M = M::All(&[SHARES, M::Permanent]);
                let dig = look!(How::Reveal, From::Until(SHARES, N::Fixed(1)), [Take::new(Many::All, CAN_ENTER, To::Battlefield)], Rest::BottomRandomButFound);
                spell(d, vec![PERMANENT_YOU_OWN], vec![reveal(Reveal::PutOnBottomNotingTypes(0)), dig]);
                d.mana_ext.retrace = true;
            },
        ),
        "Mass Polymorph" => s(
            &["Exile all creatures you control, then reveal cards from the top of your library until you reveal that many creature cards. Put all creature cards revealed this way onto the battlefield, then shuffle the rest of the revealed cards into your library."],
            |d, _| {
                let exile = W3cAEffect::Exile(On::Each(W::You, What::CREATURE)).effect();
                let count = W3cAEffect::Keep(W3cACount::ThisWay(W::Everyone, What::ANY)).effect();
                let dig = look!(How::Reveal, From::Until(M::Creature, N::Kept), [Take::new(Many::All, M::Creature, To::Battlefield)], Rest::Shuffle);
                spell(d, vec![], vec![exile, count, dig]);
            },
        ),
        "Genesis Storm" => s(
            &[
                "When you cast this spell, copy it for each time you've cast your commander from the command zone this game.",
                "Reveal cards from the top of your library until you reveal a nonland permanent card. You may put that card onto the battlefield. Then put all cards revealed this way that weren't put onto the battlefield on the bottom of your library in a random order.",
            ],
            |d, _| {
                const FOUND: M = M::All(&[M::Permanent, M::Not(&M::Land)]);
                let dig = look!(How::Reveal, From::Until(FOUND, N::Fixed(1)), [Take::new(Many::UpTo(1), FOUND, To::Battlefield)], Rest::BottomRandom);
                spell(d, vec![], vec![dig]);
                // As Skull Storm's (w3_c_c).
                let copies = Effect::LaneW3cC(W3cCEffect::CopySpell { of: W3cSpell::This, n: W3cTimes::CommanderCasts, rider: None, gains: None });
                on(d, When::YouCastThis, vec![], vec![copies]);
            },
        ),
        "Aethermage's Touch" => s(
            &["Reveal the top four cards of your library. You may put a creature card from among them onto the battlefield. It gains \"At the beginning of your end step, return this creature to its owner's hand.\" Then put the rest of the cards revealed this way on the bottom of your library in any order."],
            |d, _| {
                let four = look!(How::Reveal, From::Top(N::Fixed(4)), [Take::new(Many::UpTo(1), M::Creature, To::Battlefield)], Rest::BottomAnyOrder);
                spell(d, vec![], vec![four, reveal(Reveal::ItGainsReturnAtYourEndStep { trigger: 0 })]);
                on(d, When::Never, vec![], vec![reveal(Reveal::ReturnItToHand)]);
            },
        ),
        "Telling Time" => s(
            &["Look at the top three cards of your library. Put one of those cards into your hand, one on top of your library, and one on the bottom of your library."],
            |d, _| {
                let three = look!(How::Look, From::Top(N::Fixed(3)), [Take::new(Many::Exactly(1), M::Any, To::Hand), Take::new(Many::Exactly(1), M::Any, To::Top)], Rest::BottomAnyOrder);
                spell(d, vec![], vec![three]);
            },
        ),
        "Muxus, Goblin Grandee" => s(
            &[
                "When Muxus enters, reveal the top six cards of your library. Put all Goblin creature cards with mana value 5 or less from among them onto the battlefield and the rest on the bottom of your library in a random order.",
                "Whenever Muxus attacks, it gets +1/+1 until end of turn for each other Goblin you control.",
            ],
            |d, _| {
                const GOBLINS: M = M::All(&[M::Creature, M::Subtype("Goblin"), M::ManaValueAtMost(N::Fixed(5))]);
                let six = look!(How::Reveal, From::Top(N::Fixed(6)), [Take::new(Many::All, GOBLINS, To::Battlefield)], Rest::BottomRandom);
                on(d, When::Enters, vec![], vec![six]);
                let others = W3cACount::Permanents(W::You, What::sub(&["Goblin"]).other());
                let pump = Do::Pump { on: On::Source, power: 1, toughness: 1 };
                on(d, When::Attacks, vec![], vec![W3cAEffect::Run(others, pump).effect()]);
            },
        ),
        "Thranduil, Sindarin Liege // Silvan Rally" => s(
            &[
                "Other Elves you control get +1/+1.",
                "Landfall — Whenever a land you control enters, create a 1/1 green Elf creature token.",
                "Omen: Mill four cards, then put up to two land cards from among them into your hand.",
            ],
            |d, t| {
                lord(d, "Elf");
                let elf = Effect::CreateToken { who: Who::You, def: t.grown("elf_1_1_green"), n: 1 };
                on(d, When::LandYouControlEnters, vec![], vec![elf]);
                let four = look!(How::Mill, From::Top(N::Fixed(4)), [Take::new(Many::UpTo(2), M::Land, To::Hand)], Rest::Stay);
                omen(d, Ability::new(vec![], vec![four]));
                d.adventure = true;
            },
        ),
        "Heroes' Podium" => s(
            &[
                "Each legendary creature you control gets +1/+1 for each other legendary creature you control.",
                "{X}, {T}: Look at the top X cards of your library. You may reveal a legendary creature card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let anthem = d.statics.last_mut().expect("the anthem");
                (anthem.power, anthem.toughness) = (1, 1);
                anthem.scale = Some(W3cACount::W4cOtherLegendaryCreatures.scale());
                const LEGEND: M = M::All(&[M::Legendary, M::Creature]);
                let top = look!(How::Look, From::Top(N::X), [Take::new(Many::UpTo(1), LEGEND, To::Hand)], Rest::BottomRandom);
                activated(d, "{X}", true, vec![], vec![top]);
            },
        ),
        "Yuna's Whistle" => s(
            &["Reveal cards from the top of your library until you reveal a creature card. Put that card into your hand and the rest on the bottom of your library in a random order. When you reveal a creature card this way, put X +1/+1 counters on target creature you control, where X is the mana value of that card."],
            |d, _| {
                let dig = look!(How::Reveal, From::Until(M::Creature, N::Fixed(1)), [Take::new(Many::All, M::Creature, To::Hand)], Rest::BottomRandom);
                spell(d, vec![], vec![dig, reveal(Reveal::WhenFoundItsManaValue { trigger: 0 })]);
                let counters = W3cAEffect::Run(W3cACount::Amount, Do::Counters(On::Slot(0))).effect();
                on(d, When::Never, vec![YOUR_CREATURE], vec![counters]);
            },
        ),
        "An Unearthly Child" => s(
            &["I, II, III — Reveal cards from the top of your library until you reveal a Doctor card, a card with doctor's companion, or a Vehicle card. Put that card into your hand and the rest on the bottom of your library in a random order."],
            |d, _| {
                const FOUND: M = M::AnyOf(&[M::Subtype("Doctor"), M::DoctorsCompanion, M::Subtype("Vehicle")]);
                let dig = look!(How::Reveal, From::Until(FOUND, N::Fixed(1)), [Take::new(Many::All, FOUND, To::Hand)], Rest::BottomRandom);
                for n in 1..=3 {
                    chapter(d, n, Ability::new(vec![], vec![dig]));
                }
            },
        ),
        "Old Stickfingers" => s(
            &[
                "When you cast this spell, reveal cards from the top of your library until you reveal X creature cards. Put all creature cards revealed this way into your graveyard, then put the rest on the bottom of your library in a random order.",
                "Old Stickfingers's power and toughness are each equal to the number of creature cards in your graveyard.",
            ],
            |d, _| {
                on(d, When::YouCastThis, vec![], vec![reveal(Reveal::XCreaturesToGraveyard)]);
                let creatures = W3cACount::Cards(W::You, What::CREATURE);
                d.subsystems.w3c_a.cda = Some((Some(creatures), Some(creatures)));
            },
        ),
        "Kruphix's Insight" => s(
            &["Reveal the top six cards of your library. Put up to three enchantment cards from among them into your hand and the rest of the revealed cards into your graveyard."],
            |d, _| {
                let six = look!(How::Reveal, From::Top(N::Fixed(6)), [Take::new(Many::UpTo(3), M::Enchantment, To::Hand)], Rest::Graveyard);
                spell(d, vec![], vec![six]);
            },
        ),
        "Treasure Hunt" => s(
            &["Reveal cards from the top of your library until you reveal a nonland card, then put all cards revealed this way into your hand."],
            |d, _| {
                let dig = look!(How::Reveal, From::Until(M::Not(&M::Land), N::Fixed(1)), [Take::new(Many::All, M::Any, To::Hand)], Rest::Stay);
                spell(d, vec![], vec![dig]);
            },
        ),
        "Tazri, Beacon of Unity" => s(
            &[
                "This spell costs {1} less to cast for each creature in your party.",
                "{2/U}{2/B}{2/R}{2/G}: Look at the top six cards of your library. You may reveal up to two Cleric, Rogue, Warrior, Wizard, and/or Ally cards from among them and put them into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::LpPdPerPartyMember);
                const PARTY: M = M::AnyOf(&[M::Subtype("Cleric"), M::Subtype("Rogue"), M::Subtype("Warrior"), M::Subtype("Wizard"), M::Subtype("Ally")]);
                let six = look!(How::Look, From::Top(N::Fixed(6)), [Take::new(Many::UpTo(2), PARTY, To::Hand)], Rest::BottomRandom);
                activated(d, "{2/U}{2/B}{2/R}{2/G}", false, vec![], vec![six]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_REVEAL_SCRIPTED: &[&str] = &[
    "Shifting Shadow",
    "Curse of Unbinding",
    "Chaos Mutation",
    "Reality Scramble",
    "Mass Polymorph",
    "Genesis Storm",
    "Aethermage's Touch",
    "Telling Time",
    "Muxus, Goblin Grandee",
    "Thranduil, Sindarin Liege // Silvan Rally",
    "Heroes' Podium",
    "Yuna's Whistle",
    "An Unearthly Child",
    "Old Stickfingers",
    "Kruphix's Insight",
    "Treasure Hunt",
    "Tazri, Beacon of Unity",
];
