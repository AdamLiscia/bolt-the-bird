//! Cards push 4, core lane eachpick: "each player" or "each opponent" chooses, or does the same
//! thing (bolt-core/src/game/w4c_eachpick.rs), and five cards that other lanes' pieces make
//! possible. Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_eachpick.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::W4cMassKind::{Color as OfColor, Creature, Flier, NonFlier};
use bolt_core::W4cMassNum::{XPlus, N};
use bolt_core::W4cMassTest::{NoneOf, OneOf};
use bolt_core::{
    W4cBatchCounters, W4cBatchGroup, W4cBatchWhen, W4cEachpickEffect as E, W4cEachpickWhat as What,
    W4cMassAct, W4cMassEffect, W4cMassTest, W4cMassWho, W4cOneoff2Cond, W4cOneoff2Effect,
};

fn ep(e: E) -> Effect {
    Effect::LaneW4cEachpick(e)
}

fn each(what: What) -> Effect {
    ep(E::Each(what))
}

/// Lane mass: this much damage to each permanent that passes `tests`.
fn damage_all(tests: &'static [W4cMassTest], acts: &'static [W4cMassAct]) -> Effect {
    let who = W4cMassWho::Everyone;
    Effect::LaneW4cMass(W4cMassEffect::All { who, tests, acts })
}

/// "Whenever a creature you control with a +1/+1 counter on it deals combat damage to a player".
const COUNTERED: W4cBatchWhen = W4cBatchWhen::each(W4cBatchGroup {
    counters: Some(W4cBatchCounters::PlusOne),
    ..W4cBatchGroup::YOURS
});

pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- cards other lanes' pieces make possible ----
        "Grave Upheaval" => s(
            &[
                "Put target creature card from a graveyard onto the battlefield under your control. It gains haste.",
                "Basic landcycling {2}",
            ],
            |d, _| {
                let back = Effect::LaneW4cOneoff2(W4cOneoff2Effect::ReanimateGaining {
                    slot: 0,
                    keywords: Keywords::HASTE,
                });
                spell(d, vec![graveyard_cards(true, Controller::Any)], vec![back]);
                let land = search(SearchFor::BasicLand, SearchTo::Hand);
                let n = activated(d, "{2}", false, vec![], vec![land]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Constable of the Realm" => s(
            &[
                "Renown 2",
                "Whenever one or more +1/+1 counters are put on this creature, exile up to one other target nonland permanent until this creature leaves the battlefield.",
            ],
            |d, _| {
                let not_yet = Condition::W4cOneoff2If(W4cOneoff2Cond::NotRenowned);
                let renown = Effect::LaneW4cOneoff2(W4cOneoff2Effect::Renown(2));
                conditional(d, When::DealsCombatDamageToPlayer, not_yet, vec![], vec![renown]);
                let other = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    other: true,
                    ..Filter::ANY
                };
                d.triggers.push(Trigger {
                    when: When::PlusCountersPutOnThis,
                    ability: up_to(vec![other], vec![Effect::ExileUntilSourceLeaves(0)]),
                });
            },
        ),
        "Heaven // Earth" => s(
            &[
                "Heaven deals X damage to each creature with flying.",
                "Split: Aftermath",
                "Split: Earth deals X damage to each creature without flying.",
            ],
            |d, _| {
                const X: &[W4cMassAct] = &[W4cMassAct::Damage(XPlus(0))];
                spell(d, vec![], vec![damage_all(&[OneOf(&[Flier])], X)]);
                omen(d, Ability::new(vec![], vec![damage_all(&[OneOf(&[NonFlier])], X)]));
                d.aftermath = true;
            },
        ),
        "Oros, the Avenger" => s(
            &["Whenever Oros deals combat damage to a player, you may pay {2}{W}. If you do, Oros deals 3 damage to each nonwhite creature."],
            |d, _| {
                const NONWHITE: &[W4cMassTest] = &[OneOf(&[Creature]), NoneOf(&[OfColor(0)])];
                let pay = Effect::MayPay(ManaCost::parse("{2}{W}").expect("cost"));
                let burn = damage_all(NONWHITE, &[W4cMassAct::Damage(N(3))]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![pay, burn]);
            },
        ),
        "Oona's Blackguard" => s(
            &[
                "Each other Rogue creature you control enters with an additional +1/+1 counter on it.",
                "Whenever a creature you control with a +1/+1 counter on it deals combat damage to a player, that player discards a card.",
            ],
            |d, _| {
                d.subtype_enters_with_counter = Some("Rogue");
                let discards = Effect::Discard { who: Who::ThatPlayer, n: 1 };
                on(d, When::W4cBatch(&COUNTERED), vec![], vec![discards]);
            },
        ),
        // ---- each player ----
        "Tempt with Vengeance" => s(
            &["Tempting offer — Create X 1/1 red Elemental creature tokens with haste. Each opponent may create X 1/1 red Elemental creature tokens with haste. For each opponent who does, create X 1/1 red Elemental creature tokens with haste."],
            |d, t| {
                let def = t.grown("elemental_1_1_red_haste");
                spell(d, vec![], vec![Effect::CreateTokensX { def }, each(What::TemptWithTokens(def))]);
            },
        ),
        "Augusta, Order Returned" => s(
            &["Whenever Augusta attacks, each player exiles a card from their graveyard. When one or more nonland cards are exiled this way, put that many +1/+1 counters on target attacking creature."],
            |d, _| {
                let trigger = d.triggers.len() + 1;
                on(d, When::Attacks, vec![], vec![each(What::ExileFromGraveyard { trigger })]);
                let attacker = Filter { attacking: true, ..CREATURE };
                on(d, When::Never, vec![attacker], vec![Effect::CountersAmount(0)]);
            },
        ),
        "Struggle // Survive" => s(
            &[
                "Struggle deals damage to target creature equal to the number of lands you control.",
                "Split: Aftermath",
                "Split: Each player shuffles their graveyard into their library.",
            ],
            |d, _| {
                const LANDS: W3cACount = W3cACount::Permanents(W3cAWho::You, W3cAWhat::LAND);
                let burn = W3cAEffect::Run(LANDS, W3cADo::Damage(W3cATo::Slot(0))).effect();
                spell(d, vec![CREATURE], vec![burn]);
                omen(d, Ability::new(vec![], vec![ep(E::ShuffleGraveyards)]));
                d.aftermath = true;
            },
        ),
        "Legate Lanius, Caesar's Ace" => s(
            &[
                "Decimate — When Legate Lanius enters, each opponent sacrifices a tenth of the creatures they control of their choice, rounded up.",
                "Whenever an opponent sacrifices a creature, put a +1/+1 counter on Legate Lanius.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![each(What::SacrificeTenth)]);
                on(d, When::OpponentSacrificesCreature, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Mog, Moogle Warrior" => s(
            &["Dance — At the beginning of your end step, each player may discard a card. Each player who discarded a card this way draws a card. If a creature card was discarded this way, you create a 1/2 white Moogle creature token with lifelink. Then if a noncreature card was discarded this way, put a +1/+1 counter on each Moogle you control."],
            |d, t| {
                let effects = vec![
                    each(What::MayDiscard),
                    ep(E::DiscardersDraw),
                    ep(E::TokenIfCreatureDiscarded(t.grown("moogle_1_2_white_lifelink"))),
                    ep(E::CountersIfNoncreatureDiscarded("Moogle")),
                ];
                on(d, When::EndStep { your_turn_only: true }, vec![], effects);
            },
        ),
        "Selective Obliteration" => s(
            &["Each player chooses a color. Then exile each permanent unless it's colorless or it's only the color its controller chose."],
            |d, _| spell(d, vec![], vec![each(What::ColorsExileOthers)]),
        ),
        "Death by Dragons" => s(
            &["Each player other than target player creates a 5/5 red Dragon creature token with flying."],
            |d, t| {
                let others = ep(E::TokenForEachOther { slot: 0, def: t.red_dragon_5 });
                spell(d, vec![Filter::PLAYER], vec![others]);
            },
        ),
        "Discovery // Dispersal" => s(
            &[
                "Surveil 2, then draw a card.",
                "Split: Each opponent returns a nonland permanent they control with the greatest mana value among permanents they control to its owner's hand, then discards a card.",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::Surveil { n: 2 }, draw(1)]);
                let effects = vec![each(What::ReturnGreatest), each(What::OpponentsDiscard)];
                omen(d, Ability::new(vec![], effects));
            },
        ),
        "Foreboding Steamboat" => s(
            &[
                "When this Vehicle enters, each player chooses two nontoken, non-Vehicle creatures they control. Exile them until this Vehicle leaves the battlefield.",
                "Whenever this Vehicle attacks, put a card exiled with it into its owner's graveyard. If you do, investigate.",
                "Crew 2",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![each(What::ExileTwoUntilSourceLeaves)]);
                on(d, When::Attacks, vec![], vec![each(What::ExiledIntoGraveyard { clue: t.clue })]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Harsh Mercy" => s(
            &["Each player chooses a creature type. Destroy all creatures that aren't of a type chosen this way. They can't be regenerated."],
            |d, _| spell(d, vec![], vec![each(What::TypesDestroyOthers)]),
        ),
        "Sylvan Offering" => s(
            &[
                "Choose an opponent. You and that player each create an X/X green Treefolk creature token.",
                "Choose an opponent. You and that player each create X 1/1 green Elf Warrior creature tokens.",
            ],
            |d, t| {
                let treefolk = t.grown("treefolk_x_green");
                let effects = vec![
                    ep(E::OpponentAndYouCreate { def: treefolk, sized: true }),
                    ep(E::OpponentAndYouCreate { def: t.elf_warrior, sized: false }),
                ];
                spell(d, vec![], effects);
            },
        ),
        "Reign of the Pit" => s(
            &["Each player sacrifices a creature of their choice. Create an X/X black Demon creature token with flying, where X is the total power of the creatures sacrificed this way."],
            |d, t| {
                let demon = ep(E::TokenOfSacrificedPower(t.grown("demon_x_black_flying")));
                spell(d, vec![], vec![each(What::SacrificeCreature), demon]);
            },
        ),
        "Scythe Specter" => s(
            &["Whenever this creature deals combat damage to a player, each opponent discards a card. Each player who discarded a card with the greatest mana value among cards discarded this way loses life equal to that mana value."],
            |d, _| {
                let effects = vec![each(What::OpponentsDiscard), ep(E::GreatestDiscarderLosesLife)];
                on(d, When::DealsCombatDamageToPlayer, vec![], effects);
            },
        ),
        "Protection Racket" => s(
            &["At the beginning of your upkeep, repeat the following process for each opponent in turn order. Reveal the top card of your library. That player may pay life equal to that card's mana value. If they do, exile that card. Otherwise, put it into your hand."],
            |d, _| on(d, When::Upkeep { your_turn_only: true }, vec![], vec![each(What::PayLifeOrTopToHand)]),
        ),
        "Infernal Offering" => s(
            &[
                "Choose an opponent. You and that player each sacrifice a creature. Each player who sacrificed a creature this way draws two cards.",
                "Choose an opponent. Return a creature card from your graveyard to the battlefield, then that player returns a creature card from their graveyard to the battlefield.",
            ],
            |d, _| {
                let effects = vec![
                    ep(E::OpponentAndYouSacrifice),
                    ep(E::SacrificersDraw(2)),
                    ep(E::OpponentAndYouReturn),
                ];
                spell(d, vec![], effects);
            },
        ),
        "Duskmantle Seer" => s(
            &["At the beginning of your upkeep, each player reveals the top card of their library, loses life equal to that card's mana value, then puts it into their hand."],
            |d, _| on(d, When::Upkeep { your_turn_only: true }, vec![], vec![ep(E::RevealTopLoseLifeToHand)]),
        ),
        _ => None,
    }
}

/// Every card this module scripts (one lane per card: `scripts::tests`).
pub const W4_C_EACHPICK_SCRIPTED: &[&str] = &[
    "Grave Upheaval",
    "Constable of the Realm",
    "Heaven // Earth",
    "Oros, the Avenger",
    "Oona's Blackguard",
    "Tempt with Vengeance",
    "Augusta, Order Returned",
    "Struggle // Survive",
    "Legate Lanius, Caesar's Ace",
    "Mog, Moogle Warrior",
    "Selective Obliteration",
    "Death by Dragons",
    "Discovery // Dispersal",
    "Foreboding Steamboat",
    "Harsh Mercy",
    "Sylvan Offering",
    "Reign of the Pit",
    "Scythe Specter",
    "Protection Racket",
    "Infernal Offering",
    "Duskmantle Seer",
];
