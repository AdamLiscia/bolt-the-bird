//! NL Commander precons, lane SB. Scripts in src/scripts/pre_sb.rs. Helpers copied from
//! tests/pre_pb.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..k {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game2() -> Game {
    game_n(2)
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
    });
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with the first legal one.
fn attack(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

/// Kills `victim` with player 0's Murder, answering the dies trigger with `f`.
fn murder(g: &mut Game, victim: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, |g: &Game| f(g));
}

/// A second draw this turn (the draw step was the first), as tests/trc_ta.rs.
fn second_draw(g: &mut Game) {
    let sailor = put(g, 0, "Spectral Sailor");
    act(g, Action::Activate(sailor, 0));
    settle(g);
}

// Parked (need bolt-core pieces; see the lane report). Commanders: Faldorn (land enters from
// exile trigger), Winter (delirium four-card-type exile set), Sauron (opponent's commander dies
// trigger), Vrondiss (dice-roll trigger), Mishra (artifact copy as a 4/4 Construct), Firkraag
// ("had to attack" condition), Ashling (granted evoke; sacrificed-Elemental copy), Kardur (attack a
// player other than you; attacking creature dies), Frodo (Ring-bearer + tempt-count condition),
// Disa (Lhurgoyf to graveyard trigger; Tarmogoyf token), Neyali (play while you attacked with a
// token), Felothar (all your creatures assign damage by toughness).
// Subjective Reality: Adarkar Valkyrie (delayed dies trigger can't name the card), Terminus (all
// creatures to the bottom), Telling Time / Dream Cache / Portent / Treasure Hunt (no matching
// library-arrangement effect), Duskmantle Seer, Djinn of Wishes and Yennett (reveal-and-cast-free),
// Loyal Unicorn (prevent combat damage to your creatures), Geode Golem (free commander cast), Yuriko
// (commander ninjutsu), Silent-Blade Oni (cast from their hand), Varina (draw/discard/gain "that
// many"), Cloudform / Lightform / Jeskai Infiltrator (manifest), Magus of the Balance, Skull Storm
// (commander-cast count copies), Conundrum Sphinx / Predict (naming a card), Isolated Watchtower,
// Aethermage's Touch, Aminatou's Augury.
// Other decks (each a missing effect, trigger, condition, cost or token): Merry (once-each-turn
// artifacts-enter trigger), Sam (Food ability discount), Mentor of the Meek (power <= 2 enters),
// Skola Grovedancer (per-card land-to-graveyard trigger), Abundant Countryside (one restricted mana
// ability beside a free one), Goblin Cratermaker (colorless filter), Chameleon Colossus (+X/+X by
// power), Liliana, Death's Majesty (reanimate as a Zombie), Encore cards (Belonging, Jubilation,
// Lamentation, Broodmate Tyrant, Rakshasa Debaser), dice cards (afc), and the rest listed in the
// lane report.
#[test]
fn every_lane_pre_sb_card_is_supported() {
    for &name in bolt_cards::scripts::PRE_SB_SCRIPTED {
        supported(name);
    }
    // Scripted before this lane (pg_p3_wide), in the pool since d122cc0d.
    supported("Aminatou, the Fateshifter");
}

/// Plays `land` from seat 0's hand.
fn play(g: &mut Game, land: &str) -> ObjId {
    g.players[0].lands_played = 0;
    let l = hand(g, 0, land);
    act(g, Action::PlayLand(l));
    run(g, first);
    l
}

#[test]
fn the_taplands_enter_tapped_and_tap_for_either_color() {
    let mut g = game2();
    for name in ["Meandering River", "Submerged Boneyard"] {
        let l = play(&mut g, name);
        assert!(g.obj(l).tapped, "{name}");
        assert_eq!(
            g.def_of(l)
                .mana
                .as_ref()
                .map(|m| m.colors.iter().filter(|&&c| c).count()),
            Some(2),
            "{name}"
        );
    }
}

#[test]
fn halimar_depths_enters_tapped_and_reorders_the_top_three() {
    let mut g = game2();
    let top = top_cards(&g, 0, 3);
    let l = play(&mut g, "Halimar Depths");
    assert!(g.obj(l).tapped);
    let mut now = top_cards(&g, 0, 3);
    let mut was = top.clone();
    now.sort();
    was.sort();
    assert_eq!(now, was, "the same three cards stay on top");
}

