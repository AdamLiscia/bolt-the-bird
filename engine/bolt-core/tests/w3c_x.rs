//! Push 3 core, lane X (src/game/w3c_x.rs): "You may sacrifice another creature or artifact. If you
//! do, ...".

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Color, Decision, Effect, Filter, Game, Keywords, ObjId, Pending, Recipient,
    Step, Target, Trigger, W3cXEffect, When, Who, Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1;
const TRINKET: usize = 2; // a noncreature artifact
const CHARM: usize = 3; // an enchantment
const ROPE: usize = 4; // an artifact that can't be sacrificed
const SHOCK: usize = 5;
const NEW: usize = 6; // 1/1 artifact creature, enters: this lane's effect, draw two
const OLD_BOTH: usize = 7; // the same with Effect::MaySacrificeArtifactOrCreature
const OLD_CREATURE: usize = 8; // the same with Effect::MaySacrificeAnother

fn permanent(name: &str) -> CardDef {
    let mut d = CardDef::creature(name, "{R}", 0, 0, Keywords::NONE);
    d.types.creature = false;
    d
}

fn enters(name: &str, e: Effect) -> CardDef {
    let mut d = CardDef::creature(name, "{R}", 1, 1, Keywords::NONE);
    d.types.artifact = true;
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: Ability::new(vec![], vec![e, Effect::Draw { who: Who::You, n: 2 }]),
    });
    d
}

fn defs() -> Arc<Vec<CardDef>> {
    let mut trinket = permanent("Trinket");
    trinket.types.artifact = true;
    let mut charm = permanent("Charm");
    charm.types.enchantment = true;
    let mut rope = trinket.clone();
    rope.lp_pd.cant_be_sacrificed = true;
    let shock = Effect::Damage {
        amount: 2,
        kicked: None,
        to: Recipient::Target(0),
    };
    Arc::new(vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{R}", 2, 2, Keywords::NONE),
        trinket,
        charm,
        rope,
        CardDef::spell("Shock", "{R}", true, Ability::new(vec![Filter::ANY], vec![shock])),
        enters(
            "New",
            Effect::LaneW3cX(W3cXEffect::MaySacrificeAnotherArtifactOrCreature),
        ),
        enters("Old both", Effect::MaySacrificeArtifactOrCreature),
        enters("Old creature", Effect::MaySacrificeAnother),
    ])
}

/// Player 0's main phase, four Mountains each.
fn game() -> Game {
    let mut g = Game::empty(defs(), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..10 {
            g.add_card(p, MOUNTAIN, Zone::Library);
        }
        for _ in 0..4 {
            g.add_card(p, MOUNTAIN, Zone::Battlefield);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    g.add_card(p, def, Zone::Battlefield)
}

/// Passes until a decision (its answers), or until the stack is empty (`None`).
fn ask(g: &mut Game) -> Option<Vec<Action>> {
    loop {
        if let Pending::Decide(p) = g.pending {
            assert_eq!(p, 0, "the controller decides");
            return Some(g.legal_actions());
        }
        if g.items.is_empty() {
            return None;
        }
        act(g, Action::PassPriority);
    }
}

fn cast(g: &mut Game, def: usize) -> ObjId {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    c
}

fn same(mut a: Vec<Action>, want: &[ObjId]) -> bool {
    let mut w: Vec<Action> = want.iter().map(|&x| Action::Pick(x)).collect();
    w.push(Action::No);
    let key = |a: &Action| format!("{a:?}");
    a.sort_by_key(key);
    w.sort_by_key(key);
    a == w
}

#[test]
fn offers_your_other_artifacts_and_creatures_and_every_answer_works() {
    let mut g = game();
    let (bear, trinket) = (put(&mut g, 0, BEAR), put(&mut g, 0, TRINKET));
    let both = put(&mut g, 0, OLD_BOTH); // an artifact creature, offered once
    for def in [CHARM, ROPE] {
        put(&mut g, 0, def);
    }
    for def in [BEAR, TRINKET] {
        put(&mut g, 1, def);
    }
    let source = cast(&mut g, NEW);
    let answers = ask(&mut g).expect("a question");
    assert_eq!(g.decision, Some(Decision::W3cXMaySacrificeAnother { source }));
    assert!(same(answers.clone(), &[bear, trinket, both]), "{answers:?}");
    let cards = g.players[0].hand.len();
    for a in answers {
        let mut g = g.clone();
        act(&mut g, a);
        assert_eq!(ask(&mut g), None);
        let gone: Vec<ObjId> = [bear, trinket, both, source]
            .into_iter()
            .filter(|&x| g.obj(x).zone == Zone::Graveyard)
            .collect();
        match a {
            Action::Pick(x) => {
                assert_eq!(gone, [x]);
                assert_eq!(g.players[0].hand.len(), cards + 2);
            }
            _ => {
                assert!(gone.is_empty());
                assert_eq!(g.players[0].hand.len(), cards, "declined: no cards");
            }
        }
    }
}

#[test]
fn no_question_and_no_cards_with_nothing_else_to_sacrifice() {
    let mut g = game();
    for def in [CHARM, ROPE] {
        put(&mut g, 0, def);
    }
    put(&mut g, 1, BEAR);
    let cards = g.players[0].hand.len();
    let source = cast(&mut g, NEW);
    assert_eq!(ask(&mut g), None, "the source and the Rope aren't options");
    assert_eq!(g.obj(source).zone, Zone::Battlefield);
    assert_eq!(g.players[0].hand.len(), cards);
}

#[test]
fn still_asks_without_the_source_once_it_has_left() {
    let mut g = game();
    let bear = put(&mut g, 0, BEAR);
    let source = cast(&mut g, NEW);
    while g.obj(source).zone != Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    cast(&mut g, SHOCK); // in response to the trigger
    act(&mut g, Action::Target(Target::Object(source)));
    let answers = ask(&mut g).expect("a question");
    assert_eq!(g.obj(source).zone, Zone::Graveyard);
    assert!(same(answers, &[bear]));
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Pick(bear));
    assert_eq!(ask(&mut g), None);
    assert_eq!(g.players[0].hand.len(), cards + 2);
}

#[test]
fn the_two_older_effects_offer_what_they_did() {
    let mut g = game();
    let (bear, trinket) = (put(&mut g, 0, BEAR), put(&mut g, 0, TRINKET));
    let mut h = g.clone();
    let source = cast(&mut g, OLD_BOTH);
    let answers = ask(&mut g).expect("a question");
    assert_eq!(
        g.decision,
        Some(Decision::MaySacrificeArtifactOrCreature { source })
    );
    assert!(same(answers, &[bear, trinket, source]), "the source too");
    let source = cast(&mut h, OLD_CREATURE);
    let answers = ask(&mut h).expect("a question");
    assert_eq!(h.decision, Some(Decision::SacrificeAnother { source }));
    assert!(same(answers, &[bear]), "creatures only");
}
