//! Lane BR: unbounded recursion between `has_subtype` and `statics_on` (two training-worker
//! SIGSEGVs on 12-09, seeds 55411018 and 60003000). `has_subtype` asked every static on the
//! battlefield whether it applies, to find the ones that give a subtype; working that out ran
//! other statics' conditions and scales, and some of those (Cloud, Planet's Champion's "as long as
//! Cloud is equipped", Sting's "blocking or blocked by a Goblin or Orc", Uchuulon's count) ask
//! `has_subtype` again, of the same object, forever. The crash seeds can't be replayed (an unsaved
//! net, league-dealt decks), so each test builds a board that closes one of those loops.
#![allow(dead_code, unused_imports)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::{Action, Game, Keywords, ObjId, Pending, StaticCondition, Step, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on `defs` (99 Plains each), at player 0's first main phase on turn 3.
fn table_with(defs: Arc<Vec<bolt_core::CardDef>>) -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        defs,
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for p in 0..2 {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..3 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

fn table() -> Game {
    table_with(set("CMD").unwrap().defs.clone())
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    while !done(g) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => *g
                .legal_actions()
                .first()
                .unwrap_or_else(|| panic!("{:?}", g.pending)),
        };
        act(g, a);
    }
}

/// Attaches `a` (an Aura or Equipment) to `c` directly (setup).
fn attach(g: &mut Game, a: ObjId, c: ObjId) {
    let zcc = g.obj(c).zcc;
    g.objects[a.0 as usize].attached_to = Some((c, zcc));
}

/// Runs `f` on a thread with a 64 MB stack, so a regression shows up as a stack overflow of this
/// test process (never a silent hang) while the backstop's own depth fits comfortably.
fn deep<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap()
}

/// Seed 55411018: Bello, Bard of the Brambles on its controller's turn makes a 4+ mana value
/// non-Equipment artifact a 4/4 Elemental creature; Cloud, Planet's Champion wears an Aura and no
/// Equipment. Asking the animated artifact for a creature type it doesn't have read Cloud's "as
/// long as Cloud is equipped", which asked the Aura whether it's an Equipment, which read Cloud's
/// condition again.
#[test]
fn statics_recursion_seed_55411018_bello() {
    deep(|| {
        let mut g = table();
        put(&mut g, 0, "Bello, Bard of the Brambles");
        let archive = put(&mut g, 0, "Hedron Archive");
        let cloud = ready(&mut g, 0, "Cloud, Planet's Champion");
        let rancor = put(&mut g, 0, "Rancor");
        attach(&mut g, rancor, cloud);
        let before = Game::subtype_recursion_backstop_trips();

        assert!(
            g.types_of(archive).creature,
            "Bello animates it on its controller's turn"
        );
        assert!(g.has_subtype(archive, "Elemental"));
        assert!(!g.has_subtype(archive, "Goblin"), "the query that recursed");
        assert!(!g.has_subtype(rancor, "Equipment"));
        assert!(g.has_subtype(rancor, "Aura"));
        assert!(g.has_subtype(cloud, "Human") && !g.has_subtype(cloud, "Goblin"));
        assert_eq!((g.power(archive), g.toughness(archive)), (4, 4));
        // Rancor's +2/+0 and trample; Cloud isn't equipped, so no double strike.
        assert_eq!(g.power(cloud), g.def_of(cloud).power + 2);
        assert!(g.keywords(cloud).has(Keywords::TRAMPLE));
        assert!(!g.keywords(cloud).has(Keywords::DOUBLE_STRIKE));
        assert_eq!(
            Game::subtype_recursion_backstop_trips(),
            before,
            "the layer fix, not the backstop"
        );

        // Equipped too (Basilisk Collar after Rancor): now Cloud has double strike on its turn.
        let collar = put(&mut g, 0, "Basilisk Collar");
        attach(&mut g, collar, cloud);
        assert!(g
            .keywords(cloud)
            .has(Keywords::DOUBLE_STRIKE.with(Keywords::INDESTRUCTIBLE)));
        assert!(!g.has_subtype(archive, "Goblin"));
        assert_eq!(Game::subtype_recursion_backstop_trips(), before);
    });
}

/// Seed 60003000 (no Bello): the same loop from Cloud, Planet's Champion's condition, reached from
/// an ordinary creature's subtype (`has_base_subtype` was the innermost frame).
#[test]
fn statics_recursion_seed_60003000() {
    deep(|| {
        let mut g = table();
        let cloud = ready(&mut g, 0, "Cloud, Planet's Champion");
        let armor = put(&mut g, 0, "Ethereal Armor");
        attach(&mut g, armor, cloud);
        let bears = put(&mut g, 1, "Grizzly Bears");
        let before = Game::subtype_recursion_backstop_trips();

        assert!(g.has_subtype(bears, "Bear"));
        assert!(!g.has_subtype(bears, "Goblin"), "the query that recursed");
        assert!(!g.has_subtype(armor, "Equipment"));
        assert!(
            !g.keywords(cloud).has(Keywords::DOUBLE_STRIKE),
            "an Aura isn't an Equipment"
        );
        assert!(g.keywords(cloud).has(Keywords::FIRST_STRIKE), "Ethereal Armor");
        assert_eq!(
            Game::subtype_recursion_backstop_trips(),
            before,
            "the layer fix, not the backstop"
        );
    });
}

