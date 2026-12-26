//! Cards push 5, lane zone1: the cards core lane zone1's pieces unlock (bolt-core game/w5c_zone1.rs):
//! once-each-turn casts from a hand, graveyard or library top, Omnipresence, casts as an ability
//! resolves, exiled cards to play; with beam me up (core lane meta4's flashback object cost) and lane
//! E's exiled-card permissions. Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json.
//! Tests: tests/w5_zone1.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpClEffect;
use bolt_core::{
    W3cECards, W3cEEffect, W3cEMana, W3cEN, W3cEPlay, W3cEUntil, W3cEWho, W5cM4Act, W5cM4Cost, W5cM4Kind,
    W5cM4Need, W5cM4Way, W5cM4What, W5cZ1If, W5cZ1Mv, W5cZ1Once, W5cZ1Pool, W5cZ1Then, W5cZ1Zone,
    W5cZone1Effect, W5cZone1When,
};

fn mana(s: &str) -> ManaCost {
    ManaCost::parse(s).expect("a mana cost")
}

fn lane(e: W5cZone1Effect) -> Effect {
    Effect::LaneW5cZone1(e)
}

/// "Beam me up [cost] (You may cast this card from your graveyard for [cost] if you also return a
/// creature you control to its owner's hand. Then exile this spell.)": a flashback cost with a
/// returned creature (core lane meta4's object cost).
fn beam_me_up(d: &mut CardDef, cost: &str) {
    d.flashback = Some(mana(cost));
    d.lp_pb.w5c_meta4.cost = Some(W5cM4Cost {
        way: W5cM4Way::Flashback,
        what: W5cM4What::Permanent(W5cM4Kind::Creature),
        act: W5cM4Act::ReturnToHand,
        need: W5cM4Need::Count(1),
    });
}

/// "You may cast a [cards] spell [mv] from among [pool] without paying its mana cost."
fn cast_free(pool: W5cZ1Pool, cards: W3cECards, mv: W5cZ1Mv) -> Effect {
    lane(W5cZone1Effect::CastNow {
        pool,
        cards,
        mv,
        free: true,
        exile_after: false,
        then: W5cZ1Then::Nothing,
    })
}

/// Exile the top `n` cards of `who`'s library; you may play or cast them as `play` says (lane E).
fn exile_top_of(who: W3cEWho, n: u8, play: W3cEPlay) -> Effect {
    Effect::LaneW3cE(W3cEEffect::ExileTop {
        who,
        n: W3cEN::Fixed(n),
        play: Some(play),
        link: false,
        face_down: false,
    })
}

