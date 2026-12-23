//! Push 4 core, lane bugs29: what targets an ability doesn't target its source
//! (bolt-core/src/game/w4c_bugs29.rs), and four faults around it.
//! Helpers copied from handoff/push4/test_helpers.rs.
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
/// turn 3, every player with twelve of each basic land: enough for every spell a test casts in one
/// turn, however the generic mana is paid. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 12)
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

// ---- this lane's helpers ----

/// Answers with the first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn aim(x: ObjId) -> Action {
    Action::Target(obj(x))
}

fn seat(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// Seat 0 casts `name` from hand (targets and choices from `want`), and everything resolves.
fn cast(g: &mut Game, name: &str, want: Vec<Action>) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, prefer(want));
    c
}

/// Seat 0 kills `c` with Murder; the triggers' choices come from `want`.
fn murder(g: &mut Game, c: ObjId, want: Vec<Action>) {
    let mut w = vec![aim(c)];
    w.extend(want);
    cast(g, "Murder", w);
}

/// Every creature dies at once.
fn wrath(g: &mut Game, want: Vec<Action>) {
    cast(g, "Day of Judgment", want);
}

/// A creature token of the pool's named `name`.
fn put_token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.name == name && d.types.creature)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn attach(g: &mut Game, a: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
}

/// Goes to the declare attackers step and attacks with `who` (seat 1, or the last seat).
fn attack(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 2)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn grave_len(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

/// Answers `want` in order, one each, and declines (or takes the first legal action) after that.
fn in_order(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut want = want.into_iter();
    move |g: &Game| match want.next() {
        Some(a) => {
            assert!(g.legal_actions().contains(&a), "{a:?} of {:?}", g.legal_actions());
            a
        }
        None => no_or_first(g),
    }
}

fn hurt(g: &mut Game, x: ObjId, counters: i32) {
    g.objects[x.0 as usize].counters = counters;
}

// ---- lane bugs29's tests ----

/// The last opponent: seat 1 of 2, seat 2 of 4.
fn far(g: &Game) -> usize {
    g.n_players() / 2
}

/// Everyone passes until seat `p` has priority.
fn pass_to(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Casts or activates with `a`, answering with `f` until someone has priority; nothing resolves.
fn announce(g: &mut Game, a: Action, mut f: impl FnMut(&Game) -> Action) {
    act(g, a);
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = f(g);
        act(g, a);
    }
}

/// Seat `q` casts `name` aimed at `x` in response.
fn respond(g: &mut Game, q: usize, name: &str, x: ObjId) -> ObjId {
    pass_to(g, q);
    let c = hand(g, q, name);
    announce(g, Action::Cast(c), prefer(vec![aim(x)]));
    c
}

fn library_len(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

// 1. The source of a targeted ability isn't a target.

#[test]
fn ward_ignores_a_spell_that_targets_the_creatures_ability() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let witch = put(&mut g, 0, "Sedgemoor Witch"); // Ward: pay 3 life
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        announce(&mut g, Action::Cast(bolt), prefer(vec![seat(0)]));
        respond(&mut g, q, "Stifle", witch);
        assert!(g.triggered.is_empty() && g.items.len() == 3, "no ward trigger");
        run(&mut g, |g| panic!("{:?}", g.decision));
        assert_eq!(life(&g)[q], 40);
        assert_eq!(
            tokens(&g, 0, "Pest").len(),
            0,
            "the magecraft trigger was countered"
        );
        // The creature itself still has ward.
        pass_to(&mut g, q);
        let bounce = hand(&mut g, q, "Unsummon");
        cast_with(&mut g, bounce, prefer(vec![aim(witch), Action::Yes]));
        assert_eq!((life(&g)[q], zone(&g, witch)), (37, Zone::Hand));
    }
}

#[test]
fn kira_ignores_a_spell_that_targets_an_ability() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        put(&mut g, 0, "Kira, Great Glass-Spinner");
        let looter = put(&mut g, 0, "Merfolk Looter");
        let cards = library_len(&g, 0);
        act(&mut g, Action::Activate(looter, 0));
        respond(&mut g, q, "Stifle", looter);
        settle(&mut g);
        assert_eq!(library_len(&g, 0), cards, "Stifle wasn't countered");
        // The Looter's first time this turn is still to come.
        respond(&mut g, q, "Murder", looter);
        settle(&mut g);
        assert_eq!(zone(&g, looter), Zone::Battlefield);
    }
}

