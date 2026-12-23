//! Cards push 4, lane borrow: "has all activated abilities of ...". Scripts in
//! src/scripts/w4_c_borrow.rs, engine in bolt-core game/w4c_borrow.rs. Helpers copied from w4_c_p2b.rs.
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
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, When, Zone,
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

#[test]
fn every_lane_w4_c_borrow_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_BORROW_SCRIPTED {
        supported(name);
    }
}

// ---- Helpers ----

/// The opponent of seat 0 a test looks at: the only one, or seat 2, who isn't next to seat 0.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn to_attackers(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
}

/// Attacks with `attackers`, each at the player given, from the active player's main phase.
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    to_attackers(g);
    for &(c, q) in attackers {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Passes through combat (no blocks) to the second main phase.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && matches!(g.pending, Pending::Priority(_))
    });
}

fn power(g: &Game, c: ObjId) -> i32 {
    g.power(c)
}

/// The activated abilities `c` can use now.
fn usable(g: &Game, c: ObjId) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Activate(x, n) if x == c => Some(n),
            _ => None,
        })
        .collect()
}

/// Passes until seat `p` has priority.
fn until_priority(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
}

/// `multi`, with no lands but `lands` of seat 0's.
fn poor(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    g.multi_combat = n > 2;
    for l in lands {
        put(&mut g, 0, l);
    }
    g
}

/// The activated abilities `c` can use now whose effects, printed, have `text`.
fn usable_with(g: &Game, c: ObjId, text: &str) -> Vec<usize> {
    let mut v = usable(g, c);
    v.retain(|&n| format!("{:?}", g.activated_of(c, n).ability.effects).contains(text));
    v
}

fn can_draw(g: &Game, c: ObjId) -> bool {
    !usable_with(g, c, "Draw").is_empty()
}

/// Activates `c`'s one ability with `text`, and resolves everything (targets from `at`).
fn use_it(g: &mut Game, c: ObjId, text: &str, at: Vec<Target>) {
    let v = usable_with(g, c, text);
    assert_eq!(v.len(), 1, "{text}: {v:?}");
    act(g, Action::Activate(c, v[0]));
    run(g, pick(at));
}

/// Moves `c` to its owner's graveyard by having seat 0 cast Murder on it.
fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(vec![obj(c)]));
    assert_ne!(g.obj(c).zone, Zone::Battlefield);
}

fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let w = put(g, p, name);
    g.objects[w.0 as usize].loyalty = loyalty;
    w
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// The colors and {C} in seat 0's pool.
fn pool(g: &Game) -> (usize, usize) {
    let p = &g.players[0].pool;
    (
        p.iter().filter(|m| m.colors.iter().any(|&c| c)).count(),
        p.iter().filter(|m| m.colorless).count(),
    )
}

// ---- Manascape Refractor ----

#[test]
fn manascape_refractor_uses_every_lands_abilities_as_its_own() {
    for n in [2, 4] {
        // Islands only: {2}{R} is paid with blue mana, "as though it were mana of any color".
        let mut g = poor(n, &["Island", "Island", "Island", "Island"]);
        let gorge = put(&mut g, far(n), "Shivan Gorge"); // any player's land
        let r = put(&mut g, 0, "Manascape Refractor");
        let before = life(&g);
        use_it(&mut g, r, "Damage", vec![]);
        for q in 0..n {
            assert_eq!(
                life(&g)[q],
                before[q] - i32::from(q != 0),
                "each opponent of its controller"
            );
        }
        assert!(g.obj(r).tapped && !g.obj(gorge).tapped, "it taps itself");
        assert!(usable(&g, r).is_empty());
    }
}

#[test]
fn manascape_refractor_enters_tapped_and_makes_the_lands_mana() {
    for n in [2, 4] {
        let mut g = poor(n, &["Island", "Island", "Island"]);
        let r = hand(&mut g, 0, "Manascape Refractor");
        cast_with(&mut g, r, first);
        assert!(g.obj(r).tapped);
        g.objects[r.0 as usize].tapped = false;
        // Every other mana source is tapped: a blue spell is paid for with the Refractor.
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        settle(&mut g);
        assert!(!can(&g, Action::Cast(bolt)), "no Mountain anywhere");
        put(&mut g, 1, "Mountain");
        assert!(can(&g, Action::Cast(bolt)), "an opponent's Mountain is enough");
        let before = life(&g)[1];
        act(&mut g, Action::Cast(bolt));
        run(&mut g, pick(vec![Target::Player(1)]));
        assert_eq!(life(&g)[1], before - 3);
        assert!(g.obj(r).tapped);
    }
}

#[test]
fn a_borrowed_mana_ability_costs_and_makes_what_the_lands_does() {
    for n in [2, 4] {
        // Karplusan Forest: 1 damage for a color, none for {C}.
        let mut g = poor(n, &[]);
        let r = put(&mut g, 0, "Manascape Refractor");
        let forest = put(&mut g, 1, "Karplusan Forest");
        let mut plain = g.clone();
        use_it(&mut g, r, "Colored", vec![]);
        assert_eq!((life(&g)[0], pool(&g)), (39, (1, 0)));
        assert!(g.obj(r).tapped && !g.obj(forest).tapped);
        assert_eq!(g.players[0].pool[0].colors, [false, false, false, true, true]);
        use_it(&mut plain, r, "Colorless", vec![]);
        assert_eq!((life(&plain)[0], pool(&plain)), (40, (0, 1)));
        // Gaea's Cradle counts the creatures of the one who taps.
        let mut g = poor(n, &[]);
        let r = put(&mut g, 0, "Manascape Refractor");
        put(&mut g, 1, "Gaea's Cradle");
        put(&mut g, 1, "Grizzly Bears");
        assert!(usable(&g, r).is_empty(), "no creature, no mana");
        for _ in 0..3 {
            put(&mut g, 0, "Grizzly Bears");
        }
        use_it(&mut g, r, "TapAs", vec![]);
        assert_eq!(pool(&g), (3, 0));
    }
}

