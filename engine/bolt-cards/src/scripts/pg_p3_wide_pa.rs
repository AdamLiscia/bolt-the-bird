//! Part 3, Mac lane PA: the wide sweep of unsupported CMD-pool cards (items 17-33, ranked by NL
//! decks missing them). Card text: assets/CMD_oracle.json. Tests: tests/pg_p3_wide_pa.rs. Engine
//! pieces: bolt-core/src/game/lp_pa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Loreseeker's Stone" => s(
            &["{3}, {T}: Draw three cards. This ability costs {1} more to activate for each card in your hand."],
            |d, _| {
                let n = activated(d, "{3}", true, vec![], vec![draw(3)]);
                d.activated[n].lppa_more_per_card_in_hand = true;
            },
        ),
        "Gollum, Patient Plotter" => s(
            &[
                "When Gollum leaves the battlefield, the Ring tempts you.",
                "{B}, Sacrifice a creature: Return this card from your graveyard to your hand. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::LeavesBattlefield, vec![], vec![Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts)]);
                let n = activated(d, "{B}", false, vec![], vec![Effect::ReturnSelfToHand]);
                let a = &mut d.activated[n];
                a.from_graveyard = true;
                a.sacrifice_creature = true;
                a.sorcery = true;
            },
        ),
        "Tithe Taker" => s(
            &[
                "During your turn, spells your opponents cast cost {1} more to cast and abilities your opponents activate cost {1} more to activate unless they're mana abilities.",
                "Afterlife 1",
            ],
            |d, t| {
                d.lp_pa.opp_tax_your_turn = 1;
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 1 }]);
            },
        ),
        "Ba Sing Se" => s(
            &[
                "This land enters tapped unless you control a basic land.",
                "{T}: Add {G}.",
                "{2}{G}, {T}: Earthbend 2. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped_unless_basics = 1;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let your_land = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let n = activated(d, "{2}{G}", true, vec![your_land], vec![lane(LpPaEffect::Earthbend { slot: 0, n: 2 })]);
                d.activated[n].sorcery = true;
                d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![lane(LpPaEffect::ReturnExtraTapped)]);
            },
        ),
        "Melira, Sylvok Outcast" => s(
            &[
                "You can't get poison counters.",
                "Creatures you control can't have -1/-1 counters put on them.",
                "Creatures your opponents control lose infect.",
            ],
            |d, _| d.lp_pa.melira = true,
        ),
        "Gift of Immortality" => s(
            &[
                "Enchant creature",
                "When enchanted creature dies, return that card to the battlefield under its owner's control. Return this card to the battlefield attached to that creature at the beginning of the next end step.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.lp_pa.ghostform_trigger = Some(d.triggers.len());
                d.lp_pa.ghostform_dies_only = true;
                on(d, When::Never, vec![], vec![lane(LpPaEffect::ReturnExtraThenAuraAtEndStep)]);
            },
        ),
        "Unfinished Business" => s(
            &["Return target creature card from your graveyard to the battlefield, then return up to two target Aura and/or Equipment cards from your graveyard to the battlefield attached to that creature."],
            |d, _| {
                let creature = graveyard_cards(true, Controller::You);
                let gear = Filter { subtypes_any: &["Aura", "Equipment"], ..graveyard_cards(false, Controller::You) };
                let mut a = Ability::new(vec![creature, gear, gear], vec![lane(LpPaEffect::ReturnWithAttachments)]);
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        "Beseech the Mirror" => s(
            &[
                "Bargain",
                "Search your library for a card, exile it face down, then shuffle. If this spell was bargained, you may cast the exiled card without paying its mana cost if that spell's mana value is 4 or less. Put the exiled card into your hand if it wasn't cast this way.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::LpPaBargain);
                let find = Effect::Search { what: SearchFor::Any, to: SearchTo::LpPaHold, n: 1, kicked_n: None };
                spell(d, vec![], vec![find, lane(LpPaEffect::ExileFoundMayCastIfBargained { mv: 4 })]);
            },
        ),
        "Tevesh Szat, Doom of Fools" => s(
            &[
                "+2: Create two 0/1 black Thrull creature tokens.",
                "+1: You may sacrifice another creature or planeswalker. If you do, draw two cards, then draw another card if the sacrificed permanent was a commander.",
                "−10: Gain control of all commanders. Put all commanders from the command zone onto the battlefield under your control.",
                "Tevesh Szat, Doom of Fools can be your commander.",
                "Partner",
            ],
            |d, t| {
                loyalty(d, 2, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.thrull, n: 2 }]));
                let sac = lane(LpPaEffect::MaySacrificeAnotherCreatureOrPlaneswalker);
                loyalty(d, 1, Ability::new(vec![], vec![sac, draw(2), lane(LpPaEffect::DrawIfSacrificedCommander)]));
                loyalty(d, -10, Ability::new(vec![], vec![lane(LpPaEffect::GainAllCommanders)]));
            },
        ),
        "Gathering Stone" => s(
            &[
                "As this artifact enters, choose a creature type.",
                "Spells you cast of the chosen type cost {1} less to cast.",
                "When this artifact enters and at the beginning of your upkeep, look at the top card of your library. If it's a card of the chosen type, you may reveal it and put it into your hand. If you don't put the card into your hand, you may put it into your graveyard.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                // Creature spells of the type (a Kindred noncreature spell isn't discounted).
                d.mana_ext.chosen_type_creature_discount = 1;
                let look = lane(LpPaEffect::LookTopChosenTypeToHandElseGraveyard);
                on(d, When::Enters, vec![], vec![look]);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![look]);
            },
        ),
        "Mycosynth Lattice" => s(
            &[
                "All permanents are artifacts in addition to their other types.",
                "All cards that aren't on the battlefield, spells, and permanents are colorless.",
                "Players may spend mana as though it were mana of any color.",
            ],
            |d, _| d.lp_pa.mycosynth = true,
        ),
        "Thrumming Stone" => s(
            &["Spells you cast have ripple 4."],
            |d, _| on(d, When::YouCast, vec![], vec![lane(LpPaEffect::Ripple(4))]),
        ),
        "Tamiyo, Field Researcher" => s(
            &[
                "+1: Choose up to two target creatures. Until your next turn, whenever either of those creatures deals combat damage, you draw a card.",
                "−2: Tap up to two target nonland permanents. They don't untap during their controller's next untap step.",
                "−7: Draw three cards. You get an emblem with \"You may cast spells from your hand without paying their mana costs.\"",
            ],
            |d, _| {
                let trigger = d.triggers.len();
                on(d, When::Never, vec![], vec![draw(1)]);
                let watch = lane(LpPaEffect::WatchCombatDamage { trigger });
                loyalty(d, 1, up_to(vec![CREATURE, CREATURE], vec![watch]));
                let freeze = vec![Effect::TapFreeze(0), Effect::TapFreeze(1)];
                loyalty(d, -2, up_to(vec![NONLAND_PERMANENT, NONLAND_PERMANENT], freeze));
                loyalty(d, -7, Ability::new(vec![], vec![draw(3), lane(LpPaEffect::EmblemCastFromHandFree)]));
            },
        ),
        _ => None,
    }
}

const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

/// Every card this module scripts (checked by `tests/pg_p3_wide_pa.rs`).
pub const PG_P3_WIDE_PA_SCRIPTED: &[&str] = &[
    "Loreseeker's Stone",
    "Gollum, Patient Plotter",
    "Tithe Taker",
    "Ba Sing Se",
    "Melira, Sylvok Outcast",
    "Gift of Immortality",
    "Unfinished Business",
    "Beseech the Mirror",
    "Tevesh Szat, Doom of Fools",
    "Gathering Stone",
    "Mycosynth Lattice",
    "Thrumming Stone",
    "Tamiyo, Field Researcher",
];
