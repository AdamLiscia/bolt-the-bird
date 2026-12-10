//! Lane LS: a sample of the 323 loop combos in the playgroup decks
//! (~/bolt-handoff/merger/combo_counter_check_20261203.json), each built on a CMD board and played
//! through the `Loops` tracker the way a seat would: is the loop detected, and does a batch of 5
//! repeat it? Loops the tracker can't offer (draws, mandatory trigger chains) are asserted as such.
#![allow(dead_code)]

use bolt_cards::set;
use bolt_core::loops::{BatchResult, BatchStatus, Count, Loops};
use bolt_core::{Action, Game, ObjId, Outcome, Pending, Step, Target, Zone};

fn cid(name: &str) -> usize {
    let s = set("CMD").unwrap();
    let i = s
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"));
    assert!(s.supported[i], "{name} isn't supported");
    i
}

const W: u8 = 0;
const U: u8 = 1;
const B: u8 = 2;
const R: u8 = 3;
const G: u8 = 4;
const C: u8 = 5;

fn fillers(n: usize) -> Vec<usize> {
    let s = set("CMD").unwrap();
    (0..s.oracle.len())
        .map(|k| s.card_number(k))
        .filter(|&i| {
            s.is_supported(i)
                && s.defs[i].types.creature
                && s.defs[i].activated.is_empty()
                && s.defs[i].triggers.is_empty()
        })
        .take(n)
        .collect()
}

fn board_with(setup: impl FnOnce(&mut Game)) -> Game {
    let mut g = Game::empty(set("CMD").unwrap().defs.clone(), 7, 0);
    g.auto_pass = false;
    for p in 0..2 {
        g.players[p].life = 40;
        for c in fillers(20) {
            g.add_card(p, c, Zone::Library);
        }
    }
    setup(&mut g);
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        g.apply(Action::PassPriority).unwrap();
    }
    g.manual_mana[0] = true;
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn find(g: &Game, name: &str) -> ObjId {
    let d = cid(name);
    g.objects
        .iter()
        .filter(|o| o.def == d && !o.copy_token && !matches!(o.zone, Zone::Library | Zone::Gone))
        .map(|o| o.id)
        .next()
        .unwrap_or_else(|| panic!("{name}"))
}

fn act(g: &mut Game, t: &mut Loops, a: Action) {
    assert!(
        g.legal_actions().contains(&a),
        "{a:?} not offered; legal: {:?} (pending {:?})",
        g.legal_actions(),
        g.pending
    );
    t.before(g, a);
    let ev = g.apply(a).unwrap_or_else(|e| panic!("{e}"));
    t.after(g, &ev);
}

/// Passes until the stack is empty; decisions and targets are answered by `answer` (default: the
/// first legal action that isn't `No`).
fn settle_with(g: &mut Game, t: &mut Loops, answer: &dyn Fn(&Game, &[Action]) -> Option<Action>) {
    for _ in 0..500 {
        if g.is_over() {
            return;
        }
        let legal = g.legal_actions();
        match g.pending {
            Pending::Priority(_) if g.items.is_empty() && g.triggered.is_empty() => return,
            Pending::Priority(_) => act(g, t, Action::PassPriority),
            _ => {
                let a = answer(g, &legal)
                    .or_else(|| {
                        legal
                            .iter()
                            .copied()
                            .find(|&a| a != Action::No && a != Action::PassPriority)
                    })
                    .unwrap_or(legal[0]);
                act(g, t, a);
            }
        }
    }
    panic!("didn't settle");
}

fn settle(g: &mut Game, t: &mut Loops) {
    settle_with(g, t, &|_, _| None);
}

/// Plays `cycle` up to four times, then repeats the loop found 5 times.
struct Report {
    detected: bool,
    after_cycles: usize,
    delta: String,
    batch: Option<BatchResult>,
}

