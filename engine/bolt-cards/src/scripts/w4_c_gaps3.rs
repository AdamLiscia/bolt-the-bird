//! Push 4 core, lane gaps3: precon cards whose pieces were spread over lanes exilecast, foretell and
//! addcost, with what was missing in bolt-core game/w4c_gaps3.rs. Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_gaps3.rs.
use super::*;
use bolt_core::W4cExilecastEffect as X;
use bolt_core::W4cGaps3Effect as Fx;
use bolt_core::{
    LpPdEffect, W3cEEffect, W3cEMana, W3cEN, W3cEPlay, W3cEUntil, W3cEWho, W4cObjects, W4cPay, W4cxFind,
    W4cxMax, W4cxN, W4cxOffer,
};

const fn lane(e: Fx) -> Effect {
    Effect::LaneW4cGaps3(e)
}

fn cost(c: &str) -> ManaCost {
    ManaCost::parse(c).expect("cost")
}

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

#[rustfmt::skip]
pub(super) fn script(name: &str) -> Option<Script> {
    match name {
        "Oona, Queen of the Fae" => s(
            &["{X}{U/B}: Choose a color. Target opponent exiles the top X cards of their library. For each card of the chosen color exiled this way, create a 1/1 blue and black Faerie Rogue creature token with flying."],
            |d, t| {
                let exile = Fx::ExileTopXTokenPerChosenColor { def: t.grown("faerie_rogue_1_1_blue_black_flying") };
                activated(d, "{X}{U/B}", false, vec![OPPONENT], vec![lane(Fx::ChooseColor), lane(exile)]);
            },
        ),
        "Blightwing Bandit" => s(
            &["Whenever you cast your first spell during each opponent's turn, look at the top card of that player's library, then exile it face down. You may play that card for as long as it remains exiled, and mana of any type can be spent to cast it."],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::WhileExiled).mana(W3cEMana::AnyType).face_down();
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::ActivePlayer),
                    n: W3cEN::Fixed(1),
                    play: Some(play),
                    link: false,
                    face_down: false, // `play` says so
                });
                conditional(d, When::LpPbYouCastFirstSpellEachTurn, Condition::NotYourTurn, vec![], vec![exile]);
            },
        ),
        "Emissary of Grudges" => s(
            &[
                "As this creature enters, secretly choose an opponent.",
                "Reveal the player you chose: Choose new targets for target spell or ability if it's controlled by the chosen player and if it targets you or a permanent you control. Activate only once.",
            ],
            |d, _| {
                d.mana_ext.w4c_secret_opponent = true;
                let spell_or_ability = Filter { abilities: true, ..SPELL };
                let n = activated(d, "", false, vec![spell_or_ability], vec![lane(Fx::NewTargetsIfChosenPlayers)]);
                d.activated[n].once = true;
            },
        ),
        "Summons of Saruman" => s(
            &[
                "Amass Orcs X. Mill X cards. You may cast an instant or sorcery spell with mana value X or less from among them without paying its mana cost.",
                "Flashback—{3}{U}{R}, Exile X cards from your graveyard.",
            ],
            |d, t| {
                let amass = Effect::LaneLpPd(LpPdEffect::AmassX { subtype: "Orc", def: t.orc_army });
                let mill = Effect::LaneW4cExilecast(X::Find(W4cxFind::Mill(W4cxN::X)));
                let offer = W4cxOffer { max: W4cxMax::X, instant_or_sorcery: true, ..W4cxOffer::FREE };
                spell(d, vec![], vec![amass, mill, Effect::LaneW4cExilecast(X::Offer(offer))]);
                d.flashback = Some(cost("{3}{U}{R}"));
                d.mana_ext.w4c_addcost.flashback_objects = Some(W4cObjects::x(W4cPay::ExileFromGraveyard));
            },
        ),
        "Abstract Performance" => s(
            &["Exile the top four cards of your library in a face-down pile, then exile the top four cards of your library in a face-up pile. An opponent chooses one of those piles. Put that pile into your graveyard. Look at the cards in the other pile. You may cast a spell from among them without paying its mana cost. Put the rest into your hand."],
            |d, _| {
                spell(d, vec![], vec![
                    lane(Fx::TwoPiles { n: 4 }),
                    lane(Fx::OpponentPicksPile),
                    Effect::LaneW4cExilecast(X::Offer(W4cxOffer::FREE)),
                    lane(Fx::PileToHand),
                ]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_GAPS3_SCRIPTED: &[&str] = &[
    "Oona, Queen of the Fae",
    "Blightwing Bandit",
    "Emissary of Grudges",
    "Summons of Saruman",
    "Abstract Performance",
];
