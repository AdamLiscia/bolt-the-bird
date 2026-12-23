//! Push 4 core, lane permit: permissions to cast and play cards.
//! Scripts in src/scripts/w4_c_permit.rs, engine in bolt-core/src/game/w4c_permit.rs. Helpers copied
//! from w4_c_zonecast2.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target, W4zc2Why, Zone,
};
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
    // No opening hands or draw: each test deals its own.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether any action now casts or plays `c`.
fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(*a,
            Action::Cast(x)
            | Action::PlayLand(x)
            | Action::CastKicked(x)
            | Action::CastX(x, _)
            | Action::CastAlternative(x)
            | Action::CastFlashback(x)
            | Action::CastFromGraveyard(x)
            | Action::CastFromGraveyardAs(x, _)
            | Action::CastWith(x, _)
            | Action::CastModal(x, _) if x == c)
    })
}

/// The first of lane E's ways to cast `c` offered now.
fn way(g: &Game, c: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
}

fn use_way(g: &mut Game, c: ObjId) {
    let a = way(g, c).unwrap_or_else(|| panic!("no way to cast {c:?}: {:?}", g.legal_actions()));
    act(g, a);
}

/// `c` attacks seat `q` alone.
fn attack(g: &mut Game, c: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| match *a {
            Action::Attack(x) => x == c,
            Action::AttackPlayer(x, r) => x == c && r == q,
            _ => false,
        })
        .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
    act(g, a);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
}

/// Passes to a cast window, answering any target asked for on the way with `want`.
fn to_window(g: &mut Game, want: Vec<Target>) {
    let mut f = pick(want);
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 100, "no window: {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            f(g)
        };
        act(g, a);
    }
}

fn next_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| {
        g.turn > turn && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
}

fn target_player(q: usize) -> impl FnMut(&Game) -> Action {
    pick(vec![Target::Player(q)])
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.obj(x).tapped && g.def_of(x).types.land)
        .count()
}

/// Seat 0 kills `c`.
fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    let mut f = pick(vec![Target::Object(c)]);
    run(g, |g| if can(g, Action::Yes) { Action::Yes } else { f(g) });
}

/// Sacrifices `victim` to the first ability of `x`.
fn sacrifice_to(g: &mut Game, x: ObjId, victim: ObjId) {
    act(g, Action::ActivateWith(x, 0, victim));
}

/// Passes until something is asked, a window opens or the stack is empty.
fn until_asked(g: &mut Game) {
    while matches!(g.pending, Pending::Priority(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        act(g, Action::PassPriority);
    }
}

fn picks(g: &Game) -> Vec<ObjId> {
    let pick = |a| match a {
        Action::Pick(x) => Some(x),
        _ => None,
    };
    g.legal_actions().into_iter().filter_map(pick).collect()
}

/// The unscripted text of parked cards.
#[test]
fn every_lane_w4_c_permit_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_PERMIT_SCRIPTED {
        supported(name);
    }
    // Card: Emissary of Grudges [needs:secret-choice] "secretly choose an opponent": the choice has to stay
    // hidden from the other seats and from the bots' search (`determinize`). Lane small hides a number and a
    // card in hand while one ability resolves, not a player chosen for as long as a permanent stays.
    // Card: Psychic Battle [needs:targets-chosen] a trigger for every choice of targets (casts, activations,
    // triggers, copies), which then changes all the targets of that very spell or ability or none (CR 115.7a).
}

#[test]
fn evendo_brushrazer_plays_what_it_exiled_on_turns_you_sacrificed() {
    for n in [2, 4] {
        let mut g = multi(n);
        let altar = put(&mut g, 0, "Ashnod's Altar");
        let mut fodder: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let brushrazer = put(&mut g, 0, "Evendo Brushrazer");
        let top = library(&mut g, 0, "Llanowar Elves");
        assert!(!castable(&g, top));
        sacrifice_to(&mut g, altar, fodder.pop().unwrap());
        settle(&mut g);
        assert_eq!(zone(&g, top), Zone::Exile);
        assert!(castable(&g, top));
        // Another player's turn, even if you sacrifice something then; and your own without that.
        next_turn(&mut g);
        assert!(!castable(&g, top));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!castable(&g, top), "nothing sacrificed this turn");
        assert_eq!(zone(&g, theirs), Zone::Battlefield);
        // The land goes for {R}{R}, and that's a nontoken permanent too.
        let land = named(&g, 0, "Plains")[0];
        let forest = library(&mut g, 0, "Forest");
        sacrifice_to(&mut g, brushrazer, land);
        assert_eq!(zone(&g, land), Zone::Graveyard);
        assert_eq!(g.players[0].pool.iter().filter(|m| m.colors[3]).count(), 2);
        settle(&mut g);
        assert_eq!(zone(&g, forest), Zone::Exile);
        assert!(can(&g, Action::PlayLand(forest)), "play: lands too");
        act(&mut g, Action::Cast(top));
        settle(&mut g);
        assert_eq!(zone(&g, top), Zone::Battlefield);
    }
}