#[test]
fn phantasmal_image_survives_its_abilitys_targeting() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let looter = put(&mut g, 0, "Merfolk Looter");
        let image = hand(&mut g, 0, "Phantasmal Image");
        cast_with(&mut g, image, prefer(vec![Action::Pick(looter), aim(looter)]));
        assert_eq!(g.def_of(image).name, "Merfolk Looter");
        g.objects[image.0 as usize].since_turn = 0;
        let cards = library_len(&g, 0);
        act(&mut g, Action::Activate(image, 0));
        respond(&mut g, q, "Stifle", image);
        settle(&mut g);
        assert_eq!((zone(&g, image), library_len(&g, 0)), (Zone::Battlefield, cards));
    }
}

#[test]
fn scalelord_reckoner_ignores_a_spell_that_targets_a_dragons_ability() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        put(&mut g, 0, "Scalelord Reckoner");
        let dragon = put(&mut g, 0, "Shivan Dragon");
        let base = g.power(dragon);
        let theirs = g.permanents(q).count();
        act(&mut g, Action::Activate(dragon, 0));
        respond(&mut g, q, "Stifle", dragon);
        settle(&mut g);
        assert_eq!((g.power(dragon), g.permanents(q).count()), (base, theirs));
    }
}

#[test]
fn protection_and_shroud_do_not_cover_an_ability() {
    for n in [2, 4] {
        // Protection from white and from blue; shroud.
        for gear in ["Sword of Truth and Justice", "Lightning Greaves"] {
            let mut g = multi(n);
            let q = far(&g);
            let looter = put(&mut g, 0, "Merfolk Looter");
            let gear = put(&mut g, 0, gear);
            attach(&mut g, gear, looter);
            let cards = library_len(&g, 0);
            act(&mut g, Action::Activate(looter, 0));
            pass_to(&mut g, q);
            let (stifle, bounce) = (hand(&mut g, q, "Stifle"), hand(&mut g, q, "Unsummon"));
            assert!(
                !g.legal_actions().contains(&Action::Cast(bounce)),
                "the creature is covered"
            );
            act(&mut g, Action::Cast(stifle));
            assert_eq!(object_targets(&g), [looter]);
            act(&mut g, aim(looter));
            settle(&mut g);
            assert_eq!(library_len(&g, 0), cards);
        }
    }
}

#[test]
fn a_tax_for_targeting_a_creature_is_not_paid_for_its_ability() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        put(&mut g, 0, "Jubilant Skybonder");
        let dragon = put(&mut g, 0, "Shivan Dragon");
        let base = g.power(dragon);
        for x in g.permanents(q).collect::<Vec<_>>() {
            g.objects[x.0 as usize].tapped = true;
        }
        let island = named(&g, q, "Island")[0];
        g.objects[island.0 as usize].tapped = false;
        act(&mut g, Action::Activate(dragon, 0));
        let stifle = respond(&mut g, q, "Stifle", dragon); // {U}, and that's all there is
        settle(&mut g);
        assert_eq!((g.power(dragon), zone(&g, stifle)), (base, Zone::Graveyard));
        // The creature itself is taxed.
        g.objects[island.0 as usize].tapped = false;
        pass_to(&mut g, q);
        let bounce = hand(&mut g, q, "Unsummon");
        if g.legal_actions().contains(&Action::Cast(bounce)) {
            act(&mut g, Action::Cast(bounce));
            assert!(!object_targets(&g).contains(&dragon));
        }
    }
}

#[test]
fn siren_stormtamer_sees_no_creature_targeted() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let siren = put(&mut g, 0, "Siren Stormtamer");
        let looter = put(&mut g, 0, "Merfolk Looter");
        let counter = Action::Activate(siren, 0);
        act(&mut g, Action::Activate(looter, 0));
        respond(&mut g, q, "Voidslime", looter);
        pass_to(&mut g, 0);
        assert!(!g.legal_actions().contains(&counter), "it targets an ability");
        settle(&mut g);
        respond(&mut g, q, "Murder", looter);
        pass_to(&mut g, 0);
        assert!(
            g.legal_actions().contains(&counter),
            "that one targets a creature"
        );
    }
}

// 2. "Spells and abilities can't be countered."

#[test]
fn spider_punk_keeps_abilities_from_being_countered() {
    for n in [2, 4] {
        for counter in ["Stifle", "Voidslime"] {
            let mut g = multi(n);
            let q = far(&g);
            put(&mut g, q, "Spider-Punk"); // everyone's
            let looter = put(&mut g, 0, "Merfolk Looter");
            let cards = library_len(&g, 0);
            act(&mut g, Action::Activate(looter, 0));
            respond(&mut g, q, counter, looter);
            settle(&mut g);
            assert_eq!(library_len(&g, 0), cards - 1, "{counter}");
        }
    }
}

