//! Cards push 3, lane C_V: "strange new worlds" and the other cards that scale with the number of
//! differently named lands you control. The count is lane A's (game/w3c_a.rs); the rest of the piece
//! is game/w3c_v.rs. Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_v.rs.

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::game::w3c_v::{W3cVEffect as V, LAND_NAMES};

/// Count the differently named lands on resolution, then do it.
fn worlds(what: Do) -> Effect {
    W3cAEffect::Run(LAND_NAMES, what).effect()
}

fn v(e: V) -> Effect {
    Effect::LaneW3cV(e)
}

/// An activated ability that "costs {X} less to activate, where X is the number of differently named
/// lands you control".
fn cheaper(d: &mut CardDef, cost: &str, tap: bool, targets: Vec<Filter>, effects: Vec<Effect>) -> usize {
    let n = activated(d, cost, tap, targets, effects);
    d.activated[n].w3cv_less_per_land_name = true;
    n
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Star Trek: strange new worlds ----
        "Excalbian Gamemaster" => s(
            &[
                "Strange new worlds — When this creature enters, create X 1/1 red Officer creature tokens, where X is the number of differently named lands you control.",
                "Whenever this creature or another creature you control dies, put a +1/+1 counter on target creature you control.",
            ],
            |d, t| {
                let officers = Do::Tokens { who: W::You, def: t.grown("officer_1_1_red") };
                on(d, When::Enters, vec![], vec![worlds(officers)]);
                on(d, When::CreatureYouControlDies, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Captain Pike, Fullness of Time" => s(
            &[
                "Strange new worlds — Captain Pike's power and toughness are each equal to the number of differently named lands you control.",
                "You may look at the top card of your library any time.",
                "You may play lands from the top of your library.",
            ],
            |d, _| {
                d.subsystems.w3c_a.cda = Some((Some(LAND_NAMES), Some(LAND_NAMES)));
                d.lands_from_top = true; // looking at the top card is information only
            },
        ),
        "Ensign Pavel Chekov" => s(
            &["Strange new worlds — When Ensign Chekov enters, each opponent exiles the top X cards of their library, where X is the number of differently named lands you control. For each opponent, choose a land card that player owns exiled this way. You may play the chosen cards for as long as they remain exiled."],
            |d, _| on(d, When::Enters, vec![], vec![v(V::OpponentsExileTopChooseLands)]),
        ),
        "Astute Terraformer" => s(
            &["Strange new worlds — {6}: This creature gets +2/+2 until end of turn. This ability costs {X} less to activate, where X is the number of differently named lands you control. Activate only once each turn."],
            |d, _| {
                let n = cheaper(d, "{6}", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
                d.activated[n].once_each_turn = true;
            },
        ),
        "Deep Space Scan" => s(
            &["Strange new worlds — Draw X cards, where X is the number of differently named lands you control. You have no maximum hand size until your next turn."],
            |d, _| spell(d, vec![], vec![worlds(Do::Draw(W::You)), v(V::NoMaxHandSizeUntilYourNextTurn)]),
        ),
        "Warp Speed" => s(
            &[
                "Lands you control enter untapped.",
                "When this enchantment enters, search your library for a basic land card or Planet card, reveal it, put it into your hand, then shuffle.",
                "Strange new worlds — {7}{U}{U}, Sacrifice this enchantment: Draw two cards. This ability costs {X} less to activate, where X is the number of differently named lands you control.",
            ],
            |d, _| {
                d.mana_ext.your_lands_enter_untapped = true; // as Spelunking's
                on(d, When::Enters, vec![], vec![search(SearchFor::LpPaBasicLandOr("Planet"), SearchTo::Hand)]);
                let n = cheaper(d, "{7}{U}{U}", false, vec![], vec![draw(2)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "The Destruction of Praxis" => s(
            &["Strange new worlds — All creatures get -X/-X until end of turn, where X is the number of differently named lands you control. If X is 6 or more, create two 2/1 red Klingon Warrior creature tokens with haste."],
            |d, t| {
                // One X, counted once.
                let keep = W3cAEffect::Keep(LAND_NAMES).effect();
                let all = On::Each(W::Everyone, What::CREATURE);
                let shrink = W3cAEffect::Run(N::Kept, Do::Pump { on: all, power: -1, toughness: -1 }).effect();
                let def = t.grown("klingon_warrior_2_1_red_haste");
                spell(d, vec![], vec![keep, shrink, v(V::TokensIfKeptAtLeast { at_least: 6, def, n: 2 })]);
            },
        ),
        "Suus Mahna Practitioner" => s(
            &["Strange new worlds — {4}{U}, {T}: Tap target creature. This ability costs {X} less to activate, where X is the number of differently named lands you control."],
            |d, _| {
                cheaper(d, "{4}{U}", true, vec![CREATURE], vec![Effect::Tap(0)]);
            },
        ),
        "Species 8472" => s(
            &[
                "Strange new worlds — When this creature enters, you gain life equal to the number of differently named lands you control.",
                "This creature can't be blocked by artifact creatures.",
                "This creature can't be the target of abilities from artifact sources your opponents control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![worlds(Do::GainLife(W::You))]);
                d.subsystems.w3c_v.unblockable_by_artifact_creatures = true;
                d.subsystems.w3c_v.untargetable_by_opponents_artifact_abilities = true;
            },
        ),
        "Branching Timeline" => s(
            &["Strange new worlds — Reveal the top X cards of your library, where X is the number of differently named lands you control. Put all permanent cards revealed this way onto the battlefield tapped and the rest on the bottom of your library in a random order."],
            |d, _| spell(d, vec![], vec![v(V::RevealTopPermanentsEnterTapped)]),
        ),
        "Lt. Arex, Ever-Adapting" => s(
            &[
                "Strange new worlds — Lt. Arex's power and toughness are each equal to the number of differently named lands you control.",
                "When Lt. Arex enters, draw three cards. You may put up to three land cards from your hand onto the battlefield tapped.",
            ],
            |d, _| {
                d.subsystems.w3c_a.cda = Some((Some(LAND_NAMES), Some(LAND_NAMES)));
                on(d, When::Enters, vec![], vec![draw(3), v(V::LandsFromHandTapped(3))]);
            },
        ),
        "Chief Montgomery Scott" => s(
            &["Strange new worlds — {6}, {T}: You may put a creature or Spacecraft card from your hand onto the battlefield. It enters with X additional +1/+1 counters on it if it's a creature and X additional charge counters on it if it's a Spacecraft, where X is the number of differently named lands you control."],
            |d, _| {
                activated(d, "{6}", true, vec![], vec![v(V::CreatureOrSpacecraftFromHand)]);
            },
        ),
        // ---- Star Trek: other text ----
        "Seven of Nine, Unassimilated" => s(
            &[
                "At the beginning of your first main phase, draw a card. Then discard a card unless you control five or more differently named lands.",
                "{6}{U}: Seven of Nine's base power and toughness become 7/9. Activate only if you control seven or more differently named lands.",
            ],
            |d, _| {
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![draw(1), v(V::DiscardUnlessLandNamesAtLeast(5))]);
                let n = activated(d, "{6}{U}", false, vec![], vec![v(V::SourceBasePt(7, 9))]);
                d.activated[n].lpa_only_if = Some(Condition::W3cVLandNamesAtLeast(7));
            },
        ),
        // ---- Other sets ----
        "Emil, Vastlands Roamer" => s(
            &[
                "Creatures you control with +1/+1 counters on them have trample.",
                "{4}{G}, {T}: Create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it, where X is the number of differently named lands you control.",
            ],
            |d, t| {
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
                let fractal = V::TokenWithCounters { def: t.grown("fractal") };
                activated(d, "{4}{G}", true, vec![], vec![v(fractal)]);
            },
        ),
        "Survey Mechan" => s(
            &["{10}, Sacrifice this creature: It deals 3 damage to any target. Target player draws three cards and gains 3 life. This ability costs {X} less to activate, where X is the number of differently named lands you control."],
            |d, _| {
                let who = Who::TargetPlayer(1);
                let effects = vec![damage(3, Recipient::Target(0)), Effect::Draw { who, n: 3 }, Effect::GainLife { who, n: 3 }];
                let n = cheaper(d, "{10}", false, vec![Filter::ANY, Filter::PLAYER], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Fungal Colossus" => s(
            &["This spell costs {X} less to cast, where X is the number of differently named lands you control."],
            |d, _| d.reduction = Some(Reduction::W3cVPerLandName),
        ),
        _ => None,
    }
}

pub const W3_C_V_SCRIPTED: &[&str] = &[
    "Excalbian Gamemaster",
    "Captain Pike, Fullness of Time",
    "Ensign Pavel Chekov",
    "Astute Terraformer",
    "Deep Space Scan",
    "Warp Speed",
    "The Destruction of Praxis",
    "Suus Mahna Practitioner",
    "Species 8472",
    "Branching Timeline",
    "Lt. Arex, Ever-Adapting",
    "Chief Montgomery Scott",
    "Seven of Nine, Unassimilated",
    "Emil, Vastlands Roamer",
    "Survey Mechan",
    "Fungal Colossus",
];