#[test]
fn emet_selch_casts_from_the_graveyard_once_each_turn_for_less() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Emet-Selch of the Third Seat");
        let card = graveyard(&mut g, 0, "Divination");
        graveyard(&mut g, 1, "Divination");
        graveyard(&mut g, 0, "Grizzly Bears");
        assert!(!castable(&g, card));
        // Each other player loses life at once: one trigger.
        let soul = hand(&mut g, 0, "Syphon Soul");
        act(&mut g, Action::Cast(soul));
        until_asked(&mut g);
        assert_eq!(
            object_targets(&g),
            vec![card],
            "an instant or sorcery card of yours"
        );
        act(&mut g, Action::Target(Target::Object(card)));
        assert_eq!(g.items.len(), 1, "one trigger, however many lost life");
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::FreeCast(0));
        let (lands, cards) = (tapped_lands(&g, 0), hand_len(&g, 0));
        act(&mut g, Action::Cast(card));
        assert_eq!(tapped_lands(&g, 0), lands + 1, "{{2}} less: {{U}}");
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), cards + 2);
        assert_eq!(zone(&g, card), Zone::Exile);
        // Once each turn.
        let second = graveyard(&mut g, 0, "Divination");
        let shock = hand(&mut g, 0, "Shock");
        cast_with(&mut g, shock, |g| {
            // CR 603.2h: it doesn't even trigger once the cast was made that turn.
            assert!(!object_targets(g).contains(&second), "no second trigger");
            target_player(n - 1)(g)
        });
        assert!(matches!(g.pending, Pending::Priority(_)));
        assert_eq!(zone(&g, second), Zone::Graveyard);
        // It triggers again on another turn.
        next_turn(&mut g);
        let shock = hand(&mut g, 0, "Shock");
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        act(&mut g, Action::Cast(shock));
        act(&mut g, Action::Target(Target::Player(n - 1)));
        until_asked(&mut g);
        assert_eq!(object_targets(&g), vec![second]);
    }
}

#[test]
fn emet_selch_doesnt_count_your_own_loss() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Emet-Selch of the Third Seat");
        graveyard(&mut g, 0, "Divination");
        let shock = hand(&mut g, 0, "Shock");
        act(&mut g, Action::Cast(shock));
        act(&mut g, Action::Target(Target::Player(0)));
        until_asked(&mut g);
        assert!(matches!(g.pending, Pending::Priority(_)) && g.items.is_empty());
    }
}

#[test]
fn deeproot_historian_gives_merfolk_and_druids_retrace() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Deeproot Historian");
        let looter = graveyard(&mut g, 0, "Merfolk Looter");
        let elves = graveyard(&mut g, 0, "Llanowar Elves");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, 1, "Merfolk Looter");
        let spell = hand(&mut g, 0, "Divination");
        assert!(way(&g, looter).is_none(), "no land card to discard");
        let plains = hand(&mut g, 0, "Plains");
        assert!(way(&g, elves).is_some() && way(&g, bears).is_none() && way(&g, theirs).is_none());
        use_way(&mut g, looter);
        act(&mut g, Action::Cast(looter));
        settle(&mut g);
        assert_eq!(zone(&g, looter), Zone::Battlefield);
        assert_eq!([zone(&g, plains), zone(&g, spell)], [Zone::Graveyard, Zone::Hand]);
        // With a choice of land cards, only those.
        let mut lands = vec![hand(&mut g, 0, "Plains"), hand(&mut g, 0, "Forest")];
        use_way(&mut g, elves);
        let mut offered = picks(&g);
        offered.sort_by_key(|c| c.0);
        lands.sort_by_key(|c| c.0);
        assert_eq!(offered, lands);
    }
}

