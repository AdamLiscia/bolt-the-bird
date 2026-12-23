//! Push 4 core, lane p2: giving other permanents abilities (src/game/w4c_p2.rs; CR 113, 604, 611, 613).

use std::sync::Arc;

use bolt_core::fuzz::{random_deck, random_game};
use bolt_core::rng::Rng;
use bolt_core::{
    Ability, Action, Activated, CardDef, Color, Effect, Filter, Game, Keywords, ManaCost, ObjId, Pending,
    Scope, Static, Step, Target, Trigger, W4cP2Effect, W4cP2Gives, W4cP2To, W4cP2Until, W4cP2Who, When, Who,
    Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1; // 2/2 {1}{R}
const LORD: usize = 2; // 1/1: other creatures you control have "{T}: You gain 1 life."
const MOURNER: usize = 3; // 1/1: other creatures you control have "When this creature dies, you gain 3 life."
const SPRING: usize = 4; // 1/1: creatures you control have "{T}: Add one mana of any color."
const MUTE: usize = 5; // {R} instant: target creature loses all abilities
const BOON: usize = 6; // {R} instant: target creature gains "{T}: You gain 1 life." until end of turn
const VOW: usize = 7; // {R} instant: the same for your creatures, until your next turn
const KILL: usize = 8; // {R} instant: destroy target creature
const CLONE: usize = 9; // {R} 0/0 that may enter as a copy of a creature
const CHAMP: usize = 10; // 3/3 flying with "this creature gets +1/+0" and "{T}: You gain 5 life."
const WAVE: usize = 11; // {R} sorcery: destroy two target creatures
const BLUE: usize = 12; // {U} instant: draw a card
const FILLER: usize = 13; // {R} 1/1
const DOOMED: usize = 14; // {R} 1/1: when this creature dies, you gain 2 life
const DEFS: usize = 15;

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn tap_for_life(n: i32) -> Activated {
    Activated {
        mana: ManaCost::parse("").unwrap(),
        tap: true,
        ability: Ability::new(vec![], vec![gain(n)]),
        ..Activated::default()
    }
}

fn defs() -> Vec<CardDef> {
    let k = Keywords::NONE;
    let instant = |name: &str, targets: Vec<Filter>, e: Effect| {
        CardDef::spell(name, "{R}", true, Ability::new(targets, vec![e]))
    };
    let life = W4cP2Gives::activated(tap_for_life(1));
    let give = |to, gift, until| Effect::LaneW4cP2(W4cP2Effect::Give { to, gift, until });

    let mut lord = CardDef::creature("Lord", "{R}", 1, 1, k);
    lord.mana_ext
        .w4c_p2
        .grant(W4cP2Who::YOUR_OTHER_CREATURES, life.clone());
    let mut mourner = CardDef::creature("Mourner", "{R}", 1, 1, k);
    mourner.mana_ext.w4c_p2.grant(
        W4cP2Who::YOUR_OTHER_CREATURES,
        W4cP2Gives::trigger(When::Dies, vec![], vec![gain(3)]),
    );
    let mut spring = CardDef::creature("Spring", "{R}", 1, 1, k);
    spring
        .mana_ext
        .w4c_p2
        .grant(W4cP2Who::YOUR_CREATURES, W4cP2Gives::any_color());
    let mut boon = instant(
        "Boon",
        vec![Filter::CREATURE],
        give(W4cP2To::Slot(0), "Boon", W4cP2Until::EndOfTurn),
    );
    boon.mana_ext.w4c_p2.gifts.push(("Boon", life.clone()));
    let mut vow = instant(
        "Vow",
        vec![],
        give(
            W4cP2To::Each(W4cP2Who::YOUR_CREATURES),
            "Vow",
            W4cP2Until::YourNextTurn,
        ),
    );
    vow.mana_ext.w4c_p2.gifts.push(("Vow", life));
    let mut clone = CardDef::creature("Clone", "{R}", 0, 0, k);
    clone.enter_as_copy = true;
    let mut champ = CardDef::creature("Champ", "{2}{R}", 3, 3, Keywords::FLYING);
    champ.activated.push(tap_for_life(5));
    champ.statics.push(Static {
        scope: Scope::This,
        your_turn_only: false,
        condition: None,
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        power: 1,
        toughness: 0,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    }); // "This creature gets +1/+0."
    let mut doomed = CardDef::creature("Doomed", "{R}", 1, 1, k);
    doomed.triggers.push(Trigger {
        when: When::Dies,
        ability: Ability::new(vec![], vec![gain(2)]),
    });
    let both = Ability::new(
        vec![Filter::CREATURE; 2],
        vec![Effect::Destroy(0), Effect::Destroy(1)],
    );
    let v = vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{1}{R}", 2, 2, k),
        lord,
        mourner,
        spring,
        instant("Mute", vec![Filter::CREATURE], Effect::LoseAllAbilities(0)),
        boon,
        vow,
        instant("Kill", vec![Filter::CREATURE], Effect::Destroy(0)),
        clone,
        champ,
        CardDef::spell("Wave", "{R}", false, both),
        CardDef::spell(
            "Blue",
            "{U}",
            true,
            Ability::new(vec![], vec![Effect::Draw { who: Who::You, n: 1 }]),
        ),
        CardDef::creature("Filler", "{R}", 1, 1, k),
        doomed,
    ];
    assert_eq!(v.len(), DEFS);
    v
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

/// Player 0's main phase, turn 3, with ten Mountains each.
fn game_of(defs: Arc<Vec<CardDef>>) -> Game {
    let mut g = Game::empty(defs, 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..40 {
            g.add_card(p, MOUNTAIN, Zone::Library);
        }
        for _ in 0..10 {
            put(&mut g, p, MOUNTAIN);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game() -> Game {
    game_of(Arc::new(defs()))
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Player 0 casts `def` at `targets`; it stays on the stack.
fn cast(g: &mut Game, def: usize, targets: &[ObjId]) {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(Target::Object(t)));
    }
}

fn resolve(g: &mut Game) {
    while !g.items.is_empty() || !g.triggered.is_empty() {
        act(g, Action::PassPriority);
    }
}

fn spell(g: &mut Game, def: usize, targets: &[ObjId]) {
    cast(g, def, targets);
    resolve(g);
}

/// The numbers of the activated abilities `c` can use now.
fn usable(g: &Game, c: ObjId) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Activate(x, n) if x == c => Some(n),
            _ => None,
        })
        .collect()
}

