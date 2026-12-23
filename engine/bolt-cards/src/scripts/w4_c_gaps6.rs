//! Cards push 4, engine lane gaps6: cards of the precons' "gaps" list. Engine piece:
//! bolt-core/src/game/w4c_gaps6.rs, with lanes replace, zonecast2, exilecast and N. Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_gaps6.rs.
//!
//! Parked:
//! - Alms Collector ("If an opponent would draw two or more cards, instead you and that player each
//!   draw a card."): the engine draws card by card, so nothing says how many cards one instruction
//!   draws. It needs a "draw N" event at every place that draws.
//! - Tezzeret, Betrayer of Flesh ("The first activated ability of an artifact you activate each turn
//!   costs {2} less to activate."): mana abilities count (CR 605.1a, 602.1), and while a cost is paid the
//!   engine taps mana artifacts by itself, so the player can't say which ability was the first.

use super::*;
use bolt_core::{
    W4cExilecastEffect, W4cGaps6Dies, W4cGaps6Effect, W4cZonecast2Effect, W4cxFind, W4cxMax, W4cxOffer,
};

const fn lane(e: W4cGaps6Effect) -> Effect {
    Effect::LaneW4cGaps6(e)
}

/// An exile instead of a graveyard: lane replace's hooks ask whose it was.
fn exiles(d: &mut CardDef, dies: Option<W4cGaps6Dies>) {
    d.lp_pb.w4c_replace.on = true;
    d.lp_pb.w4c_gaps6.on = true;
    d.lp_pb.w4c_gaps6.dies = dies;
}

/// Foretell (CR 702.143), as w3_l8.rs.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Cosmic Intervention" => s(
            &[
                "If a permanent you control would be put into a graveyard from the battlefield this turn, exile it instead. Return it to the battlefield under its owner's control at the beginning of the next end step.",
                "Foretell {1}{W}",
            ],
            |d, _| {
                exiles(d, None);
                spell(d, vec![], vec![lane(W4cGaps6Effect::ExileYoursAndReturnThisTurn)]);
                foretell(d, "{1}{W}");
            },
        ),
        "Crafty Cutpurse" => s(
            &["When this creature enters, each token that would be created under an opponent's control this turn is created under your control instead."],
            |d, _| {
                d.lp_pb.w4c_gaps6.on = true;
                on(d, When::Enters, vec![], vec![lane(W4cGaps6Effect::OpponentsTokensAreYoursThisTurn)]);
            },
        ),
        "Rayami, First of the Fallen" => s(
            &[
                "If a nontoken creature would die, exile that card with a blood counter on it instead.",
                "As long as an exiled creature card with a blood counter on it has flying, Rayami has flying. The same is true for first strike, double strike, deathtouch, haste, hexproof, indestructible, lifelink, menace, protection, reach, trample, and vigilance.",
            ],
            |d, _| {
                exiles(d, Some(W4cGaps6Dies::Blood));
                d.lp_pb.w4c_gaps6.blood_keywords = true;
            },
        ),
        "Rod of Absorption" => s(
            &[
                "Whenever a player casts an instant or sorcery spell, exile it instead of putting it into a graveyard as it resolves.",
                "{X}, {T}, Sacrifice this artifact: You may cast any number of spells from among cards exiled with this artifact with total mana value X or less without paying their mana costs.",
            ],
            |d, _| {
                d.lp_pb.w4c_gaps6.on = true;
                d.lp_pb.w4c_gaps6.any_instant_or_sorcery = Some(d.triggers.len() as u8);
                let exile = Effect::LaneW4cZonecast2(W4cZonecast2Effect::ExileSpellAsItResolves);
                on(d, When::Never, vec![], vec![exile]);
                let find = W4cExilecastEffect::Find(W4cxFind::W4cGaps6ExiledWithSacrificed);
                let offer = W4cExilecastEffect::Offer(W4cxOffer {
                    max: W4cxMax::TotalX,
                    any_number: true,
                    ..W4cxOffer::FREE
                });
                let effects = vec![Effect::LaneW4cExilecast(find), Effect::LaneW4cExilecast(offer)];
                let n = activated(d, "{X}", true, vec![], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Thought Reflection" => s(&["If you would draw a card, draw two cards instead."], |d, _| {
            d.zones.w3c_n.card = true;
            d.zones.w3c_n.draw_two_instead = true;
            d.lp_pb.w4c_gaps6.on = true;
        }),
        "Valentin, Dean of the Vein" => s(
            &[
                "If a nontoken creature an opponent controls would die, exile it instead. When you do, you may pay {2}. If you do, create a 1/1 black and green Pest creature token with \"When this token dies, you gain 1 life.\"",
                "Back: Whenever you gain life, you may pay {1}. If you do, put a +1/+1 counter on each creature you control and those creatures gain trample until end of turn.",
            ],
            |d, t| {
                let when_you_do = d.triggers.len() as u8;
                exiles(d, Some(W4cGaps6Dies::WhenYouDo(when_you_do)));
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                let pest = Effect::CreateToken { who: Who::You, def: t.pest, n: 1 };
                on(d, When::Never, vec![], vec![pay, pest]);
                let b = d.back.as_mut().expect("Lisette, Dean of the Root");
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                let counters = Effect::CountersAll { who: Who::You, n: 1 };
                let trample = Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE };
                on(b, When::YouGainLife, vec![], vec![pay, counters, trample]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_GAPS6_SCRIPTED: &[&str] = &[
    "Cosmic Intervention",
    "Crafty Cutpurse",
    "Rayami, First of the Fallen",
    "Rod of Absorption",
    "Thought Reflection",
    "Valentin, Dean of the Vein",
];
