//! Cards push 3, lane L9. Scripts in src/scripts/w3_l9.rs. Helpers copied from
//! tests/w2_l8.rs.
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
#[test]
fn every_lane_w3_l9_card_is_supported() {
    // Caps: Manifold Mouse picks double strike or trample as the trigger goes on the stack (two
    // modes, as Silverback Elder), not on resolution. Sutina's attack trigger asks only while you
    // control a land (with none there is nothing to return). Necron Deathmark: player slot first,
    // the creature slot is the optional one.
    // Parked (each needs a bolt-core piece): Muxus (no reveal-six put-all Goblins), Tariel (no
    // random creature card from a graveyard), Omnath, Locus of the Void (+1/+1 per unspent mana
    // counts green only), Annie Joins Up (no legendary-creature trigger doubler), Liesa (no
    // life-for-commander-tax), Satoru (no "one or more nontoken, none cast" batch trigger),
    // Gilt-Leaf Archdruid (tap_untapped excludes the source; no gain control of all lands),
    // Woodland Weavemaster (no Elf-only restriction on power-X mana), Monica Rambeau (back: no
    // counter on each other creature), Vivi's Persistence (no commander enters/attacks trigger from
    // the graveyard), Through the Forest Gate (no any-number lands from top twenty), Gallifrey
    // Council Chamber (any-color restriction takes one subtype, not Time Lord or Alien), Thief of
    // Sanity (no look-three exile-one face down), Kardur (no forced attack on another player; no
    // attacking-creature-dies trigger), Wandering Fumarole (no switch P/T), Echo Storm (no copies
    // per commander cast), Kitt Kanto (no tap-two reflexive goad on each player's turn), Sydri
    // (Karn's animate lasts until your next turn, not end of turn), Impact Resonance (no greatest
    // damage this turn), Mirror Match (no blocking copies), Impending Flux (no paradox count),
    // Iridian Maelstrom (no "isn't all colors" filter), Yavimaya Bloomsage (Channel half: no
    // pay-life mana ability), Mastery of the Unseen (no manifest top card), Denry Klin (no counter
    // choice or copy-counters), Kaya's Wrath (gain counts every creature, not yours), Mysterious
    // Stranger (no per-graveyard exile and random copy), Aurora Phoenix (no cast-with-cascade
    // graveyard trigger), Fight Rigging (PlayHideaway has no power-7 condition), Avengers Quinjet
    // (no Hero-only put from hand), Kothophed (no another-player's-permanent to graveyard
    // trigger), Riveteers Confluence (no land from hand or graveyard), Narset (no exile four, cast
    // noncreature free), Sadistic Shell Game (no each-player-chooses), Cataclysmic Prospecting (no
    // Desert mana tracking), O'aka (no remove-any-counter-from-nonland cost), Ravenous
    // Gigantotherium (no devour, no divided-then-fight-back), Stilt-Man (no Villain batch
    // damage steal), Kulrath Knight (no counters-can't-attack-or-block static), Hibernation Sliver
    // (no granted sliver bounce), Boltbender (no change targets of any number), Knight Rampager (no
    // attacks-random-opponent), Illuna (no mutate), Enhanced Surveillance (no surveil extra),
    // Pyromancer's Goggles (no copy-when-mana-spent), Fear of Sleep Paralysis (no Room unlock
    // trigger, no stun-counter lock), Lazav (no become-copy-of-graveyard-card), Constable of the
    // Realm (no renown), Leonin Shikari (instant equip is your-turn only), Reg Barclay (no
    // non-legendary Illusion-artifact copy), Thunderwolf Cavalry (no counter on each other
    // creature you control).
    // Token parks: Launch the Fleet and Charisma Bobblehead ("1/1 white Soldier creature token",
    // no abilities; Launch also needs a granted attack trigger), Hero of Precinct One ("1/1 white
    // Human creature token"), Ardoz ("1/1 red Goblin creature token with haste"), Night Soil ("1/1
    // green Saproling creature token"), Grismold ("1/1 green Plant creature token"), Restless
    // Anchorage (Map token: colorless artifact "{1}, {T}, Sacrifice this artifact: Target creature
    // you control explores. Activate only as a sorcery."), Kitt Kanto also "1/1 green and white
    // Citizen creature token".
    for name in bolt_cards::scripts::W3_L9_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn to_attackers(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
}

#[test]
fn zombie_infestation_discards_two_for_a_zombie() {
    let mut g = game2();
    let z = put(&mut g, 0, "Zombie Infestation");
    let b = hand(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(z, 0, b));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h - 2);
    let t = tokens(&g, 0, "Zombie");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (2, 2));
}