fn run(name: &str, mut g: Game, cycle: &dyn Fn(&mut Game, &mut Loops)) -> Report {
    let mut t = Loops::new(&[0], &[]);
    let mut after = 0;
    for k in 1..=4 {
        cycle(&mut g, &mut t);
        if g.is_over() {
            break;
        }
        if !t.offers(&g, 0).is_empty() {
            after = k;
            break;
        }
    }
    let offer = t.offers(&g, 0).last().map(|l| (l.id, l.delta.text(0)));
    let Some((id, delta)) = offer else {
        eprintln!(
            "COMBO {name}: not detected (loops {}, found {})",
            t.loops.len(),
            t.found.len()
        );
        return Report {
            detected: false,
            after_cycles: 0,
            delta: String::new(),
            batch: None,
        };
    };
    t.start_repeat(&g, 0, id, Count::N(5)).unwrap();
    let mut log = Vec::new();
    let mut r = t.run(&mut g, &mut log);
    while r.status == BatchStatus::Waiting {
        r = t.window_pass(&mut g, &mut log);
    }
    eprintln!(
        "COMBO {name}: detected after {after} cycle(s); delta: {delta}; x5: {} done {:?} {}",
        r.done, r.reason, r.text
    );
    Report {
        detected: true,
        after_cycles: after,
        delta,
        batch: Some(r),
    }
}

fn assert_loop(r: &Report) {
    assert!(r.detected);
    let b = r.batch.as_ref().unwrap();
    assert_eq!((b.status, b.done), (BatchStatus::Done, 5), "{}", b.json());
}

// ---- mana loops ----

#[test]
fn devoted_druid_vizier_of_remedies() {
    let g = board_with(|g| {
        put(g, 0, "Devoted Druid");
        put(g, 0, "Vizier of Remedies");
    });
    let r = run("Devoted Druid + Vizier of Remedies", g, &|g, t| {
        let d = find(g, "Devoted Druid");
        act(g, t, Action::TapForMana(d, G));
        act(g, t, Action::Activate(d, 0));
        settle(g, t);
    });
    assert_loop(&r);
    assert_eq!(r.delta, "+1 mana (G)");
}

#[test]
fn isochron_scepter_dramatic_reversal() {
    let mut g = board_with(|g| {
        for n in ["Sol Ring", "Sol Ring", "Wastes", "Wastes"] {
            put(g, 0, n);
        }
    });
    let mut t0 = Loops::new(&[], &[]);
    let reversal = g.add_card(0, cid("Dramatic Reversal"), Zone::Hand);
    let scepter = g.add_card(0, cid("Isochron Scepter"), Zone::Hand);
    let wastes: Vec<ObjId> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&c| g.name_of(c) == "Wastes")
        .collect();
    for w in wastes {
        act(&mut g, &mut t0, Action::TapForMana(w, C));
    }
    act(&mut g, &mut t0, Action::Cast(scepter));
    settle_with(&mut g, &mut t0, &|_, _| Some(Action::Pick(reversal)));
    let r = run(
        "Isochron Scepter + Dramatic Reversal (+ two Sol Rings)",
        g,
        &|g, t| {
            let rings: Vec<ObjId> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&c| g.name_of(c) == "Sol Ring")
                .collect();
            for ring in rings {
                act(g, t, Action::TapForMana(ring, C));
            }
            act(g, t, Action::Activate(find(g, "Isochron Scepter"), 0));
            settle(g, t);
            if let Pending::FreeCast(_) = g.pending {
                let copy = g
                    .legal_actions()
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast(_)))
                    .unwrap();
                act(g, t, copy);
                settle(g, t);
            }
        },
    );
    assert_loop(&r);
    assert_eq!(r.delta, "+2 mana (C)");
}

#[test]
fn deadeye_navigator_palinchron() {
    let mut g = board_with(|g| {
        put(g, 0, "Deadeye Navigator");
        for _ in 0..7 {
            put(g, 0, "Island");
        }
    });
    let mut t0 = Loops::new(&[], &[]);
    let pal = g.add_card(0, cid("Palinchron"), Zone::Hand);
    act(&mut g, &mut t0, Action::Cast(pal));
    settle_with(&mut g, &mut t0, &|_, l| {
        l.contains(&Action::Yes).then_some(Action::Yes)
    });
    let r = run("Deadeye Navigator + Palinchron", g, &|g, t| {
        let islands: Vec<ObjId> = g
            .battlefield
            .iter()
            .copied()
            .filter(|&c| g.name_of(c) == "Island")
            .collect();
        for i in islands {
            act(g, t, Action::TapForMana(i, U));
        }
        let pal = find(g, "Palinchron");
        act(g, t, Action::Activate(pal, 1)); // Deadeye's flicker, granted to its pair
        settle_with(g, t, &|_, l| l.contains(&Action::Yes).then_some(Action::Yes));
    });
    assert_loop(&r);
}