#[test]
fn elsha_casts_noncreature_spells_from_the_top_at_instant_speed() {
    for n in [2, 4] {
        let mut g = multi(n);
        let elsha = put(&mut g, 0, "Elsha of the Infinite");
        let bears = library(&mut g, 0, "Grizzly Bears");
        assert!(!castable(&g, bears));
        let own = hand(&mut g, 0, "Divination");
        let top = library(&mut g, 0, "Divination");
        assert!(can(&g, Action::Cast(top)) && can(&g, Action::Cast(own)));
        // During another player's turn: only the one on top has flash.
        advance(&mut g, |g| g.turn == 4 && g.pending == Pending::Priority(0));
        assert!(can(&g, Action::Cast(top)) && !can(&g, Action::Cast(own)));
        let cards = hand_len(&g, 0);
        act(&mut g, Action::Cast(top));
        assert!(!can(&g, Action::Cast(own)));
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), cards + 2);
        assert_eq!((g.power(elsha), g.toughness(elsha)), (4, 4), "prowess");
    }
}

/// "You may cast noncreature spells": playing a land isn't casting one (CR 116.2a), so a spell card's land
/// back stays where it is, unless lands may be played from there too.
#[test]
fn elsha_plays_no_land_from_the_top() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Elsha of the Infinite");
        let top = library(&mut g, 0, "Valakut Awakening // Valakut Stoneforge");
        let own = hand(&mut g, 0, "Valakut Awakening // Valakut Stoneforge");
        assert!(can(&g, Action::Cast(top)) && !can(&g, Action::PlayLand(top)));
        assert!(can(&g, Action::PlayLand(own)), "from hand, as before");
        put(&mut g, 0, "Oracle of Mul Daya");
        assert!(can(&g, Action::Cast(top)) && can(&g, Action::PlayLand(top)));
        act(&mut g, Action::PlayLand(top));
        assert_eq!(zone(&g, top), Zone::Battlefield);
    }
}

/// The same for the older cards that let creature spells be cast from there.
#[test]
fn vizier_of_the_menagerie_plays_no_land_from_the_top() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Vizier of the Menagerie");
        let top = library(&mut g, 0, "Boggart Trawler // Boggart Bog");
        assert!(can(&g, Action::Cast(top)) && !can(&g, Action::PlayLand(top)));
        let forest = library(&mut g, 0, "Forest");
        assert!(!castable(&g, forest));
    }
}

/// "Only the alternative characteristics are evaluated" (CR 716.3a): a creature card's Adventure is a
/// noncreature spell, with flash from there.
#[test]
fn elsha_casts_the_adventure_of_the_card_on_top() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Elsha of the Infinite");
        let own = hand(&mut g, 0, "Virtue of Loyalty // Ardenvale Fealty");
        let virtue = library(&mut g, 0, "Virtue of Loyalty // Ardenvale Fealty");
        assert!(can(&g, Action::Cast(virtue)) && can(&g, Action::CastOmen(virtue)));
        assert!(can(&g, Action::CastOmen(own)), "from hand, as before");
        let knight = library(&mut g, 0, "Foulmire Knight // Profane Insight");
        assert!(!can(&g, Action::CastOmen(virtue)), "not on top now");
        assert!(can(&g, Action::CastOmen(knight)) && !castable(&g, knight));
        let theirs = library(&mut g, 1, "Foulmire Knight // Profane Insight");
        assert!(!can(&g, Action::CastOmen(theirs)));
        advance(&mut g, |g| g.turn == 4 && g.pending == Pending::Priority(0));
        let (cards, lands) = (hand_len(&g, 0), tapped_lands(&g, 0));
        act(&mut g, Action::CastOmen(knight));
        settle(&mut g);
        assert_eq!((hand_len(&g, 0), tapped_lands(&g, 0)), (cards + 1, lands + 3));
        assert_eq!(zone(&g, knight), Zone::Exile, "on an adventure");
    }
}