#[test]
fn scarland_thrinax_grows_by_sacrificing() {
    let mut g = game2();
    let th = put(&mut g, 0, "Scarland Thrinax");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(th, 0, b));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.power(th), 3);
}

#[test]
fn restless_bivouac_animates_and_puts_a_counter_when_it_attacks() {
    let mut g = game2();
    let l = put(&mut g, 0, "Restless Bivouac");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!((g.power(l), g.toughness(l)), (2, 2));
    to_attackers(&mut g);
    act(&mut g, Action::Attack(l));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 3);
}

#[test]
fn mirage_mesa_enters_tapped() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Mirage Mesa");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
}

#[test]
fn necron_deathmark_destroys_and_mills() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let lib = g.players[1].library.len();
    let c = hand(&mut g, 0, "Necron Deathmark");
    cast_with(&mut g, c, pick(vec![Target::Player(1), Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.players[1].library.len(), lib - 3);
}

#[test]
fn celestine_returns_a_creature_up_to_the_life_gained() {
    let mut g = game2();
    put(&mut g, 0, "Celestine, the Living Saint");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    g.life_gained_this_turn[0] = 2;
    advance(&mut g, |g| {
        g.step == Step::End
            && g.items.is_empty()
            && g.triggered.is_empty()
            && g.pending == Pending::Priority(0)
    });
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
}

#[test]
fn its_clobberin_time_bites_and_rebounds() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "It's Clobberin' Time!");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(mine), Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Exile, "rebound");
}

#[test]
fn sutina_returns_a_land_to_put_a_counter() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sutina, Speaker of the Tajuru");
    let h = hand_len(&g, 0);
    to_attackers(&mut g);
    act(&mut g, Action::Attack(s));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&Action::Target(Target::Object(s))) {
            Action::Target(Target::Object(s))
        } else {
            l[0]
        }
    });
    assert_eq!(hand_len(&g, 0), h + 1, "a land back");
    assert_eq!(g.power(s), 3);
}

#[test]
fn manifold_mouse_gives_a_mouse_double_strike_at_combat() {
    let mut g = game2();
    let m = put(&mut g, 0, "Manifold Mouse");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let ks = g.keywords(m);
    assert!(ks.has(Keywords::DOUBLE_STRIKE) || ks.has(Keywords::TRAMPLE));
}

#[test]
fn bespoke_battlewagon_banks_energy_and_spends_it() {
    let mut g = game2();
    let w = put(&mut g, 0, "Bespoke Battlewagon");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 2);
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[w.0 as usize].tapped = false;
    act(&mut g, Action::Activate(w, 1));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.obj(b).tapped);
    assert_eq!(g.players[0].energy, 0);
}

#[test]
fn venser_makes_two_hasty_copies_of_an_opponents_permanent() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let v = hand(&mut g, 0, "Venser, Fervent Forger");
    act(&mut g, Action::Cast(v));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else if let Some(m) = l.iter().find(|a| matches!(a, Action::Mode(1))) {
            *m
        } else {
            l[0]
        }
    });
    let copies: Vec<ObjId> = named(&g, 0, "Grizzly Bears");
    assert_eq!(copies.len(), 2);
    assert!(g.keywords(copies[0]).has(Keywords::HASTE));
}
