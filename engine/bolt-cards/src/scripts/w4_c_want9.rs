//! Push 4 core, lane want9: fifteen cards, on bolt-core game/w4c_want9.rs and other lanes' pieces.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_want9.rs.

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAStat as Stat, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{
    LpPaEffect, W3cEAfter, W3cECards, W3cEEffect, W3cEMv, W3cEPool, W3cEThen, W3cHCount as Count,
    W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W4cActcostEffect, W4cActcostPart as Part,
    W4cActcostPrice as Price, W4cActcostThen as Then, W4cActcostVerb as Verb, W4cActcostWhat as Paid,
    W4cWant9Effect as Want,
};

const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };
const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

const fn w9(e: Want) -> Effect {
    Effect::LaneW4cWant9(e)
}

const fn h(e: Op) -> Effect {
    Effect::LaneW3cH(e)
}

/// Count on resolution, then do it.
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "South Wind Avatar" => s(
            &[
                "Whenever another creature you control dies, you gain life equal to its toughness.",
                "Whenever you gain life, each opponent loses 1 life.",
            ],
            |d, _| {
                let gain = run(N::Extra(Stat::Toughness), Do::GainLife(W::You));
                on(d, When::W4cWant9AnotherYourCreatureDies, vec![], vec![gain]);
                let lose = Effect::LoseLife { who: Who::EachOpponent, n: 1 };
                on(d, When::YouGainLife, vec![], vec![lose]);
            },
        ),
        "Bloodline Recollector // Ancestral Craving" => s(
            &["At the beginning of each end step, if three or more creatures died this turn, this creature becomes prepared."],
            |d, _| {
                d.prepare.card = true;
                let target = Who::TargetPlayer(0);
                d.omen = Some(bolt_core::Omen {
                    name: "Ancestral Craving".into(),
                    cost: ManaCost::parse("{B}").expect("cost"),
                    instant: true,
                    spell: Ability::new(
                        vec![Filter::PLAYER],
                        vec![Effect::Draw { who: target, n: 3 }, Effect::LoseLife { who: target, n: 3 }],
                    ),
                });
                conditional(
                    d,
                    When::EndStep { your_turn_only: false },
                    Condition::W4cWant9CreaturesDiedThisTurn(3),
                    vec![],
                    vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)],
                );
            },
        ),
        "Winter, Tormented Loner" => s(
            &[
                "When Winter enters, you may sacrifice a creature or planeswalker. When you do, each opponent sacrifices a creature of their choice.",
                "Winter gets +1/+0 for each creature and planeswalker card in your graveyard.",
            ],
            |d, _| {
                const ONE: Part = Part {
                    n: 1,
                    more: 0,
                    ways: &[(Verb::Sacrifice, Paid { creature: true, planeswalker: true, ..Paid::ANY })],
                };
                const PRICE: Price = Price { parts: &[ONE], ..Price::FREE };
                let pay = W4cActcostEffect::MayPay { price: &PRICE, then: Then::Reflexive(1), otherwise: &[] };
                on(d, When::Enters, vec![], vec![Effect::LaneW4cActcost(pay)]);
                let each = Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 };
                on(d, When::Never, vec![], vec![each]); // trigger 1: "when you do"
                static_on(d, Scope::This, false, Keywords::NONE);
                let cards = What { creature: true, planeswalker: true, ..What::ANY };
                let x = d.statics.last_mut().expect("just added");
                (x.power, x.scale) = (1, Some(N::Cards(W::You, cards).scale()));
            },
        ),
        "Mathemagics" => s(&["Target player draws 2ˣ cards."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![w9(Want::DrawTwoToX { slot: 0 })]);
        }),
        "Harsh Annotation" => s(
            &["Destroy target creature. Its controller creates a 1/1 white and black Inkling creature token with flying."],
            |d, t| {
                let def = t.grown("inkling_1_1_white_black_flying");
                let token = Effect::CreateToken { who: Who::ControllerOf(0), def, n: 1 };
                spell(d, vec![CREATURE], vec![Effect::Destroy(0), token]);
            },
        ),
        "Krang & Shredder" => s(
            &[
                "Whenever Krang & Shredder enter or attack, each opponent exiles cards from the top of their library until they exile a nonland card.",
                "Disappear — At the beginning of your end step, if a permanent left the battlefield under your control this turn, you may cast a card exiled with Krang & Shredder without paying its mana cost.",
            ],
            |d, _| {
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![w9(Want::OpponentsExileUntilNonland)]);
                }
                let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                    pool: W3cEPool::ExiledWithSource,
                    cards: W3cECards::Any,
                    mv: W3cEMv::Any,
                    one: true,
                    free: true,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: false,
                    then: W3cEThen::Nothing,
                });
                // Disappear asks what revolt asks.
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::W3cFRevolt, vec![], vec![cast]);
            },
        ),
        "Planetarium of Wan Shi Tong" => s(
            &[
                "{1}, {T}: Scry 2.",
                "Whenever you scry or surveil, look at the top card of your library. You may cast that card without paying its mana cost. Do this only once each turn.",
            ],
            |d, _| {
                activated(d, "{1}", true, vec![], vec![Effect::Scry { n: 2 }]);
                on(d, When::YouScryOrSurveil, vec![], vec![w9(Want::MayCastTopOnceEachTurn)]);
            },
        ),
        "Spirit Water Revival" => s(
            &[
                "As an additional cost to cast this spell, you may waterbend {6}.",
                "Draw two cards. If this spell's additional cost was paid, instead shuffle your graveyard into your library, draw seven cards, and you have no maximum hand size for the rest of the game.",
                "Exile Spirit Water Revival.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{6}");
                d.mana_ext.w4c_want9.waterbend = 6;
                spell(d, vec![], vec![draw(2), Effect::ExileSourceSpell]);
                let paid = vec![
                    w9(Want::ShuffleGraveyardIntoLibrary),
                    draw(7),
                    Effect::Emblem(EmblemKind::NoMaxHandSize),
                    Effect::ExileSourceSpell,
                ];
                d.kicked_spell = Some(Ability::new(vec![], paid));
            },
        ),
        "Waterbender Ascension" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, put a quest counter on this enchantment. Then if it has four or more quest counters on it, draw a card.",
                "Waterbend {4}: Target creature can't be blocked this turn.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let put = h(Op::Put { on: At::Source, kind: Kinds::QUEST, n: 1 });
                let count = Count::OnSource(Kinds::QUEST);
                let then = h(Op::If { count, at_least: 4, then: &[DRAW], otherwise: &[] });
                on(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], vec![put, then]);
                let evade = Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE };
                let n = activated(d, "", false, vec![CREATURE], vec![evade]);
                d.activated[n].w4c_actcost.waterbend = 4;
            },
        ),
        "Gwenom, Remorseless" => s(
            &[
                "Whenever Gwenom attacks, until end of turn, you may look at the top card of your library any time and you may play cards from the top of your library. If you cast a spell this way, pay life equal to its mana value rather than pay its mana cost.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![w9(Want::PlayFromTopForLife)]);
            },
        ),
        "Shadow of the Goblin" => s(
            &[
                "Unreliable Visions — At the beginning of your first main phase, discard a card. If you do, draw a card.",
                "Undying Vengeance — Whenever you play a land or cast a spell from anywhere other than your hand, this enchantment deals 1 damage to each opponent.",
            ],
            |d, _| {
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![w9(Want::DiscardThenDraw)]);
                for when in [When::W4cWant9YouPlayLandNotFromHand, When::LpPbYouCastNotFromHand] {
                    on(d, when, vec![], vec![damage(1, Recipient::EachOpponent)]);
                }
            },
        ),
        "Terrific Team-Up" => s(
            &[
                "This spell costs {2} less to cast if you control a permanent with mana value 4 or greater.",
                "One or two target creatures you control each get +1/+0 until end of turn. They each deal damage equal to their power to target creature an opponent controls.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::W4cWant9IfYouControlMvAtLeast { mv: 4, n: 2 });
                let effects = vec![
                    Effect::Pump { slot: 1, power: 1, toughness: 0 },
                    Effect::Pump { slot: 2, power: 1, toughness: 0 },
                    Effect::Bite { from: 1, to: 0 },
                    Effect::Bite { from: 2, to: 0 },
                ];
                let mut a = Ability::new(vec![OPP_CREATURE, YOUR_CREATURE, YOUR_CREATURE], effects);
                a.min_targets = Some(2);
                d.spell = Some(a);
            },
        ),
        "The Water Crystal" => s(
            &[
                "Blue spells you cast cost {1} less to cast.",
                "If an opponent would mill one or more cards, they mill that many cards plus four instead.",
                "{4}{U}{U}, {T}: Each opponent mills cards equal to the number of cards in your hand.",
            ],
            |d, _| {
                d.mana_ext.colored_spell_discount = Some(([false, true, false, false, false], 1));
                d.mana_ext.w4c_want9.opponents_mill_plus = 4;
                let mill = run(N::Hand(W::You), Do::Mill(W::Opponents));
                activated(d, "{4}{U}{U}", true, vec![], vec![mill]);
            },
        ),
        "Summon: Fenrir" => s(
            &[
                "I — Crescent Fang — Search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "II — Heavenward Howl — When you next cast a creature spell this turn, that creature enters with an additional +1/+1 counter on it.",
                "III — Ecliptic Growl — Draw a card if you control the creature with the greatest power or tied for the greatest power.",
            ],
            |d, _| {
                // Trigger 0: chapter II's delayed one.
                on(d, When::Never, vec![], vec![w9(Want::ThatSpellEntersWithCounter)]);
                let land = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                chapter(d, 1, Ability::new(vec![], vec![land]));
                chapter(d, 2, Ability::new(vec![], vec![Effect::NextCreatureSpellThisTurn(0)]));
                chapter(d, 3, Ability::new(vec![], vec![w9(Want::DrawIfGreatestPower)]));
            },
        ),
        "Duress" => s(
            &["Target opponent reveals their hand. You choose a noncreature, nonland card from it. That player discards that card."],
            |d, _| spell(d, vec![OPPONENT], vec![w9(Want::DiscardNoncreatureNonland { slot: 0 })]),
        ),
        _ => None,
    }
}

/// The cards this file scripts (one script per card: see `scripts::SCRIPT_FILES`).
pub const W4_C_WANT9_SCRIPTED: &[&str] = &[
    "South Wind Avatar",
    "Bloodline Recollector // Ancestral Craving",
    "Winter, Tormented Loner",
    "Mathemagics",
    "Harsh Annotation",
    "Krang & Shredder",
    "Planetarium of Wan Shi Tong",
    "Spirit Water Revival",
    "Waterbender Ascension",
    "Gwenom, Remorseless",
    "Shadow of the Goblin",
    "Terrific Team-Up",
    "The Water Crystal",
    "Summon: Fenrir",
    "Duress",
];
