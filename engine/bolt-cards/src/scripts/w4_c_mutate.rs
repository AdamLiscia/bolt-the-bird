//! Push 4 core, lane mutate: the cards with mutate (engine: game/w4c_mutate.rs). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_mutate.rs.

use super::*;
use bolt_core::{W4cMutateEffect, W4cMutateFilter, W4cMutateWhen};

/// "Whenever this creature mutates".
const MUTATES: When = When::W4cMutate(W4cMutateWhen::Mutates);

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

fn e(effect: W4cMutateEffect) -> Effect {
    Effect::LaneW4cMutate(effect)
}

/// Mutate `cost` (CR 702.140a): an alternative cost, with a non-Human creature the spell's owner owns
/// as its target.
fn mutate(d: &mut CardDef, cost: &str) {
    let host = Filter {
        w4c_mutate: W4cMutateFilter::Host,
        ..CREATURE
    };
    d.alt_cost = Some((ManaCost::parse(cost).expect("mutate cost"), 0));
    d.overload_spell = Some(Ability::new(vec![host], vec![]));
    d.mana_ext.w4c_mutate.mutate = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Otrimi, the Ever-Playful" => s(
            &[
                "Mutate {1}{B}{G}{U}",
                "Whenever this creature deals combat damage to a player, return target creature card with mutate from your graveyard to your hand.",
            ],
            |d, _| {
                mutate(d, "{1}{B}{G}{U}");
                let card = Filter { w4c_mutate: W4cMutateFilter::HasMutate, ..graveyard_cards(true, Controller::You) };
                on(d, When::DealsCombatDamageToPlayer, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Mindleecher" => s(
            &[
                "Mutate {4}{B}",
                "Whenever this creature mutates, exile the top card of each opponent's library face down. You may look at and play those cards for as long as they remain exiled.",
            ],
            |d, _| {
                mutate(d, "{4}{B}");
                on(d, MUTATES, vec![], vec![e(W4cMutateEffect::ExileOpponentsTopToPlay)]);
            },
        ),
        "Sawtusk Demolisher" => s(
            &[
                "Mutate {3}{G}",
                "Whenever this creature mutates, destroy target noncreature permanent. Its controller creates a 3/3 green Beast creature token.",
            ],
            |d, t| {
                mutate(d, "{3}{G}");
                let token = t.grown("beast_3_3_green");
                let target = Filter { noncreature: true, ..PERMANENT };
                on(d, MUTATES, vec![target], vec![e(W4cMutateEffect::DestroyItsControllerCreates { slot: 0, token })]);
            },
        ),
        "Cavern Whisperer" => s(
            &["Mutate {3}{B}", "Whenever this creature mutates, each opponent discards a card."],
            |d, _| {
                mutate(d, "{3}{B}");
                on(d, MUTATES, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
            },
        ),
        "Gemrazer" => s(
            &[
                "Mutate {1}{G}{G}",
                "Whenever this creature mutates, destroy target artifact or enchantment an opponent controls.",
            ],
            |d, _| {
                mutate(d, "{1}{G}{G}");
                let target = Filter { controller: Controller::Opponent, ..ARTIFACT_OR_ENCHANTMENT };
                on(d, MUTATES, vec![target], vec![Effect::Destroy(0)]);
            },
        ),
        "Brokkos, Apex of Forever" => s(
            &["Mutate {2}{U/B}{G}{G}", "You may cast this card from your graveyard using its mutate ability."],
            |d, _| {
                mutate(d, "{2}{U/B}{G}{G}");
                d.mana_ext.w4c_mutate.from_graveyard = true;
            },
        ),
        "Auspicious Starrix" => s(
            &[
                "Mutate {5}{G}",
                "Whenever this creature mutates, exile cards from the top of your library until you exile X permanent cards, where X is the number of times this creature has mutated. Put those permanent cards onto the battlefield.",
            ],
            |d, _| {
                mutate(d, "{5}{G}");
                on(d, MUTATES, vec![], vec![e(W4cMutateEffect::ExileUntilXPermanents)]);
            },
        ),
        "Illuna, Apex of Wishes" => s(
            &[
                "Mutate {3}{R/G}{U}{U}",
                "Whenever this creature mutates, exile cards from the top of your library until you exile a nonland permanent card. Put that card onto the battlefield or into your hand.",
            ],
            |d, _| {
                mutate(d, "{3}{R/G}{U}{U}");
                on(d, MUTATES, vec![], vec![e(W4cMutateEffect::ExileUntilNonlandPermanent)]);
            },
        ),
        "Glowstone Recluse" => s(
            &["Mutate {3}{G}", "Whenever this creature mutates, put two +1/+1 counters on it."],
            |d, _| {
                mutate(d, "{3}{G}");
                on(d, MUTATES, vec![], vec![Effect::CountersSelf { n: 2 }]);
            },
        ),
        "Dreamtail Heron" => s(
            &["Mutate {3}{U}", "Whenever this creature mutates, draw a card."],
            |d, _| {
                mutate(d, "{3}{U}");
                on(d, MUTATES, vec![], vec![draw(1)]);
            },
        ),
        "Archipelagore" => s(
            &[
                "Mutate {5}{U}",
                "Whenever this creature mutates, tap up to X target creatures, where X is the number of times this creature has mutated. Those creatures don't untap during their controller's next untap step.",
            ],
            |d, _| {
                mutate(d, "{5}{U}");
                // X is the trigger's (`StackItem::x`), checked as each target is chosen.
                let target = Filter { up_to_x: true, ..CREATURE };
                let ability = up_to(vec![target; 12], (0..12).map(Effect::TapFreeze).collect());
                d.triggers.push(Trigger { when: MUTATES, ability });
            },
        ),
        "Trumpeting Gnarr" => s(
            &["Mutate {3}{G/U}{G/U}", "Whenever this creature mutates, create a 3/3 green Beast creature token."],
            |d, t| {
                mutate(d, "{3}{G/U}{G/U}");
                let beast = Effect::CreateToken { who: Who::You, def: t.grown("beast_3_3_green"), n: 1 };
                on(d, MUTATES, vec![], vec![beast]);
            },
        ),
        "Nethroi, Apex of Death" => s(
            &[
                "Mutate {4}{G/W}{B}{B}",
                "Whenever this creature mutates, return any number of target creature cards with total power 10 or less from your graveyard to the battlefield.",
            ],
            |d, _| {
                mutate(d, "{4}{G/W}{B}{B}");
                let card = Filter { w4c_mutate: W4cMutateFilter::TotalPower(10), ..graveyard_cards(true, Controller::You) };
                let ability = up_to(vec![card; 20], vec![e(W4cMutateEffect::ReturnTargets)]);
                d.triggers.push(Trigger { when: MUTATES, ability });
            },
        ),
        "Chittering Harvester" => s(
            &["Mutate {4}{B}", "Whenever this creature mutates, each opponent sacrifices a creature of their choice."],
            |d, _| {
                mutate(d, "{4}{B}");
                on(d, MUTATES, vec![], vec![Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 }]);
            },
        ),
        "Insatiable Hemophage" => s(
            &[
                "Mutate {2}{B}",
                "Whenever this creature mutates, each opponent loses X life and you gain X life, where X is the number of times this creature has mutated.",
            ],
            |d, _| {
                mutate(d, "{2}{B}");
                on(d, MUTATES, vec![], vec![e(W4cMutateEffect::DrainX)]);
            },
        ),
        "Boneyard Lurker" => s(
            &[
                "Mutate {2}{B/G}{B/G}",
                "Whenever this creature mutates, return target permanent card from your graveyard to your hand.",
            ],
            |d, _| {
                mutate(d, "{2}{B/G}{B/G}");
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, MUTATES, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Migratory Greathorn" => s(
            &[
                "Mutate {2}{G}",
                "Whenever this creature mutates, search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                mutate(d, "{2}{G}");
                on(d, MUTATES, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
            },
        ),
        "Souvenir Snatcher" => s(
            &["Mutate {5}{U}", "Whenever this creature mutates, gain control of target noncreature artifact."],
            |d, _| {
                mutate(d, "{5}{U}");
                let target = Filter { noncreature: true, ..ARTIFACT };
                // For as long as it stays, with no change to its types (Blatant Thievery's effect).
                on(d, MUTATES, vec![target], vec![Effect::GainControlBecomesSubtypes(0, &[])]);
            },
        ),
        "Pouncing Shoreshark" => s(
            &[
                "Mutate {3}{U}",
                "Whenever this creature mutates, you may return target creature an opponent controls to its owner's hand.",
            ],
            |d, _| {
                mutate(d, "{3}{U}");
                may(d, MUTATES, vec![OPP_CREATURE], vec![Effect::Bounce(0)]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_MUTATE_SCRIPTED: &[&str] = &[
    "Archipelagore",
    "Auspicious Starrix",
    "Boneyard Lurker",
    "Brokkos, Apex of Forever",
    "Cavern Whisperer",
    "Chittering Harvester",
    "Dreamtail Heron",
    "Gemrazer",
    "Glowstone Recluse",
    "Illuna, Apex of Wishes",
    "Insatiable Hemophage",
    "Migratory Greathorn",
    "Mindleecher",
    "Nethroi, Apex of Death",
    "Otrimi, the Ever-Playful",
    "Pouncing Shoreshark",
    "Sawtusk Demolisher",
    "Souvenir Snatcher",
    "Trumpeting Gnarr",
];