fn once(d: &mut CardDef, zone: W5cZ1Zone, cards: W3cECards, free: bool, finality: bool) {
    d.lp_pb.w5c_zone1.once = Some(W5cZ1Once {
        zone,
        cards,
        free,
        finality,
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- beam me up ----
        "Federation Resupply" => s(
            &[
                "Search your library for an Aura, Equipment, or Spacecraft card, reveal it, put it into your hand, then shuffle.",
                "Beam me up {3}{W}",
            ],
            |d, _| {
                let what = SearchFor::AnySubtype(&["Aura", "Equipment", "Spacecraft"]);
                spell(d, vec![], vec![search(what, SearchTo::Hand)]);
                beam_me_up(d, "{3}{W}");
            },
        ),
        "Adversary by Algorithm" => s(
            &["Create a 3/3 colorless Illusion artifact creature token.", "Beam me up {3}{G}"],
            |d, t| {
                let def = t.grown("illusion_3_3_artifact");
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
                beam_me_up(d, "{3}{G}");
            },
        ),
        "Energize" => s(
            &["Return target creature an opponent controls to its owner's hand.", "Beam me up {3}{U}"],
            |d, _| {
                spell(d, vec![OPP_CREATURE], vec![Effect::Bounce(0)]);
                beam_me_up(d, "{3}{U}");
            },
        ),
        "There's Coffee in that Nebula" => s(
            &[
                "Look at the top five cards of your library. You may reveal a Plains card or nonland permanent card with mana value 3 or less from among them and put it into your hand. Put the rest on the bottom in a random order.",
                "Beam me up {2}{W}",
            ],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 5,
                    pick: Pick::W5cZone1PlainsOrSmallPermanent,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                spell(d, vec![], vec![look]);
                beam_me_up(d, "{2}{W}");
            },
        ),
        "Transporter Malfunction" => s(
            &["Transporter Malfunction deals 3 damage to any target.", "Beam me up {3}{R}{R}{R}"],
            |d, _| {
                spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
                beam_me_up(d, "{3}{R}{R}{R}");
            },
        ),
        "Boarding Action" => s(
            &["Create a 2/1 red Klingon Warrior creature token with haste.", "Beam me up {2}{R}"],
            |d, t| {
                let def = t.grown("klingon_warrior_2_1_red_haste");
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
                beam_me_up(d, "{2}{R}");
            },
        ),
        "Open Communications" => s(&["Draw a card.", "Beam me up {2}{U}"], |d, _| {
            spell(d, vec![], vec![draw(1)]);
            beam_me_up(d, "{2}{U}");
        }),
        "Pattern Buffer Preservation" => s(
            &[
                "Look at the top two cards of your library. Put one of them into your hand and the other into your graveyard.",
                "Beam me up {1}{B}",
            ],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 2,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::GraveyardTakeOne,
                };
                spell(d, vec![], vec![look]);
                beam_me_up(d, "{1}{B}");
            },
        ),
        "Pure Energy" => s(
            &["Distribute two +1/+1 counters among one or two target creatures.", "Beam me up {2}{W}"],
            |d, _| {
                let mut split = up_to(vec![CREATURE; 2], vec![Effect::DividedCounters]);
                split.min_targets = Some(1);
                split.divide = 2;
                d.spell = Some(split);
                beam_me_up(d, "{2}{W}");
            },
        ),
        // ---- exiled cards to play ----
        "Fallen Shinobi" => s(
            &[
                "Ninjutsu {2}{U}{B}",
                "Whenever this creature deals combat damage to a player, that player exiles the top two cards of their library. Until end of turn, you may play those cards without paying their mana costs.",
            ],
            |d, _| {
                let n = activated(d, "{2}{U}{B}", false, vec![], vec![Effect::LaneLpCl(LpClEffect::Ninjutsu)]);
                d.activated[n].lpcl_ninjutsu = true;
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn).mana(W3cEMana::Free);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![exile_top_of(W3cEWho::DamagedPlayer, 2, play)]);
            },
        ),
        "Daxos of Meletis" => s(
            &[
                "Daxos can't be blocked by creatures with power 3 or greater.",
                "Whenever Daxos deals combat damage to a player, exile the top card of that player's library. You gain life equal to that card's mana value. Until end of turn, you may cast that card and you may spend mana as though it were mana of any color to cast that spell.",
            ],
            |d, _| {
                d.lp_pb.w5c_zone1.not_blocked_by_power_at_least = Some(3);
                let exile = lane(W5cZone1Effect::ExileThatPlayersTopGainLifeCastAnyColor);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![exile]);
            },
        ),
        "Oracle's Vault" => s(
            &[
                "{2}, {T}: Exile the top card of your library. Until end of turn, you may play that card. Put a brick counter on this artifact.",
                "{T}: Exile the top card of your library. Until end of turn, you may play that card without paying its mana cost. Activate only if there are three or more brick counters on this artifact.",
            ],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn);
                let exile = exile_top_of(W3cEWho::Who(Who::You), 1, play);
                activated(d, "{2}", true, vec![], vec![exile, Effect::KindCounterSelf(1)]);
                let free = exile_top_of(W3cEWho::Who(Who::You), 1, play.mana(W3cEMana::Free));
                let n = activated(d, "", true, vec![], vec![free]);
                d.activated[n].lpa_only_if = Some(Condition::SourceKindCountersAtLeast(3));
            },
        ),
        "Exploratory Mission" => s(
            &["Landfall \u{2014} Whenever a land you control enters, put a quest counter on this enchantment. Then exile cards from the top of your library until you exile a nonland card. You may play that card this turn. If this enchantment has five or more quest counters on it, add {R}{R}."],
            |d, _| {
                let fx = vec![
                    Effect::QuestCounterSelf,
                    lane(W5cZone1Effect::ExileTopUntilNonlandPlayThisTurn),
                    lane(W5cZone1Effect::OnlyIf(W5cZ1If::SourceQuestAtLeast(5))),
                    Effect::AddMana { color: Color::Red, n: 2 },
                ];
                on(d, When::LandYouControlEnters, vec![], fx);
            },
        ),
        "Apex of Power" => s(
            &[
                "Exile the top seven cards of your library. Until end of turn, you may cast spells from among them.",
                "If this spell was cast from your hand, add ten mana of any one color.",
            ],
            |d, _| {
                let play = W3cEPlay::cast(W3cEUntil::EndOfTurn);
                let fx = vec![
                    exile_top_of(W3cEWho::Who(Who::You), 7, play),
                    lane(W5cZone1Effect::OnlyIf(W5cZ1If::CastFromHand)),
                    Effect::AddManaOneColor(10),
                ];
                spell(d, vec![], fx);
            },
        ),
        // ---- casts as an ability resolves ----
        "Velomachus Lorehold" => s(
            &["Whenever Velomachus Lorehold attacks, look at the top seven cards of your library. You may cast an instant or sorcery spell with mana value less than or equal to Velomachus Lorehold's power from among them without paying its mana cost. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let cast = cast_free(W5cZ1Pool::TopOfLibrary(7), W3cECards::InstantOrSorcery, W5cZ1Mv::AtMostSourcePower);
                on(d, When::Attacks, vec![], vec![cast]);
            },
        ),
        "Diviner of Mist" => s(
            &["Whenever this creature attacks, mill four cards. You may cast an instant or sorcery spell from your graveyard with mana value 4 or less without paying its mana cost. If that spell would be put into your graveyard, exile it instead."],
            |d, _| {
                let cast = lane(W5cZone1Effect::CastNow {
                    pool: W5cZ1Pool::YourGraveyard,
                    cards: W3cECards::InstantOrSorcery,
                    mv: W5cZ1Mv::AtMost(4),
                    free: true,
                    exile_after: true,
                    then: W5cZ1Then::Nothing,
                });
                on(d, When::Attacks, vec![], vec![Effect::Mill { who: Who::You, n: 4 }, cast]);
            },
        ),
        "Yennett, Cryptic Sovereign" => s(
            &["Whenever Yennett attacks, reveal the top card of your library. You may cast it without paying its mana cost if its mana value is odd. If you don't cast it, draw a card."],
            |d, _| {
                let cast = lane(W5cZone1Effect::CastNow {
                    pool: W5cZ1Pool::TopCard,
                    cards: W3cECards::Any,
                    mv: W5cZ1Mv::Odd,
                    free: true,
                    exile_after: false,
                    then: W5cZ1Then::DrawIfNotCast,
                });
                on(d, When::Attacks, vec![], vec![cast]);
            },
        ),
        "Epistolary Librarian" => s(
            &["Veil of Time \u{2014} Whenever this creature attacks, you may cast a spell with mana value X or less from your hand without paying its mana cost, where X is the number of attacking creatures."],
            |d, _| {
                let cast = cast_free(W5cZ1Pool::Hand, W3cECards::Any, W5cZ1Mv::AtMostAttackers);
                on(d, When::Attacks, vec![], vec![cast]);
            },
        ),
        // ---- permissions ----
        "Zaffai and the Tempests" => s(
            &["Once during each of your turns, you may cast an instant or sorcery spell from your hand without paying its mana cost."],
            |d, _| once(d, W5cZ1Zone::Hand, W3cECards::InstantOrSorcery, true, false),
        ),
        "Omnipresence" => s(
            &["You may cast spells with mana value less than or equal to the number of creatures you control from your hand without paying their mana costs."],
            |d, _| d.lp_pb.w5c_zone1.free_from_hand_mv_at_most_creatures = true,
        ),
        "Overflow Submatrix" => s(
            &["Once during each of your turns, you may cast an artifact creature spell from your graveyard. If you cast a spell this way, that artifact creature enters with a finality counter on it."],
            |d, _| once(d, W5cZ1Zone::Graveyard, W3cECards::ArtifactCreature, false, true),
        ),
        "Zefram Cochrane, Warp Pioneer" => s(
            &[
                "You may look at the top card of your library any time.",
                "Once during each of your turns, you may cast an artifact spell from the top of your library.",
                "Spacecraft you control enter with two additional charge counters on them.",
            ],
            |d, _| {
                // Looking at the top card any time is information only.
                once(d, W5cZ1Zone::Top, W3cECards::Artifact, false, false);
                d.lp_pb.w5c_zone1.spacecraft_extra_charge = 2;
            },
        ),
        "Brainstealer Dragon" => s(
            &[
                "At the beginning of your end step, exile the top card of each opponent's library. You may play those cards for as long as they remain exiled. If you cast a spell this way, you may spend mana as though it were mana of any color to cast it.",
                "Whenever a nonland permanent an opponent owns enters the battlefield under your control, they lose life equal to its mana value.",
            ],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::WhileExiled).mana(W3cEMana::AnyColor);
                let exile = exile_top_of(W3cEWho::Who(Who::EachOpponent), 1, play);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![exile]);
                let when = When::LaneW5cZone1(W5cZone1When::OpponentOwnedNonlandEntersUnderYou);
                on(d, when, vec![], vec![lane(W5cZone1Effect::ThatPlayerLosesAmount)]);
            },
        ),
        "Suspend Aggression" => s(
            &["Exile target nonland permanent and the top card of your library. For each of those cards, its owner may play it until the end of their next turn."],
            |d, _| {
                let nonland = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    ..Filter::ANY
                };
                let target = lane(W5cZone1Effect::ExileSlotOwnerPlaysUntilTheirNextTurn(0));
                let top = lane(W5cZone1Effect::ExileYourTopOwnerPlaysUntilTheirNextTurn);
                spell(d, vec![nonland], vec![target, top]);
            },
        ),
        _ => None,
    }
}

/// The lane's beam me up cards (core lane meta4's flashback object cost).
pub const W5_ZONE1_BEAM_ME_UP: &[&str] = &[
    "Federation Resupply",
    "Adversary by Algorithm",
    "Energize",
    "There's Coffee in that Nebula",
    "Transporter Malfunction",
    "Boarding Action",
    "Open Communications",
    "Pattern Buffer Preservation",
    "Pure Energy",
];

pub const W5_ZONE1_SCRIPTED: &[&str] = &[
    "Federation Resupply",
    "Adversary by Algorithm",
    "Energize",
    "There's Coffee in that Nebula",
    "Transporter Malfunction",
    "Boarding Action",
    "Open Communications",
    "Pattern Buffer Preservation",
    "Pure Energy",
    "Fallen Shinobi",
    "Daxos of Meletis",
    "Oracle's Vault",
    "Exploratory Mission",
    "Apex of Power",
    "Velomachus Lorehold",
    "Diviner of Mist",
    "Yennett, Cryptic Sovereign",
    "Epistolary Librarian",
    "Zaffai and the Tempests",
    "Omnipresence",
    "Overflow Submatrix",
    "Zefram Cochrane, Warp Pioneer",
    "Brainstealer Dragon",
    "Suspend Aggression",
];