#[test]
fn an_ability_on_the_stack_stays_when_its_land_leaves() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Wasteland");
        let gorge = put(&mut g, 1, "Shivan Gorge");
        let r = put(&mut g, 0, "Manascape Refractor");
        let k = usable_with(&g, r, "Damage")[0];
        let before = life(&g);
        act(&mut g, Action::Activate(r, k));
        let w = usable_with(&g, mine, "Destroy")[0];
        act(&mut g, Action::Activate(mine, w));
        act(&mut g, Action::Target(obj(gorge)));
        settle(&mut g);
        assert_eq!(g.obj(gorge).zone, Zone::Graveyard);
        assert_eq!(life(&g)[1], before[1] - 1, "it resolved all the same (CR 113.7a)");
        // Later it's gone.
        g.objects[r.0 as usize].tapped = false;
        settle(&mut g);
        assert!(usable_with(&g, r, "Damage").is_empty());
    }
}

// ---- Exiled cards ----

#[test]
fn dark_impostor_has_what_it_exiled() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let imp = put(&mut g, 0, "Dark Impostor");
        let mage = put(&mut g, far(n), "Azure Mage");
        assert!(
            !can_draw(&g, imp),
            "a creature on the battlefield isn't exiled with it"
        );
        use_it(&mut g, imp, "ExileSlots", vec![obj(mage)]);
        assert_eq!((g.obj(mage).zone, power(&g, imp)), (Zone::Exile, 3));
        let before = hand_size(&g, 0);
        use_it(&mut g, imp, "Draw", vec![]);
        assert_eq!(hand_size(&g, 0), before + 1);
        // Another Impostor exiled nothing.
        let other = put(&mut g, 0, "Dark Impostor");
        assert!(!can_draw(&g, other));
        // It becomes a new object: the card is exiled with the old one (CR 400.7).
        assert!(can_draw(&g, imp));
        murder(&mut g, imp);
        assert_eq!(g.obj(mage).zone, Zone::Exile);
        let back = hand(&mut g, 0, "Reanimate");
        cast_with(&mut g, back, pick(vec![obj(imp)]));
        assert_eq!(g.obj(imp).zone, Zone::Battlefield, "the same card");
        assert!(!can_draw(&g, imp));
    }
}

#[test]
fn steward_of_the_harvest_gives_your_creatures_the_lands_abilities() {
    for n in [2, 4] {
        let mut g = multi(n);
        let gorge = graveyard(&mut g, 0, "Shivan Gorge");
        let forest = graveyard(&mut g, 0, "Karplusan Forest");
        let theirs = graveyard(&mut g, 1, "Shivan Gorge");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let foe = put(&mut g, 1, "Grizzly Bears");
        let s = hand(&mut g, 0, "Steward of the Harvest");
        cast_with(&mut g, s, pick(vec![obj(gorge), obj(forest)]));
        assert_eq!(
            (g.obj(gorge).zone, g.obj(forest).zone),
            (Zone::Exile, Zone::Exile)
        );
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
        assert!(usable(&g, s).is_empty(), "summoning sick: they all have {{T}}");
        assert!(g.def_of(foe).activated.is_empty());
        let before = life(&g)[1];
        use_it(&mut g, bears, "Damage", vec![]);
        assert_eq!(life(&g)[1], before - 1);
        assert!(g.obj(bears).tapped);
        murder(&mut g, s);
        g.objects[bears.0 as usize].tapped = false;
        assert!(usable(&g, bears).is_empty(), "without the Steward they have none");
    }
}

#[test]
fn rex_has_the_abilities_of_cards_with_brain_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let rex = put(&mut g, 0, "Rex, Cyber-Hound");
        let mage = graveyard(&mut g, far(n), "Azure Mage");
        assert!(usable_with(&g, rex, "ExileSlots").is_empty(), "no energy");
        let library = g.players[far(n)].library.len();
        attack(&mut g, &[(rex, far(n))]);
        finish_combat(&mut g);
        assert_eq!(g.players[0].energy, 2);
        assert_eq!(g.players[far(n)].library.len(), library - 2);
        use_it(&mut g, rex, "ExileSlots", vec![obj(mage)]);
        assert_eq!((g.obj(mage).zone, g.players[0].energy), (Zone::Exile, 0));
        let before = hand_size(&g, 0);
        use_it(&mut g, rex, "Draw", vec![]);
        assert_eq!(hand_size(&g, 0), before + 1);
        // "All cards in exile with brain counters on them": another Rex has it too.
        let theirs = put(&mut g, 1, "Rex, Cyber-Hound");
        assert!(g.def_of(theirs).activated.len() > 1);
    }
}

#[test]
fn mairsil_uses_each_caged_ability_once_each_turn() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let mage = hand(&mut g, 0, "Azure Mage");
        let staff = graveyard(&mut g, 0, "Staff of Domination");
        let theirs = graveyard(&mut g, 1, "Azure Mage");
        let m = hand(&mut g, 0, "Mairsil, the Pretender");
        let mut offered = Vec::new();
        cast_with(&mut g, m, |g| {
            offered = g.legal_actions();
            Action::Pick(mage)
        });
        assert!(offered.contains(&Action::Pick(staff)) && offered.contains(&Action::No));
        assert!(!offered.contains(&Action::Pick(theirs)));
        assert_eq!(g.obj(mage).zone, Zone::Exile);
        let before = hand_size(&g, 0);
        use_it(&mut g, m, "Draw", vec![]);
        assert_eq!(hand_size(&g, 0), before + 1);
        assert!(!can_draw(&g, m), "once each turn");
        // The limit is Mairsil's own: a second one, of an opponent, has nothing ("cards you own").
        let other = put(&mut g, 1, "Mairsil, the Pretender");
        assert!(g.def_of(other).activated.is_empty());
        let next = g.turn + n as u32;
        turn_of(&mut g, next, 0);
        assert!(can_draw(&g, m), "a new turn");
    }
}

