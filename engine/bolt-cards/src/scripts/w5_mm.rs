//! Cards push 5, lane MM: cards from current Modern meta decks (first half), archetype by archetype, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_mm.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAWhat, W3cAWho};
use bolt_core::{
    LpKEffect, LpPaEffect, S13Effect, W3cBCond, W3cBEffect, W3cHCount, W3cHEffect, W4cMassAct, W4cMassCmp,
    W4cMassEffect, W4cMassKind, W4cMassNum, W4cMassTest, W4cMassWho,
};

const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

const fn h(e: W3cHEffect) -> Effect {
    Effect::LaneW3cH(e)
}

/// "If `cond`, `then`", checked as it resolves (w3_c_b's `when`).
fn when(cond: W3cBCond, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: &[],
    })
}

/// "If `cond`, `then`, otherwise `otherwise`", checked as it resolves.
fn branch(cond: W3cBCond, then: &'static [Effect], otherwise: &'static [Effect]) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then,
        otherwise,
    })
}

/// "Suspend `n`—`cost`" on a card with no mana cost (as Ancestral Vision's).
fn suspend(d: &mut CardDef, n: u8, cost: &str) {
    d.zones.no_mana_cost = true;
    let k = activated(d, cost, false, vec![], vec![Effect::SuspendSource(n)]);
    d.activated[k].plot = true;
    d.activated[k].sorcery = true;
}

/// Fatal Push: destroy the target if its mana value is at most `n - 1`, checked as it resolves.
const PUSH_2: &[Effect] = &[Effect::LaneW3cH(W3cHEffect::If {
    count: W3cHCount::ManaValueOfSlot(0),
    at_least: 3,
    then: &[],
    otherwise: &[Effect::Destroy(0)],
})];
const PUSH_4: &[Effect] = &[Effect::LaneW3cH(W3cHEffect::If {
    count: W3cHCount::ManaValueOfSlot(0),
    at_least: 5,
    then: &[],
    otherwise: &[Effect::Destroy(0)],
})];