/// Player `q`'s main phase, `turns` turns from now, every step between played through.
fn main_after(g: &mut Game, turns: u32) {
    let turn = g.turn + turns;
    let there =
        |g: &Game| g.turn == turn && g.step == Step::Main1 && g.pending == Pending::Priority(g.active);
    while !there(g) {
        assert!(g.turn <= turn);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
}

// ---- Statics ----

#[test]
fn a_static_gives_its_ability_while_it_applies() {
    let mut g = game();
    let bear = put(&mut g, 0, BEAR);
    let theirs = put(&mut g, 1, BEAR);
    assert!(usable(&g, bear).is_empty());
    let lord = put(&mut g, 0, LORD);
    assert_eq!(usable(&g, bear), [0]);
    assert!(usable(&g, lord).is_empty(), "\"other\"");
    assert!(g.def_of(theirs).activated.is_empty(), "\"you control\"");
    act(&mut g, Action::Activate(bear, 0));
    assert!(g.obj(bear).tapped, "the creature itself taps");
    resolve(&mut g);
    assert_eq!(g.players[0].life, 21);
    // It ends as its source leaves.
    let other = put(&mut g, 0, BEAR);
    assert_eq!(usable(&g, other), [0]);
    spell(&mut g, KILL, &[lord]);
    assert!(usable(&g, other).is_empty());
}

#[test]
fn a_creature_that_leaves_loses_what_it_was_given() {
    let mut g = game();
    put(&mut g, 0, LORD);
    let bear = put(&mut g, 0, BEAR);
    let kept = Arc::new(defs());
    assert_eq!(g.def_of(bear).activated.len(), 1);
    spell(&mut g, KILL, &[bear]);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.def_of(bear).activated, kept[BEAR].activated);
    assert_eq!(g.def_of(bear).triggers, kept[BEAR].triggers);
}