/// Mairsil, there since before this turn, with `cards` caged as its triggers would have.
fn mairsil_with(g: &mut Game, cards: &[&str]) -> ObjId {
    for c in cards {
        let c = g.add_card(0, cid(c), Zone::Exile);
        let zcc = g.obj(c).zcc;
        g.w4cb.counters.push((c, zcc, "cage"));
    }
    put(g, 0, "Mairsil, the Pretender")
}

#[test]
fn mairsil_uses_a_caged_mana_ability_once_each_turn() {
    for n in [2, 4] {
        let mut g = poor(n, &[]);
        let m = mairsil_with(&mut g, &["Llanowar Elves"]);
        let k = usable(&g, m);
        assert_eq!(k.len(), 1, "{{T}}: Add {{G}}");
        act(&mut g, Action::Activate(m, k[0]));
        assert_eq!((pool(&g), g.obj(m).tapped), ((1, 0), true));
        // Untapped, it still can't: not by itself, nor to pay for a spell.
        g.objects[m.0 as usize].tapped = false;
        g.players[0].pool.clear();
        settle(&mut g);
        assert!(usable(&g, m).is_empty());
        let elf = hand(&mut g, 0, "Llanowar Elves");
        assert!(!can(&g, Action::Cast(elf)));
        let next = g.turn + n as u32;
        turn_of(&mut g, next, 0);
        assert_eq!(usable(&g, m), k, "a new turn");
    }
}

#[test]
fn a_caged_ability_for_one_of_several_colors_has_one_limit() {
    for n in [2, 4] {
        // Gilded Lotus: "{T}: Add three mana of any one color."
        let mut g = poor(n, &[]);
        let m = mairsil_with(&mut g, &["Gilded Lotus", "Llanowar Elves", "Llanowar Elves"]);
        let k = usable(&g, m);
        assert_eq!(k.len(), 7, "five colors, and two Elves");
        act(&mut g, Action::Activate(m, k[1]));
        assert_eq!(pool(&g), (3, 0));
        g.objects[m.0 as usize].tapped = false;
        settle(&mut g);
        let left = usable(&g, m);
        assert_eq!(
            left,
            k[5..],
            "the Lotus is used up in every color, the Elves aren't"
        );
        act(&mut g, Action::Activate(m, left[0]));
        g.objects[m.0 as usize].tapped = false;
        settle(&mut g);
        assert_eq!(
            usable(&g, m),
            left[1..],
            "each Elves card's ability is another one"
        );
    }
}

#[test]
fn mairsil_may_exile_nothing() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mage = hand(&mut g, 0, "Azure Mage");
        let m = hand(&mut g, 0, "Mairsil, the Pretender");
        cast_with(&mut g, m, |_| Action::No);
        assert_eq!(g.obj(mage).zone, Zone::Hand);
        assert!(usable(&g, m).is_empty());
    }
}

#[test]
fn idris_has_the_artifacts_abilities_and_its_mana_value() {
    for n in [2, 4] {
        let mut g = multi(n);
        let res = put(&mut g, 0, "Aetherflux Reservoir"); // mana value 4
        let theirs = put(&mut g, 1, "Staff of Domination");
        let idris = hand(&mut g, 0, "Idris, Soul of the TARDIS");
        cast_with(&mut g, idris, |g| {
            assert!(!can(g, Action::Pick(theirs)) && !can(g, Action::No));
            Action::Pick(res)
        });
        assert_eq!(g.obj(res).zone, Zone::Exile);
        assert_eq!((power(&g, idris), g.toughness(idris)), (7, 7));
        // Its trigger: 1 life for each spell cast this turn, this the second.
        let before = life(&g)[0];
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bears, first);
        assert_eq!(life(&g)[0], before + 2);
        // "Pay 50 life: This deals 50 damage to any target": Idris does.
        g.players[0].life = 60;
        g.players[far(n)].life = 100;
        use_it(&mut g, idris, "Damage", vec![Target::Player(far(n))]);
        assert_eq!((life(&g)[0], life(&g)[far(n)]), (10, 50));
        assert_eq!(g.obj(idris).zone, Zone::Battlefield);
        // When it leaves, the artifact comes back.
        murder(&mut g, idris);
        let back = named(&g, 0, "Aetherflux Reservoir");
        assert_eq!(back.len(), 1);
    }
}

#[test]
fn idris_with_two_exiled_artifacts_has_both() {
    // Panharmonicon: the imprint ability triggers twice, and "the exiled card" is each of the two
    // (CR 607.3).
    for n in [2, 4] {
        for second in ["Staff of Domination", "Aetherflux Reservoir"] {
            let mut g = multi(n);
            put(&mut g, 0, "Panharmonicon");
            let res = put(&mut g, 0, "Aetherflux Reservoir"); // mana value 4
            let other = put(&mut g, 0, second); // mana value 3, or 4
            let idris = hand(&mut g, 0, "Idris, Soul of the TARDIS");
            let mut asked = 0;
            cast_with(&mut g, idris, |g| {
                let pick = [res, other].map(Action::Pick).into_iter().find(|&a| can(g, a));
                asked += usize::from(pick.is_some());
                pick.unwrap_or_else(|| first(g))
            });
            assert_eq!(asked, 2);
            assert_eq!((g.obj(res).zone, g.obj(other).zone), (Zone::Exile, Zone::Exile));
            let twins = second == "Aetherflux Reservoir";
            assert_eq!(power(&g, idris), if twins { 3 + 4 + 4 } else { 3 + 4 + 3 });
            assert_eq!(usable_with(&g, idris, "Draw").len(), usize::from(!twins));
            // The second spell this turn: 2 life for each Reservoir.
            let before = life(&g)[0];
            let bears = hand(&mut g, 0, "Grizzly Bears");
            cast_with(&mut g, bears, first);
            assert_eq!(life(&g)[0], before + if twins { 4 } else { 2 });
            g.players[0].life = 60;
            assert_eq!(usable_with(&g, idris, "Damage").len(), 1);
            // Both come back.
            murder(&mut g, idris);
            assert_eq!(
                named(&g, 0, "Aetherflux Reservoir").len(),
                if twins { 2 } else { 1 }
            );
            assert_eq!(named(&g, 0, second).len(), if twins { 2 } else { 1 });
        }
    }
}