const DAMAGE_SLOT_0: Effect = Effect::Damage {
    amount: 1,
    kicked: None,
    to: Recipient::Target(0),
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Hideaway as Cemetery Tampering's; the free play opened (as its graveyard check with no
        // threshold) only if a creature of yours has power 7 or more after the counter.
        "Fight Rigging" => s(
            &[
                "Hideaway 5",
                "At the beginning of combat on your turn, put a +1/+1 counter on target creature you control. Then if you control a creature with power 7 or greater, you may play the exiled card without paying its mana cost.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Hideaway(5)]);
                let play = Effect::LaneS13(S13Effect::PlayHideawayIfGraveyardAtLeast(0));
                let effects = vec![
                    Effect::Counters { slot: 0, n: 1 },
                    when(W3cBCond::Holds(Condition::ControlPowerAtLeast(7)), vec![play]),
                ];
                on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], effects);
            },
        ),
        // Energy paid as Rampaging Aetherhood's (paying none is declining).
        "Galvanic Discharge" => s(
            &["Choose target creature or planeswalker. You get {E}{E}{E} , then you may pay any amount of {E}. Galvanic Discharge deals that much damage to that permanent."],
            |d, _| {
                const THEN: &[Effect] = &[h(W3cHEffect::With { count: W3cHCount::Removed, e: &DAMAGE_SLOT_0 })];
                let pay = h(W3cHEffect::MayPayAnyEnergy { then: THEN });
                d.lp_pb.w3c_h.on = true; // w3_c_h's `lane`
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Energy(3), pay]);
            },
        ),
        // Delve as Dig Through Time's (the player picks which cards, game/w3c_p.rs).
        "Hooting Mandrills" => s(&["Delve"], |d, _| d.mana_ext.delve = true),
        "Archmage's Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Counter target spell.",
                "\u{2022} Target player draws two cards.",
                "\u{2022} Gain control of target nonland permanent with mana value 1 or less.",
            ],
            |d, _| {
                let small = Filter { max_mana_value: Some(1), ..NONLAND_PERMANENT };
                d.modes = vec![
                    Ability::new(vec![SPELL], vec![Effect::Counter(0)]),
                    Ability::new(vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 2 }]),
                    Ability::new(vec![small], vec![Effect::LaneLpPa(LpPaEffect::GainControl(0))]),
                ];
            },
        ),
        // Cascade as Maelstrom Wanderer's; the pump as Haze of Rage's.
        "Violent Outburst" => s(&["Cascade", "Creatures you control get +1/+0 until end of turn."], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 0 }]);
        }),
        // The sacrifice as Reshape's cast without X: the artifact named with `Action::CastWith`.
        "Shrapnel Blast" => s(
            &["As an additional cost to cast this spell, sacrifice an artifact.", "Shrapnel Blast deals 5 damage to any target."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::LpPaSacrificeArtifactX);
                spell(d, vec![Filter::ANY], vec![damage(5, Recipient::Target(0))]);
            },
        ),
        "Pyretic Ritual" => s(&["Add {R}{R}{R}."], |d, _| {
            spell(d, vec![], vec![Effect::AddMana { color: Color::Red, n: 3 }]);
        }),
        // The mana value is checked as it resolves (any creature can be targeted). Revolt as
        // w3_c_f's condition, read through w3_c_b's `Holds`; the never-firing trigger carrying it
        // turns on that lane's leaves-the-battlefield tracking (`Game::w3cf_note_def`).
        // That `When::Never` trigger has no effects and must never get a Reflexive: it exists only
        // so `w3cf_note_def` sees the revolt condition at deck load.
        "Fatal Push" => s(
            &[
                "Destroy target creature if it has mana value 2 or less.",
                "Revolt \u{2014} Destroy that creature if it has mana value 4 or less instead if a permanent left the battlefield under your control this turn.",
            ],
            |d, _| {
                let push = branch(W3cBCond::Holds(Condition::W3cFRevolt), PUSH_4, PUSH_2);
                d.lp_pb.w3c_h.on = true; // w3_c_h's `lane`
                spell(d, vec![CREATURE], vec![push]);
                on(d, When::Never, vec![], vec![]);
                d.triggers.last_mut().expect("just added").ability.condition = Some(Condition::W3cFRevolt);
            },
        ),
        // The static as M.O.D.O.K.'s; the hand ability as Radiant Solar's.
        "Waker of Waves" => s(
            &[
                "Creatures your opponents control get -1/-0.",
                "{1}{U}, Discard this card: Look at the top two cards of your library. Put one of them into your hand and the other into your graveyard.",
            ],
            |d, _| {
                static_on(d, Scope::OpponentsCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = -1;
                st.toughness = 0;
                let look = Effect::LookAtTop {
                    n: 2,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::GraveyardTakeOne,
                };
                let n = activated(d, "{1}{U}", false, vec![], vec![look]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // Living Death's effect, suspended. Cap (inherited from Ancestral Vision's recipe): the
        // suspend activation uses the stack, where suspending is a special action (CR 702.62a).
        "Living End" => s(
            &[
                "Suspend 3\u{2014}{2}{B}{B}",
                "Each player exiles all creature cards from their graveyard, then sacrifices all creatures they control, then puts all cards they exiled this way onto the battlefield.",
            ],
            |d, _| {
                suspend(d, 3, "{2}{B}{B}");
                spell(d, vec![], vec![Effect::LivingDeath]);
            },
        ),
        // Bribery's effect, suspended (the same stack-using suspend cap as Living End).
        "Inevitable Betrayal" => s(
            &[
                "Suspend 3\u{2014}{1}{U}{U}",
                "Search target opponent's library for a creature card and put that card onto the battlefield under your control. Then that player shuffles.",
            ],
            |d, _| {
                suspend(d, 3, "{1}{U}{U}");
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                spell(d, vec![opp], vec![Effect::LaneLpK(LpKEffect::SearchTargetOpponentCreatureOntoBattlefield)]);
            },
        ),
        // As Urza's Bauble: the look is information only; you draw at the next upkeep.
        "Mishra's Bauble" => s(
            &["{T}, Sacrifice this artifact: Look at the top card of target player's library. Draw a card at the beginning of the next turn's upkeep."],
            |d, _| {
                let draw_later = Effect::NextUpkeepDraws { slot: 1, theirs: 0, yours: 1 };
                let n = activated(d, "", true, vec![Filter::PLAYER], vec![draw_later]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Experimental Synthesizer" => s(
            &[
                "When this artifact enters or leaves the battlefield, exile the top card of your library. Until end of turn, you may play that card.",
                "{2}{R}, Sacrifice this artifact: Create a 2/2 white Samurai creature token with vigilance. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
                on(d, When::LeavesBattlefield, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
                let samurai = Effect::CreateToken { who: Who::You, def: t.grown("samurai_2_2_white_vigilance"), n: 1 };
                let n = activated(d, "{2}{R}", false, vec![], vec![samurai]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // "Sacrifice another artifact" as Filigree Vector's.
        "Legion Extruder" => s(
            &[
                "When this artifact enters, it deals 2 damage to any target.",
                "{2}, {T}, Sacrifice another artifact: Create a 3/3 colorless Golem artifact creature token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
                let golem = Effect::CreateToken { who: Who::You, def: t.grown("golem_3_3_artifact"), n: 1 };
                let n = activated(d, "{2}", true, vec![], vec![golem]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].sacrifice_another = true;
            },
        ),
        // As Primeval Herald, with Hour of Promise's two lands.
        "Primeval Titan" => s(
            &["Whenever this creature enters or attacks, you may search your library for up to two land cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| {
                let find = Effect::Search { what: SearchFor::Land, to: SearchTo::Battlefield { tapped: true }, n: 2, kicked_n: None };
                may(d, When::Enters, vec![], vec![find]);
                may(d, When::Attacks, vec![], vec![find]);
            },
        ),
        // The count as Heidegger's (changelings and granted types count, game/w3c_a.rs).
        "Eldrazi Linebreaker" => s(
            &[
                "Devoid",
                "At the beginning of combat on your turn, target creature you control gains haste and gets +X/+0 until end of turn, where X is the number of Eldrazi you control.",
            ],
            |d, _| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                let eldrazi = W3cACount::Permanents(W3cAWho::You, W3cAWhat::sub(&["Eldrazi"]));
                let pump = W3cAEffect::Run(eldrazi, W3cADo::Pump { on: W3cAOn::Slot(0), power: 1, toughness: 0 }).effect();
                let haste = Effect::Grant { slot: 0, keywords: Keywords::HASTE };
                on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], vec![haste, pump]);
            },
        ),
        // Domain as Scion of Draco's; the exile as Web Up's.
        "Leyline Binding" => s(
            &[
                "Domain \u{2014} This spell costs {1} less to cast for each basic land type among lands you control.",
                "When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::LpPaDomain(1));
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        _ => None,
    }
}

pub const W5_MM_SCRIPTED: &[&str] = &[
    "Fight Rigging",
    "Galvanic Discharge",
    "Hooting Mandrills",
    "Archmage's Charm",
    "Violent Outburst",
    "Shrapnel Blast",
    "Pyretic Ritual",
    "Fatal Push",
    "Waker of Waves",
    "Living End",
    "Inevitable Betrayal",
    "Mishra's Bauble",
    "Experimental Synthesizer",
    "Legion Extruder",
    "Primeval Titan",
    "Eldrazi Linebreaker",
    "Leyline Binding",
];
