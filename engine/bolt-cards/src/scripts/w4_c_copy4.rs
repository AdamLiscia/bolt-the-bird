//! Cards push 4, core lane copy4: copies of cards milled, revealed, exiled from a hand or imprinted, the
//! exiled card copied whenever a creature connects, and doubling X (game/w4c_copy4.rs in bolt-core).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_copy4.rs.

use super::*;
use bolt_core::card::W3cEnter;
use bolt_core::effect::{
    W3cRider, W3cWhen, W3cWhich, W4cC2Effect, W4cCopy2Effect, W4cCopy4Effect, W4cCopy4When,
};
use bolt_core::game::w3c_c::{w3c_also, w3c_only_color, w3c_set_pt};
use bolt_core::LpPbEffect;

const fn fx(e: W4cCopy4Effect) -> Effect {
    Effect::LaneW4cCopy4(e)
}

/// Haunting Imitation: "it's 1/1, it's a Spirit in addition to its other types, and it has flying".
fn haunting(d: &mut CardDef) {
    w3c_set_pt(d, 1, 1);
    w3c_also(d, &["Spirit"]);
    flying(d);
}

fn flying(d: &mut CardDef) {
    d.keywords = d.keywords.with(Keywords::FLYING);
}

/// Shadow Kin's upkeep ability, which what it becomes has too.
fn shadow_kin(d: &mut CardDef) {
    let rider = W3cRider(shadow_kin);
    let mill = fx(W4cCopy4Effect::EachMillsMayBecome { n: 3, rider });
    on(d, When::Upkeep { your_turn_only: true }, vec![], vec![mill]);
}

/// Embalmed: "no mana cost, it's white, and it's a Zombie in addition to its other types".
fn embalmed(d: &mut CardDef) {
    d.cost = ManaCost::default();
    d.zones.no_mana_cost = true;
    w3c_only_color(d, Color::White);
    w3c_also(d, &["Zombie"]);
}