#[test]
fn agathas_soul_cauldron_shares_what_it_exiled_and_any_mana_pays() {
    for n in [2, 4] {
        // Azure Mage's {3}{U} with Forests only.
        let mut g = poor(n, &["Forest"; 4]);
        let c = put(&mut g, 0, "Agatha's Soul Cauldron");
        let mage = graveyard(&mut g, 1, "Azure Mage");
        let shock = graveyard(&mut g, 1, "Lightning Bolt");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let plain = put(&mut g, 0, "Grizzly Bears");
        assert!(!can_draw(&g, bears));
        use_it(&mut g, c, "ExileThenIfCreature", vec![obj(mage), obj(bears)]);
        assert_eq!((g.obj(mage).zone, g.obj(bears).counters), (Zone::Exile, 1));
        assert!(can_draw(&g, bears) && !can_draw(&g, plain));
        let before = hand_size(&g, 0);
        use_it(&mut g, bears, "Draw", vec![]);
        assert_eq!(hand_size(&g, 0), before + 1);
        // A card that's no creature: exiled, no counter.
        g.objects[c.0 as usize].tapped = false;
        use_it(&mut g, c, "ExileThenIfCreature", vec![obj(shock), obj(plain)]);
        assert_eq!((g.obj(shock).zone, g.obj(plain).counters), (Zone::Exile, 0));
    }
}

#[test]
fn the_cauldrons_any_mana_pays_for_part_of_the_phyrexian_pips() {
    for n in [2, 4] {
        // Tekuthal's {1}{U/P}{U/P} with two Plains and 3 life: one pip with white mana, "as though it
        // were mana of any color", and one with 2 life is the only way.
        let mut g = poor(n, &["Plains"; 2]);
        let bears = put(&mut g, 0, "Grizzly Bears");
        g.objects[bears.0 as usize].counters = 3;
        g.players[0].life = 3;
        let tek = put(&mut g, 0, "Tekuthal, Inquiry Dominus");
        assert!(usable(&g, tek).is_empty(), "no blue mana");
        put(&mut g, 0, "Agatha's Soul Cauldron");
        act(&mut g, Action::Activate(tek, 0));
        for _ in 0..3 {
            act(&mut g, Action::Pick(bears));
        }
        settle(&mut g);
        assert_eq!((life(&g)[0], g.obj(bears).counters), (1, 0));
        assert!(named(&g, 0, "Plains").iter().all(|&x| g.obj(x).tapped));
    }
}

#[test]
fn a_counter_paid_for_a_borrowed_ability_is_the_borrowers() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = put(&mut g, 0, "Agatha's Soul Cauldron");
        let ballista = graveyard(&mut g, 0, "Walking Ballista");
        let bears = put(&mut g, 0, "Grizzly Bears");
        use_it(&mut g, c, "ExileThenIfCreature", vec![obj(ballista), obj(bears)]);
        assert_eq!(power(&g, bears), 3);
        let before = life(&g)[1];
        use_it(&mut g, bears, "Damage", vec![Target::Player(1)]);
        assert_eq!(
            life(&g)[1],
            before - 1,
            "it resolves though the Bears have it no more"
        );
        assert_eq!((g.obj(bears).counters, power(&g, bears)), (0, 2));
        assert!(usable(&g, bears).is_empty(), "no counter: the ability is gone");
    }
}

// ---- Grell Philosopher ----

#[test]
fn grell_philosopher_borrows_an_artifact_until_end_of_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let staff = put(&mut g, far(n), "Staff of Domination");
        let mine = put(&mut g, 0, "Staff of Domination");
        let grell = hand(&mut g, 0, "Grell Philosopher");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let mut offered = Vec::new();
        cast_with(&mut g, grell, |g| {
            offered = object_targets(g);
            Action::Target(obj(staff))
        });
        assert!(offered.contains(&staff) && !offered.contains(&mine));
        assert_eq!(g.def_of(grell).activated.len(), 5);
        assert!(g.def_of(bears).activated.is_empty(), "no Horror");
        // It's an ability of the Philosopher: "Untap this artifact" untaps the Philosopher.
        g.objects[grell.0 as usize].tapped = true;
        use_it(&mut g, grell, "UntapSelf", vec![]);
        assert!(!g.obj(grell).tapped);
        // What it gained stays when the artifact leaves (CR 611.2c), until end of turn.
        let wreck = hand(&mut g, 0, "Disenchant");
        cast_with(&mut g, wreck, pick(vec![obj(staff)]));
        assert_eq!(g.obj(staff).zone, Zone::Graveyard);
        assert!(!usable_with(&g, grell, "UntapSelf").is_empty());
        turn_of(&mut g, 4, 1);
        until_priority(&mut g, 0);
        assert!(usable(&g, grell).is_empty());
    }
}

#[test]
fn blue_mana_pays_for_any_color_of_what_the_philosopher_gained() {
    for n in [2, 4] {
        for (land, pays) in [("Island", true), ("Forest", false)] {
            let mut g = poor(n, &["Island"; 3]);
            let capsule = put(&mut g, 1, "Executioner's Capsule"); // {1}{B}, {T}, sacrifice
            let bears = put(&mut g, 1, "Grizzly Bears");
            let grell = hand(&mut g, 0, "Grell Philosopher");
            cast_with(&mut g, grell, pick(vec![obj(capsule)]));
            g.objects[grell.0 as usize].since_turn = 0; // {T}
            put(&mut g, 0, land);
            put(&mut g, 0, "Forest");
            let k = usable_with(&g, grell, "Destroy");
            assert_eq!(!k.is_empty(), pays, "{land}");
            if pays {
                act(&mut g, Action::Activate(grell, k[0]));
                run(&mut g, pick(vec![obj(bears)]));
                assert_eq!(g.obj(bears).zone, Zone::Graveyard);
                assert_eq!(
                    g.obj(grell).zone,
                    Zone::Graveyard,
                    "\"sacrifice this\" is the Philosopher"
                );
                assert_eq!(g.obj(capsule).zone, Zone::Battlefield);
            }
        }
    }
}

