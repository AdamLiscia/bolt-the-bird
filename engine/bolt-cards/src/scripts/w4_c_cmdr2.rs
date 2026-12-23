//! Cards push 4, core lane cmdr2: precon commanders (bolt-core game/w4c_cmdr2.rs). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_cmdr2.rs.

use super::*;
use bolt_core::{LpGuCost, MpPaEffect, SubsystemEffect, W3cFEffect, W3cHEffect, W3cHSet};
use bolt_core::{W3cDAmount, W3cDCount, W4cCmdr2Effect as Op, W4cCmdr2Ext};

const PLAYER_OR_PLANESWALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};
const ANOTHER_PERMANENT: Filter = Filter {
    any_permanent: true,
    players: false,
    other: true,
    ..Filter::ANY
};
const YOUR_CREATURES: W3cHSet = W3cHSet::Filter(&YOUR_CREATURE);

const fn op(e: Op) -> Effect {
    Effect::LaneW4cCmdr2(e)
}

/// "Put a +1/+1 counter on each [set]."
fn grow_each(d: &mut CardDef, set: W3cHSet) -> Effect {
    d.lp_pb.w3c_h.on = true;
    Effect::LaneW3cH(W3cHEffect::PutEach {
        set,
        n: 1,
        untap: false,
    })
}

const TWO_ARTIFACTS: LpGuCost = LpGuCost::SacrificeArtifacts(2);
const BREYA: W4cCmdr2Ext = W4cCmdr2Ext {
    costs: &[(0, TWO_ARTIFACTS), (1, TWO_ARTIFACTS), (2, TWO_ARTIFACTS)],
    ..W4cCmdr2Ext::NONE
};
const NALIA: W4cCmdr2Ext = W4cCmdr2Ext {
    top_spells: &["Cleric", "Rogue", "Warrior", "Wizard"],
    ..W4cCmdr2Ext::NONE
};