#[test]
fn elsha_casts_the_noncreature_back_of_the_card_on_top() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Elsha of the Infinite");
        let birgi = library(&mut g, 0, "Birgi, God of Storytelling // Harnfel, Horn of Bounty");
        assert!(!can(&g, Action::Cast(birgi)), "a creature");
        assert!(can(&g, Action::CastModal(birgi, 1)));
        advance(&mut g, |g| g.turn == 4 && g.pending == Pending::Priority(0));
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::CastModal(birgi, 1));
        settle(&mut g);
        assert_eq!(
            (zone(&g, birgi), tapped_lands(&g, 0)),
            (Zone::Battlefield, lands + 5)
        );
        assert_eq!(g.def_of(birgi).name, "Harnfel, Horn of Bounty");
    }
}

#[test]
fn furious_rise_keeps_a_card_playable_until_it_exiles_another() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Furious Rise");
        let angel = put(&mut g, 0, "Serra Angel");
        let a = library(&mut g, 0, "Llanowar Elves");
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(zone(&g, a), Zone::Exile);
        assert!(castable(&g, a), "no end but another card");
        let b = library(&mut g, 0, "Forest");
        turn_of(&mut g, 3 + 2 * n as u32, 0);
        assert!(!castable(&g, a), "another card was exiled");
        assert!(can(&g, Action::PlayLand(b)));
        // Without a creature with power 4 it doesn't trigger, and the permission goes on.
        murder(&mut g, angel);
        let c = library(&mut g, 0, "Llanowar Elves");
        advance(&mut g, |g| g.step == Step::End);
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Library);
        g.players[0].library.pop();
        turn_of(&mut g, 3 + 3 * n as u32, 0);
        assert!(can(&g, Action::PlayLand(b)));
    }
}

#[test]
fn superior_foes_may_exile_and_each_copy_counts_for_itself() {
    let mut g = multi(4);
    put(&mut g, 0, "Superior Foes of Spider-Man");
    let a = library(&mut g, 0, "Llanowar Elves");
    let small = hand(&mut g, 0, "Divination");
    let mut declined = g.clone();
    cast_with(&mut declined, small, yes_or_first);
    assert_eq!(
        zone(&declined, a),
        Zone::Hand,
        "mana value 3: no trigger, just drawn"
    );
    let first_spell = hand(&mut g, 0, "Serra Angel");
    let mut no = g.clone();
    cast_with(&mut no, first_spell, no_or_first);
    assert_eq!(zone(&no, a), Zone::Library, "may");
    cast_with(&mut g, first_spell, yes_or_first);
    assert!(castable(&g, a));
    // Another creature with the same ability keeps its own card.
    let other = put(&mut g, 0, "Furious Rise");
    let b = library(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.step == Step::End && g.items.is_empty());
    settle(&mut g);
    assert_eq!((zone(&g, b), zone(&g, other)), (Zone::Exile, Zone::Battlefield));
    turn_of(&mut g, 7, 0);
    assert!(castable(&g, a) && castable(&g, b));
}

#[test]
fn unstable_amulet_burns_and_its_card_outlasts_it() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ironworks = put(&mut g, 0, "Krark-Clan Ironworks");
        let amulet = hand(&mut g, 0, "Unstable Amulet");
        cast_with(&mut g, amulet, first);
        assert_eq!(g.players[0].energy, 2);
        let before = life(&g);
        let top = library(&mut g, 0, "Llanowar Elves");
        act(&mut g, Action::Activate(amulet, 0));
        settle(&mut g);
        assert_eq!((zone(&g, top), g.players[0].energy), (Zone::Exile, 0));
        let mut gone = g.clone();
        sacrifice_to(&mut gone, ironworks, amulet);
        settle(&mut gone);
        assert!(castable(&gone, top), "still, after the Amulet left");
        act(&mut g, Action::Cast(top));
        settle(&mut g);
        let after: Vec<i32> = (0..n).map(|q| before[q] - (q > 0) as i32).collect();
        assert_eq!(life(&g), after);
    }
}

#[test]
fn reinterpret_casts_up_to_the_countered_spells_mana_value() {
    for n in [2, 4] {
        let mut g = multi(n);
        // X counts: {X}{B}{B} with X = 1 is 3.
        let drain = hand(&mut g, 0, "Exsanguinate");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let equal = hand(&mut g, 0, "Divination");
        let angel = hand(&mut g, 0, "Serra Angel");
        let reinterpret = hand(&mut g, 0, "Reinterpret");
        let before = life(&g);
        act(&mut g, Action::CastX(drain, 1));
        act(&mut g, Action::Cast(reinterpret));
        to_window(&mut g, vec![Target::Object(drain)]);
        assert_eq!(zone(&g, drain), Zone::Graveyard);
        assert!(can(&g, Action::Cast(bears)) && can(&g, Action::Cast(equal)));
        assert!(!can(&g, Action::Cast(angel)) && can(&g, Action::PassPriority));
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::Cast(bears));
        settle(&mut g);
        assert_eq!((zone(&g, bears), tapped_lands(&g, 0)), (Zone::Battlefield, lands));
        assert_eq!((zone(&g, equal), life(&g)), (Zone::Hand, before), "one spell");
    }
}