// ---- Graveyards ----

#[test]
fn trazyn_has_the_abilities_of_artifact_cards_in_your_graveyard() {
    for n in [2, 4] {
        let mut g = multi(n);
        let t = put(&mut g, 0, "Trazyn the Infinite");
        graveyard(&mut g, 1, "Staff of Domination");
        graveyard(&mut g, 0, "Azure Mage"); // no artifact
        assert!(usable(&g, t).is_empty());
        let staff = graveyard(&mut g, 0, "Staff of Domination");
        let before = hand_size(&g, 0);
        use_it(&mut g, t, "Draw", vec![]);
        assert_eq!(hand_size(&g, 0), before + 1);
        assert!(g.obj(t).tapped && g.obj(staff).zone == Zone::Graveyard);
        // Dimir Signet: {1}, {T}: Add {U}{B}.
        g.objects[t.0 as usize].tapped = false;
        graveyard(&mut g, 0, "Dimir Signet");
        use_it(&mut g, t, "Add(", vec![]);
        assert_eq!(pool(&g), (2, 0));
    }
}

#[test]
fn trazyn_sacrifices_itself_for_a_lotus_petal() {
    for n in [2, 4] {
        let mut g = poor(n, &[]);
        let t = put(&mut g, 0, "Trazyn the Infinite");
        let petal = graveyard(&mut g, 0, "Lotus Petal");
        use_it(&mut g, t, "TapAs", vec![]);
        assert_eq!(pool(&g), (1, 0));
        assert_eq!(
            (g.obj(t).zone, g.obj(petal).zone),
            (Zone::Graveyard, Zone::Graveyard)
        );
    }
}

#[test]
fn thranduil_has_the_abilities_of_your_dead_elves() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let t = put(&mut g, 0, "Thranduil, the Elvenking");
        graveyard(&mut g, 0, "Azure Mage"); // no Elf
        assert!(usable(&g, t).is_empty());
        // Another legendary Elf enters: draw two, discard one.
        let ezuri = hand(&mut g, 0, "Ezuri, Renegade Leader");
        let before = hand_size(&g, 0);
        cast_with(&mut g, ezuri, first);
        assert_eq!(hand_size(&g, 0), before - 1 + 1);
        // An Elf that isn't legendary doesn't.
        let elf = hand(&mut g, 0, "Llanowar Elves");
        let before = hand_size(&g, 0);
        cast_with(&mut g, elf, first);
        assert_eq!(hand_size(&g, 0), before - 1);
        assert!(usable(&g, t).is_empty(), "Ezuri is on the battlefield");
        murder(&mut g, ezuri);
        // {G}: Regenerate another target Elf. {2}{G}{G}{G}: Elves get +3/+3.
        assert_eq!(usable(&g, t).len(), 2);
        let k = usable(&g, t);
        let pump = k
            .into_iter()
            .find(|&n| g.activated_of(t, n).ability.targets.is_empty());
        act(&mut g, Action::Activate(t, pump.unwrap()));
        settle(&mut g);
        assert_eq!((power(&g, t), power(&g, elf)), (8, 4));
    }
}

// ---- Creatures ----

#[test]
fn drana_and_linvala_uses_what_your_opponents_cant() {
    for n in [2, 4] {
        let mut g = poor(n, &["Forest"; 4]); // any mana pays {3}{U}
        for q in 1..n {
            put(&mut g, q, "Island");
        }
        let mage = put(&mut g, far(n), "Azure Mage");
        let d = put(&mut g, 0, "Drana and Linvala");
        let mine = put(&mut g, 0, "Azure Mage");
        for _ in 0..4 {
            put(&mut g, far(n), "Island");
        }
        assert!(!can_draw(&g, mine), "{{U}} for its own");
        let mut theirs = g.clone();
        let before = hand_size(&g, 0);
        use_it(&mut g, d, "Draw", vec![]);
        assert_eq!(hand_size(&g, 0), before + 1);
        until_priority(&mut theirs, far(n));
        assert!(!can_draw(&theirs, mage));
        // Lost with the creature.
        for _ in 0..3 {
            put(&mut g, 0, "Swamp");
        }
        murder(&mut g, mage);
        assert_eq!(usable(&g, d).len(), 0);
    }
}

#[test]
fn drana_and_linvala_taps_for_an_opponents_mana_creatures_mana() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = poor(n, &[]);
        let elves = put(&mut g, q, "Llanowar Elves");
        let growth = hand(&mut g, q, "Giant Growth");
        let mine = hand(&mut g, 0, "Llanowar Elves");
        assert!(!can(&g, Action::Cast(mine)));
        let mut without = g.clone();
        until_priority(&mut without, q);
        assert!(can(&without, Action::Cast(growth)));
        let d = put(&mut g, 0, "Drana and Linvala");
        let mut theirs = g.clone();
        until_priority(&mut theirs, q);
        assert!(
            !can(&theirs, Action::Cast(growth)),
            "a mana ability is stopped too"
        );
        cast_with(&mut g, mine, first);
        assert_eq!(g.obj(mine).zone, Zone::Battlefield);
        assert!(g.obj(d).tapped && !g.obj(elves).tapped);
    }
}

#[test]
fn a_summoning_sick_creature_cant_tap_as_another_card() {
    for n in [2, 4] {
        let mut g = poor(n, &[]);
        let m = put(&mut g, 0, "Marvin, Murderous Mimic");
        put(&mut g, 0, "Circle of Dreams Druid"); // {G} for each creature you control
        assert_eq!(usable_with(&g, m, "TapAs").len(), 1);
        g.objects[m.0 as usize].since_turn = g.turn;
        settle(&mut g);
        assert!(usable(&g, m).is_empty(), "CR 302.6");
    }
}