#[test]
fn summoning_sickness_holds_for_a_given_tap_ability() {
    let mut g = game();
    put(&mut g, 0, LORD);
    let c = g.add_card(0, BEAR, Zone::Hand);
    act(&mut g, Action::Cast(c));
    resolve(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(usable(&g, c).is_empty(), "CR 302.6");
    main_after(&mut g, 2);
    assert_eq!(usable(&g, c), [0]);
}

#[test]
fn an_ability_on_the_stack_outlives_its_grant_and_its_creature() {
    for victims in [&[0usize][..], &[1], &[0, 1]] {
        let mut g = game();
        let lord = put(&mut g, 0, LORD);
        let bear = put(&mut g, 0, BEAR);
        act(&mut g, Action::Activate(bear, 0));
        for &v in victims {
            cast(&mut g, KILL, &[[lord, bear][v]]);
        }
        resolve(&mut g);
        assert_eq!(g.players[0].life, 21, "{victims:?}: CR 113.7a");
    }
}

#[test]
fn two_sources_of_a_trigger_are_two_abilities() {
    let mut g = game();
    put(&mut g, 0, MOURNER);
    put(&mut g, 0, MOURNER);
    let bear = put(&mut g, 0, BEAR);
    spell(&mut g, KILL, &[bear]);
    assert_eq!(g.players[0].life, 26);
}

#[test]
fn creatures_that_die_together_see_each_others_grants() {
    // The Bear's trigger looks back (CR 603.10a), though its source left first.
    let mut g = game();
    let mourner = put(&mut g, 0, MOURNER);
    let bear = put(&mut g, 0, BEAR);
    for id in [mourner, bear] {
        g.objects[id.0 as usize].damage = 9; // both die in one state-based action (CR 704.3)
    }
    act(&mut g, Action::PassPriority);
    resolve(&mut g);
    assert_eq!(g.obj(mourner).zone, Zone::Graveyard);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 23);
}

// ---- Effects with a duration ----

#[test]
fn until_end_of_turn_ends_in_the_cleanup_step() {
    let mut g = game();
    let bear = put(&mut g, 0, BEAR);
    spell(&mut g, BOON, &[bear]);
    assert_eq!(usable(&g, bear), [0]);
    main_after(&mut g, 1);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(usable(&g, bear).is_empty(), "CR 514.2");
}

#[test]
fn until_your_next_turn_lasts_through_the_opponents() {
    let mut g = game();
    let bear = put(&mut g, 0, BEAR);
    spell(&mut g, VOW, &[]);
    let late = put(&mut g, 0, BEAR);
    assert_eq!(usable(&g, bear), [0]);
    assert!(usable(&g, late).is_empty(), "the group is fixed (CR 611.2c)");
    main_after(&mut g, 1);
    act(&mut g, Action::PassPriority);
    assert_eq!((g.active, g.pending), (1, Pending::Priority(0)));
    assert_eq!(usable(&g, bear), [0], "still, on their turn");
    // Over as your turn begins: not even in your upkeep.
    while g.active == 1 {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            _ => g.legal_actions()[0],
        };
        act(&mut g, a);
    }
    assert!(usable(&g, bear).is_empty());
    main_after(&mut g, 0);
    assert!(usable(&g, bear).is_empty());
}

// ---- Copies (CR 707.2) ----

/// A Clone of `of` for player 0.
fn copy_of(g: &mut Game, of: ObjId) -> ObjId {
    let c = g.add_card(0, CLONE, Zone::Hand);
    act(g, Action::Cast(c));
    let mut n = 0;
    while g.obj(c).zone != Zone::Battlefield || g.pending != Pending::Priority(0) || !g.items.is_empty() {
        n += 1;
        assert!(n < 50, "{:?} {:?}", g.pending, g.decision);
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => [Action::Pick(of), Action::Target(Target::Object(of)), Action::Yes]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0]),
        };
        act(g, a);
    }
    g.objects[c.0 as usize].since_turn = 0;
    c
}

#[test]
fn a_given_ability_is_not_copied() {
    let mut g = game();
    let bear = put(&mut g, 0, BEAR);
    spell(&mut g, BOON, &[bear]);
    let copy = copy_of(&mut g, bear);
    assert_eq!(g.def_of(copy).name, "Bear");
    assert_eq!(usable(&g, bear), [0]);
    assert!(usable(&g, copy).is_empty());
    // Unless the static applies to the copy as well.
    put(&mut g, 0, LORD);
    assert_eq!(usable(&g, copy), [0]);
}