#[test]
fn spider_punk_stops_kiras_countering_of_an_ability() {
    for n in [2, 4] {
        for punk in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            put(&mut g, 0, "Kira, Great Glass-Spinner");
            let looter = put(&mut g, 0, "Merfolk Looter");
            if punk {
                put(&mut g, q, "Spider-Punk");
            }
            let fanatic = put(&mut g, q, "Mogg Fanatic");
            pass_to(&mut g, q);
            announce(&mut g, Action::Activate(fanatic, 0), prefer(vec![aim(looter)]));
            settle(&mut g);
            let left = if punk { Zone::Graveyard } else { Zone::Battlefield };
            assert_eq!(zone(&g, looter), left);
        }
    }
}

// 3. Spellskite.

#[test]
fn spellskite_cannot_take_the_place_of_an_ability() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let looter = put(&mut g, 0, "Merfolk Looter");
        let skite = put(&mut g, 0, "Spellskite");
        let cards = library_len(&g, 0);
        act(&mut g, Action::Activate(looter, 0));
        let stifle = respond(&mut g, q, "Stifle", looter);
        pass_to(&mut g, 0);
        // Two, so that one is on the stack as the other resolves.
        for _ in 0..2 {
            announce(&mut g, Action::Activate(skite, 0), prefer(vec![aim(stifle)]));
        }
        run(&mut g, |g| {
            assert!(!matches!(g.decision, Some(Decision::TargetToSource { .. })));
            first(g)
        });
        assert_eq!(library_len(&g, 0), cards, "Stifle kept its target");
    }
}

// 4. "Its controller draws a card."

#[test]
fn ertai_has_the_abilitys_controller_draw() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        // Seat 0 controls seat q's Looter and activates it; then it dies and is seat q's card again.
        let looter = put(&mut g, q, "Merfolk Looter");
        g.objects[looter.0 as usize].controller = 0;
        act(&mut g, Action::Activate(looter, 0));
        respond(&mut g, q, "Murder", looter);
        while zone(&g, looter) == Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.items.len(), 1, "its ability is still there");
        let cards = [library_len(&g, 0), library_len(&g, q)];
        pass_to(&mut g, q);
        let ertai = hand(&mut g, q, "Ertai Resurrected");
        act(&mut g, Action::Cast(ertai));
        run(&mut g, prefer(vec![Action::Mode(0), aim(looter)]));
        // Seat 0 draws one for Ertai; the Looter's ability draws and discards nothing.
        assert_eq!([library_len(&g, 0), library_len(&g, q)], [cards[0] - 1, cards[1]]);
        assert_eq!(grave_len(&g, 0), 0);
    }
}

// ---- lane bugs26's pieces that had no test ----

#[test]
fn tidebinder_strips_the_same_object_only() {
    for n in [2, 4] {
        for blink in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            let looter = put(&mut g, 0, "Merfolk Looter");
            let cards = library_len(&g, 0);
            act(&mut g, Action::Activate(looter, 0));
            pass_to(&mut g, q);
            let binder = hand(&mut g, q, "Tishana's Tidebinder");
            act(&mut g, Action::Cast(binder));
            // Until its trigger has its target.
            while g
                .items
                .last()
                .is_none_or(|i| i.source != binder || i.targets.is_empty())
            {
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    _ => prefer(vec![aim(looter)])(&g),
                };
                act(&mut g, a);
            }
            if blink {
                respond(&mut g, 0, "Cloudshift", looter);
            }
            settle(&mut g);
            assert_eq!(library_len(&g, 0), cards, "countered either way");
            g.objects[looter.0 as usize].since_turn = 0;
            g.objects[looter.0 as usize].tapped = false;
            pass_to(&mut g, 0);
            let can = g.legal_actions().contains(&Action::Activate(looter, 0));
            assert_eq!(can, blink, "the one that came back is a new object");
        }
    }
}

/// Both modes on Grapeshot: its storm trigger is copied, and the spell gets a new target.
#[test]
fn return_the_favor_tells_a_spell_from_its_own_trigger() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let angel = put(&mut g, q, "Serra Angel");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, prefer(vec![seat(q)])); // for storm
        assert_eq!(life(&g)[q], 37);
        let shot = hand(&mut g, 0, "Grapeshot");
        announce(&mut g, Action::Cast(shot), prefer(vec![seat(q)]));
        let favor = hand(&mut g, 0, "Return the Favor");
        act(&mut g, Action::CastModal(favor, 2));
        act(&mut g, aim(shot));
        let two =
            matches!(&g.decision, Some(Decision::W3cPStackAbility { options, .. }) if options.len() == 2);
        assert!(two, "{:?}", g.decision);
        act(&mut g, Action::Mode(0)); // the trigger
        act(&mut g, aim(shot)); // only the spell has a single target
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.decision);
        run(&mut g, prefer(vec![aim(angel)]));
        assert!(g.obj(angel).damage >= 1, "the spell's new target");
        let dealt = 37 - life(&g)[q] + g.obj(angel).damage;
        assert_eq!(dealt, 3, "Grapeshot, its storm copy, and the copied trigger's");
    }
}