#[test]
fn extract_brain_lets_the_opponent_choose_what_you_see() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let bears = hand(&mut g, q, "Grizzly Bears");
        let angel = hand(&mut g, q, "Serra Angel");
        let forest = hand(&mut g, q, "Forest");
        let brain = hand(&mut g, 0, "Extract Brain");
        act(&mut g, Action::CastX(brain, 2));
        act(&mut g, Action::Target(Target::Player(q)));
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::Decide(q), "their choice");
        assert_eq!(picks(&g).len(), 3);
        act(&mut g, Action::Pick(angel));
        assert_eq!(picks(&g).len(), 2);
        act(&mut g, Action::Pick(forest));
        assert_eq!(g.pending, Pending::FreeCast(0));
        assert_eq!(
            g.legal_actions(),
            vec![Action::Cast(angel), Action::PassPriority],
            "nothing about the card not chosen, no land"
        );
        // The caster looks at all the chosen cards, the land too, and nobody else does.
        assert_eq!(g.cards_looked_at(0), vec![angel, forest]);
        for p in 1..n {
            assert!(g.cards_looked_at(p).is_empty());
        }
        // So a guess at what's hidden leaves both as they are for the caster, not the card not chosen.
        for _ in 0..12 {
            library(&mut g, q, "Sol Ring");
        }
        let guesses = |viewer: usize, c: ObjId| {
            let same = |seed: u64| {
                let mut h = g.clone();
                h.determinize(viewer, seed);
                h.obj(c).def == g.obj(c).def
            };
            (0..30).all(same)
        };
        assert!(guesses(0, forest) && guesses(0, angel) && !guesses(0, bears));
        if n == 4 {
            assert!(
                !guesses(1, forest) && !guesses(1, angel),
                "not revealed to the others"
            );
        }
        act(&mut g, Action::Cast(angel));
        settle(&mut g);
        assert_eq!((zone(&g, angel), g.obj(angel).controller), (Zone::Battlefield, 0));
        assert_eq!([zone(&g, bears), zone(&g, forest)], [Zone::Hand; 2]);
        assert_eq!(g.cards_looked_at(0), vec![forest], "still in that hand");
    }
}

#[test]
fn extract_brain_takes_a_whole_hand_without_asking() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let bears = hand(&mut g, q, "Grizzly Bears");
        let brain = hand(&mut g, 0, "Extract Brain");
        act(&mut g, Action::CastX(brain, 3));
        act(&mut g, Action::Target(Target::Player(q)));
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::FreeCast(0));
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Hand);
    }
}

#[test]
fn extract_brain_shows_lands_with_nothing_to_cast() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let forest = hand(&mut g, q, "Forest");
        let brain = hand(&mut g, 0, "Extract Brain");
        act(&mut g, Action::CastX(brain, 1));
        act(&mut g, Action::Target(Target::Player(q)));
        until_asked(&mut g);
        assert!(matches!(g.pending, Pending::Priority(_)), "no window");
        assert_eq!(g.cards_looked_at(0), vec![forest]);
    }
}

/// The game goes on for the others: nobody who left is asked, and seat 2 can still cast a spell.
fn goes_on_without_seat_0(g: &mut Game) {
    let there = |g: &Game| assert_ne!(g.pending.player(), Some(0), "{:?}", g.pending);
    let mut guard = 0;
    while !matches!(g.pending, Pending::Priority(_)) {
        there(g);
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        let a = first(g);
        act(g, a);
    }
    there(g);
    let shock = hand(g, 2, "Shock");
    advance(g, |g| g.pending == Pending::Priority(2));
    act(g, Action::Cast(shock));
    act(g, Action::Target(Target::Player(1)));
    run(g, |g| {
        there(g);
        first(g)
    });
    there(g);
    assert_eq!(g.players[1].life, 38);
    assert!(g.free_casts.is_empty());
    let ragavan = |&x: &ObjId| g.def_of(x).name == "First Mate Ragavan";
    assert!(!g.battlefield.iter().any(ragavan), "nobody is left to create it");
    let turn = g.turn;
    advance(g, |g| {
        there(g);
        g.turn > turn && g.step == Step::Main1
    });
}

