//! Cards push 4, core lane oneoff2: cards that needed a small engine piece of their own
//! (bolt-core/src/game/w4c_oneoff2.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_oneoff2.rs.

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect};
use bolt_core::{W3cECards, W4cOneoff2Cond, W4cOneoff2Effect as E, W4cOneoff2When};

fn oo(e: E) -> Effect {
    Effect::LaneW4cOneoff2(e)
}

pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Trove Warden" => s(
            &[
                "Landfall — Whenever a land you control enters, exile target permanent card with mana value 3 or less from your graveyard.",
                "When this creature dies, put each permanent card exiled with it onto the battlefield under the control of that card's owner.",
            ],
            |d, _| {
                let card = Filter {
                    permanent_cards: true,
                    max_mana_value: Some(3),
                    ..graveyard_cards(false, Controller::You)
                };
                on(d, When::LandYouControlEnters, vec![card], vec![oo(E::ExileSlotWithSource(0))]);
                on(d, When::Dies, vec![], vec![oo(E::ReturnExiledWithSource { creatures: false })]);
            },
        ),
        "Endless Sands" => s(
            &[
                "{T}: Add {C}.",
                "{2}, {T}: Exile target creature you control.",
                "{4}, {T}, Sacrifice this land: Return each creature card exiled with this land to the battlefield under its owner's control.",
            ],
            |d, _| {
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
                activated(d, "{2}", true, vec![YOUR_CREATURE], vec![oo(E::ExileSlotWithSource(0))]);
                let back = oo(E::ReturnExiledWithSource { creatures: true });
                let n = activated(d, "{4}", true, vec![], vec![back]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Fated Return" => s(
            &["Put target creature card from a graveyard onto the battlefield under your control. It gains indestructible. If it's your turn, scry 2."],
            |d, _| {
                let back = oo(E::ReanimateGaining {
                    slot: 0,
                    keywords: Keywords::INDESTRUCTIBLE,
                });
                const YOUR_TURN: &W3cBCond = &W3cBCond::Holds(Condition::YourTurn);
                let scry = Effect::LaneW3cB(W3cBEffect::If {
                    cond: YOUR_TURN,
                    then: &[Effect::Scry { n: 2 }],
                    otherwise: &[],
                });
                spell(d, vec![graveyard_cards(true, Controller::Any)], vec![back, scry]);
            },
        ),
        "Brago, King Eternal" => s(
            &["Whenever Brago deals combat damage to a player, exile any number of target nonland permanents you control, then return those cards to the battlefield under their owner's control."],
            |d, _| {
                let yours = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                // "Any number": more slots than a player has nonland permanents worth choosing.
                let ability = up_to(vec![yours; 60], vec![oo(E::BlinkTargets)]);
                d.triggers.push(Trigger {
                    when: When::DealsCombatDamageToPlayer,
                    ability,
                });
            },
        ),
        "Holy Avenger" => s(
            &[
                "Equipped creature has double strike.",
                "Whenever equipped creature deals combat damage, you may put an Aura card from your hand onto the battlefield attached to it.",
                "Equip {2}{W}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::DOUBLE_STRIKE);
                let it = Filter {
                    players: false,
                    any_permanent: true,
                    triggering: true,
                    ..Filter::ANY
                };
                let when = When::W4cOneoff2(W4cOneoff2When::EquippedDealsCombatDamage);
                on(d, when, vec![it], vec![oo(E::MayPutAuraFromHandOnto(0))]);
                equip(d, "{2}{W}");
            },
        ),
        "Relic Seeker" => s(
            &[
                "Renown 1",
                "When this creature becomes renowned, you may search your library for an Equipment card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                let not_yet = Condition::W4cOneoff2If(W4cOneoff2Cond::NotRenowned);
                conditional(d, When::DealsCombatDamageToPlayer, not_yet, vec![], vec![oo(E::Renown(1))]);
                let equipment = search(SearchFor::Subtype("Equipment"), SearchTo::Hand);
                may(d, When::W4cOneoff2(W4cOneoff2When::BecomesRenowned), vec![], vec![equipment]);
            },
        ),
        "Revival Experiment" => s(
            &["For each permanent type, return up to one card of that type from your graveyard to the battlefield. You lose 3 life for each card returned this way. Exile Revival Experiment."],
            |d, _| {
                let effects = vec![
                    oo(E::ChooseCardOfEachPermanentType),
                    oo(E::ReturnChosen),
                    oo(E::LoseLifePerReturned(3)),
                    Effect::ExileSourceSpell,
                ];
                spell(d, vec![], effects);
            },
        ),
        "Niko Defies Destiny" => s(
            &[
                "I — You gain 2 life for each foretold card you own in exile.",
                "II — Add {W}{U}. Spend this mana only to foretell cards or cast spells that have foretell.",
                "III — Return target card with foretell from your graveyard to your hand.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![], vec![oo(E::GainLifePerForetold(2))]));
                chapter(d, 2, Ability::new(vec![], vec![oo(E::ForetellMana(0)), oo(E::ForetellMana(1))]));
                let card = Filter {
                    w3ce: W3cECards::W4cForetell,
                    ..graveyard_cards(false, Controller::You)
                };
                chapter(d, 3, Ability::new(vec![card], vec![Effect::Bounce(0)]));
            },
        ),
        "Capricopian" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "{2}: Put a +1/+1 counter on this creature, then you may reselect which player this creature is attacking. Only the player this creature is attacking may activate this ability and only during the declare attackers step.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                let effects = vec![Effect::CountersSelf { n: 1 }, oo(E::MayReselectAttackedPlayer)];
                let n = activated(d, "{2}", false, vec![], effects);
                let attacked = W4cOneoff2Cond::AttackedBySourceInDeclareAttackers;
                d.activated[n].lpa_only_if = Some(Condition::W4cOneoff2If(attacked));
                d.lp_pb.g13_any_player_activates = true;
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (one lane per card: `scripts::tests`).
pub const W4_C_ONEOFF2_SCRIPTED: &[&str] = &[
    "Trove Warden",
    "Endless Sands",
    "Fated Return",
    "Brago, King Eternal",
    "Holy Avenger",
    "Relic Seeker",
    "Revival Experiment",
    "Niko Defies Destiny",
    "Capricopian",
];