#[test]
fn basalt_monolith_forsaken_monument() {
    let g = board_with(|g| {
        put(g, 0, "Basalt Monolith");
        put(g, 0, "Forsaken Monument");
    });
    let r = run("Basalt Monolith + Forsaken Monument", g, &|g, t| {
        let m = find(g, "Basalt Monolith");
        act(g, t, Action::TapForMana(m, C));
        act(g, t, Action::Activate(m, 0));
        settle(g, t);
    });
    assert_loop(&r);
}

#[test]
fn basalt_monolith_nyxbloom_ancient() {
    let g = board_with(|g| {
        put(g, 0, "Basalt Monolith");
        put(g, 0, "Nyxbloom Ancient");
    });
    let r = run("Basalt Monolith + Nyxbloom Ancient", g, &|g, t| {
        let m = find(g, "Basalt Monolith");
        act(g, t, Action::TapForMana(m, C));
        act(g, t, Action::Activate(m, 0));
        settle(g, t);
    });
    assert_loop(&r);
    assert_eq!(r.delta, "+6 mana (C)");
}

#[test]
fn grim_monolith_nyxbloom_ancient() {
    let g = board_with(|g| {
        put(g, 0, "Grim Monolith");
        put(g, 0, "Nyxbloom Ancient");
    });
    let r = run("Grim Monolith + Nyxbloom Ancient", g, &|g, t| {
        let m = find(g, "Grim Monolith");
        act(g, t, Action::TapForMana(m, C));
        act(g, t, Action::Activate(m, 0));
        settle(g, t);
    });
    assert_loop(&r);
}

#[test]
fn basalt_monolith_kinnan() {
    let g = board_with(|g| {
        put(g, 0, "Basalt Monolith");
        put(g, 0, "Kinnan, Bonder Prodigy");
    });
    let r = run("Basalt Monolith + Kinnan, Bonder Prodigy", g, &|g, t| {
        let m = find(g, "Basalt Monolith");
        act(g, t, Action::TapForMana(m, C));
        settle(g, t);
        act(g, t, Action::Activate(m, 0));
        settle(g, t);
    });
    assert_loop(&r);
}

/// `creature` equipped with Umbral Mantle, tapped for `color`, then untapped with the Mantle.
fn mantle_cycle(creature: &'static str, color: u8) -> impl Fn(&mut Game, &mut Loops) {
    move |g, t| {
        let c = find(g, creature);
        let tap = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::TapForMana(x, k) if *x == c && *k == color))
            .unwrap_or(Action::Activate(c, 0)); // a mana ability scripted as an activated one
        act(g, t, tap);
        settle(g, t);
        let m = find(g, "Umbral Mantle");
        let untap = Action::Activate(m, 0); // the ability it grants, activated through the Mantle
        act(g, t, untap);
        settle(g, t);
    }
}

fn mantle_board(creature: &str, extra: &[&str]) -> Game {
    let mut g = board_with(|g| {
        put(g, 0, creature);
        put(g, 0, "Umbral Mantle");
        for e in extra {
            put(g, 0, e);
        }
    });
    let mut t0 = Loops::new(&[], &[]);
    let (m, c) = (find(&g, "Umbral Mantle"), find(&g, creature));
    act(&mut g, &mut t0, Action::Activate(m, 1)); // Equip {0}
    settle_with(&mut g, &mut t0, &|_, _| Some(Action::Target(Target::Object(c))));
    assert_eq!(g.obj(m).attached_to.map(|a| a.0), Some(c));
    g
}

#[test]
fn priest_of_titania_umbral_mantle() {
    let g = mantle_board(
        "Priest of Titania",
        &["Llanowar Elves", "Elvish Mystic", "Llanowar Elves"],
    );
    let r = run(
        "Priest of Titania + Umbral Mantle",
        g,
        &mantle_cycle("Priest of Titania", G),
    );
    assert_loop(&r);
    assert_eq!(r.delta, "+1 mana (G), +2 power on Priest of Titania");
}

#[test]
fn marwyn_umbral_mantle() {
    let mut g = mantle_board("Marwyn, the Nurturer", &[]);
    let m = find(&g, "Marwyn, the Nurturer");
    g.objects[m.0 as usize].counters = 3;
    let r = run(
        "Marwyn, the Nurturer + Umbral Mantle",
        g,
        &mantle_cycle("Marwyn, the Nurturer", G),
    );
    assert_loop(&r);
}