/// CR 800.4a: the caster leaves while the opponent is choosing. With two players the game is over.
#[test]
fn extract_brains_caster_may_leave_before_the_cards_are_chosen() {
    for n in [2, 4] {
        let q = n / 2;
        for chosen in [0, 1] {
            let mut g = multi(n);
            let angel = hand(&mut g, q, "Serra Angel");
            let bears = hand(&mut g, q, "Grizzly Bears");
            hand(&mut g, q, "Forest");
            let brain = hand(&mut g, 0, "Extract Brain");
            act(&mut g, Action::CastX(brain, 2));
            act(&mut g, Action::Target(Target::Player(q)));
            until_asked(&mut g);
            assert_eq!(g.pending, Pending::Decide(q));
            if chosen == 1 {
                act(&mut g, Action::Pick(angel));
            }
            g.concede(0);
            assert_eq!(g.is_over(), n == 2);
            if n == 4 {
                goes_on_without_seat_0(&mut g);
                assert_eq!([zone(&g, angel), zone(&g, bears)], [Zone::Hand; 2]);
            }
        }
    }
}

/// The caster leaves while the window is open, or while choosing the free spell's target.
#[test]
fn a_caster_may_leave_with_the_window_open() {
    for n in [2, 4] {
        for casting in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Baral and Kari Zev");
            let bears = put(&mut g, 1, "Grizzly Bears");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            let murder = hand(&mut g, 0, "Murder");
            act(&mut g, Action::Cast(murder));
            act(&mut g, Action::Target(Target::Object(bears)));
            until_asked(&mut g);
            assert_eq!(g.pending, Pending::FreeCast(0));
            if casting {
                act(&mut g, Action::Cast(bolt));
                assert_eq!(g.pending, Pending::ChooseTarget(0));
            }
            g.concede(0);
            assert_eq!(g.is_over(), n == 2);
            if n == 4 {
                goes_on_without_seat_0(&mut g);
                assert_eq!(zone(&g, bears), Zone::Battlefield, "Murder left with its caster");
            }
        }
    }
}

#[test]
fn boltbender_turned_up_may_redirect_each_other_spell_and_ability() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let bender = hand(&mut g, 0, "Boltbender");
        act(&mut g, Action::CastAlternative(bender));
        settle(&mut g);
        assert!(g.obj(bender).face_down);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let shock = hand(&mut g, 0, "Shock");
        let before = life(&g);
        for c in [bolt, shock] {
            act(&mut g, Action::Cast(c));
            act(&mut g, Action::Target(Target::Player(0)));
        }
        act(&mut g, Action::Activate(bender, 0));
        assert!(!g.obj(bender).face_down);
        // The trigger resolves first: the Shock on top is asked about, then the Bolt.
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::Decide(0));
        assert!(can(&g, Action::No) && !can(&g, Action::Target(Target::Player(0))));
        let mut kept = g.clone();
        act(&mut g, Action::Target(Target::Player(q)));
        assert_eq!(g.pending, Pending::Decide(0));
        act(&mut g, Action::Target(Target::Player(q)));
        settle(&mut g);
        let mut want = before.clone();
        want[q] -= 5;
        assert_eq!(life(&g), want);
        // Any number: only the second.
        act(&mut kept, Action::No);
        act(&mut kept, Action::Target(Target::Player(q)));
        settle(&mut kept);
        let mut want = before.clone();
        want[0] -= 2;
        want[q] -= 3;
        assert_eq!(life(&kept), want);
    }
}

#[test]
fn geode_golem_casts_your_commander_for_its_tax() {
    for n in [2, 4] {
        let mut g = multi(n);
        let golem = put(&mut g, 0, "Geode Golem");
        let bello = g.commanders[0].unwrap();
        g.objects[bello.0 as usize].command_zone_casts = 1;
        assert_eq!(zone(&g, bello), Zone::Command);
        attack(&mut g, golem, n - 1);
        let mut guard = 0;
        while !matches!(g.pending, Pending::FreeCast(0)) {
            guard += 1;
            assert!(guard < 100, "no window: {:?}", g.pending);
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        assert_eq!(g.legal_actions(), vec![Action::Cast(bello), Action::PassPriority]);
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::Cast(bello));
        assert_eq!(tapped_lands(&g, 0), lands + 2, "the tax is an additional cost");
        settle(&mut g);
        assert_eq!(zone(&g, bello), Zone::Battlefield);
        assert_eq!(g.obj(bello).command_zone_casts, 2);
    }
}

