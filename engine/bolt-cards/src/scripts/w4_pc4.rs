//! Cards push 4, lane PC4: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc4.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect, W3cIf, W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cATo, W3cAWho};
use bolt_core::{LpBEffect, W3cFEffect, W3cHCount, W3cHEffect, W3cHSet};

/// "target nonland permanent": anyone's.
const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

/// "attacking creatures": anyone's.
const ATTACKING: Filter = Filter {
    attacking: true,
    ..CREATURE
};

/// "If the card in target slot `slot` is a creature card, `then`. Otherwise, `otherwise`."
fn if_creature_card(slot: u8, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(W3cBCond::SlotIsCreature(slot))),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Realm Seekers" => s(
            &[
                "This creature enters with X +1/+1 counters on it, where X is the total number of cards in all players' hands.",
                "{2}{G}, Remove a +1/+1 counter from this creature: Search your library for a land card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                d.subsystems.w3c_a.enters_counters = Some(W3cACount::Hand(W3cAWho::Everyone));
                let n = activated(d, "{2}{G}", false, vec![], vec![search(SearchFor::Land, SearchTo::Hand)]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        // The granted trigger as Sunbond's: it's the creature's controller's, about that creature.
        "Field-Tested Frying Pan" => s(
            &[
                "When this Equipment enters, create a Food token, then create a 1/1 white Halfling creature token and attach this Equipment to it.",
                "Equipped creature has \"Whenever you gain life, this creature gets +X/+X until end of turn, where X is the amount of life you gained.\"",
                "Equip {2}",
            ],
            |d, t| {
                let make = |def| Effect::CreateToken { who: Who::You, def, n: 1 };
                on(d, When::Enters, vec![], vec![make(t.food), make(t.halfling), Effect::AttachToCreated]);
                let pump = W3cADo::Pump { on: W3cAOn::Extra, power: 1, toughness: 1 };
                on(d, When::EnchantedControllerGainsLife, vec![], vec![W3cAEffect::Run(W3cACount::Amount, pump).effect()]);
                equip(d, "{2}");
            },
        ),
        // `With` does nothing at zero: with no attacking creature left, a spell with mana value 0.
        "Epistolary Librarian" => s(
            &["Veil of Time — Whenever this creature attacks, you may cast a spell with mana value X or less from your hand without paying its mana cost, where X is the number of attacking creatures."],
            |d, _| {
                let count = W3cHCount::Size(W3cHSet::Filter(&ATTACKING));
                let cast = Effect::LaneW3cH(W3cHEffect::With { count, e: &Effect::MayCastFromHandFreeMvAtMostX });
                let zero = Effect::MayCastFromHandFree { max_mv: 0 };
                let either = W3cHEffect::If { count, at_least: 1, then: vec![cast].leak(), otherwise: vec![zero].leak() };
                on(d, When::Attacks, vec![], vec![Effect::LaneW3cH(either)]);
            },
        ),
        // Lane C's trigger doesn't see its own source die, so that is a second trigger (one or the other
        // happens, never both).
        "Locthwain Lancer" => s(
            &["Whenever a nontoken Knight you control dies, each opponent loses 1 life and you draw a card."],
            |d, _| {
                let effects = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, draw(1)];
                let knight = W3cWhich { subtype: Some("Knight"), ..W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE };
                on(d, When::W3cC(W3cWhen::Dies(knight)), vec![], effects.clone());
                on(d, When::Dies, vec![], effects);
                d.triggers.last_mut().expect("just added").ability.condition = Some(Condition::W3cC(W3cIf::NotAToken));
            },
        ),
        "Temporal Cleansing" => s(
            &["Convoke", "The owner of target nonland permanent puts it into their library second from the top or on the bottom."],
            |d, _| {
                d.mana_ext.convoke = true;
                spell(d, vec![NONLAND_PERMANENT], vec![Effect::LaneW3cF(W3cFEffect::OwnerPutsSecondOrBottom { slot: 0 })]);
            },
        ),
        "Gargoyle Flock" => s(
            &["Skyswarm — At the beginning of your end step, if a creature entered the battlefield under your control this turn, create a 1/1 blue Tyranid Gargoyle creature token with flying."],
            |d, t| {
                let def = t.grown("tyranid_gargoyle_1_1_blue_flying");
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
                let entered = Condition::W3cHAtLeast(W3cHCount::CreaturesEnteredUnderYouThisTurn, 1);
                d.triggers.last_mut().expect("just added").ability.condition = Some(entered);
            },
        ),
        // Exiled first, then counted: a card is still a creature card in exile. One life gain, not two.
        "The Binding of the Titans" => s(
            &[
                "I — Each player mills three cards.",
                "II — Exile up to two target cards from graveyards. For each creature card exiled this way, you gain 1 life.",
                "III — Return target creature or land card from your graveyard to your hand.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![], vec![Effect::Mill { who: Who::EachPlayer, n: 3 }]));
                let card = graveyard_cards(false, Controller::Any);
                let both = if_creature_card(1, vec![gain(2)], vec![gain(1)]);
                let second = if_creature_card(1, vec![gain(1)], vec![]);
                let count = if_creature_card(0, vec![both], vec![second]);
                chapter(d, 2, up_to(vec![card; 2], vec![Effect::Exile(0), Effect::Exile(1), count]));
                let mine = Filter { creature_or_land: true, ..graveyard_cards(false, Controller::You) };
                chapter(d, 3, Ability::new(vec![mine], vec![Effect::Bounce(0)]));
            },
        ),
        "Enter the God-Eternals" => s(
            &["Enter the God-Eternals deals 4 damage to target creature and you gain life equal to the damage dealt this way. Target player mills four cards. Amass Zombies 4."],
            |d, t| {
                let hit = W3cAEffect::Run(W3cACount::Fixed(4), W3cADo::Damage(W3cATo::Slot(0))).effect();
                let life = W3cAEffect::Run(W3cACount::DamageDealtThisWay, W3cADo::GainLife(W3cAWho::You)).effect();
                let mill = Effect::Mill { who: Who::TargetPlayer(1), n: 4 };
                let amass = Effect::Amass { subtype: "Zombie", n: 4, def: t.grown("zombie_army") };
                spell(d, vec![CREATURE, Filter::PLAYER], vec![hit, life, mill, amass]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC4_SCRIPTED: &[&str] = &[
    "Realm Seekers",
    "Field-Tested Frying Pan",
    "Epistolary Librarian",
    "Locthwain Lancer",
    "Temporal Cleansing",
    "Gargoyle Flock",
    "The Binding of the Titans",
    "Enter the God-Eternals",
];
