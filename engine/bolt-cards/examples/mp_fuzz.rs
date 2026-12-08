//! Multiplayer fuzz (phase 1b, mp_phase0_design.md §8.5): rules-vs-rules Commander games at N seats
//! on the playgroup deck file, checking the multiplayer invariants after every move.
//!
//!     mp_fuzz [--seats N] [--games G] [--decks FILE] [--seed0 S] [--threads T] [--check] [--quiet]
//!
//! Build it with the `fuzz` profile (release speed, debug assertions on), so a missed two-player
//! site (`Game::the_opponent` in a game of more than two) panics instead of picking a wrong player:
//!
//!     cargo run --profile fuzz --example mp_fuzz -- --seats 4 --games 2000
//!
//! Invariants: no panic; a player who left never has a choice to make; the game ends with one
//! player left or a draw (or hits the turn/move cap: "timeout"); once it's over every seat has a
//! place. `--check` also runs `Game::check_invariants` after every move (slower).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bolt_cards::set;
use bolt_core::{baseline, Action, CommanderOptions, Game, Outcome, Pending};

struct Deck {
    commanders: Vec<usize>,
    cards: Vec<usize>,
}

fn read_decks(path: &str) -> Vec<Deck> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut out = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let body = l.split('#').next().unwrap();
        let (cmd, cards) = body.split_once('|').expect("a Commander deck line");
        out.push(Deck {
            commanders: cmd.split(',').map(|x| x.trim().parse().unwrap()).collect(),
            cards: cards.split_whitespace().map(|x| x.parse().unwrap()).collect(),
        });
    }
    out
}

#[derive(Default, Clone)]
struct Report {
    k: usize,
    result: String,
    turns: u32,
    moves: usize,
    secs: f64,
    violation: Option<String>,
}

/// The decks game `k` seats (fixed by `k` alone) and its seed and first player.
fn job(k: usize, n: usize, n_decks: usize, seed0: u64) -> (Vec<usize>, u64, usize) {
    let decks = (0..n)
        .map(|i| (k * 7 + i * 13 + 3 * (k / n_decks)) % n_decks)
        .collect();
    (decks, seed0 + k as u64, k % n)
}

