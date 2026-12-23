//! Cards push 4, core lane batch: combat-damage triggers for a group (game/w4c_batch.rs in bolt-core).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_batch.rs.

use bolt_core::{LpClEffect, W4cBatchCounters, W4cBatchEffect, W4cBatchGroup, W4cBatchTo, W4cBatchWhen};

use super::*;

const YOURS: W4cBatchGroup = W4cBatchGroup::YOURS;
const ANYONES: W4cBatchGroup = W4cBatchGroup::ANYONES;

const fn yours(subtypes: &'static [&'static str]) -> W4cBatchGroup {
    W4cBatchGroup { subtypes, ..YOURS }
}

const NINJAS_ROGUES: W4cBatchWhen = W4cBatchWhen::one_or_more(yours(&["Ninja", "Rogue"]));
const ROGUES: W4cBatchWhen = W4cBatchWhen::one_or_more(yours(&["Rogue"]));
const NONHUMANS: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
    not_subtypes: &["Human"],
    ..YOURS
});
const PLUS_ONE: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
    counters: Some(W4cBatchCounters::PlusOne),
    ..YOURS
});
const DRAGONS: W4cBatchWhen = W4cBatchWhen {
    to: W4cBatchTo::Opponent,
    ..W4cBatchWhen::one_or_more(yours(&["Dragon"]))
};
const MONARCH: W4cBatchWhen = W4cBatchWhen {
    to: W4cBatchTo::You,
    while_monarch: true,
    ..W4cBatchWhen::one_or_more(ANYONES)
};
const PIRATES: W4cBatchWhen = W4cBatchWhen {
    any_damage: true,
    ..W4cBatchWhen::opponents(yours(&["Pirate"]))
};
const ZOMBIES: W4cBatchWhen = W4cBatchWhen::opponents(yours(&["Zombie"]));
const WARRIORS: W4cBatchWhen = W4cBatchWhen::opponents(W4cBatchGroup {
    subtypes: &["Warrior"],
    ..ANYONES
});
const SLIVER: W4cBatchWhen = W4cBatchWhen::each(W4cBatchGroup {
    subtypes: &["Sliver"],
    ..ANYONES
});
const COMMANDER: W4cBatchWhen = W4cBatchWhen::each(W4cBatchGroup {
    your_commander: true,
    ..ANYONES
});
const LEGENDS: W4cBatchGroup = W4cBatchGroup {
    legendary: true,
    ..ANYONES
};