#[test]
fn sphinx_of_jwar_isle_is_a_flying_shroud_five_five() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sphinx of Jwar Isle");
    assert_eq!((g.power(s), g.toughness(s)), (5, 5));
    assert!(g.keywords(s).has(Keywords::FLYING) && g.keywords(s).has(Keywords::SHROUD));
}

#[test]
fn crystal_ball_seers_lantern_and_sigiled_starfish_scry() {
    for (name, n) in [
        ("Crystal Ball", 2usize),
        ("Seer's Lantern", 1),
        ("Sigiled Starfish", 1),
    ] {
        let mut g = game2();
        let x = put(&mut g, 0, name);
        act(&mut g, Action::Activate(x, 0));
        let mut seen = 0;
        run(&mut g, |g: &Game| {
            seen += 1;
            first(g)
        });
        assert!(g.obj(x).tapped, "{name}");
        assert!(seen >= n, "{name}: a scry decision per card");
    }
}

#[test]
fn akromas_vengeance_destroys_artifacts_creatures_and_enchantments_but_not_lands() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ball = put(&mut g, 1, "Crystal Ball");
    let charm = put(&mut g, 1, "Search the Premises");
    let v = hand(&mut g, 0, "Akroma's Vengeance");
    cast_with(&mut g, v, first);
    for x in [bears, ball, charm] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    assert!(g.permanents(1).count() >= 25, "lands stay");
    let v2 = hand(&mut g, 0, "Akroma's Vengeance");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(v2, 0));
    settle(&mut g);
    assert_eq!(g.obj(v2).zone, Zone::Graveyard, "cycled");
    assert_eq!(g.players[0].hand.len(), before, "discard one, draw one");
}

#[test]
fn esper_charm_makes_a_player_discard_two() {
    let mut g = game2();
    for _ in 0..3 {
        hand(&mut g, 1, "Plains");
    }
    let before = g.players[1].hand.len();
    let c = hand(&mut g, 0, "Esper Charm");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].hand.len(), before - 2);
    let c = hand(&mut g, 0, "Esper Charm");
    let before = g.players[0].hand.len();
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before - 1 + 2);
}

#[test]
fn ninja_of_the_deep_hours_may_draw_on_combat_damage() {
    let mut g = game2();
    let n = put(&mut g, 0, "Ninja of the Deep Hours");
    let before = g.players[0].hand.len();
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(n));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g)[1], 38);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn night_incarnate_shrinks_every_creature_when_it_leaves() {
    let mut g = game2();
    let ni = put(&mut g, 0, "Night Incarnate");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    murder(&mut g, ni, first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!((g.power(angel), g.toughness(angel)), (1, 1));
}

#[test]
fn enigma_sphinx_goes_third_from_the_top_when_it_dies() {
    let mut g = game2();
    let s = put(&mut g, 0, "Enigma Sphinx");
    murder(&mut g, s, first);
    assert_eq!(g.obj(s).zone, Zone::Library);
    let lib = &g.players[0].library;
    assert_eq!(lib[lib.len() - 3], s);
}

#[test]
fn banishing_stroke_puts_a_permanent_on_the_bottom() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let b = hand(&mut g, 0, "Banishing Stroke");
    cast_with(&mut g, b, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Library);
    assert_eq!(g.players[1].library[0], angel, "the bottom");
}

#[test]
fn high_priest_of_penance_may_destroy_a_nonland_permanent_when_dealt_damage() {
    let mut g = game2();
    let hp = put(&mut g, 0, "High Priest of Penance");
    g.objects[hp.0 as usize].since_turn = 0;
    let angel = put(&mut g, 1, "Serra Angel");
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(hp)))
            && g.obj(hp).zone == Zone::Battlefield
            && g.items.is_empty()
        {
            Action::Target(Target::Object(hp))
        } else if l.contains(&Action::Target(Target::Object(angel))) {
            Action::Target(Target::Object(angel))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
}

#[test]
fn serra_avatar_is_as_big_as_your_life_and_shuffles_back() {
    let mut g = game2();
    let a = put(&mut g, 0, "Serra Avatar");
    assert_eq!((g.power(a), g.toughness(a)), (40, 40));
    g.players[0].life = 12;
    assert_eq!(g.power(a), 12);
    murder(&mut g, a, first);
    assert_eq!(g.obj(a).zone, Zone::Library);
}