#[test]
fn a_copy_of_the_source_gives_too() {
    let mut g = game();
    let lord = put(&mut g, 0, LORD);
    assert!(usable(&g, lord).is_empty());
    let copy = copy_of(&mut g, lord);
    assert_eq!(usable(&g, lord), [0], "from the copy");
    assert_eq!(usable(&g, copy), [0], "from the original");
}

#[test]
fn a_dies_trigger_given_to_a_copy_triggers() {
    let mut g = game();
    put(&mut g, 0, MOURNER);
    let champ = put(&mut g, 0, CHAMP);
    let copy = copy_of(&mut g, champ);
    spell(&mut g, KILL, &[copy]);
    assert_eq!(g.def_of(copy).name, "Clone");
    assert_eq!(g.players[0].life, 23);
}

// ---- "Loses all abilities" in timestamp order (CR 613.7) ----

#[test]
fn abilities_given_before_the_loss_are_lost_and_later_ones_stay() {
    let mut g = game();
    let champ = put(&mut g, 0, CHAMP);
    put(&mut g, 0, LORD);
    assert_eq!(usable(&g, champ), [0, 1]);
    assert_eq!(g.power(champ), 4);
    spell(&mut g, MUTE, &[champ]);
    assert!(usable(&g, champ).is_empty(), "both its own and the given one");
    assert!(!g.keywords(champ).has(Keywords::FLYING));
    // A later static, and only that one.
    let second = put(&mut g, 0, LORD);
    assert_eq!(usable(&g, champ).len(), 1);
    assert!(!g.keywords(champ).has(Keywords::FLYING), "its own stay lost");
    assert_eq!(g.power(champ), 3, "its static too");
    g.check_invariants().unwrap();
    let n = usable(&g, champ)[0];
    act(&mut g, Action::Activate(champ, n));
    resolve(&mut g);
    assert_eq!(g.players[0].life, 21);
    spell(&mut g, KILL, &[second]);
    g.objects[champ.0 as usize].tapped = false;
    assert!(usable(&g, champ).is_empty());
    // And lost again to a later loss.
    put(&mut g, 0, LORD);
    assert_eq!(usable(&g, champ).len(), 1);
    spell(&mut g, MUTE, &[champ]);
    assert!(usable(&g, champ).is_empty());
}

#[test]
fn an_effect_after_the_loss_stays_and_one_before_does_not() {
    for boon_first in [true, false] {
        let mut g = game();
        let bear = put(&mut g, 0, BEAR);
        let order = if boon_first { [BOON, MUTE] } else { [MUTE, BOON] };
        for d in order {
            spell(&mut g, d, &[bear]);
        }
        assert_eq!(
            usable(&g, bear).len(),
            !boon_first as usize,
            "boon first: {boon_first}"
        );
    }
}

#[test]
fn a_source_that_lost_its_abilities_gives_nothing() {
    let mut g = game();
    let lord = put(&mut g, 0, LORD);
    let bear = put(&mut g, 0, BEAR);
    spell(&mut g, MUTE, &[lord]);
    assert!(usable(&g, bear).is_empty());
    // Even when it has been given an ability since.
    spell(&mut g, BOON, &[lord]);
    assert_eq!(usable(&g, lord).len(), 1);
    assert!(usable(&g, bear).is_empty());
}

// ---- Mana ----

#[test]
fn a_given_mana_ability_pays() {
    for spring in [false, true] {
        let mut g = game();
        if spring {
            put(&mut g, 0, SPRING);
        }
        let c = g.add_card(0, BLUE, Zone::Hand);
        assert_eq!(g.legal_actions().contains(&Action::Cast(c)), spring, "blue mana");
        if spring {
            act(&mut g, Action::Cast(c));
            resolve(&mut g);
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
        }
    }
}

// ---- Nothing changes for anything else ----

#[test]
fn an_object_with_no_given_ability_reads_its_own_definition() {
    let d = Arc::new(defs());
    let mut g = game_of(d.clone());
    let bear = put(&mut g, 0, BEAR);
    assert!(!g.w4cp2.on);
    assert!(std::ptr::eq(g.def_of(bear), &d[BEAR]), "off");
    let lord = put(&mut g, 1, LORD); // player 1's: not for player 0's creatures
    assert!(g.w4cp2.on);
    assert!(
        std::ptr::eq(g.def_of(bear), &d[BEAR]),
        "on, but not given anything"
    );
    assert!(std::ptr::eq(g.def_of(lord), &d[LORD]));
}