#[test]
fn halo_forager_pays_x_then_targets_a_card_with_that_mana_value() {
    for n in [2, 4] {
        let mut g = multi(n);
        let three = graveyard(&mut g, n - 1, "Divination");
        let one = graveyard(&mut g, 0, "Shock");
        graveyard(&mut g, 0, "Vampire Nighthawk");
        let forager = hand(&mut g, 0, "Halo Forager");
        act(&mut g, Action::Cast(forager));
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::Decide(0));
        assert!(can(&g, Action::No) && can(&g, Action::Mode(1)));
        let mut declined = g.clone();
        act(&mut declined, Action::No);
        settle(&mut declined);
        assert_eq!(zone(&declined, three), Zone::Graveyard);
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::Mode(3));
        assert_eq!(tapped_lands(&g, 0), lands + 3);
        until_asked(&mut g);
        assert_eq!(object_targets(&g), vec![three], "chosen after the payment");
        act(&mut g, Action::Target(Target::Object(three)));
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::FreeCast(0));
        let cards = hand_len(&g, 0);
        act(&mut g, Action::Cast(three));
        settle(&mut g);
        assert_eq!(tapped_lands(&g, 0), lands + 3, "for no more mana");
        assert_eq!(hand_len(&g, 0), cards + 2);
        assert_eq!([zone(&g, three), zone(&g, one)], [Zone::Exile, Zone::Graveyard]);
    }
}

#[test]
fn hildibrand_returns_as_an_adventure_until_the_end_of_your_next_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let hildibrand = put(&mut g, 0, "Hildibrand Manderville // Gentleman's Rise");
        murder(&mut g, hildibrand);
        assert_eq!(zone(&g, hildibrand), Zone::Graveyard);
        assert!(!castable(&g, hildibrand), "only as an Adventure");
        // An instant: also on another player's turn.
        advance(&mut g, |g| g.turn == 4 && g.pending == Pending::Priority(0));
        assert!(can(&g, Action::CastOmen(hildibrand)));
        let mut late = g.clone();
        turn_of(&mut late, 3 + n as u32, 0);
        assert!(can(&late, Action::CastOmen(hildibrand)), "your next turn");
        advance(&mut late, |g| {
            g.turn == 4 + n as u32 && g.pending == Pending::Priority(0)
        });
        assert!(!can(&late, Action::CastOmen(hildibrand)), "it ended");
        act(&mut g, Action::CastOmen(hildibrand));
        settle(&mut g);
        assert_eq!(zone(&g, hildibrand), Zone::Exile);
        let zombie = tokens(&g, 0, "Zombie");
        assert_eq!(zombie.len(), 1);
        assert_eq!(g.power(zombie[0]), 2);
        turn_of(&mut g, 3 + n as u32, 0);
        act(&mut g, Action::Cast(hildibrand));
        settle(&mut g);
        assert_eq!((g.power(zombie[0]), g.toughness(zombie[0])), (3, 3));
        assert_eq!(g.power(hildibrand), 2, "tokens only");
    }
}