#[test]
fn natural_reclamation_cascades_and_destroys_an_enchantment() {
    let mut g = game2();
    let e = put(&mut g, 1, "Search the Premises");
    let n = hand(&mut g, 0, "Natural Reclamation");
    let lib = g.players[0].library.len();
    cast_with(&mut g, n, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
    assert_eq!(
        g.players[0].library.len(),
        lib,
        "cascade misses on a library of Plains, all back"
    );
}

#[test]
fn the_new_lands_enter_tapped() {
    let mut g = game2();
    for name in [
        "Darkmoss Bridge",
        "Drossforge Bridge",
        "Highland Forest",
        "Prismari Campus",
    ] {
        let l = play(&mut g, name);
        assert!(g.obj(l).tapped, "{name}");
    }
    let bridge = named(&g, 0, "Darkmoss Bridge")[0];
    assert!(g.keywords(bridge).has(Keywords::INDESTRUCTIBLE));
    let campus = named(&g, 0, "Prismari Campus")[0];
    g.objects[campus.0 as usize].tapped = false;
    act(&mut g, Action::Activate(campus, 0));
    settle(&mut g);
    assert!(g.obj(campus).tapped);
}

#[test]
fn prophetic_prism_carven_caryatid_draw_on_entering() {
    let mut g = game2();
    for name in ["Prophetic Prism", "Carven Caryatid"] {
        let before = g.players[0].hand.len();
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
        assert_eq!(
            (g.obj(c).zone, g.players[0].hand.len()),
            (Zone::Battlefield, before + 1),
            "{name}: added, cast, drew one"
        );
    }
    let prism = named(&g, 0, "Prophetic Prism")[0];
    assert!(g.def_of(prism).paid_mana.is_some());
}

#[test]
fn jaddi_offshoot_gains_one_per_land() {
    let mut g = game2();
    put(&mut g, 0, "Jaddi Offshoot");
    play(&mut g, "Forest");
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn shivan_hellkite_pings() {
    let mut g = game2();
    let h = put(&mut g, 0, "Shivan Hellkite");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 39);
}

#[test]
fn token_makers_and_token_anthems() {
    let mut g = game2();
    put(&mut g, 0, "Phantom General");
    put(&mut g, 0, "Intangible Virtue");
    let h = hand(&mut g, 0, "Hordeling Outburst");
    cast_with(&mut g, h, first);
    let m = hand(&mut g, 0, "Midnight Haunting");
    cast_with(&mut g, m, first);
    let goblins = tokens(&g, 0, "Goblin");
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!((goblins.len(), spirits.len()), (3, 2));
    assert_eq!((g.power(goblins[0]), g.toughness(goblins[0])), (3, 3));
    assert_eq!(
        g.def_of(goblins[0]).colors,
        [false, false, false, true, false],
        "red Goblins"
    );
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING) && g.keywords(spirits[0]).has(Keywords::VIGILANCE));
}

#[test]
fn nyx_fleece_ram_gains_on_your_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Nyx-Fleece Ram");
    turn_of(&mut g, 5, 0);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn breath_of_malfegor_hits_each_opponent() {
    let mut g = multi(3);
    let b = hand(&mut g, 0, "Breath of Malfegor");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g), vec![40, 35, 35]);
}

#[test]
fn magmatic_force_shoots_on_every_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Magmatic Force");
    g.start_turn(4, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(1)
    });
    assert_eq!(
        life(&g).iter().sum::<i32>(),
        77,
        "three damage on the opponent's upkeep"
    );
}

#[test]
fn thunder_dragon_burns_creatures_without_flying() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let t = hand(&mut g, 0, "Thunder Dragon");
    cast_with(&mut g, t, first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
}

#[test]
fn sprite_dragon_grows_on_noncreature_spells() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sprite Dragon");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(g.power(s), 2);
}

#[test]
fn executioners_capsule_kills_a_nonblack_creature() {
    let mut g = game2();
    let c = put(&mut g, 0, "Executioner's Capsule");
    let angel = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn servo_schematic_makes_a_servo_coming_and_going() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Servo Schematic");
    cast_with(&mut g, s, first);
    assert_eq!(tokens(&g, 0, "Servo").len(), 1);
    let shatter = hand(&mut g, 0, "Naturalize");
    cast_with(&mut g, shatter, pick(vec![Target::Object(s)]));
    assert_eq!(tokens(&g, 0, "Servo").len(), 2);
}

