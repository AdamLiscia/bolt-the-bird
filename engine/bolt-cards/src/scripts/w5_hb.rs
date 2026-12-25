//! Cards push 5, lane HB: park harvest on top of train 5's core, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_hb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBWho};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAWhat, W3cAWho};
use bolt_core::{GrowPdEffect, LpBEffect, LpPaEffect, W3cBCond, W3cBEffect, W5cSmallCond, W5cSmallEffect};

/// "If `cond`, `then`", checked as it resolves (w3_c_b's `when`, as lane Z's).
fn when(cond: W3cBCond, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: &[],
    })
}

/// "You may pay `cost`. If you do, `then`." (w3_c_b's `may`, as lane Z's).
fn may_pay(cost: &str, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who: W3cBWho::You,
        act: W3cBAct::PayMana(ManaCost::parse(cost).expect("a mana cost")),
        then: then.leak(),
        otherwise: &[],
    })
}

fn small(e: W5cSmallEffect) -> Effect {
    Effect::LaneW5cSmall(e)
}

fn delirium() -> Condition {
    Condition::W5cSmall(W5cSmallCond::Delirium)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The upkeep trigger as Topplegeist's (lane Z): an intervening delirium "if" on each
        // opponent's upkeep (not your turn); any creature may be the target.
        "Obsessive Skinner" => s(
            &[
                "When this creature enters, put a +1/+1 counter on target creature.",
                "Delirium \u{2014} At the beginning of each opponent's upkeep, if there are four or more card types among cards in your graveyard, put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let cond = Condition::Both(Box::new(Condition::NotYourTurn), Box::new(delirium()));
                let counter = vec![Effect::Counters { slot: 0, n: 1 }];
                conditional(d, When::Upkeep { your_turn_only: false }, cond, vec![CREATURE], counter);
            },
        ),
        // Delirium is read as it resolves: the spell itself is on the stack, and the exiled
        // creatures go to exile, so neither counts.
        "Descend upon the Sinful" => s(
            &[
                "Exile all creatures.",
                "Delirium \u{2014} Create a 4/4 white Angel creature token with flying if there are four or more card types among cards in your graveyard.",
            ],
            |d, t| {
                let angel = Effect::CreateToken { who: Who::You, def: t.angel_4, n: 1 };
                let rider = when(W3cBCond::Holds(delirium()), vec![angel]);
                spell(d, vec![], vec![Effect::ExileAllOfType(1), rider]);
            },
        ),
        // Intervening delirium "if" on the attack trigger; "other attacking creatures" as
        // Firebird, Blazing Ranger's.
        "Demolisher Spawn" => s(
            &["Delirium \u{2014} Whenever this creature attacks, if there are four or more card types among cards in your graveyard, other attacking creatures get +4/+4 until end of turn."],
            |d, _| {
                let others = W3cAOn::Each(W3cAWho::Everyone, W3cAWhat { attacking: true, ..W3cAWhat::CREATURE.other() });
                let pump = W3cAEffect::Run(W3cACount::Fixed(4), W3cADo::Pump { on: others, power: 1, toughness: 1 }).effect();
                conditional(d, When::Attacks, delirium(), vec![], vec![pump]);
            },
        ),
        // A split card as Fire // Ice; Chaos is core-small2's "Creatures can't block this turn."
        "Order // Chaos" => s(
            &["Exile target attacking creature.", "Split: Creatures can't block this turn."],
            |d, _| {
                spell(d, vec![Filter { attacking: true, ..CREATURE }], vec![Effect::Exile(0)]);
                omen(d, Ability::new(vec![], vec![small(W5cSmallEffect::CreaturesCantBlockThisTurn)]));
            },
        ),
        // "Up to one target creature can't block this turn" as Daring Discovery's; the monarch is
        // checked as it resolves, with or without a target.
        "Aragorn, King of Gondor" => s(
            &[
                "When Aragorn enters, you become the monarch.",
                "Whenever Aragorn attacks, up to one target creature can't block this turn. If you're the monarch, creatures can't block this turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let no_blocks = when(W3cBCond::YouAreMonarch, vec![small(W5cSmallEffect::CreaturesCantBlockThisTurn)]);
                let effects = vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }, no_blocks];
                d.triggers.push(Trigger { when: When::Attacks, ability: up_to(vec![CREATURE], effects) });
            },
        ),
        // Self-inclusive: core-small3's any-of scope with one subtype (changelings count).
        "Kinsbaile Cavalier" => s(&["Knight creatures you control have double strike."], |d, _| {
            static_on(d, Scope::W5cSmallYourAnyOf(&["Knight"]), false, Keywords::DOUBLE_STRIKE);
        }),
        "Cloudshredder Sliver" => s(&["Sliver creatures you control have flying and haste."], |d, _| {
            let k = Keywords::FLYING.with(Keywords::HASTE);
            static_on(d, Scope::W5cSmallYourAnyOf(&["Sliver"]), false, k);
        }),
        // The tokens exiled as core-small2's Daring Piracy; drawing that many plus one is drawing
        // that many, then one (CR 121.2: cards are drawn one at a time).
        "Chandra, Flamecaller" => s(
            &[
                "+1: Create two 3/1 red Elemental creature tokens with haste. Exile them at the beginning of the next end step.",
                "0: Discard all the cards in your hand, then draw that many cards plus one.",
                "\u{2212}X: Chandra deals X damage to each creature.",
            ],
            |d, t| {
                let make = Effect::CreateToken { who: Who::You, def: t.grown("elemental_3_1_red_haste"), n: 2 };
                loyalty(d, 1, Ability::new(vec![], vec![make, small(W5cSmallEffect::ExileCreatedAtEnd)]));
                let wheel = Effect::LaneLpPa(LpPaEffect::HandAwayDrawThatMany { shuffle: false, each: false });
                loyalty(d, 0, Ability::new(vec![], vec![wheel, draw(1)]));
                let burn = Effect::DamageX { to: Recipient::EachCreature { without_flying: false } };
                loyalty(d, bolt_core::card::LOYALTY_MINUS_X, Ability::new(vec![], vec![burn]));
            },
        ),
        // Hardened Scales's replacement; the draw as Primal Empathy's (checked as it resolves).
        "High Score" => s(
            &[
                "If one or more +1/+1 counters would be put on a creature you control, that many plus one +1/+1 counters are put on it instead.",
                "At the beginning of your end step, draw a card if you control a creature with the greatest power among creatures on the battlefield.",
            ],
            |d, _| {
                d.counters_plus_one = true;
                let greatest = when(W3cBCond::Holds(Condition::ControlGreatestPower), vec![draw(1)]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![greatest]);
            },
        ),
        // The trigger as Pirate Peddlers's (the sacrificed permanent is gone, so it's "another");
        // the target is chosen as it triggers, the {2} asked as it resolves.
        "Furnace Celebration" => s(
            &["Whenever you sacrifice another permanent, you may pay {2}. If you do, this enchantment deals 2 damage to any target."],
            |d, _| {
                let hit = may_pay("{2}", vec![damage(2, Recipient::Target(0))]);
                on(d, When::YouSacrifice, vec![Filter::ANY], vec![hit]);
            },
        ),
        // The sacrifice as Innocent Blood's; the counter trigger as Mayhem Devil's.
        "Merchant of Venom" => s(
            &[
                "When this creature enters, each player sacrifices a creature of their choice.",
                "Whenever a player sacrifices a permanent, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GrowPd(GrowPdEffect::EachPlayerSacrificesCreatureTogether)]);
                on(d, When::W3cKPlayerSacrificesAPermanent, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // "Activate only if" as Endless Atlas's (lane A).
        "Sea Gate Wreckage" => s(
            &["{T}: Add {C}.", "{2}{C}, {T}: Draw a card. Activate only if you have no cards in hand."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{2}{C}", true, vec![], vec![draw(1)]);
                d.activated[n].lpa_only_if = Some(Condition::HandSizeExactly(0));
            },
        ),
        // The enters tokens as Champions from Beyond's (the X paid to cast it); the activated X
        // pays no victim (exiling the source itself), with "Activate only if" as Thran Quarry's
        // condition and only during your turn.
        "Defenders of Humanity" => s(
            &[
                "When this enchantment enters, create X 2/2 white Astartes Warrior creature tokens with vigilance.",
                "{X}{2}{W}, Exile this enchantment: Create X 2/2 white Astartes Warrior creature tokens with vigilance. Activate only if you control no creatures and only during your turn.",
            ],
            |d, t| {
                let def = t.grown("astartes_warrior_2_2_white_vigilance");
                on(d, When::Enters, vec![], vec![Effect::LaneLpB(LpBEffect::CreateTokensSourceX(def))]);
                let make = W3cAEffect::Run(W3cACount::X, W3cADo::Tokens { who: W3cAWho::You, def }).effect();
                let n = activated(d, "{X}{2}{W}", false, vec![], vec![make]);
                d.activated[n].exile_self = true;
                d.activated[n].your_turn_only = true;
                d.activated[n].lpa_only_if = Some(Condition::LpPaControlNoCreatures);
            },
        ),
        _ => None,
    }
}

pub const W5_HB_SCRIPTED: &[&str] = &[
    "Obsessive Skinner",
    "Descend upon the Sinful",
    "Demolisher Spawn",
    "Order // Chaos",
    "Aragorn, King of Gondor",
    "Kinsbaile Cavalier",
    "Cloudshredder Sliver",
    "Chandra, Flamecaller",
    "High Score",
    "Furnace Celebration",
    "Merchant of Venom",
    "Sea Gate Wreckage",
    "Defenders of Humanity",
];