// 5. A copy of a spell that can't be countered.

/// Seat `p` casts Twincast on `spell`, and it resolves: the copy, aimed at `new`, is on the stack.
fn twincast(g: &mut Game, p: usize, spell: ObjId, new: Action) {
    use bolt_core::StackKind;
    let twin = respond(g, p, "Twincast", spell);
    let mut guard = 0;
    while zone(g, twin) == Zone::Stack || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => new,
        };
        act(g, a);
    }
    let copies = |g: &Game| g.items.iter().filter(|i| i.kind == StackKind::SpellCopy).count();
    assert_eq!(copies(g), 1);
}

#[test]
fn a_copy_has_the_spells_own_cant_be_countered() {
    for n in [2, 4] {
        for counter in ["Voidslime", "Remand", "Whirlwind Denial"] {
            let mut g = multi(n);
            let q = far(&g);
            let (a, b) = (put(&mut g, q, "Merfolk Looter"), put(&mut g, q, "Merfolk Looter"));
            let decay = hand(&mut g, 0, "Abrupt Decay");
            announce(&mut g, Action::Cast(decay), prefer(vec![aim(a)]));
            twincast(&mut g, 0, decay, aim(b));
            respond(&mut g, q, counter, decay);
            run(&mut g, |g| panic!("{:?}", g.decision)); // nobody is asked to pay for it
            let at = [zone(&g, a), zone(&g, b), zone(&g, decay)];
            assert_eq!(at, [Zone::Graveyard; 3], "{counter}");
        }
    }
}

#[test]
fn ward_cannot_counter_the_copy_either() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let looter = put(&mut g, q, "Merfolk Looter");
        let witch = put(&mut g, q, "Sedgemoor Witch"); // Ward: pay 3 life
        let decay = hand(&mut g, 0, "Abrupt Decay");
        announce(&mut g, Action::Cast(decay), prefer(vec![aim(looter)]));
        twincast(&mut g, 0, decay, aim(witch));
        run(&mut g, prefer(vec![Action::No]));
        let at = [zone(&g, looter), zone(&g, witch)];
        assert_eq!((at, life(&g)[0]), ([Zone::Graveyard; 2], 40));
    }
}

/// Cavern of Souls: "that spell can't be countered" is about the spell its mana was spent on.
#[test]
fn a_copy_does_not_have_what_the_mana_gave_the_spell() {
    for n in [2, 4] {
        for counter in [None, Some("Voidslime"), Some("Remand")] {
            let mut g = multi(n);
            let q = far(&g);
            let mine: Vec<ObjId> = g.permanents(0).collect();
            let cavern = put(&mut g, 0, "Cavern of Souls");
            g.objects[cavern.0 as usize].chosen_type = Some("Elf".to_string());
            let engine = put(&mut g, 0, "Lithoform Engine");
            for &x in &mine {
                g.objects[x.0 as usize].tapped = true;
            }
            let elves = hand(&mut g, 0, "Llanowar Elves");
            announce(&mut g, Action::Cast(elves), first);
            assert!(g.obj(elves).cast_uncounterable);
            for &x in &mine {
                g.objects[x.0 as usize].tapped = false;
            }
            announce(&mut g, Action::Activate(engine, 2), prefer(vec![aim(elves)]));
            while g.items.last().is_some_and(|i| i.source == engine) {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(g.items.len(), 2, "the spell and its copy");
            if let Some(c) = counter {
                respond(&mut g, q, c, elves);
            }
            settle(&mut g);
            assert_eq!(zone(&g, elves), Zone::Battlefield);
            let all = named(&g, 0, "Llanowar Elves").len();
            assert_eq!(all, if counter.is_some() { 1 } else { 2 }, "{counter:?}");
        }
    }
}

/// Veil of Summer: "Spells you control can't be countered this turn": the copies you control.
#[test]
fn a_copy_has_what_its_own_controllers_spells_have() {
    for n in [2, 4] {
        for yours in [true, false] {
            let mut g = multi(n);
            let q = far(&g);
            cast(&mut g, "Veil of Summer", vec![]);
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            announce(&mut g, Action::Cast(bolt), prefer(vec![seat(q)]));
            if yours {
                twincast(&mut g, 0, bolt, seat(q));
                respond(&mut g, q, "Voidslime", bolt);
                settle(&mut g);
                assert_eq!((life(&g)[0], life(&g)[q]), (40, 34));
            } else {
                twincast(&mut g, q, bolt, seat(0));
                respond(&mut g, 0, "Voidslime", bolt);
                settle(&mut g);
                assert_eq!((life(&g)[0], life(&g)[q]), (40, 37), "the copy is seat {q}'s");
            }
        }
    }
}