fn batch(e: W4cBatchEffect) -> Effect {
    Effect::LaneW4cBatch(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Malcolm, Keen-Eyed Navigator" => s(
            &[
                "Whenever one or more Pirates you control deal damage to your opponents, you create a Treasure token for each opponent dealt damage.",
                "Partner",
            ],
            // The trigger's amount is how many opponents.
            |d, t| on(d, When::W4cBatch(&PIRATES), vec![], vec![Effect::CreateTokensAmount { def: t.treasure }]),
        ),
        "Prosperous Thief" => s(
            &[
                "Ninjutsu {1}{U}",
                "Whenever one or more Ninja or Rogue creatures you control deal combat damage to a player, create a Treasure token.",
            ],
            |d, t| {
                let n = activated(d, "{1}{U}", false, vec![], vec![Effect::LaneLpCl(LpClEffect::Ninjutsu)]);
                d.activated[n].lpcl_ninjutsu = true;
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::W4cBatch(&NINJAS_ROGUES), vec![], vec![treasure]);
            },
        ),
        "Tamiyo, Upriser Crowned" => s(
            &[
                "When Tamiyo enters, you become the monarch.",
                "Whenever one or more creatures deal combat damage to you while you're the monarch, tap those creatures and put a stun counter on each of them.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                on(d, When::W4cBatch(&MONARCH), vec![], vec![batch(W4cBatchEffect::TapAndStunThose)]);
            },
        ),
        "Hordewing Skaab" => s(
            &[
                "Other Zombies you control have flying.",
                "Whenever one or more Zombies you control deal combat damage to one or more of your opponents, you may draw cards equal to the number of opponents dealt damage this way. If you do, discard that many cards.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourSubtype("Zombie"), false, Keywords::FLYING);
                let loot = vec![Effect::DrawAmount, batch(W4cBatchEffect::DiscardAmount)];
                may(d, When::W4cBatch(&ZOMBIES), vec![], loot);
            },
        ),
        "Keeper of Fables" => s(
            &["Whenever one or more non-Human creatures you control deal combat damage to a player, draw a card."],
            |d, _| on(d, When::W4cBatch(&NONHUMANS), vec![], vec![draw(1)]),
        ),
        "Parapet Thrasher" => s(
            &[
                "Whenever one or more Dragons you control deal combat damage to an opponent, choose one that hasn't been chosen this turn \u{2014}",
                "\u{2022} Destroy target artifact that opponent controls.",
                "\u{2022} This creature deals 4 damage to each other opponent.",
                "\u{2022} Exile the top card of your library. You may play it this turn.",
            ],
            |d, _| {
                let theirs = Filter { lppa_about_controls: true, ..ARTIFACT };
                let modes = vec![
                    Ability::new(vec![theirs], vec![Effect::Destroy(0)]),
                    Ability::new(vec![], vec![batch(W4cBatchEffect::DamageEachOtherOpponent(4))]),
                    Ability::new(vec![], vec![Effect::ExileTopToPlayThisTurn(1)]),
                ];
                on_modal(d, When::W4cBatch(&DRAGONS), None, modes);
                d.modes_once_each_turn = true;
            },
        ),
        "Brood Sliver" => s(
            &["Whenever a Sliver deals combat damage to a player, its controller may create a 1/1 colorless Sliver creature token."],
            |d, t| {
                let create = batch(W4cBatchEffect::ItsControllerCreates(t.grown("sliver_1_1_colorless")));
                on(d, When::W4cBatch(&SLIVER), vec![], vec![batch(W4cBatchEffect::ItsControllerMay), create]);
            },
        ),
        "Synapse Sliver" => s(
            &["Whenever a Sliver deals combat damage to a player, its controller may draw a card."],
            |d, _| {
                let draws = batch(W4cBatchEffect::ItsControllerDraws(1));
                on(d, When::W4cBatch(&SLIVER), vec![], vec![batch(W4cBatchEffect::ItsControllerMay), draws]);
            },
        ),
        "Jocasta, Automaton Avenger" => s(
            &[
                "Whenever your commander deals combat damage to a player, put a +1/+1 counter on Jocasta.",
                "Whenever you attack with your commander, if this card is in your graveyard, you may return it to the battlefield tapped and attacking.",
            ],
            |d, _| {
                on(d, When::W4cBatch(&COMMANDER), vec![], vec![Effect::CountersSelf { n: 1 }]);
                let back = vec![batch(W4cBatchEffect::MayReturnSelfAttacking)];
                on(d, When::W4cBatchYouAttackWithCommanderFromGraveyard, vec![], back);
            },
        ),
        "Mindblade Render" => s(
            &["Whenever your opponents are dealt combat damage, if any of that damage was dealt by a Warrior, you draw a card and you lose 1 life."],
            |d, _| {
                on(d, When::W4cBatch(&WARRIORS), vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
            },
        ),
        "Haliya, Ascendant Cadet" => s(
            &[
                "Whenever Haliya enters or attacks, put a +1/+1 counter on target creature you control.",
                "Whenever one or more creatures you control with +1/+1 counters on them deal combat damage to a player, draw a card.",
            ],
            |d, _| {
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                }
                on(d, When::W4cBatch(&PLUS_ONE), vec![], vec![draw(1)]);
            },
        ),
        "Anowon, the Ruin Thief" => s(
            &[
                "Other Rogues you control get +1/+1.",
                "Whenever one or more Rogues you control deal combat damage to a player, that player mills a card for each 1 damage dealt to them. If the player mills at least one creature card this way, you draw a card.",
            ],
            |d, _| {
                lord(d, "Rogue");
                let mill = batch(W4cBatchEffect::ThatPlayerMillsAmountDrawIfCreature);
                on(d, When::W4cBatch(&ROGUES), vec![], vec![mill]);
            },
        ),
        "Blitzball" => s(
            &[
                "{T}: Add one mana of any color.",
                "GOOOOAAAALLL! \u{2014} {T}, Sacrifice this artifact: Draw two cards. Activate only if an opponent was dealt combat damage by a legendary creature this turn.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = activated(d, "", true, vec![], vec![draw(2)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].w4c_batch_opponent_hit_by = Some(&LEGENDS);
            },
        ),
        _ => None,
    }
}

pub const W4_C_BATCH_SCRIPTED: &[&str] = &[
    "Malcolm, Keen-Eyed Navigator",
    "Prosperous Thief",
    "Tamiyo, Upriser Crowned",
    "Hordewing Skaab",
    "Keeper of Fables",
    "Parapet Thrasher",
    "Brood Sliver",
    "Synapse Sliver",
    "Jocasta, Automaton Avenger",
    "Mindblade Render",
    "Haliya, Ascendant Cadet",
    "Anowon, the Ruin Thief",
    "Blitzball",
];