/// The token of Vizier of Many Faces: what it enters as a copy of is embalmed too.
fn embalmed_vizier(d: &mut CardDef) {
    embalmed(d);
    d.gr_pc.w3c_c.enter = Some(W3cEnter::creature(embalmed));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Mimic Vat" => s(
            &[
                "Imprint — Whenever a nontoken creature dies, you may exile that card. If you do, return each other card exiled with this artifact to its owner's graveyard.",
                "{3}, {T}: Create a token that's a copy of a card exiled with this artifact. It gains haste. Exile it at the beginning of the next end step.",
            ],
            |d, _| {
                let dies = W3cWhich { nontoken: true, yours: None, ..W3cWhich::CREATURE };
                let imprint = vec![Effect::LaneLpPb(LpPbEffect::YouMay), fx(W4cCopy4Effect::ImprintThatCard)];
                on(d, When::W3cC(W3cWhen::Dies(dies)), vec![], imprint);
                activated(d, "{3}", true, vec![], vec![fx(W4cCopy4Effect::CopyImprinted)]);
            },
        ),
        "Haunting Imitation" => s(
            &["Each player reveals the top card of their library. For each creature card revealed this way, create a token that's a copy of that card, except it's 1/1, it's a Spirit in addition to its other types, and it has flying. If no creature cards were revealed this way, return Haunting Imitation to its owner's hand."],
            |d, _| {
                spell(d, vec![], vec![fx(W4cCopy4Effect::EachRevealsTopCopyCreatures(W3cRider(haunting)))]);
            },
        ),
        "Shadow Kin" => s(
            &["At the beginning of your upkeep, each player mills three cards. You may exile a creature card from among the cards milled this way. If you do, this creature becomes a copy of that card, except it has this ability."],
            |d, _| shadow_kin(d),
        ),
        "Surge to Victory" => s(
            &["Exile target instant or sorcery card from your graveyard. Creatures you control get +X/+0 until end of turn, where X is that card's mana value. Whenever a creature you control deals combat damage to a player this turn, copy the exiled card. You may cast the copy without paying its mana cost."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                spell(d, vec![card], vec![fx(W4cCopy4Effect::SurgeToVictory(0))]);
            },
        ),
        "Arcane Artisan" => s(
            &[
                "{2}{U}, {T}: Target player draws a card, then exiles a card from their hand. If a creature card is exiled this way, that player creates a token that's a copy of that card.",
                "When this creature leaves the battlefield, exile all tokens created with it at the beginning of the next end step.",
            ],
            |d, _| {
                let draw = Effect::Draw { who: Who::TargetPlayer(0), n: 1 };
                let copy = fx(W4cCopy4Effect::ExilesFromHandCopyCreature(0));
                activated(d, "{2}{U}", true, vec![Filter::PLAYER], vec![draw, copy]);
                on(d, When::LeavesBattlefield, vec![], vec![fx(W4cCopy4Effect::ExileCreatedAtNextEnd)]);
            },
        ),
        "Vesuvan Drifter" => s(
            &[
                "You may look at the top card of your library any time.",
                "At the beginning of each combat, you may reveal the top card of your library. If you reveal a creature card this way, this creature becomes a copy of that card until end of turn, except it has flying.",
            ],
            |d, _| {
                d.gr_pc.w4c_copy4.looks_at_top = true;
                let copy = fx(W4cCopy4Effect::BecomeRevealedTop(W3cRider(flying)));
                on(d, When::BeginCombatEachTurn, vec![], vec![fx(W4cCopy4Effect::MayRevealTop), copy]);
            },
        ),
        "Unbound Flourishing" => s(
            &[
                "Whenever you cast a permanent spell with a mana cost that contains {X}, double the value of X.",
                "Whenever you cast an instant or sorcery spell or activate an ability, if that spell's mana cost or that ability's activation cost contains {X}, copy that spell or ability. You may choose new targets for the copy.",
            ],
            |d, _| {
                let double = fx(W4cCopy4Effect::DoubleThatX);
                on(d, When::W4cCopy4(W4cCopy4When::CastPermanentSpellWithX), vec![], vec![double]);
                let copy = Effect::LaneW4cC2(W4cC2Effect::CopyThatSpell { gains: None });
                on(d, When::W4cCopy4(W4cCopy4When::CastInstantOrSorceryWithX), vec![], vec![copy]);
                let copy = Effect::LaneW4cC2(W4cC2Effect::CopyThatAbility);
                on(d, When::W4cCopy4(W4cCopy4When::ActivateAbilityWithX), vec![], vec![copy]);
            },
        ),
        "Ominous Harvest" => s(&["Gravestorm", "Target player draws a card and loses 1 life."], |d, _| {
            let gravestorm = Effect::LaneW4cCopy2(W4cCopy2Effect::CopyGravestorm);
            on(d, When::YouCastThis, vec![], vec![gravestorm]);
            let who = Who::TargetPlayer(0);
            spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who, n: 1 }, Effect::LoseLife { who, n: 1 }]);
        }),
        "Vizier of Many Faces" => s(
            &[
                "You may have this creature enter as a copy of any creature on the battlefield, except if this creature was embalmed, the token has no mana cost, it's white, and it's a Zombie in addition to its other types.",
                "Embalm {3}{U}{U}",
            ],
            |d, _| {
                d.gr_pc.w3c_c.enter = Some(W3cEnter::creature(|_| {}));
                let token = fx(W4cCopy4Effect::EmbalmSource(W3cRider(embalmed_vizier)));
                renew(d, "{3}{U}{U}", vec![], vec![token]);
            },
        ),
        _ => None,
    }
}

/// Every card scripted here.
pub const W4_C_COPY4_SCRIPTED: &[&str] = &[
    "Mimic Vat",
    "Haunting Imitation",
    "Shadow Kin",
    "Surge to Victory",
    "Arcane Artisan",
    "Vesuvan Drifter",
    "Unbound Flourishing",
    "Ominous Harvest",
    "Vizier of Many Faces",
];