/// Passes to the next end step's triggers resolving, answering with `f`, until seat `q`'s turn
/// `turn` reaches its first main phase.
fn through_end_step(g: &mut Game, f: fn(&Game) -> Action) {
    while g.step != Step::End {
        step(g);
    }
    while g.step == Step::End || !g.items.is_empty() || !g.triggered.is_empty() {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
        if g.step == Step::Cleanup {
            break;
        }
    }
}

#[test]
fn stensia_bloodhall_burns_a_player_for_two() {
    let mut g = game2();
    let l = put(&mut g, 0, "Stensia Bloodhall");
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 38);
}

#[test]
fn shire_terrace_fetches_a_basic_tapped() {
    let mut g = game2();
    let l = put(&mut g, 0, "Shire Terrace");
    let lands = g.permanents(0).count();
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    assert_eq!(g.permanents(0).count(), lands, "one land for another");
}

#[test]
fn the_gaffer_draws_at_end_step_only_after_three_life() {
    let mut g = game2();
    put(&mut g, 0, "The Gaffer");
    let hand0 = g.players[0].hand.len();
    through_end_step(&mut g, first);
    assert_eq!(g.players[0].hand.len(), hand0, "no life gained");
    turn_of(&mut g, 5, 0);
    let hand0 = g.players[0].hand.len();
    put(&mut g, 0, "Jaddi Offshoot");
    for _ in 0..3 {
        play(&mut g, "Forest");
    }
    through_end_step(&mut g, first);
    assert_eq!(g.players[0].hand.len(), hand0 + 1);
}

#[test]
fn butterbur_makes_a_food_only_without_one() {
    let mut g = game2();
    put(&mut g, 0, "Butterbur, Bree Innkeeper");
    through_end_step(&mut g, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    turn_of(&mut g, 5, 0);
    through_end_step(&mut g, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1, "already had one");
}

#[test]
fn deathreap_ritual_may_draw_after_a_death() {
    let mut g = game2();
    put(&mut g, 0, "Deathreap Ritual");
    let bears = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, bears, first);
    let hand0 = g.players[0].hand.len();
    through_end_step(&mut g, yes_or_first);
    assert_eq!(g.players[0].hand.len(), hand0 + 1);
}

#[test]
fn bloodgift_demon_makes_a_player_draw_and_lose_one() {
    let mut g = game2();
    put(&mut g, 0, "Bloodgift Demon");
    let hand1 = g.players[1].hand.len();
    g.start_turn(5, 0);
    let mut guard = 0;
    while !(g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 500);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => pick(vec![Target::Player(1)])(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g)[1], 39);
    assert_eq!(g.players[1].hand.len(), hand1 + 1);
}

#[test]
fn emeria_angel_may_make_a_bird_on_landfall() {
    let mut g = game2();
    put(&mut g, 0, "Emeria Angel");
    g.players[0].lands_played = 0;
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    run(&mut g, yes_or_first);
    let birds = tokens(&g, 0, "Bird");
    assert_eq!(birds.len(), 1);
    // "a 1/1 white Bird creature token with flying".
    assert_eq!(g.def_of(birds[0]).colors, [true, false, false, false, false]);
    assert!(g.keywords(birds[0]).has(Keywords::FLYING));
}

#[test]
fn ingot_chewer_destroys_an_artifact_even_evoked() {
    let mut g = game2();
    let ball = put(&mut g, 1, "Crystal Ball");
    let c = hand(&mut g, 0, "Ingot Chewer");
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, pick(vec![Target::Object(ball)]));
    assert_eq!(g.obj(ball).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "evoked");
}

#[test]
fn goldnight_commander_pumps_the_team_per_arrival() {
    let mut g = game2();
    let gc = put(&mut g, 0, "Goldnight Commander");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.power(gc), 3);
    assert_eq!(g.power(b), 3);
}

#[test]
fn generous_ent_makes_food_or_forestcycles() {
    let mut g = game2();
    let e = hand(&mut g, 0, "Generous Ent");
    cast_with(&mut g, e, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    let e2 = hand(&mut g, 0, "Generous Ent");
    act(&mut g, Action::Activate(e2, 0));
    settle(&mut g);
    assert_eq!(g.obj(e2).zone, Zone::Graveyard, "cycled");
}

#[test]
fn arboreal_grazer_puts_a_land_from_hand_tapped() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Forest");
    let a = hand(&mut g, 0, "Arboreal Grazer");
    cast_with(&mut g, a, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(f)) {
            Action::Pick(f)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
    assert!(g.obj(f).tapped);
}

#[test]
fn tower_defense_gives_toughness_and_reach() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Tower Defense");
    cast_with(&mut g, t, first);
    assert_eq!(g.toughness(b), 7);
    assert!(g.keywords(b).has(Keywords::REACH));
}