/// Sting, the Glinting Dagger: "first strike as long as it's blocking or blocked by a Goblin or
/// Orc", blocked by a creature that's neither: the blocker's subtypes read Sting's condition, which
/// read the blocker's subtypes.
#[test]
fn statics_recursion_sting_blocked_by_a_non_goblin() {
    deep(|| {
        let mut g = table();
        let c = ready(&mut g, 0, "Grizzly Bears");
        let sting = put(&mut g, 0, "Sting, the Glinting Dagger");
        attach(&mut g, sting, c);
        let bears = ready(&mut g, 1, "Grizzly Bears");
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
        act(&mut g, Action::Attack(c));
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(1)));
        act(
            &mut g,
            Action::Block {
                blocker: bears,
                attacker: c,
            },
        );
        act(&mut g, Action::FinishBlocks);
        let before = Game::subtype_recursion_backstop_trips();
        assert!(!g.has_subtype(bears, "Goblin"));
        assert!(!g.keywords(c).has(Keywords::FIRST_STRIKE), "not a Goblin or Orc");
        assert!(g.keywords(c).has(Keywords::HASTE));
        assert_eq!(Game::subtype_recursion_backstop_trips(), before);
    });
}

/// Adam's Cloud deck in one board: Cloud, Planet's Champion wearing Rancor, Halvar ("enchanted or
/// equipped"), Firion ("equipped creatures"), Bruenor (+2/+0 per Equipment), Kellan (+1/+0 per Aura
/// or Equipment on Kellan). Each of those asks attachments for their subtypes while statics are
/// worked out; with Cloud's Aura that recursed. The answers are the cards' own.
#[test]
fn statics_recursion_cloud_deck_board() {
    deep(|| {
        let mut g = table();
        let cloud = ready(&mut g, 0, "Cloud, Planet's Champion");
        let rancor = put(&mut g, 0, "Rancor");
        attach(&mut g, rancor, cloud);
        put(&mut g, 0, "Halvar, God of Battle // Sword of the Realms");
        put(&mut g, 0, "Firion, Wild Rose Warrior");
        put(&mut g, 0, "Bruenor Battlehammer");
        let kellan = put(&mut g, 0, "Kellan, the Fae-Blooded // Birthright Boon");
        let armor = put(&mut g, 0, "Ethereal Armor");
        attach(&mut g, armor, kellan);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let hammer = put(&mut g, 0, "Loxodon Warhammer");
        attach(&mut g, hammer, bears);
        let before = Game::subtype_recursion_backstop_trips();

        let kc = g.keywords(cloud);
        assert!(kc.has(Keywords::DOUBLE_STRIKE), "Halvar: enchanted");
        assert!(kc.has(Keywords::TRAMPLE), "Rancor");
        assert!(
            !kc.has(Keywords::INDESTRUCTIBLE),
            "Cloud's own: only while equipped"
        );
        assert!(!kc.has(Keywords::HASTE), "Firion: only equipped creatures");
        let kb = g.keywords(bears);
        assert!(kb.has(Keywords::HASTE) && kb.has(Keywords::DOUBLE_STRIKE) && kb.has(Keywords::LIFELINK));
        // 2 + Warhammer 3 + Bruenor 2 (one Equipment) + Kellan 1 (one Aura on Kellan).
        assert_eq!(g.power(bears), 8);
        // Rancor 2 + Kellan 1; Bruenor counts no Equipment on Cloud.
        assert_eq!(g.power(cloud), g.def_of(cloud).power + 3);
        assert!(!g.has_subtype(cloud, "Goblin") && g.has_subtype(cloud, "Human"));
        assert!(g.has_subtype(hammer, "Equipment") && !g.has_subtype(rancor, "Equipment"));
        assert_eq!(
            Game::subtype_recursion_backstop_trips(),
            before,
            "the layer fix, not the backstop"
        );
    });
}

/// The backstop: a (made-up) Aura that makes the enchanted creature an Angel "as long as it's
/// blocking or blocked by an Angel", on both creatures in a block. The two subtypes depend on each
/// other, which no layer ordering untangles. Past the depth limit `has_subtype` answers from printed
/// and base characteristics instead of recursing, so the query finishes.
#[test]
fn statics_recursion_backstop_ends_a_self_referential_subtype_static() {
    deep(|| {
        let mut defs = (*set("CMD").unwrap().defs).clone();
        let destiny = &mut defs[cid("Angelic Destiny")];
        let st = destiny
            .statics
            .iter_mut()
            .find(|s| s.subtype == Some("Angel"))
            .expect("Angelic Destiny's static");
        st.condition = Some(StaticCondition::LpPaAttachedBlockingOrBlockedBySubtype(&[
            "Angel",
        ]));
        let mut g = table_with(Arc::new(defs));
        let a = ready(&mut g, 0, "Grizzly Bears");
        let b = ready(&mut g, 1, "Grizzly Bears");
        let (da, db) = (
            put(&mut g, 0, "Angelic Destiny"),
            put(&mut g, 1, "Angelic Destiny"),
        );
        attach(&mut g, da, a);
        attach(&mut g, db, b);
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
        act(&mut g, Action::Attack(a));
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(1)));
        g.combat.as_mut().unwrap().blocks.push((b, a)); // setup: b blocks a
        let before = Game::subtype_recursion_backstop_trips();
        let _ = g.has_subtype(a, "Angel"); // either answer; it returns
        assert!(
            Game::subtype_recursion_backstop_trips() > before,
            "the backstop ended it"
        );
        assert!(g.has_subtype(a, "Bear") && !g.has_subtype(a, "Goblin"));
        // A finite answer on a modest stack too (a 2 MB worker thread).
        std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(move || g.has_subtype(b, "Angel"))
            .unwrap()
            .join()
            .expect("no stack overflow at the depth limit");
    });
}