#[rustfmt::skip]
pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Chishiro, the Shattered Blade" => s(
            &[
                "Whenever an Aura or Equipment you control enters, create a 2/2 red Spirit creature token with menace.",
                "At the beginning of your end step, put a +1/+1 counter on each modified creature you control.",
            ],
            |d, t| {
                let spirit = Effect::CreateToken { who: Who::You, def: t.grown("spirit_2_2_red_menace"), n: 1 };
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Aura", "Equipment"]), vec![], vec![spirit]);
                let grow = grow_each(d, W3cHSet::YourModifiedCreatures);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![grow]);
            },
        ),
        "Breya, Etherium Shaper" => s(
            &[
                "When Breya enters, create two 1/1 blue Thopter artifact creature tokens with flying.",
                "{2}, Sacrifice two artifacts: Choose one —",
                "• Breya deals 3 damage to target player or planeswalker.",
                "• Target creature gets -4/-4 until end of turn.",
                "• You gain 5 life.",
            ],
            |d, t| {
                let thopters = Effect::CreateToken { who: Who::You, def: t.grown("thopter_1_1_blue_artifact_flying"), n: 2 };
                on(d, When::Enters, vec![], vec![thopters]);
                // The mode is chosen as it's activated (CR 700.2): one ability per mode, each with
                // the cost (`BREYA`).
                activated(d, "{2}", false, vec![PLAYER_OR_PLANESWALKER], vec![damage(3, Recipient::Target(0))]);
                activated(d, "{2}", false, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -4, toughness: -4 }]);
                activated(d, "{2}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]);
                d.lp_pb.w4c_cmdr2 = Some(&BREYA);
            },
        ),
        "Szarekh, the Silent King" => s(
            &["My Will Be Done — Whenever Szarekh attacks, mill three cards. You may put an artifact creature card or Vehicle card from among the cards milled this way into your hand."],
            |d, _| on(d, When::Attacks, vec![], vec![op(Op::MillMayTakeArtifactCreatureOrVehicle(3))]),
        ),
        "Davros, Dalek Creator" => s(
            &["At the beginning of your end step, create a 3/3 black Dalek artifact creature token with menace if an opponent lost 3 or more life this turn. Then each opponent who lost 3 or more life this turn faces a villainous choice — You draw a card, or that player discards a card."],
            |d, t| {
                let dalek = op(Op::TokenIfOpponentLostLife { n: 3, def: t.grown("dalek_3_3_black_artifact_menace") });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![dalek, op(Op::WoundedOpponentsDrawOrDiscard(3))]);
            },
        ),
        "Frodo, Adventurous Hobbit" => s(
            &[
                "Partner with Sam, Loyal Attendant",
                "Whenever Frodo attacks, if you gained 3 or more life this turn, the Ring tempts you. Then if Frodo is your Ring-bearer and the Ring has tempted you two or more times this game, draw a card.",
            ],
            |d, _| {
                let sam = Effect::LaneW3cF(W3cFEffect::PartnerWith { slot: 0, name: &["Sam, Loyal Attendant"] });
                on(d, When::Enters, vec![Filter::PLAYER], vec![sam]);
                let gained = Condition::LpALifeGainedThisTurnAtLeast(3);
                let tempts = Effect::Subsystem(SubsystemEffect::RingTempts);
                conditional(d, When::Attacks, gained, vec![], vec![tempts, op(Op::DrawIfRingBearer { tempted: 2 })]);
            },
        ),
        "Nalia de'Arnise" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may cast Cleric, Rogue, Warrior, and Wizard spells from the top of your library.",
                "At the beginning of combat on your turn, if you have a full party, put a +1/+1 counter on each creature you control and those creatures gain deathtouch until end of turn.",
            ],
            |d, _| {
                // Looking at the top card is information only: no rules effect.
                d.lp_pb.w4c_cmdr2 = Some(&NALIA);
                let grow = grow_each(d, YOUR_CREATURES);
                let grant = Effect::LaneW3cH(W3cHEffect::PumpEach { set: YOUR_CREATURES, power: 0, toughness: 0, keywords: Keywords::DEATHTOUCH });
                conditional(d, When::BeginCombatYourTurn, Condition::W4cCmdr2FullParty, vec![], vec![grow, grant]);
            },
        ),
        "Winter, Cynical Opportunist" => s(
            &[
                "Whenever Winter attacks, mill three cards.",
                "Delirium — At the beginning of your end step, you may exile any number of cards from your graveyard with four or more card types among them. If you do, put a permanent card from among them onto the battlefield with a finality counter on it.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![op(Op::ExileFourTypesPutOne)]);
            },
        ),
        "Estrid, the Masked" => s(
            &[
                "+2: Untap each enchanted permanent you control.",
                "−1: Create a white Aura enchantment token named Mask attached to another target permanent. The token has enchant permanent and umbra armor.",
                "−7: Mill seven cards. Return all non-Aura enchantment cards from your graveyard to the battlefield, then do the same for Aura cards.",
                "Estrid, the Masked can be your commander.",
            ],
            |d, t| {
                loyalty(d, 2, Ability::new(vec![], vec![op(Op::UntapEnchanted)]));
                let mask = op(Op::AuraTokenAttached { def: t.grown("mask_white_aura") });
                loyalty(d, -1, Ability::new(vec![ANOTHER_PERMANENT], vec![mask]));
                let mill = Effect::Mill { who: Who::You, n: 7 };
                let back = [false, true].map(|auras| op(Op::ReturnEnchantments { auras }));
                loyalty(d, -7, Ability::new(vec![], vec![mill, back[0], back[1]]));
                // "can be your commander": a deckbuilding permission; the engine takes any commander.
            },
        ),
        "Ob Nixilis of the Black Oath" => s(
            &[
                "+2: Each opponent loses 1 life. You gain life equal to the life lost this way.",
                "−2: Create a 5/5 black Demon creature token with flying. You lose 2 life.",
                "−8: You get an emblem with \"{1}{B}, Sacrifice a creature: You gain X life and draw X cards, where X is the sacrificed creature's power.\"",
                "Ob Nixilis of the Black Oath can be your commander.",
            ],
            |d, t| {
                let gain = Effect::LaneMpPa(MpPaEffect::GainLifeLostByEachOpponent(1)); // as Kokusho
                loyalty(d, 2, Ability::new(vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain]));
                let demon = Effect::CreateToken { who: Who::You, def: t.grown("demon_5_5_black_flying"), n: 1 };
                loyalty(d, -2, Ability::new(vec![], vec![demon, Effect::LoseLife { who: Who::You, n: 2 }]));
                let emblem = op(Op::EmblemWithActivated { def: t.grown("ob_nixilis_emblem") });
                loyalty(d, -8, Ability::new(vec![], vec![emblem]));
                // "can be your commander": a deckbuilding permission; the engine takes any commander.
            },
        ),
        "Yuma, Proud Protector" => s(
            &[
                "This spell costs {1} less to cast for each land card in your graveyard.",
                "Whenever Yuma enters or attacks, you may sacrifice a land. If you do, draw a card.",
                "Whenever a Desert card is put into your graveyard from anywhere, create a 4/2 green Plant Warrior creature token with reach.",
            ],
            |d, t| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::LandCardsInYourGraveyard, 1));
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![Effect::MaySacrificeLand, draw(1)]);
                }
                let plant = Effect::CreateToken { who: Who::You, def: t.grown("plant_warrior_4_2_green_reach"), n: 1 };
                on(d, When::W4cCmdr2DesertToYourGraveyard, vec![], vec![plant]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_CMDR2_SCRIPTED: &[&str] = &[
    "Chishiro, the Shattered Blade",
    "Breya, Etherium Shaper",
    "Szarekh, the Silent King",
    "Davros, Dalek Creator",
    "Frodo, Adventurous Hobbit",
    "Nalia de'Arnise",
    "Winter, Cynical Opportunist",
    "Estrid, the Masked",
    "Ob Nixilis of the Black Oath",
    "Yuma, Proud Protector",
];
