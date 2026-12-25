//! Cards push 5, lane O: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_o.rs.
#![allow(unused_imports)]

use std::sync::Arc;

use super::*;
use bolt_core::{LpPdEffect, MpPaEffect, W4cP2Gives, W4cP2Who, W4cP910At, W4cP910What, W4cP910When};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

const NONLAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

/// Exalted as a granted trigger, as Merchant of Truth's (w4_c_p2).
fn exalted() -> Arc<W4cP2Gives> {
    W4cP2Gives::trigger(When::YouAttack, vec![], vec![Effect::Exalted])
}

/// Outlast, as Ainok Bond-Kin's (w3_l6).
fn outlast(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, true, vec![], vec![Effect::CountersSelf { n: 1 }]);
    d.activated[n].sorcery = true;
}

/// Impending N, as Overlord of the Mistmoors' (w3_d6).
fn impending(d: &mut CardDef, n: u8, cost: &str) {
    d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
        mana: ManaCost::parse(cost).expect("cost"),
        ..Default::default()
    });
    d.lp_pa.impending = n;
    let tick = Effect::LaneLpPa(bolt_core::LpPaEffect::RemoveTimeCounterSelf);
    let end = When::EndStep { your_turn_only: true };
    conditional(d, end, Condition::LpPaSourceHasTimeCounter, vec![], vec![tick]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Rashel, Fist of Torm" => s(&["Auras you control have exalted."], |d, _| {
            d.mana_ext.w4c_p2.grant(W4cP2Who::yours("Aura"), exalted());
        }),
        // Saryth's tapped-creature scope, with hexproof.
        "The Wandering Rescuer" => s(&["Convoke", "Other tapped creatures you control have hexproof."], |d, _| {
            d.mana_ext.convoke = true;
            static_on(d, Scope::OtherYourTappedCreatures, false, Keywords::HEXPROOF);
        }),
        "Overlord of the Floodpits" => s(
            &[
                "Impending 4\u{2014}{1}{U}{U}",
                "Whenever this permanent enters or attacks, draw two cards, then discard a card.",
            ],
            |d, _| {
                impending(d, 4, "{1}{U}{U}");
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![draw(2), discard(1)]);
                }
            },
        ),
        "Ral's Reinforcements" => s(&["Create two 1/1 blue and red Elemental creature tokens."], |d, t| {
            let def = t.grown("elemental_1_1_blue_red");
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 2 }]);
        }),
        // As Archetype of Aggression, with first strike.
        "Archetype of Courage" => s(
            &[
                "Creatures you control have first strike.",
                "Creatures your opponents control lose first strike and can't have or gain first strike.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::FIRST_STRIKE);
                d.lp_pb.g9_opp_lose = Keywords::FIRST_STRIKE;
            },
        ),
        // Fatehold Charm's second mode.
        "Unsubstantiate" => s(&["Return target spell or creature to its owner's hand."], |d, _| {
            let spell_or_creature = Filter {
                players: false,
                planeswalkers: false,
                spells: true,
                ..Filter::ANY
            };
            spell(d, vec![spell_or_creature], vec![Effect::BounceSpellOrPermanent(0)]);
        }),
        "Glistener Elf" => s(&["Infect"], |d, _| d.infect = true),
        "Gilded Pinions" => s(
            &[
                "When this Equipment enters, create a Treasure token.",
                "Equipped creature has flying.",
                "Equip {2}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                attached(d, false, 0, 0, Keywords::FLYING);
                equip(d, "{2}");
            },
        ),
        // Afterlife as Tithe Taker's.
        "Orzhov Enforcer" => s(&["Afterlife 1"], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 1 }]);
        }),
        "Knight of Dawn's Light" => s(
            &[
                "If you would gain life, you gain that much life plus 1 instead.",
                "{1}{W}: This creature gets +1/+1 until end of turn.",
            ],
            |d, _| {
                d.lp_a.life_gain_plus_one = true;
                activated(d, "{1}{W}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        "Mer-Ek Nightblade" => s(
            &["Outlast {B}", "Each creature you control with a +1/+1 counter on it has deathtouch."],
            |d, _| {
                outlast(d, "{B}");
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::DEATHTOUCH);
            },
        ),
        // Advanced Reconstruction's level-2 trigger, always on.
        "Fuming Effigy" => s(
            &["Whenever one or more cards leave your graveyard, this creature deals 1 damage to each opponent."],
            |d, _| on(d, When::CardsLeaveYourGraveyard, vec![], vec![damage(1, Recipient::EachOpponent)]),
        ),
        // Omnath, Locus of the Roil's count, of Mountains (any permanent with the subtype).
        "Spawn of Thraxes" => s(
            &["When this creature enters, it deals damage to any target equal to the number of Mountains you control."],
            |d, _| {
                let hit = Effect::DamagePerYouControlSubtype { subtype: "Mountain", slot: 0 };
                on(d, When::Enters, vec![Filter::ANY], vec![hit]);
            },
        ),
        // Kodama's Reach's two searches, of basic lands and/or Gates (Circuitous Route's).
        "Navigation Orb" => s(
            &["{2}, {T}, Sacrifice this artifact: Search your library for up to two basic land cards and/or Gate cards, reveal those cards, put one onto the battlefield tapped and the other into your hand, then shuffle."],
            |d, _| {
                let what = SearchFor::BasicLandOrGate;
                let effects = vec![search(what, SearchTo::Battlefield { tapped: true }), search(what, SearchTo::Hand)];
                let n = activated(d, "{2}", true, vec![], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Entwine as Rude Awakening's: the third mode is both.
        "Journey of Discovery" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Search your library for up to two basic land cards, reveal them, put them into your hand, then shuffle.",
                "\u{2022} You may play up to two additional lands this turn.",
                "Entwine {2}{G}",
            ],
            |d, _| {
                let fetch = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Hand, n: 2, kicked_n: None };
                let lands = [Effect::ExtraLandThisTurn, Effect::ExtraLandThisTurn];
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![fetch]),
                        Ability::new(vec![], lands.to_vec()),
                        Ability::new(vec![], vec![fetch, lands[0], lands[1]]),
                    ],
                );
                d.entwine = ManaCost::parse("{2}{G}");
            },
        ),
        // Conjured Currency's exchange, as an activated ability; the Totem can target itself.
        "Avarice Totem" => s(&["{5}: Exchange control of this artifact and target nonland permanent."], |d, _| {
            activated(d, "{5}", false, vec![NONLAND], vec![Effect::LaneLpPd(LpPdEffect::ExchangeSourceWith(0))]);
        }),
        // Each attacker's defending player is the trigger's player (game/w4c_p910.rs).
        "Campaign of Vengeance" => s(
            &["Whenever a creature you control attacks, defending player loses 1 life and you gain 1 life."],
            |d, _| {
                let when = When::W4cP910(W4cP910When::Attacks {
                    yours: true,
                    at: W4cP910At::Anything,
                    what: W4cP910What::Any,
                    another: false,
                });
                let effects = vec![
                    Effect::LoseLife { who: Who::OpponentThatPlayer, n: 1 },
                    Effect::GainLife { who: Who::You, n: 1 },
                ];
                on(d, when, vec![], effects);
            },
        ),
        // Juggernaut's blocking restriction; survival as Kona's.
        "Cynical Loner" => s(
            &[
                "This creature can't be blocked by Glimmers.",
                "Survival \u{2014} At the beginning of your second main phase, if this creature is tapped, you may search your library for a card, put it into your graveyard, then shuffle.",
            ],
            |d, _| {
                d.not_blocked_by = Some("Glimmer");
                let entomb = search(SearchFor::Any, SearchTo::Graveyard);
                conditional(d, When::PostcombatMainYourTurn, Condition::SourceTapped, vec![], vec![entomb]);
                d.triggers.last_mut().expect("just added").ability.optional = true;
            },
        ),
        "Lieutenant Kirtar" => s(&["{1}{W}, Sacrifice Lieutenant Kirtar: Exile target attacking creature."], |d, _| {
            let attacker = Filter { attacking: true, ..CREATURE };
            let n = activated(d, "{1}{W}", false, vec![attacker], vec![Effect::Exile(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Voltaic Servant" => s(&["At the beginning of your end step, untap target artifact."], |d, _| {
            on(d, When::EndStep { your_turn_only: true }, vec![ARTIFACT], vec![Effect::UntapTarget(0)]);
        }),
        // The life loss first: "its controller" is the same either way. Transmute as Perplex's.
        "Clutch of the Undercity" => s(
            &["Return target permanent to its owner's hand. Its controller loses 3 life.", "Transmute {1}{U}{B}"],
            |d, _| {
                spell(d, vec![PERMANENT], vec![Effect::LoseLife { who: Who::ControllerOf(0), n: 3 }, Effect::Bounce(0)]);
                let n = activated(d, "{1}{U}{B}", false, vec![], vec![search(SearchFor::ManaValue(4), SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Levitation" => s(&["Creatures you control have flying."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::FLYING);
        }),
        "Vitalizing Wind" => s(&["Creatures you control get +7/+7 until end of turn."], |d, _| {
            spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 7, toughness: 7 }]);
        }),
        "Gold Pan" => s(
            &["When this Equipment enters, create a Treasure token.", "Equipped creature gets +1/+1.", "Equip {1}"],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                attached(d, false, 1, 1, Keywords::NONE);
                equip(d, "{1}");
            },
        ),
        "Chaplain's Blessing" => s(&["You gain 5 life."], |d, _| {
            spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]);
        }),
        "Vryn Wingmare" => s(&["Noncreature spells cost {1} more to cast."], |d, _| {
            d.mana_ext.noncreature_spell_tax = 1;
        }),
        "Sheltering Light" => s(&["Target creature gains indestructible until end of turn. Scry 1."], |d, _| {
            let grant = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
            spell(d, vec![CREATURE], vec![grant, Effect::Scry { n: 1 }]);
        }),
        "Persistent Specimen" => s(&["{2}{B}: Return this card from your graveyard to the battlefield tapped."], |d, _| {
            let n = activated(d, "{2}{B}", false, vec![], vec![Effect::ReturnSelfTapped]);
            d.activated[n].from_graveyard = true;
        }),
        // Kokusho's drain, for 3.
        "Blood Tithe" => s(&["Each opponent loses 3 life. You gain life equal to the life lost this way."], |d, _| {
            let gain = Effect::LaneMpPa(MpPaEffect::GainLifeLostByEachOpponent(3));
            spell(d, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 3 }, gain]);
        }),
        _ => None,
    }
}

pub const W5_O_SCRIPTED: &[&str] = &[
    "Rashel, Fist of Torm",
    "The Wandering Rescuer",
    "Overlord of the Floodpits",
    "Ral's Reinforcements",
    "Archetype of Courage",
    "Unsubstantiate",
    "Glistener Elf",
    "Gilded Pinions",
    "Orzhov Enforcer",
    "Knight of Dawn's Light",
    "Mer-Ek Nightblade",
    "Fuming Effigy",
    "Spawn of Thraxes",
    "Navigation Orb",
    "Journey of Discovery",
    "Avarice Totem",
    "Campaign of Vengeance",
    "Cynical Loner",
    "Lieutenant Kirtar",
    "Voltaic Servant",
    "Clutch of the Undercity",
    "Levitation",
    "Vitalizing Wind",
    "Gold Pan",
    "Chaplain's Blessing",
    "Vryn Wingmare",
    "Sheltering Light",
    "Persistent Specimen",
    "Blood Tithe",
];