// One test per hook in game.rs: a card with nothing given to it does the same with the flag off and on.

/// Everything a hook could change about the game, as text.
fn look(g: &Game) -> String {
    let mut s = format!(
        "{:?} {:?} {:?} {:?} life {} {} legal {:?} stack {:?} waiting {:?}\n",
        g.turn,
        g.step,
        g.pending,
        g.result,
        g.players[0].life,
        g.players[1].life,
        g.legal_actions(),
        g.items,
        g.triggered
    );
    for i in 0..g.objects.len() {
        let c = ObjId(i as u32);
        let o = g.obj(c);
        if g.def_of(c).name == "Mountain" {
            continue;
        }
        s += &format!("{} {:?} {} {}", g.def_of(c).name, o.zone, o.zcc, o.tapped);
        if o.zone == Zone::Battlefield {
            s += &format!(" {}/{} {:?}", g.power(c), g.toughness(c), g.keywords(c));
        }
        s.push('\n');
    }
    s
}

/// Plays `f` with the flag off and with it on (a card in player 1's library has a piece nothing uses),
/// and compares everything `f` looked at.
fn same_with_the_flag_on(f: impl Fn(&mut Game, &mut Vec<String>)) {
    let mut flagged = defs();
    let gifts = &mut flagged[FILLER].mana_ext.w4c_p2.gifts;
    gifts.push(("Filler", W4cP2Gives::any_color()));
    let [off, on] = [defs(), flagged].map(|d| {
        let mut g = game_of(Arc::new(d));
        g.add_card(1, FILLER, Zone::Library);
        let mut seen = vec![look(&g)];
        f(&mut g, &mut seen);
        seen.push(look(&g));
        (g.w4cp2.on, seen)
    });
    assert_eq!((off.0, on.0), (false, true));
    assert!(off.1.len() > 2, "nothing was looked at");
    assert_eq!(off.1, on.1);
}

#[test]
fn hook_add_card_changes_nothing_else() {
    same_with_the_flag_on(|g, seen| {
        for (p, d) in [(0, CHAMP), (1, BEAR), (0, DOOMED)] {
            put(g, p, d);
            seen.push(look(g));
        }
    });
}

#[test]
fn hooks_lost_abilities_and_keywords_change_nothing_else() {
    same_with_the_flag_on(|g, seen| {
        let champ = put(g, 0, CHAMP);
        assert!(g.keywords(champ).has(Keywords::FLYING));
        seen.push(look(g));
        spell(g, MUTE, &[champ]);
        assert!(!g.keywords(champ).has(Keywords::FLYING));
        assert_eq!((g.power(champ), usable(g, champ).len()), (3, 0));
        seen.push(look(g));
    });
}

#[test]
fn hook_move_to_changes_nothing_else() {
    same_with_the_flag_on(|g, seen| {
        let doomed = put(g, 0, DOOMED);
        let copy = copy_of(g, doomed);
        assert_eq!(g.def_of(copy).name, "Doomed");
        seen.push(look(g));
        spell(g, KILL, &[doomed]);
        assert_eq!(g.players[0].life, 22);
        seen.push(look(g));
        spell(g, KILL, &[copy]); // whatever a copy's own trigger does, it does with the flag on too
        seen.push(look(g));
    });
}

#[test]
fn hook_activations_changes_nothing_else() {
    same_with_the_flag_on(|g, seen| {
        let champ = put(g, 0, CHAMP);
        assert_eq!(usable(g, champ), [0]);
        act(g, Action::Activate(champ, 0));
        seen.push(look(g));
        resolve(g);
        assert_eq!(g.players[0].life, 25);
        assert!(usable(g, champ).is_empty(), "tapped");
        seen.push(look(g));
    });
}

#[test]
fn hook_cast_changes_nothing_else() {
    same_with_the_flag_on(|g, seen| {
        put(g, 0, BEAR);
        cast(g, BEAR, &[]);
        assert!(g.triggered.is_empty() && g.items.len() == 1);
        seen.push(look(g));
        resolve(g);
        seen.push(look(g));
    });
}