#[test]
fn marvin_has_your_creatures_abilities_live() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let m = put(&mut g, 0, "Marvin, Murderous Mimic");
        put(&mut g, 1, "Azure Mage");
        put(&mut g, 0, "Marvin, Murderous Mimic");
        assert!(usable(&g, m).is_empty(), "yours, with another name");
        let mage = put(&mut g, 0, "Azure Mage");
        let k = usable_with(&g, m, "Draw")[0];
        let before = hand_size(&g, 0);
        act(&mut g, Action::Activate(m, k));
        murder(&mut g, mage); // in response
        assert_eq!(hand_size(&g, 0), before + 1, "the ability resolves");
        assert!(usable(&g, m).is_empty(), "and Marvin has it no more");
        let again = put(&mut g, 0, "Azure Mage");
        assert!(can_draw(&g, m));
        // Two copies of an ability are no more than one.
        put(&mut g, 0, "Azure Mage");
        assert_eq!(usable_with(&g, m, "Draw").len(), 1);
        let _ = again;
    }
}

#[test]
fn a_marvin_without_haste_cant_use_a_borrowed_tap_ability() {
    for n in [2, 4] {
        let mut g = poor(n, &[]);
        put(&mut g, 0, "Llanowar Elves");
        let m = put(&mut g, 0, "Marvin, Murderous Mimic");
        let bears = hand(&mut g, 0, "Grizzly Bears"); // {1}{G}: one from each
        assert!(can(&g, Action::Cast(bears)));
        g.objects[m.0 as usize].since_turn = g.turn;
        settle(&mut g);
        assert!(!can(&g, Action::Cast(bears)), "summoning sick (CR 602.5a)");
    }
}

#[test]
fn a_reflexive_or_delayed_trigger_comes_with_the_ability_that_names_it() {
    for n in [2, 4] {
        // Saffi: "Sacrifice Saffi: When target creature is put into your graveyard this turn, return it."
        let mut g = multi(n);
        let m = put(&mut g, 0, "Marvin, Murderous Mimic");
        put(&mut g, 0, "Saffi Eriksdotter");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let k = usable(&g, m);
        assert_eq!(k.len(), 1);
        act(&mut g, Action::Activate(m, k[0]));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(g.obj(m).zone, Zone::Graveyard, "Marvin is what's sacrificed");
        assert_eq!(named(&g, 0, "Saffi Eriksdotter").len(), 1);
        let kill = hand(&mut g, 0, "Murder");
        cast_with(&mut g, kill, pick(vec![obj(bears)]));
        assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1, "returned");
    }
}

/// Casts Synth Infiltrator ("... as a copy of any creature on the battlefield, except it's a Synth
/// artifact creature in addition to its other types") as a copy of `of`.
fn synth_copy(g: &mut Game, of: ObjId) -> ObjId {
    let c = hand(g, 0, "Synth Infiltrator");
    cast_with(g, c, |g| {
        let l = g.legal_actions();
        let want = [Action::Pick(of), Action::Yes];
        want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert!(g.types_of(c).artifact, "a copy with an exception");
    c
}

#[test]
fn a_copy_with_exceptions_lends_all_its_abilities() {
    for n in [2, 4] {
        // Saffi's ability names a trigger of its card.
        let mut g = multi(n);
        let m = put(&mut g, 0, "Marvin, Murderous Mimic");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let saffi = put(&mut g, far(n), "Saffi Eriksdotter");
        assert!(usable(&g, m).is_empty());
        let copy = synth_copy(&mut g, saffi);
        assert_eq!(g.def_of(copy).name, "Saffi Eriksdotter");
        let k = usable(&g, m);
        assert_eq!(k.len(), 1);
        act(&mut g, Action::Activate(m, k[0]));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(
            (g.obj(m).zone, g.obj(copy).zone),
            (Zone::Graveyard, Zone::Battlefield)
        );
        let kill = hand(&mut g, 0, "Murder");
        cast_with(&mut g, kill, pick(vec![obj(bears)]));
        assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1, "returned");
        // Circle of Dreams Druid: "{T}: Add {G} for each creature you control."
        let mut g = multi(n);
        let m = put(&mut g, 0, "Marvin, Murderous Mimic");
        let druid = put(&mut g, far(n), "Circle of Dreams Druid");
        synth_copy(&mut g, druid);
        g.players[0].pool.clear();
        use_it(&mut g, m, "TapAs", vec![]);
        assert_eq!(pool(&g), (2, 0));
        assert!(g.obj(m).tapped);
    }
}

// ---- Borrowers of each other ----

#[test]
fn two_borrowers_of_each_other_end_and_the_younger_has_more() {
    for n in [2, 4] {
        let mut g = multi(n);
        let old = put(&mut g, 0, "Drana and Linvala");
        put(&mut g, 0, "Azure Mage");
        let young = put(&mut g, 1, "Drana and Linvala");
        // Each depends on the other, so they apply in timestamp order (CR 613.8b): the older sees a
        // Drana and Linvala with no activated ability, the younger sees the Mage's.
        assert_eq!(g.def_of(old).activated.len(), 0);
        assert_eq!(g.def_of(young).activated.len(), 1);
        // One more ability on the other side: the older has that one, the younger both.
        put(&mut g, 1, "Walking Ballista"); // toughness 0: gone at the next check
        assert_eq!(g.def_of(old).activated.len(), 2);
        assert_eq!(g.def_of(young).activated.len(), 3);
    }
}

#[test]
fn a_borrower_waits_for_one_it_depends_on() {
    for n in [2, 4] {
        let mut g = multi(n);
        // Marvin is the older, but what Drana and Linvala has depends on nothing of Marvin's.
        let m = put(&mut g, 0, "Marvin, Murderous Mimic");
        let d = put(&mut g, 0, "Drana and Linvala");
        put(&mut g, far(n), "Azure Mage");
        assert!(can_draw(&g, d) && can_draw(&g, m), "CR 613.8a");
    }
}

#[test]
fn a_table_full_of_borrowers_settles() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        for p in 0..n {
            for name in [
                "Marvin, Murderous Mimic",
                "Drana and Linvala",
                "Manascape Refractor",
                "Agatha's Soul Cauldron",
                "Trazyn the Infinite",
            ] {
                put(&mut g, p, name);
            }
            graveyard(&mut g, p, "Manascape Refractor");
            graveyard(&mut g, p, "Staff of Domination");
        }
        let count = |g: &Game| -> Vec<usize> {
            let all = (0..n).flat_map(|p| g.permanents(p).collect::<Vec<_>>());
            all.map(|x| g.def_of(x).activated.len()).collect()
        };
        let before = count(&g);
        for _ in 0..n {
            act(&mut g, Action::PassPriority); // to the beginning of combat
        }
        assert_eq!(count(&g), before, "nothing grows from check to check");
    }
}