#[test]
fn hornet_nest_makes_an_insect_per_damage() {
    let mut g = game2();
    let n = put(&mut g, 0, "Hornet Nest");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Object(n)]));
    let insects = tokens(&g, 0, "Insect");
    assert_eq!(insects.len(), 3);
    assert!(g.keywords(insects[0]).has(Keywords::DEATHTOUCH));
}

#[test]
fn greenwarden_returns_a_card_on_entering_and_dying() {
    let mut g = game2();
    let gy = graveyard(&mut g, 0, "Lightning Bolt");
    let gy2 = graveyard(&mut g, 0, "Shock");
    let w = hand(&mut g, 0, "Greenwarden of Murasa");
    cast_with(&mut g, w, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(gy))) {
            Action::Target(Target::Object(gy))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(gy).zone, Zone::Hand);
    murder(&mut g, w, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(gy2))) {
            Action::Target(Target::Object(gy2))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(gy2).zone, Zone::Hand);
    assert_eq!(g.obj(w).zone, Zone::Exile);
}

#[test]
fn mycosynth_wellspring_finds_a_basic_coming_and_going() {
    let mut g = game2();
    let hand0 = g.players[0].hand.len();
    let w = hand(&mut g, 0, "Mycosynth Wellspring");
    cast_with(&mut g, w, yes_or_first);
    assert_eq!(g.players[0].hand.len(), hand0 + 1, "a Plains");
    let n = hand(&mut g, 0, "Naturalize");
    cast_with(&mut g, n, pick(vec![Target::Object(w)]));
    assert_eq!(g.players[0].hand.len(), hand0 + 2);
}

#[test]
fn wall_of_blossoms_draws() {
    let mut g = game2();
    let hand0 = g.players[0].hand.len();
    let w = hand(&mut g, 0, "Wall of Blossoms");
    cast_with(&mut g, w, first);
    assert_eq!(g.players[0].hand.len(), hand0 + 1);
}

#[test]
fn rile_pings_your_creature_grants_trample_and_draws() {
    let mut g = game2();
    let a = put(&mut g, 0, "Serra Angel");
    let hand0 = g.players[0].hand.len();
    let r = hand(&mut g, 0, "Rile");
    cast_with(&mut g, r, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(a).damage, 1);
    assert!(g.keywords(a).has(Keywords::TRAMPLE));
    assert_eq!(g.players[0].hand.len(), hand0 + 1);
}

#[test]
fn demon_bolt_is_foretold_then_hits_a_creature_for_four() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Demon Bolt");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Exile, "foretold for {{2}}");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
}

#[test]
fn foundation_breaker_evoked_destroys_an_artifact() {
    let mut g = game2();
    let ball = put(&mut g, 1, "Crystal Ball");
    let c = hand(&mut g, 0, "Foundation Breaker");
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(ball))) {
            Action::Target(Target::Object(ball))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(ball).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "evoked");
}

#[test]
fn orchard_strider_makes_two_foods_or_cycles_for_a_basic() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Orchard Strider");
    cast_with(&mut g, o, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 2);
    let o2 = hand(&mut g, 0, "Orchard Strider");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(o2, 0));
    settle(&mut g);
    assert_eq!(g.obj(o2).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before, "a Plains for the Strider");
}

#[test]
fn eagles_of_the_north_pump_and_give_first_strike() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Eagles of the North");
    cast_with(&mut g, e, first);
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE));
    let e2 = hand(&mut g, 0, "Eagles of the North");
    act(&mut g, Action::Activate(e2, 0));
    settle(&mut g);
    assert_eq!(g.obj(e2).zone, Zone::Graveyard, "plainscycled");
}

#[test]
fn white_suns_zenith_makes_x_cats_and_shuffles_back() {
    let mut g = game2();
    let z = hand(&mut g, 0, "White Sun's Zenith");
    act(&mut g, Action::CastX(z, 3));
    settle(&mut g);
    let cats = tokens(&g, 0, "Cat");
    assert_eq!(cats.len(), 3);
    assert_eq!((g.power(cats[0]), g.toughness(cats[0])), (2, 2));
    assert_eq!(
        g.def_of(cats[0]).colors,
        [true, false, false, false, false],
        "white Cats"
    );
    assert_eq!(g.obj(z).zone, Zone::Library);
}