#[test]
fn hook_continue_resolving_changes_nothing_else() {
    same_with_the_flag_on(|g, seen| {
        let (a, b) = (put(g, 0, DOOMED), put(g, 1, DOOMED));
        spell(g, WAVE, &[a, b]); // one spell with two effects
        assert_eq!((g.players[0].life, g.players[1].life), (22, 22));
        seen.push(look(g));
    });
}

#[test]
fn hook_state_based_actions_changes_nothing_else() {
    same_with_the_flag_on(|g, seen| {
        for (p, d) in [(0, DOOMED), (0, CHAMP), (1, DOOMED)] {
            let c = put(g, p, d);
            g.objects[c.0 as usize].damage = 9;
        }
        act(g, Action::PassPriority);
        seen.push(look(g));
        resolve(g);
        assert_eq!((g.players[0].life, g.players[1].life), (22, 22));
        seen.push(look(g));
    });
}

#[test]
fn hooks_enter_and_cleanup_change_nothing_else() {
    same_with_the_flag_on(|g, seen| {
        let champ = put(g, 0, CHAMP);
        spell(g, MUTE, &[champ]);
        // Every action of two turns, so each step and both cleanup steps.
        let turn = g.turn + 2;
        while g.turn < turn {
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => g.legal_actions()[0],
            };
            act(g, a);
            seen.push(look(g));
        }
    });
}

/// The same random games with the flag on (one card in the decks has a piece that nothing uses) and off
/// go the same way: every hook does nothing for cards without a given ability.
#[test]
fn games_go_the_same_with_the_flag_on() {
    let plain = Arc::new(defs());
    let mut flagged = defs();
    flagged[FILLER]
        .mana_ext
        .w4c_p2
        .gifts
        .push(("Filler", W4cP2Gives::any_color()));
    let flagged = Arc::new(flagged);
    let spells = [BEAR, MUTE, KILL, CLONE, CHAMP, WAVE, FILLER];
    for seed in 0..40 {
        let mut rng = Rng::new(seed);
        let mut a = random_deck(&[MOUNTAIN], &spells, &mut rng);
        a[39] = FILLER;
        let b = random_deck(&[MOUNTAIN], &spells, &mut rng);
        let run = |d: &Arc<Vec<CardDef>>| {
            let r = random_game(d.clone(), [&a, &b], seed, true).unwrap_or_else(|e| panic!("{e}"));
            (r.outcome, r.turns, r.actions, r.capped)
        };
        assert_eq!(run(&plain), run(&flagged), "seed {seed}");
    }
}

/// Random games full of given abilities end, with every invariant kept.
#[test]
fn random_games_with_given_abilities_keep_the_invariants() {
    let d = Arc::new(defs());
    let spells: Vec<usize> = (BEAR..BLUE).collect();
    for seed in 0..120 {
        let mut rng = Rng::new(seed);
        let a = random_deck(&[MOUNTAIN], &spells, &mut rng);
        let b = random_deck(&[MOUNTAIN], &spells, &mut rng);
        random_game(d.clone(), [&a, &b], seed, true).unwrap_or_else(|e| panic!("{e}"));
    }
}

/// A given "you may" is asked of the creature's controller.
#[test]
fn a_given_may_trigger_asks() {
    let mut d = defs();
    let t = Trigger {
        when: When::Dies,
        ability: Ability::new(vec![], vec![gain(3)]).optional(),
    };
    let ext = &mut d[MOURNER].mana_ext.w4c_p2;
    ext.grants.clear();
    ext.grant(
        W4cP2Who::YOUR_OTHER_CREATURES,
        Arc::new(W4cP2Gives::Trigger(Box::new(t))),
    );
    for (answer, life) in [(Action::Yes, 23), (Action::No, 20)] {
        let mut g = game_of(Arc::new(d.clone()));
        put(&mut g, 0, MOURNER);
        let bear = put(&mut g, 0, BEAR);
        cast(&mut g, KILL, &[bear]);
        // The trigger has left the stack by the time it asks, so the question is waited for as well.
        let mut asked = Vec::new();
        while !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::Decide(_)) {
            let a = match g.pending {
                Pending::Decide(p) => {
                    asked.push(p);
                    answer
                }
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        assert_eq!(asked, [0], "once, its controller");
        assert_eq!(g.players[0].life, life);
    }
}