// ---- Koh ----

#[test]
fn koh_has_the_abilities_of_the_last_chosen_card() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let cutthroat = put(&mut g, far(n), "Zulaport Cutthroat");
        let mage = put(&mut g, 1, "Azure Mage");
        let koh = hand(&mut g, 0, "Koh, the Face Stealer");
        cast_with(&mut g, koh, pick(vec![obj(cutthroat)]));
        assert_eq!(g.obj(cutthroat).zone, Zone::Exile);
        // Another nontoken creature dies: Koh may exile it.
        let kill = hand(&mut g, 0, "Murder");
        let mut may = false;
        cast_with(&mut g, kill, |g| {
            if let Pending::Decide(_) = g.pending {
                may = can(g, Action::No);
                Action::Pick(mage)
            } else {
                Action::Target(obj(mage))
            }
        });
        assert!(may);
        assert_eq!(g.obj(mage).zone, Zone::Exile);
        assert!(!can_draw(&g, koh), "none is chosen yet");
        let before = life(&g)[0];
        use_it_picking(&mut g, koh, mage);
        assert_eq!(life(&g)[0], before - 1);
        assert!(can_draw(&g, koh));
        // The other card: its abilities, triggered ones too, instead of the first one's.
        use_it_picking(&mut g, koh, cutthroat);
        assert!(!can_draw(&g, koh));
        let bears = put(&mut g, 0, "Grizzly Bears");
        let before = life(&g);
        let kill = hand(&mut g, 0, "Murder");
        cast_with(&mut g, kill, |g| {
            let l = g.legal_actions();
            [Action::Target(obj(bears)), Action::No]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        assert_eq!(life(&g)[0], before[0] + 1);
        for q in 1..n {
            assert_eq!(life(&g)[q], before[q] - 1);
        }
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    }
}

#[test]
fn koh_doesnt_exile_a_card_that_left_the_graveyard_since() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let koh = put(&mut g, 0, "Koh, the Face Stealer");
        let mage = put(&mut g, far(n), "Azure Mage");
        let kill = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(kill));
        act(&mut g, Action::Target(obj(mage)));
        while g.obj(mage).zone == Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.items.len(), 1, "Koh's trigger");
        assert_eq!((g.items[0].source, g.items[0].extra), (koh, Some(mage)));
        // The card goes to its owner's hand and back: another object (CR 400.7).
        g.objects[mage.0 as usize].zcc += 2;
        run(&mut g, |g| {
            assert!(!can(g, Action::Pick(mage)));
            first(g)
        });
        assert_eq!(g.obj(mage).zone, Zone::Graveyard);
    }
}

/// Koh's "Choose a creature card exiled with Koh", choosing `c`.
fn use_it_picking(g: &mut Game, koh: ObjId, c: ObjId) {
    let v = usable_with(g, koh, "ChooseExiledCreature");
    act(g, Action::Activate(koh, v[0]));
    run(g, |g| {
        assert!(can(g, Action::Pick(c)));
        Action::Pick(c)
    });
}

// ---- Nicol Bolas ----

#[test]
fn nicol_bolas_uses_other_planeswalkers_loyalty_abilities() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bolas = walker(&mut g, 0, "Nicol Bolas, Dragon-God", 4);
        let own = g.def_of(bolas).loyalty_abilities.len();
        assert_eq!(own, 3);
        let garruk = walker(&mut g, far(n), "Garruk Wildspeaker", 3);
        assert_eq!(g.def_of(bolas).loyalty_abilities.len(), 6);
        // -1: Create a 3/3 Beast. Bolas pays, and its controller has the Beast.
        let beast = (own..6)
            .find(|&k| g.def_of(bolas).loyalty_abilities[k].0 == -1)
            .unwrap();
        act(&mut g, Action::Loyalty(bolas, beast));
        settle(&mut g);
        assert_eq!((g.obj(bolas).loyalty, g.obj(garruk).loyalty), (3, 3));
        assert_eq!(tokens(&g, 0, "Beast").len(), 1);
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Loyalty(x, _) if *x == bolas)));
        // Nobody else borrows them, and they go with Garruk.
        let m = put(&mut g, 0, "Marvin, Murderous Mimic");
        assert!(g.def_of(m).loyalty_abilities.is_empty());
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![obj(garruk)]));
        assert_eq!(g.obj(garruk).zone, Zone::Graveyard);
        g.objects[bolas.0 as usize].loyalty_turn = 0;
        settle(&mut g);
        let left: Vec<usize> = g
            .legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::Loyalty(x, k) if x == bolas => Some(k),
                _ => None,
            })
            .collect();
        assert_eq!(left, vec![0, 1], "its own +1 and -3");
    }
}

