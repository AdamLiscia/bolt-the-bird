//! Push 4 core, lane trek (src/game/w4c_trek.rs): goad for as long as a player controls something,
//! -1/-1 counters that can't be put, and that a game without the lane's cards leaves the hooks off.
//! The cards are tested in bolt-cards' tests/w4_c_trek.rs.

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Color, CommanderOptions, Effect, Filter, Game, Keywords, LpPaEffect, ObjId,
    Pending, Step, Target, Trigger, W4cTrekEffect, When, Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1; // 2/2
const ZAP: usize = 2; // {R} instant, destroy target creature
const WITHER: usize = 3; // {R} instant, a -1/-1 counter on target creature
const CHIEF: usize = 4; // everyone's commander, which nobody can cast
const CAPTAIN: usize = 5; // 4/4, "this and target creature are goaded for as long as you control this"
const ANGEL: usize = 6; // 4/4, your creatures can't have -1/-1 counters put on them

fn defs() -> Vec<CardDef> {
    let k = Keywords::NONE;
    let spell = |name: &str, e| {
        let ability = Ability::new(vec![Filter::CREATURE], vec![e]);
        CardDef::spell(name, "{R}", true, ability)
    };
    let mut captain = CardDef::creature("Captain", "{R}", 4, 4, k);
    captain.mana_ext.w4c_trek.on = true;
    let goad = Effect::LaneW4cTrek(W4cTrekEffect::GoadSourceAndSlotWhileYouControl { slot: 0 });
    captain.triggers.push(Trigger {
        when: When::Enters,
        ability: Ability::new(vec![Filter::CREATURE], vec![goad]),
    });
    let mut angel = CardDef::creature("Angel", "{R}", 4, 4, k);
    angel.mana_ext.w4c_trek.on = true;
    angel.mana_ext.w4c_trek.yours_no_minus_counters = true;
    vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{R}", 2, 2, k),
        spell("Zap", Effect::Destroy(0)),
        spell(
            "Wither",
            Effect::LaneLpPa(LpPaEffect::MinusCounters { slot: 0, n: 1 }),
        ),
        CardDef::creature("Chief", "{W}{W}", 2, 2, k),
        captain,
        angel,
    ]
}

fn game(n: usize) -> Game {
    let library = vec![MOUNTAIN; 60];
    let decks: Vec<&[usize]> = (0..n).map(|_| library.as_slice()).collect();
    let chiefs: Vec<&[usize]> = (0..n).map(|_| &[CHIEF][..]).collect();
    let options = CommanderOptions {
        starting_life: 40,
        ..CommanderOptions::default()
    };
    let mut g = Game::new_commander_seats(Arc::new(defs()), &decks, &chiefs, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = n > 2;
    for p in 0..n {
        for _ in 0..5 {
            put(&mut g, p, MOUNTAIN);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn act(g: &mut Game, a: Action) {
    if let Err(e) = g.apply(a) {
        panic!("{e}; legal: {:?}", g.legal_actions());
    }
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Seat 0 casts `def` with every target `t`; it all resolves.
fn cast(g: &mut Game, def: usize, t: ObjId) -> ObjId {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    while !g.items.is_empty() || matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = match g.pending {
            Pending::ChooseTarget(_) => Action::Target(Target::Object(t)),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    c
}

#[test]
fn goad_lasts_as_long_as_its_player_controls_the_source() {
    let mut g = game(4);
    let bear = put(&mut g, 2, BEAR);
    let captain = cast(&mut g, CAPTAIN, bear);
    assert!(g.w4ctrek.on);
    assert!(g.is_goaded(bear) && g.is_goaded(captain));
    // Under another player's control it's over (CR 611.2b).
    g.objects[captain.0 as usize].controller = 1;
    assert!(!g.is_goaded(bear) && !g.is_goaded(captain));
    g.objects[captain.0 as usize].controller = 0;
    cast(&mut g, ZAP, captain);
    assert_eq!(g.obj(captain).zone, Zone::Graveyard);
    assert!(!g.is_goaded(bear));
}

#[test]
fn minus_counters_cant_be_put_on_the_angels_side() {
    let mut g = game(2);
    let (mine, theirs) = (put(&mut g, 0, BEAR), put(&mut g, 1, BEAR));
    assert!(!g.w4ctrek.on);
    cast(&mut g, WITHER, mine);
    assert_eq!(g.obj(mine).counters, -1, "as before without the Angel");
    let second = put(&mut g, 0, BEAR);
    put(&mut g, 0, ANGEL);
    cast(&mut g, WITHER, second);
    cast(&mut g, WITHER, theirs);
    assert_eq!((g.obj(second).counters, g.obj(theirs).counters), (0, -1));
}