#[test]
fn circle_of_dreams_druid_umbral_mantle() {
    let g = mantle_board(
        "Circle of Dreams Druid",
        &["Llanowar Elves", "Elvish Mystic", "Llanowar Elves"],
    );
    let r = run(
        "Circle of Dreams Druid + Umbral Mantle",
        g,
        &mantle_cycle("Circle of Dreams Druid", G),
    );
    assert_loop(&r);
}

// ---- sacrifice loops ----

#[test]
fn ashnods_altar_pitiless_plunderer_reassembling_skeleton() {
    let g = board_with(|g| {
        put(g, 0, "Ashnod's Altar");
        put(g, 0, "Pitiless Plunderer");
        put(g, 0, "Reassembling Skeleton");
    });
    let r = run(
        "Ashnod's Altar + Pitiless Plunderer + Reassembling Skeleton",
        g,
        &|g, t| {
            let (altar, sk) = (find(g, "Ashnod's Altar"), find(g, "Reassembling Skeleton"));
            act(g, t, Action::ActivateWith(altar, 0, sk));
            settle(g, t);
            let treasure = g
                .battlefield
                .iter()
                .copied()
                .find(|&c| g.name_of(c) == "Treasure")
                .unwrap();
            act(g, t, Action::TapForMana(treasure, B));
            settle(g, t);
            let back = g
                .legal_actions()
                .into_iter()
                .find(|a| matches!(a, Action::Activate(x, _) if *x == sk))
                .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
            act(g, t, back);
            settle(g, t);
        },
    );
    assert_loop(&r);
}

#[test]
fn gravecrawler_phyrexian_altar_blood_artist_until_dead() {
    let g = board_with(|g| {
        put(g, 0, "Phyrexian Altar");
        put(g, 0, "Diregraf Ghoul");
        put(g, 0, "Blood Artist");
        put(g, 0, "Gravecrawler");
    });
    let cycle = |g: &mut Game, t: &mut Loops| {
        let (altar, gc) = (find(g, "Phyrexian Altar"), find(g, "Gravecrawler"));
        act(g, t, Action::ActivateWith(altar, 0, gc));
        settle_with(g, t, &|_, l| {
            l.iter()
                .copied()
                .find(|a| matches!(a, Action::Mode(m) if *m == B))
                .or(l
                    .iter()
                    .copied()
                    .find(|a| *a == Action::Target(Target::Player(1))))
        });
        let gc = find(g, "Gravecrawler");
        let cast = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Cast(x) | Action::CastFromGraveyard(x) if *x == gc))
            .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
        act(g, t, cast);
        settle_with(g, t, &|_, l| {
            l.iter()
                .copied()
                .find(|a| *a == Action::Target(Target::Player(1)))
        });
    };
    let r = run(
        "Gravecrawler + Phyrexian Altar + Blood Artist (+ a Zombie)",
        g.clone(),
        &cycle,
    );
    assert_loop(&r);
    // until_dead: the opponent loses 1 a loop.
    let mut g = g;
    let mut t = Loops::new(&[0], &[]);
    cycle(&mut g, &mut t);
    cycle(&mut g, &mut t);
    let id = t.offers(&g, 0)[0].id;
    let life = g.players[1].life;
    t.start_repeat(&g, 0, id, Count::UntilDead).unwrap();
    let mut log = Vec::new();
    let mut res = t.run(&mut g, &mut log);
    while res.status == BatchStatus::Waiting {
        res = t.window_pass(&mut g, &mut log);
    }
    eprintln!("COMBO until_dead: {}", res.json());
    assert_eq!(res.reason, Some("opponents_dead"));
    assert_eq!(res.status, BatchStatus::Done);
    assert_eq!(res.done as i32, life, "one life a loop");
    assert_eq!(g.result, Some(Outcome::Winner(0)));
}

// ---- loops a shortcut doesn't cover ----