#[test]
fn herald_of_anguish_makes_opponents_discard_and_shrinks_for_an_artifact() {
    let mut g = game2();
    let h = put(&mut g, 0, "Herald of Anguish");
    let ball = put(&mut g, 0, "Crystal Ball");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(h, 0, ball));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(ball).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    let hand1 = g.players[1].hand.len();
    through_end_step(&mut g, first);
    assert_eq!(g.players[1].hand.len(), hand1 - 1);
}

#[test]
fn pristine_talisman_taps_for_colorless_and_a_life() {
    let mut g = game2();
    let t = put(&mut g, 0, "Pristine Talisman");
    assert_eq!(g.def_of(t).mana_tap_life, 1);
    assert!(g.def_of(t).mana.as_ref().is_some_and(|m| m.colorless));
}

#[test]
fn mask_of_memory_may_loot_two_on_combat_damage() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mask of Memory");
    let b = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, m, b);
    let before = g.players[0].hand.len();
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.players[0].hand.len(), before + 1, "two drawn, one discarded");
}

#[test]
fn abundant_growth_draws_and_fixes_a_land() {
    let mut g = game2();
    let land = g.permanents(0).find(|&x| g.types_of(x).land).unwrap();
    let before = g.players[0].hand.len();
    let a = hand(&mut g, 0, "Abundant Growth");
    cast_with(&mut g, a, pick(vec![Target::Object(land)]));
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn prava_pumps_tokens_on_your_turn_and_makes_soldiers() {
    let mut g = game2();
    let p = put(&mut g, 0, "Prava of the Steel Legion");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 1);
    assert_eq!((g.power(s[0]), g.toughness(s[0])), (2, 5));
    g.start_turn(4, 1);
    assert_eq!(
        (g.power(s[0]), g.toughness(s[0])),
        (1, 1),
        "not on the opponent's turn"
    );
}

/// Puts a land, a creature, an instant and an artifact into seat 0's graveyard (delirium).
fn delirium(g: &mut Game) {
    for name in ["Plains", "Grizzly Bears", "Lightning Bolt", "Crystal Ball"] {
        graveyard(g, 0, name);
    }
}

#[test]
fn gnarlwood_dryad_and_grim_flayer_grow_with_delirium() {
    let mut g = game2();
    let d = put(&mut g, 0, "Gnarlwood Dryad");
    let f = put(&mut g, 0, "Grim Flayer");
    assert_eq!((g.power(d), g.power(f)), (1, 2));
    delirium(&mut g);
    assert_eq!((g.power(d), g.toughness(d)), (3, 3));
    assert_eq!((g.power(f), g.toughness(f)), (4, 4));
}

#[test]
fn grim_flayer_surveils_three_on_combat_damage() {
    let mut g = game2();
    let f = put(&mut g, 0, "Grim Flayer");
    let mut decided = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(f));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => {
                decided += 1;
                first(&g)
            }
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g)[1], 38);
    assert!(decided >= 1, "the surveil asked");
}

#[test]
fn skyship_stalker_firebreathes_and_gains_first_strike_and_haste() {
    let mut g = game2();
    let s = put(&mut g, 0, "Skyship Stalker");
    for i in 0..3 {
        act(&mut g, Action::Activate(s, i));
        settle(&mut g);
    }
    assert_eq!(g.power(s), 4);
    assert!(g.keywords(s).has(Keywords::FIRST_STRIKE) && g.keywords(s).has(Keywords::HASTE));
}

#[test]
fn siege_gang_lieutenant_makes_hasty_goblins_with_your_commander_and_flings_them() {
    let mut g = game2();
    let s = put(&mut g, 0, "Siege-Gang Lieutenant");
    let cmd = g.commanders[0].expect("Bello");
    cast_with(&mut g, cmd, first);
    while g.step != Step::BeginCombat || !g.items.is_empty() || !g.triggered.is_empty() {
        step(&mut g);
    }
    let goblins = tokens(&g, 0, "Goblin");
    assert_eq!(goblins.len(), 2);
    assert!(g.keywords(goblins[0]).has(Keywords::HASTE));
    let fling = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == s))
        .expect("the fling");
    act(&mut g, fling);
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 39);
}

