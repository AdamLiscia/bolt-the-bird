//! Push 4 core, lane toplib: cards that search or use the top of the library. Card text:
//! assets/CMD_oracle_ext.json. Engine: bolt-core/src/game/w4c_toplib.rs, and w4c_p4.rs for Saheeli's
//! Directive's look. Tests: tests/w4_c_toplib.rs.

use super::*;
use bolt_core::game::w3c_g::W3cGEffect;
use bolt_core::game::w3c_h::W3cHEffect;
use bolt_core::{
    W4cP4Count, W4cP4Effect, W4cP4From, W4cP4How, W4cP4HowMany, W4cP4Look, W4cP4Match, W4cP4Rest, W4cP4Take,
    W4cP4To, W4cP4Who, W4cToplibEffect as Op,
};

const fn top(e: Op) -> Effect {
    Effect::LaneW4cToplib(e)
}

/// A search whose card the next effect places.
fn find(what: SearchFor) -> Effect {
    search(what, SearchTo::LpPdHold)
}

/// Saheeli's Directive: any number of artifact cards with mana value X or less from the top X.
const DIRECTIVE: &W4cP4Look = &W4cP4Look {
    who: W4cP4Who::You,
    from: W4cP4From::Top(W4cP4Count::X),
    how: W4cP4How::Reveal,
    takes: &[W4cP4Take::new(
        W4cP4HowMany::AnyNumber,
        W4cP4Match::All(&[W4cP4Match::Artifact, W4cP4Match::ManaValueAtMost(W4cP4Count::X)]),
        W4cP4To::Battlefield,
    )],
    rest: W4cP4Rest::Graveyard,
};

/// "Target creature defending player controls".
const DEFENDERS_CREATURE: Filter = Filter {
    mp_that_player: true,
    ..OPP_CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Mayael the Anima" => s(
            &["{3}{R}{G}{W}, {T}: Look at the top five cards of your library. You may put a creature card with power 5 or greater from among them onto the battlefield. Put the rest on the bottom of your library in any order."],
            |d, _| {
                let look = top(Op::LookForCreaturePower { n: 5, power: 5 });
                activated(d, "{3}{R}{G}{W}", true, vec![], vec![look]);
            },
        ),
        "Nazahn, Revered Bladesmith" => s(
            &[
                "When Nazahn enters, search your library for an Equipment card and reveal it. If you reveal a card named Hammer of Nazahn this way, put it onto the battlefield. Otherwise, put that card into your hand. Then shuffle.",
                "Whenever an equipped creature you control attacks, you may tap target creature defending player controls.",
            ],
            |d, _| {
                let place = top(Op::FoundToBattlefieldIfNamed("Hammer of Nazahn"));
                on(d, When::Enters, vec![], vec![find(SearchFor::Subtype("Equipment")), place]);
                may(d, When::W4cToplibEquippedYouControlAttacks, vec![DEFENDERS_CREATURE], vec![Effect::Tap(0)]);
            },
        ),
        "Strata Scythe" => s(
            &[
                "Imprint — When this Equipment enters, search your library for a land card, exile it, then shuffle.",
                "Equipped creature gets +1/+1 for each land on the battlefield with the same name as the exiled card.",
                "Equip {3}",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![find(SearchFor::Land), top(Op::ImprintFound)]);
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::W4cToplibLandsNamedAsImprinted);
                equip(d, "{3}");
            },
        ),
        "Saheeli's Directive" => s(
            &[
                "Improvise",
                "Reveal the top X cards of your library. You may put any number of artifact cards with mana value X or less from among them onto the battlefield. Then put all cards revealed this way that weren't put onto the battlefield into your graveyard.",
            ],
            |d, _| {
                d.mana_ext.improvise = true;
                spell(d, vec![], vec![Effect::LaneW4cP4(W4cP4Effect::Look(DIRECTIVE))]);
            },
        ),
        "Moonlight Bargain" => s(
            &["Look at the top five cards of your library. For each card, put that card into your graveyard unless you pay 2 life. Then put the rest into your hand."],
            |d, _| spell(d, vec![], vec![top(Op::LookPayLifeForEach { n: 5, life: 2 })]),
        ),
        "Predict" => s(
            &["Choose a card name, then target player mills a card. If a card with the chosen name was milled this way, you draw two cards. Otherwise, you draw a card."],
            |d, _| {
                let mill = top(Op::MillNamedDraw { slot: 0, hit: 2, miss: 1 });
                spell(d, vec![Filter::PLAYER], vec![top(Op::ChooseNameForMill(0)), mill]);
            },
        ),
        "Vault 112: Sadistic Simulation" => s(
            &[
                "I, II — Tap up to one target creature and put a stun counter on it. You get {E}{E} .",
                "III — Pay any amount of {E}. If you paid one or more {E} this way, shuffle your library, then exile that many cards from the top. You may play one of those cards without paying its mana cost.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                for n in [1, 2] {
                    chapter(d, n, up_to(vec![CREATURE], vec![Effect::TapAndStun(0), Effect::Energy(2)]));
                }
                const THEN: &[Effect] = &[top(Op::ShuffleExilePaidPlayOneFree)];
                let pay = Effect::LaneW3cH(W3cHEffect::MayPayAnyEnergy { then: THEN });
                chapter(d, 3, Ability::new(vec![], vec![pay]));
            },
        ),
        "Scattering Stroke" => s(
            &["Counter target spell. Clash with an opponent. If you win, at the beginning of your next main phase, you may add an amount of {C} equal to that spell's mana value."],
            |d, _| {
                const WIN: &[Effect] = &[top(Op::AtNextMain { trigger: 0 })];
                let clash = Effect::LaneW3cG(W3cGEffect::Clash { defending: false, win: WIN });
                spell(d, vec![SPELL], vec![top(Op::NoteManaValue(0)), Effect::Counter(0), clash]);
                may(d, When::Never, vec![], vec![top(Op::AddColorlessAmount)]);
            },
        ),
        "Technomancer" => s(
            &["When this creature enters, mill three cards, then return any number of artifact creature cards with total mana value 6 or less from your graveyard to the battlefield."],
            |d, _| {
                let back = top(Op::ReturnArtifactCreatures(6));
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }, back]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_TOPLIB_SCRIPTED: &[&str] = &[
    "Mayael the Anima",
    "Nazahn, Revered Bladesmith",
    "Strata Scythe",
    "Saheeli's Directive",
    "Moonlight Bargain",
    "Predict",
    "Vault 112: Sadistic Simulation",
    "Scattering Stroke",
    "Technomancer",
];