#[test]
fn exquisite_blood_sanguine_bond_resolves_by_itself_with_no_anchor() {
    // A mandatory triggered loop: the stack never empties, so there is no position to repeat from (no
    // anchor). The engine plays it out on its own, through every trigger's target choice.
    let mut g = board_with(|g| {
        put(g, 0, "Exquisite Blood");
        put(g, 0, "Sanguine Bond");
    });
    let mut t = Loops::new(&[0], &[]);
    g.players[1].life = 10;
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    put(&mut g, 0, "Mountain");
    act(&mut g, &mut t, Action::Cast(bolt));
    act(&mut g, &mut t, Action::Target(Target::Player(1)));
    settle_with(&mut g, &mut t, &|_, l| {
        l.iter()
            .copied()
            .find(|a| *a == Action::Target(Target::Player(1)))
    });
    eprintln!(
        "COMBO Exquisite Blood + Sanguine Bond: no anchor, resolves on its own: {:?}",
        g.result
    );
    assert!(t.loops.is_empty());
    assert_eq!(g.result, Some(Outcome::Winner(0)));
}

#[test]
fn niv_mizzet_curiosity_draws_so_not_offered() {
    // Each draw pings, each ping draws: a mandatory chain that draws, so never a shortcut.
    let mut g = board_with(|_| {});
    let niv = put(&mut g, 0, "Niv-Mizzet, Parun");
    let cur = put(&mut g, 0, "Curiosity");
    g.objects[cur.0 as usize].attached_to = Some((niv, g.obj(niv).zcc));
    g.players[1].life = 10;
    let mut t = Loops::new(&[0], &[]);
    let opt = g.add_card(0, cid("Opt"), Zone::Hand);
    let island = put(&mut g, 0, "Island");
    act(&mut g, &mut t, Action::TapForMana(island, U));
    act(&mut g, &mut t, Action::Cast(opt));
    settle_with(&mut g, &mut t, &|_, l| {
        l.iter()
            .copied()
            .find(|a| *a == Action::Target(Target::Player(1)))
    });
    eprintln!(
        "COMBO Niv-Mizzet + Curiosity: draws, never offered: {:?}",
        g.result
    );
    assert!(t.loops.is_empty());
    assert_eq!(g.result, Some(Outcome::Winner(0)));
}

#[test]
fn blood_artist_gravecrawler_warren_soultrader() {
    let g = board_with(|g| {
        put(g, 0, "Warren Soultrader");
        put(g, 0, "Diregraf Ghoul");
        put(g, 0, "Blood Artist");
        put(g, 0, "Gravecrawler");
    });
    let opp = |_: &Game, l: &[Action]| {
        l.iter()
            .copied()
            .find(|a| *a == Action::Target(Target::Player(1)))
    };
    let r = run(
        "Blood Artist + Gravecrawler + Warren Soultrader (+ a Zombie)",
        g,
        &|g, t| {
            let (st, gc) = (find(g, "Warren Soultrader"), find(g, "Gravecrawler"));
            act(g, t, Action::ActivateWith(st, 0, gc));
            settle_with(g, t, &opp);
            let treasure = g
                .battlefield
                .iter()
                .copied()
                .find(|&c| g.name_of(c) == "Treasure")
                .unwrap();
            act(g, t, Action::TapForMana(treasure, B));
            settle(g, t);
            let gc = find(g, "Gravecrawler");
            let cast = g
                .legal_actions()
                .into_iter()
                .find(|a| matches!(a, Action::Cast(x) | Action::CastFromGraveyard(x) if *x == gc))
                .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
            act(g, t, cast);
            settle_with(g, t, &opp);
        },
    );
    assert_loop(&r);
    assert_eq!(r.delta, "opponent \u{2212}1 life");
}

#[test]
fn food_chain_squee() {
    let g = board_with(|g| {
        put(g, 0, "Food Chain");
        put(g, 0, "Squee, the Immortal");
    });
    let r = run("Food Chain + Squee, the Immortal", g, &|g, t| {
        let (fc, sq) = (find(g, "Food Chain"), find(g, "Squee, the Immortal"));
        let exile = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::ActivateWith(x, _, v) if *x == fc && *v == sq))
            .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
        act(g, t, exile);
        settle_with(g, t, &|_, l| {
            l.iter()
                .copied()
                .find(|a| matches!(a, Action::Mode(m) if *m == R))
        });
        let sq = find(g, "Squee, the Immortal");
        let cast = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Cast(x) if *x == sq))
            .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
        act(g, t, cast);
        settle(g, t);
    });
    // Food Chain's mana is kept apart (creature spells only): the delta counts it as restricted mana.
    assert_loop(&r);
    assert_eq!(r.delta, "+1 restricted mana");
}