#[test]
fn baral_and_kari_zev_cast_a_lesser_spell_of_a_shared_type_or_get_ragavan() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Baral and Kari Zev");
        let first = hand(&mut g, 0, "Harmonize"); // {2}{G}{G} sorcery
        let lesser = hand(&mut g, 0, "Divination"); // 3, sorcery
        let other = hand(&mut g, 0, "Syphon Soul"); // 3, sorcery
        let instant = hand(&mut g, 0, "Lightning Bolt");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(first));
        until_asked(&mut g);
        let mut declined = g.clone();
        // While the first spell is still on the stack, among sorceries of mana value 3 or less.
        assert_eq!((g.pending, zone(&g, first)), (Pending::FreeCast(0), Zone::Stack));
        assert!(can(&g, Action::Cast(lesser)) && can(&g, Action::Cast(other)));
        assert!(
            !castable(&g, instant) && !castable(&g, bears),
            "no shared card type"
        );
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::Cast(lesser));
        settle(&mut g);
        assert_eq!(tapped_lands(&g, 0), lands, "without paying");
        assert_eq!((zone(&g, lesser), zone(&g, other)), (Zone::Graveyard, Zone::Hand));
        assert!(tokens(&g, 0, "First Mate Ragavan").is_empty(), "they did");

        act(&mut declined, Action::PassPriority);
        let made = |g: &Game| tokens(g, 0, "First Mate Ragavan");
        assert_eq!(made(&declined).len(), 1, "before the first spell resolves");
        assert_eq!(zone(&declined, first), Zone::Stack);
        let ragavan = made(&declined)[0];
        assert!(declined.keywords(ragavan).has(Keywords::HASTE));
        settle(&mut declined);
        // Not the second one that turn; the first one on another player's turn, yes.
        act(&mut declined, Action::Cast(instant));
        run(&mut declined, pick(vec![Target::Player(n - 1)]));
        assert_eq!(made(&declined), vec![ragavan]);
        next_turn(&mut declined);
        assert!(!declined.keywords(ragavan).has(Keywords::HASTE));
    }
}

/// "Lesser", not equal; with nothing to cast there's no window, just the token.
#[test]
fn baral_and_kari_zev_with_no_lesser_spell_make_ragavan_on_any_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Baral and Kari Zev");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let same = hand(&mut g, 0, "Shock"); // 1 as well
        advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(n - 1)));
        while tokens(&g, 0, "First Mate Ragavan").is_empty() {
            assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
            act(&mut g, Action::PassPriority);
        }
        assert_eq!((zone(&g, bolt), zone(&g, same)), (Zone::Stack, Zone::Hand));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "First Mate Ragavan").len(), 1);
    }
}

/// The half being cast is what's compared (CR 716.3a): Profane Insight, a {2}{B} instant, not the creature
/// card it's on.
#[test]
fn a_free_spell_from_hand_may_be_an_adventure() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Baral and Kari Zev");
        let knight = hand(&mut g, 0, "Foulmire Knight // Profane Insight");
        let drain = hand(&mut g, 0, "Exsanguinate"); // {X}{B}{B} sorcery
        let hold = g.clone();
        act(&mut g, Action::CastX(drain, 2)); // 4, but a sorcery
        run(&mut g, first);
        assert_eq!(
            tokens(&g, 0, "First Mate Ragavan").len(),
            1,
            "no shared card type"
        );

        let mut g = hold;
        let reinterpret = hand(&mut g, 0, "Reinterpret"); // {2}{U}{R} instant, 4
        act(&mut g, Action::CastX(drain, 1));
        // The trigger for the sorcery first: nothing to cast with it.
        while tokens(&g, 0, "First Mate Ragavan").is_empty() {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(reinterpret)); // counters mana value 3
        to_window(&mut g, vec![Target::Object(drain)]);
        assert!(can(&g, Action::Cast(knight)) && can(&g, Action::CastOmen(knight)));
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::CastOmen(knight));
        settle(&mut g);
        assert_eq!((zone(&g, knight), tapped_lands(&g, 0)), (Zone::Exile, lands));
    }
}

/// A lane card far from play turns the hooks on; the same game offers the same choices without it.
#[test]
fn games_without_these_cards_stay_the_same() {
    let play = |extra: &str, n: usize| {
        let mut g = multi(n);
        g.add_card(0, cid(extra), Zone::Exile);
        for p in 0..n {
            for name in ["Lightning Bolt", "Divination", "Grizzly Bears", "Syphon Soul"] {
                hand(&mut g, p, name);
            }
            graveyard(&mut g, p, "Merfolk Looter");
        }
        let mut seen = Vec::new();
        for k in 0..400 {
            if g.is_over() {
                break;
            }
            let legal = g.legal_actions();
            let a = legal[(k * 7 + 3) % legal.len()];
            seen.push((format!("{legal:?}"), life(&g)));
            act(&mut g, a);
        }
        (g.w4permit.on, seen)
    };
    for n in [2, 4] {
        let (off, without) = play("Serra Angel", n);
        let (on, with) = play("Elsha of the Infinite", n);
        assert!(!off && on);
        assert!(without == with);
    }
}