#[test]
fn entreat_the_dead_returns_exactly_x_creature_cards() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Serra Angel");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let c = graveyard(&mut g, 0, "Night Incarnate");
    let e = hand(&mut g, 0, "Entreat the Dead");
    act(&mut g, Action::CastX(e, 2));
    let mut picked = vec![];
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for x in [a, b] {
            if !picked.contains(&x) && l.contains(&Action::Target(Target::Object(x))) {
                picked.push(x);
                return Action::Target(Target::Object(x));
            }
        }
        l[0]
    });
    assert_eq!(
        (g.obj(a).zone, g.obj(b).zone, g.obj(c).zone),
        (Zone::Battlefield, Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn treason_of_isengard_stacks_a_spell_and_amasses_two() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let t = hand(&mut g, 0, "Treason of Isengard");
    cast_with(&mut g, t, pick(vec![Target::Object(bolt)]));
    assert_eq!(top_cards(&g, 0, 1), vec![bolt]);
    let army: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.is_token(x) && g.types_of(x).creature)
        .collect();
    assert_eq!(army.len(), 1);
    assert_eq!(g.power(army[0]), 2);
}

#[test]
fn bloodbraid_challenger_escapes_from_the_graveyard() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Bloodbraid Challenger");
    for _ in 0..3 {
        graveyard(&mut g, 0, "Plains");
    }
    let escape = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Cast(x) | Action::CastAlternative(x) if *x == b))
        .expect("escape");
    act(&mut g, escape);
    run(&mut g, first);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert_eq!(g.players[0].graveyard.len(), 0, "three others exiled");
}

#[test]
fn great_oak_guardian_pumps_and_untaps_a_players_creatures() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let o = hand(&mut g, 0, "Great Oak Guardian");
    cast_with(&mut g, o, pick(vec![Target::Player(0)]));
    assert_eq!(g.power(b), 4);
    assert!(!g.obj(b).tapped);
}

#[test]
fn treebeard_makes_food_and_grows_a_halfling_or_treefolk_on_life_gain() {
    let mut g = game2();
    let gaffer = put(&mut g, 0, "The Gaffer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Treebeard, Gracious Host");
    cast_with(&mut g, t, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 2);
    put(&mut g, 0, "Jaddi Offshoot");
    g.players[0].lands_played = 0;
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    let offered = std::cell::Cell::new(false);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bears))) {
            offered.set(true);
        }
        pick(vec![Target::Object(gaffer)])(g)
    });
    assert!(!offered.get(), "a Bear is no Halfling or Treefolk");
    assert_eq!(g.power(gaffer), 3);
}

#[test]
fn corsairs_of_umbar_makes_a_goblin_unblockable_and_amasses_three() {
    let mut g = game2();
    let c = put(&mut g, 0, "Corsairs of Umbar");
    let h = hand(&mut g, 0, "Hordeling Outburst");
    cast_with(&mut g, h, first);
    let gob = tokens(&g, 0, "Goblin")[0];
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        assert!(
            !object_targets(g).contains(&bears),
            "a Bear is no Goblin, Orc or Pirate"
        );
        pick(vec![Target::Object(gob)])(g)
    });
    assert!(g.keywords(gob).has(Keywords::UNBLOCKABLE));
    attack(&mut g, c, 1);
    let army: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.is_token(x) && g.power(x) == 3)
        .collect();
    assert_eq!(army.len(), 1, "a 0/0 Army with three counters");
}

#[test]
fn slobad_makes_an_artifact_indestructible_for_another() {
    let mut g = game2();
    let s = put(&mut g, 0, "Slobad, Goblin Tinkerer");
    let ball = put(&mut g, 0, "Crystal Ball");
    let lantern = put(&mut g, 0, "Seer's Lantern");
    act(&mut g, Action::ActivateWith(s, 0, ball));
    run(&mut g, pick(vec![Target::Object(lantern)]));
    assert_eq!(g.obj(ball).zone, Zone::Graveyard);
    assert!(g.keywords(lantern).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn decree_of_savagery_counters_the_team_or_one_creature_when_cycled() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let d = hand(&mut g, 0, "Decree of Savagery");
    cast_with(&mut g, d, first);
    assert_eq!(g.power(b), 6);
    let d2 = hand(&mut g, 0, "Decree of Savagery");
    act(&mut g, Action::Activate(d2, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(d2).zone, Zone::Graveyard);
    assert_eq!(g.power(b), 10);
}