#[test]
fn nicol_bolas_makes_each_opponent_exile_a_card_or_permanent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bolas = walker(&mut g, 0, "Nicol Bolas, Dragon-God", 4);
        for q in 1..n {
            hand(&mut g, q, "Grizzly Bears");
        }
        let cards: Vec<usize> = (0..n).map(|q| hand_size(&g, q)).collect();
        let lands: Vec<usize> = (0..n).map(|q| g.permanents(q).count()).collect();
        act(&mut g, Action::Loyalty(bolas, 0));
        let mut asked = Vec::new();
        run(&mut g, |g| {
            let Pending::Decide(q) = g.pending else { panic!() };
            asked.push(q);
            assert_eq!(
                g.permanents(q).count(),
                lands[q],
                "nothing is exiled until all have chosen"
            );
            assert_eq!(g.legal_actions().len(), cards[q] + lands[q]);
            // Seat 1 gives a card, the others a permanent.
            let c = if q == 1 {
                g.players[q].hand[0]
            } else {
                g.permanents(q).next().unwrap()
            };
            Action::Pick(c)
        });
        assert_eq!(asked, (1..n).collect::<Vec<_>>());
        assert_eq!(hand_size(&g, 0), cards[0] + 1);
        for q in 1..n {
            assert_eq!(hand_size(&g, q), cards[q] - usize::from(q == 1));
            assert_eq!(g.permanents(q).count(), lands[q] - usize::from(q != 1));
        }
    }
}

#[test]
fn an_emblem_nicol_bolas_made_works_after_he_and_its_planeswalker_have_left() {
    for n in [2, 4] {
        // Professor Dellian Fel, -6: "You get an emblem with 'Whenever you gain life, target opponent
        // loses that much life.'"
        let q = far(n);
        let mut g = multi(n);
        let staff = put(&mut g, 0, "Staff of Domination");
        let bolas = walker(&mut g, 0, "Nicol Bolas, Dragon-God", 6);
        let fel = walker(&mut g, q, "Professor Dellian Fel", 3);
        let k = (3..g.def_of(bolas).loyalty_abilities.len())
            .find(|&k| g.def_of(bolas).loyalty_abilities[k].0 == -6)
            .unwrap();
        act(&mut g, Action::Loyalty(bolas, k));
        settle(&mut g);
        assert_eq!(g.obj(bolas).zone, Zone::Graveyard, "no loyalty left");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![obj(fel)]));
        assert_eq!(g.obj(fel).zone, Zone::Graveyard);
        let before = life(&g);
        use_it(&mut g, staff, "GainLife", vec![Target::Player(q)]);
        for p in 0..n {
            let change = i32::from(p == 0) - i32::from(p == q);
            assert_eq!(life(&g)[p], before[p] + change);
        }
    }
}

#[test]
fn the_active_player_is_the_first_to_choose_for_nicol_bolas() {
    // CR 101.4. The ability resolves on seat 2's turn (activated at instant speed).
    let mut g = multi(4);
    let bolas = walker(&mut g, 0, "Nicol Bolas, Dragon-God", 4);
    act(&mut g, Action::Loyalty(bolas, 0));
    g.active = 2;
    let mut asked = Vec::new();
    run(&mut g, |g| {
        if let Pending::Decide(q) = g.pending {
            asked.push(q);
        }
        first(g)
    });
    assert_eq!(asked, [2, 3, 1]);
}

#[test]
fn nicol_bolas_beats_opponents_without_a_legend() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bolas = walker(&mut g, 0, "Nicol Bolas, Dragon-God", 9);
        let safe = 1;
        put(&mut g, safe, "Ezuri, Renegade Leader");
        act(&mut g, Action::Loyalty(bolas, 2));
        settle(&mut g);
        for q in 1..n {
            assert_eq!(g.players[q].lost, q != safe);
        }
        assert!(!g.players[0].lost);
        if n == 2 {
            // With no legend, that's the game.
            let mut g = multi(n);
            let bolas = walker(&mut g, 0, "Nicol Bolas, Dragon-God", 9);
            act(&mut g, Action::Loyalty(bolas, 2));
            while !matches!(g.pending, Pending::GameOver) && !g.items.is_empty() {
                act(&mut g, Action::PassPriority);
            }
            assert!(g.players[1].lost);
        }
    }
}

// ---- The hooks ----

#[test]
fn what_can_never_be_found_again_is_forgotten() {
    for n in [2, 4] {
        // Uses of limited abilities in earlier turns.
        let mut g = poor(n, &[]);
        let m = mairsil_with(&mut g, &["Llanowar Elves"]);
        for _ in 0..3 {
            let k = usable(&g, m);
            act(&mut g, Action::Activate(m, k[0]));
            assert_eq!(g.w4cb_remembered(), [1, 1, 0]);
            let next = g.turn + n as u32;
            turn_of(&mut g, next, 0);
        }
        // Cards that came back, and permanents that left.
        let mut g = game_with(n, 9);
        for _ in 0..3 {
            put(&mut g, 0, "Mind Stone");
            let idris = hand(&mut g, 0, "Idris, Soul of the TARDIS");
            cast_with(&mut g, idris, first);
            assert_eq!(g.w4cb_remembered(), [0, 0, 1]);
            murder(&mut g, idris);
        }
    }
}

#[test]
fn a_game_without_these_cards_leaves_the_lane_off() {
    for n in [2, 4] {
        let mut g = multi(n);
        for name in [
            "Azure Mage",
            "Walking Ballista",
            "Staff of Domination",
            "Karplusan Forest",
        ] {
            put(&mut g, 0, name);
        }
        let mage = named(&g, 0, "Azure Mage")[0];
        use_it(&mut g, mage, "Draw", vec![]);
        assert!(!g.w4cb.on);
        // The first card of the lane switches it on, and changes nothing for the others.
        let before = usable(&g, mage);
        put(&mut g, 1, "Marvin, Murderous Mimic");
        assert!(g.w4cb.on);
        assert_eq!(usable(&g, mage), before);
    }
}

/// Every activated ability of the pool that names a trigger of its card can be borrowed with it.
#[test]
fn every_ability_that_names_a_trigger_can_be_borrowed() {
    let pool = set("CMD").unwrap();
    let mut cant = Vec::new();
    for d in pool.defs.iter() {
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            if f.activated
                .iter()
                .any(|a| !bolt_core::w4c_borrow_can_lend(&a.ability))
            {
                cant.push(f.name.clone());
            }
        }
    }
    assert!(cant.is_empty(), "{cant:?}");
}