fn play(k: usize, n: usize, decks: &[Deck], seed0: u64, check: bool) -> Report {
    let t0 = Instant::now();
    let (idx, seed, first) = job(k, n, decks.len(), seed0);
    let max_turns = (40 * n as u32).max(80);
    let max_moves = (1500 * n).max(6000);
    let mut rep = Report {
        k,
        ..Default::default()
    };
    let out = catch_unwind(AssertUnwindSafe(|| -> Result<(String, u32, usize), String> {
        let cs = set("CMD").unwrap();
        let ds: Vec<&[usize]> = idx.iter().map(|&i| decks[i].cards.as_slice()).collect();
        let cm: Vec<&[usize]> = idx.iter().map(|&i| decks[i].commanders.as_slice()).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; bolt_core::game::MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(cs.defs.clone(), &ds, &cm, options, seed, first);
        g.commander_choice = true;
        g.multi_combat = std::env::var_os("MP_COMBAT").is_some();
        let mut moves = 0;
        // MP_FUZZ_TRACE=1: the last moves before a violation, for one game (--start K --games 1).
        let trace = std::env::var_os("MP_FUZZ_TRACE").is_some();
        let mut recent: std::collections::VecDeque<String> = std::collections::VecDeque::new();
        loop {
            if g.is_over() {
                let r = match g.result.unwrap() {
                    Outcome::Winner(w) => format!("p{w}"),
                    Outcome::Draw => "draw".into(),
                };
                if n > 2 && g.live_players() > 1 && g.end_reason.is_none() && g.result != Some(Outcome::Draw)
                {
                    return Err(format!("over with {} players still in", g.live_players()));
                }
                if n > 2 && g.placements().contains(&0) {
                    return Err(format!("placements incomplete: {:?}", g.placements()));
                }
                return Ok((r, g.turn, moves));
            }
            if g.turn > max_turns || moves >= max_moves {
                return Ok(("timeout".into(), g.turn, moves));
            }
            let who = g.pending.player().unwrap();
            if g.has_left(who) {
                let what = g.choosing.as_ref().map(|c| g.def_of(c.item.source).name.clone());
                let dec = g.decision.as_ref().map(|d| format!("{d:?}"));
                return Err(format!(
                    "seat {who} left but has to act: {:?} (choosing {what:?}, decision {dec:?}, turn {}, step {:?})",
                    g.pending, g.turn, g.step
                ));
            }
            let legal = g.legal_actions();
            if legal.is_empty() {
                return Err("no legal actions".into());
            }
            let a = baseline::choose(&g, &legal);
            if trace {
                let what = |o: Option<bolt_core::ObjId>| o.map(|c| g.def_of(c).name.clone());
                let src = g
                    .resolving
                    .as_ref()
                    .map(|r| r.item.source)
                    .or(g.choosing.as_ref().map(|c| c.item.source));
                recent.push_back(format!(
                    "t{} {:?} {:?} dec {:?} src {:?} -> {a:?}",
                    g.turn,
                    g.step,
                    g.pending,
                    g.decision,
                    what(src)
                ));
                if recent.len() > 25 {
                    recent.pop_front();
                }
            }
            let failed_before = g.failed_casts.len();
            g.apply(a).map_err(|e| format!("{a:?}: {e}"))?;
            moves += 1;
            if g.failed_casts.len() > failed_before {
                // A cast offered as legal and rolled back as unpayable: which game and card.
                // The action that began it (the rollback can come at its last target).
                let began = g.failed_casts.last().map_or(a, |e| e.2);
                let card = match began {
                    Action::Cast(c)
                    | Action::CastAlternative(c)
                    | Action::CastKicked(c)
                    | Action::CastFlashback(c)
                    | Action::CastFromGraveyard(c)
                    | Action::CastFromGraveyardAs(c, _)
                    | Action::CastModal(c, _)
                    | Action::CastX(c, _)
                    | Action::Activate(c, _)
                    | Action::ActivateX { id: c, .. } => Some(g.def_of(c).name.clone()),
                    _ => None,
                };
                eprintln!(
                    "MP_FUZZ_ROLLBACK game {k} turn {} seat {who} {began:?} {card:?}",
                    g.turn
                );
            }
            if check {
                // Stack cards vs spell items can disagree mid-cast in two-player games as well
                // (pre-existing, not a multiplayer invariant): not counted here.
                if let Err(e) = g.check_invariants() {
                    if !e.starts_with("stack cards") && !treasure_tapped_in_graveyard(&g, &e) {
                        if trace {
                            for r in &recent {
                                eprintln!("  {r}");
                            }
                        }
                        return Err(e);
                    }
                }
            }
            if matches!(g.pending, Pending::GameOver) != g.is_over() {
                return Err("pending and result disagree".into());
            }
        }
    }));
    match out {
        Ok(Ok((r, t, m))) => {
            rep.result = r;
            rep.turns = t;
            rep.moves = m;
        }
        Ok(Err(v)) => {
            rep.result = "violation".into();
            rep.violation = Some(v);
        }
        Err(p) => {
            let msg = p
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            rep.result = "panic".into();
            rep.violation = Some(msg);
        }
    }
    rep.secs = t0.elapsed().as_secs_f64();
    rep
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str, d: &str| -> String {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1).cloned())
            .unwrap_or_else(|| d.to_string())
    };
    let n: usize = arg("--seats", "4").parse().unwrap();
    let games: usize = arg("--games", "100").parse().unwrap();
    let start: usize = arg("--start", "0").parse().unwrap();
    let seed0: u64 = arg("--seed0", "9100000").parse().unwrap();
    let threads: usize = arg("--threads", "4").parse().unwrap();
    let path = arg("--decks", "../handoff/cmd/playable_decks.txt");
    let check = args.iter().any(|a| a == "--check");
    let quiet = args.iter().any(|a| a == "--quiet");
    let decks = Arc::new(read_decks(&path));
    // Panics are reported per game; keep their messages, not the default hook's output.
    let last_panic: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    {
        let lp = last_panic.clone();
        std::panic::set_hook(Box::new(move |info| {
            let loc = info
                .location()
                .map(|l| format!("{}:{}", l.file(), l.line()))
                .unwrap_or_default();
            lp.lock().unwrap().push(loc);
            if std::env::var_os("MP_FUZZ_BT").is_some() {
                // The engine frames of the panic (a debug-assertion or overflow site in a closure).
                let bt = std::backtrace::Backtrace::force_capture().to_string();
                let frames: Vec<&str> = bt
                    .lines()
                    .filter(|l| l.contains("bolt-core/src"))
                    .take(6)
                    .collect();
                eprintln!("{}", frames.join("\n"));
            }
        }));
    }
    let next = Arc::new(AtomicUsize::new(start));
    let reports = Arc::new(Mutex::new(Vec::new()));
    let t0 = Instant::now();
    let handles: Vec<_> = (0..threads)
        .map(|_| {
            let (next, reports, decks, lp) =
                (next.clone(), reports.clone(), decks.clone(), last_panic.clone());
            std::thread::spawn(move || loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= start + games {
                    break;
                }
                let mut r = play(k, n, &decks, seed0, check);
                if r.result == "panic" {
                    let at = lp.lock().unwrap().pop().unwrap_or_default();
                    r.violation = Some(format!("{} at {at}", r.violation.unwrap_or_default()));
                }
                if !quiet && r.violation.is_some() {
                    eprintln!("game {k} {}: {}", r.result, r.violation.as_deref().unwrap_or(""));
                }
                reports.lock().unwrap().push(r);
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    let mut reports = reports.lock().unwrap().clone();
    reports.sort_by_key(|r| r.k);
    let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
    for r in &reports {
        let key = if r.result.starts_with('p') && r.result.len() == 2 {
            "win".to_string()
        } else {
            r.result.clone()
        };
        *counts.entry(key).or_default() += 1;
    }
    let played: Vec<&Report> = reports.iter().filter(|r| r.violation.is_none()).collect();
    let mean =
        |f: &dyn Fn(&Report) -> f64| played.iter().map(|r| f(r)).sum::<f64>() / played.len().max(1) as f64;
    let mut sites: std::collections::BTreeMap<String, usize> = Default::default();
    for r in &reports {
        if let Some(v) = &r.violation {
            let at = v.rsplit(" at ").next().unwrap_or(v).to_string();
            *sites
                .entry(if r.result == "panic" { at } else { v.clone() })
                .or_default() += 1;
        }
    }
    println!(
        "MP_FUZZ seats={n} games={} {:?} wall={:.0}s mean_game={:.2}s mean_turns={:.1} mean_moves={:.0}",
        reports.len(),
        counts,
        t0.elapsed().as_secs_f64(),
        mean(&|r| r.secs),
        mean(&|r| r.turns as f64),
        mean(&|r| r.moves as f64),
    );
    for (s, c) in sites.iter().take(40) {
        println!("  {c:5} {s}");
    }
    let bad = reports.iter().filter(|r| r.violation.is_some()).count();
    std::process::exit(if bad == 0 { 0 } else { 1 });
}

/// A known 2-player engine bug (fixed on branch bugs-2p, the identity-breaking batch): a Treasure
/// making two mana with a doubler is tapped again in the graveyard by its second unit. Tolerated
/// here when that's the only off-battlefield state: tapped, no damage, no counters, a Treasure-like
/// source.
fn treasure_tapped_in_graveyard(g: &Game, e: &str) -> bool {
    e.starts_with("off-battlefield object carries state")
        && g.objects
            .iter()
            .filter(|o| {
                o.zone != bolt_core::Zone::Battlefield && (o.tapped || o.damage != 0 || o.counters != 0)
            })
            .all(|o| o.damage == 0 && o.counters == 0 && g.def_of(o.id).sac_for_mana)
}
