//! Audit 1 (12-14, "what can I do with this card?"): for each card named in AUDIT_CARDS (a JSON list of
//! names), the actions the engine offers for it in hand, on the battlefield, in the graveyard and in exile,
//! on a table with plenty of mana of every color. One JSON line per card to AUDIT_OUT. Findings only:
//! `cargo test --release -p bolt-cards --test audit_actions -- --ignored --nocapture`.
#![allow(dead_code)]

use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Step, Zone};

fn cid(name: &str) -> Option<usize> {
    set("CMD").unwrap().index_of(name)
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name).expect(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Player 0's main phase on turn 3 of a 2-seat Commander game: 8 of each basic land each, Sol Ring and
/// Llanowar Elves for player 0; Grizzly Bears, Sol Ring, Rhystic Study and Liliana for player 1 (targets);
/// a creature and an instant in each graveyard; two Plains in player 0's hand (discard costs).
fn base() -> Game {
    let s = set("CMD").unwrap();
    let plains = vec![cid("Plains").unwrap(); 99];
    let decks: Vec<&[usize]> = vec![plains.as_slice(), plains.as_slice()];
    let c0 = [cid("Najeela, the Blade-Blossom").unwrap()]; // five-color identity (Command Tower)
    let c1 = [cid("Ms. Bumbleflower").unwrap()];
    let cmd: Vec<&[usize]> = vec![&c0, &c1];
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(s.defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest", "Wastes"] {
            for _ in 0..8 {
                put(&mut g, p, land);
            }
        }
        g.add_card(p, cid("Grizzly Bears").unwrap(), Zone::Graveyard);
        g.add_card(p, cid("Lightning Bolt").unwrap(), Zone::Graveyard);
    }
    // Player 0: artifacts, creatures to sacrifice, tap or crew with, a legendary creature with power 4+;
    // artifact and enchantment cards and escape fodder in the graveyard; a creature card in hand.
    for n in [
        "Sol Ring",
        "Commander's Sphere",
        "Llanowar Elves",
        "Llanowar Elves",
        "Llanowar Elves",
        "Grizzly Bears",
        "Grizzly Bears",
        "Old Gnawbone",
    ] {
        put(&mut g, 0, n);
    }
    for n in ["Sol Ring", "Rhystic Study"] {
        g.add_card(0, cid(n).unwrap(), Zone::Graveyard);
    }
    for _ in 0..8 {
        g.add_card(0, cid("Plains").unwrap(), Zone::Graveyard);
    }
    g.add_card(0, cid("Grizzly Bears").unwrap(), Zone::Hand);
    for n in [
        "Old Gnawbone",
        "Grizzly Bears",
        "Sol Ring",
        "Rhystic Study",
        "Liliana, Dreadhorde General",
    ] {
        put(&mut g, 1, n);
    }
    for _ in 0..2 {
        g.add_card(0, cid("Plains").unwrap(), Zone::Hand);
    }
    g.start_turn(3, 0);
    let mut guard = 0;
    while g.step != Step::Main1 {
        g.apply(Action::PassPriority).expect("pass");
        guard += 1;
        assert!(guard < 50);
    }
    g.manual_mana[0] = true; // list TapForMana moves
    g
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push(' '),
            c => o.push(c),
        }
    }
    o
}

/// The actions naming `me`, with `me` written SELF and other objects by card name.
fn naming(g: &Game, me: ObjId) -> Vec<String> {
    let mut out = Vec::new();
    for a in g.legal_actions() {
        let d = format!("{a:?}");
        let mut s = String::new();
        let mut hit = false;
        let mut rest = d.as_str();
        while let Some(i) = rest.find("ObjId(") {
            s.push_str(&rest[..i]);
            let after = &rest[i + 6..];
            let j = after.find(')').unwrap_or(after.len());
            let n: u32 = after[..j].parse().unwrap_or(u32::MAX);
            if n == me.0 {
                hit = true;
                s.push_str("SELF");
            } else if (n as usize) < g.objects.len() {
                s.push_str(&format!("<{}>", g.def_of(ObjId(n)).name));
            } else {
                s.push_str("<?>");
            }
            rest = &after[(j + 1).min(after.len())..];
        }
        s.push_str(rest);
        if hit {
            out.push(s);
        }
    }
    out
}

fn scenario(b: &Game, c: usize, zone: Zone) -> Result<Vec<String>, String> {
    catch_unwind(AssertUnwindSafe(|| {
        let mut g = b.clone();
        let id = g.add_card(0, c, zone);
        if zone == Zone::Battlefield {
            g.objects[id.0 as usize].since_turn = 0;
            g.objects[id.0 as usize].loyalty = 20; // a planeswalker put straight in has none (CR 306.5b)
            g.objects[id.0 as usize].counters = 10; // +1/+1-style counters for abilities that remove them
        }
        naming(&g, id)
    }))
    .map_err(|e| {
        e.downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "panic".into())
    })
}

fn list(r: &Result<Vec<String>, String>) -> String {
    match r {
        Ok(v) => format!(
            "[{}]",
            v.iter()
                .map(|s| format!("\"{}\"", esc(s)))
                .collect::<Vec<_>>()
                .join(",")
        ),
        Err(e) => format!(
            "{{\"panic\":\"{}\"}}",
            esc(&e.chars().take(300).collect::<String>())
        ),
    }
}

#[test]
#[ignore]
fn audit_actions() {
    if std::env::var("AUDIT_CARDS").is_err() {
        return; // a tool, run by hand with AUDIT_CARDS set (the gate runs ignored tests too)
    }
    let names: Vec<String> = serde_json::from_str(
        &std::fs::read_to_string(std::env::var("AUDIT_CARDS").expect("AUDIT_CARDS")).expect("read"),
    )
    .expect("json");
    let mut out = std::fs::File::create(std::env::var("AUDIT_OUT").expect("AUDIT_OUT")).expect("out");
    std::panic::set_hook(Box::new(|_| {}));
    let b = base();
    let s = set("CMD").unwrap();
    for name in &names {
        let Some(c) = cid(name) else {
            writeln!(out, "{{\"name\":\"{}\",\"in_pool\":false}}", esc(name)).unwrap();
            continue;
        };
        let d = &s.defs[c];
        let mana = d
            .mana
            .map(|m| {
                let mut t: String = "WUBRG"
                    .chars()
                    .enumerate()
                    .filter(|(i, _)| m.colors[*i])
                    .map(|(_, ch)| ch)
                    .collect();
                if m.colorless {
                    t.push('C');
                }
                t
            })
            .unwrap_or_default();
        writeln!(
            out,
            "{{\"name\":\"{}\",\"in_pool\":true,\"supported\":{},\"def\":{{\"activated\":{},\"loyalty\":{},\"land_mana\":\"{}\",\"kicker\":{},\"flashback\":{},\"alt_cost\":{},\"warp\":{},\"morph\":{}}},\"hand\":{},\"battlefield\":{},\"graveyard\":{},\"exile\":{}}}",
            esc(name),
            s.supported[c],
            d.activated.len(),
            d.loyalty_abilities.len(),
            mana,
            d.kicker.is_some(),
            d.flashback.is_some(),
            d.alt_cost.is_some(),
            d.warp.is_some(),
            d.morph.is_some(),
            list(&scenario(&b, c, Zone::Hand)),
            list(&scenario(&b, c, Zone::Battlefield)),
            list(&scenario(&b, c, Zone::Graveyard)),
            list(&scenario(&b, c, Zone::Exile)),
        )
        .unwrap();
    }
}

/// A bare table: player 0's main phase, no permanents; `with_wastes` gives player 0 two Wastes (to pay a
/// mana ability's own {1}, as a Signet needs).
fn bare(with_wastes: bool) -> Game {
    let s = set("CMD").unwrap();
    let plains = vec![cid("Plains").unwrap(); 99];
    let decks: Vec<&[usize]> = vec![plains.as_slice(), plains.as_slice()];
    let c0 = [cid("Najeela, the Blade-Blossom").unwrap()];
    let c1 = [cid("Ms. Bumbleflower").unwrap()];
    let cmd: Vec<&[usize]> = vec![&c0, &c1];
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(s.defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    if with_wastes {
        put(&mut g, 0, "Wastes");
        put(&mut g, 0, "Wastes");
    }
    g.start_turn(3, 0);
    let mut guard = 0;
    while g.step != Step::Main1 {
        g.apply(Action::PassPriority).expect("pass");
        guard += 1;
        assert!(guard < 50);
    }
    g
}

/// Mana payability (12-14): for each card and color in AUDIT_MANA ([[name, "WUBRGC"], ...]), whether the card
/// alone (on the battlefield since an earlier turn, plus two Wastes for colored probes) lets player 0 cast a
/// one-pip spell of that color (Savannah Lions, Aegis Turtle, Carrion Feeder, Fanatical Firebrand,
/// Llanowar Elves; Sol Ring for {C}, without the Wastes). Writes AUDIT_OUT.
#[test]
#[ignore]
fn audit_mana() {
    if std::env::var("AUDIT_MANA").is_err() {
        return; // a tool, run by hand with AUDIT_MANA set (the gate runs ignored tests too)
    }
    let todo: Vec<(String, String)> = serde_json::from_str(
        &std::fs::read_to_string(std::env::var("AUDIT_MANA").expect("AUDIT_MANA")).expect("read"),
    )
    .expect("json");
    let mut out = std::fs::File::create(std::env::var("AUDIT_OUT").expect("AUDIT_OUT")).expect("out");
    std::panic::set_hook(Box::new(|_| {}));
    let probes = [
        ('W', "Savannah Lions"),
        ('U', "Aegis Turtle"),
        ('B', "Carrion Feeder"),
        ('R', "Fanatical Firebrand"),
        ('G', "Llanowar Elves"),
        ('C', "Sol Ring"),
    ];
    let with = bare(true);
    let without = bare(false);
    for (name, colors) in &todo {
        let Some(c) = cid(name) else { continue };
        let mut res = Vec::new();
        for (col, probe) in probes {
            if !colors.contains(col) {
                continue;
            }
            let b = if col == 'C' { &without } else { &with };
            let r = catch_unwind(AssertUnwindSafe(|| {
                let mut g = b.clone();
                let id = g.add_card(0, c, Zone::Battlefield);
                g.objects[id.0 as usize].since_turn = 0;
                g.objects[id.0 as usize].counters = 10;
                let p = g.add_card(0, cid(probe).unwrap(), Zone::Hand);
                if g.legal_actions().contains(&Action::Cast(p)) {
                    return 1; // the auto-payer uses it
                }
                if reach(&g, p, 3) {
                    2 // only by activating it first (into the pool)
                } else {
                    0
                }
            }));
            res.push(format!(
                "\"{col}\":{}",
                match r {
                    Ok(1) => "true",
                    Ok(2) => "\"manual\"",
                    Ok(_) => "false",
                    Err(_) => "\"panic\"",
                }
            ));
        }
        writeln!(
            out,
            "{{\"name\":\"{}\",\"pay\":{{{}}}}}",
            esc(name),
            res.join(",")
        )
        .unwrap();
    }
}

/// Whether some sequence of at most `depth` moves (no passing, no casting anything else) makes `probe`
/// castable: a mana ability activated into the pool, its color chosen, and so on.
fn reach(g: &Game, probe: ObjId, depth: u32) -> bool {
    if depth == 0 {
        return false;
    }
    for a in g.legal_actions() {
        if matches!(a, Action::PassPriority | Action::PlayLand(_)) || format!("{a:?}").starts_with("Cast") {
            continue;
        }
        let mut h = g.clone();
        if catch_unwind(AssertUnwindSafe(|| h.apply(a).is_ok())).unwrap_or(false)
            && (h.legal_actions().contains(&Action::Cast(probe)) || reach(&h, probe, depth - 1))
        {
            return true;
        }
    }
    false
}

fn path(g: &Game, probe: ObjId, depth: u32) -> Option<Vec<String>> {
    if depth == 0 {
        return None;
    }
    for a in g.legal_actions() {
        if matches!(a, Action::PassPriority | Action::PlayLand(_)) || format!("{a:?}").starts_with("Cast") {
            continue;
        }
        let mut h = g.clone();
        if catch_unwind(AssertUnwindSafe(|| h.apply(a).is_ok())).unwrap_or(false) {
            let here = format!("{a:?} -> pending {:?} pool {:?}", h.pending, h.players[0].pool);
            if h.legal_actions().contains(&Action::Cast(probe)) {
                return Some(vec![here]);
            }
            if let Some(mut rest) = path(&h, probe, depth - 1) {
                rest.insert(0, here);
                return Some(rest);
            }
        }
    }
    None
}

/// AUDIT_TRACE="name" prints the moves that make a W probe castable with that card alone.
#[test]
#[ignore]
fn audit_trace() {
    if std::env::var("AUDIT_TRACE").is_err() {
        return; // a tool, run by hand with AUDIT_TRACE set (the gate runs ignored tests too)
    }
    let name = std::env::var("AUDIT_TRACE").expect("AUDIT_TRACE");
    let mut g = bare(true);
    let id = g.add_card(0, cid(&name).unwrap(), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    let probe = std::env::var("AUDIT_PROBE").unwrap_or_else(|_| "Savannah Lions".into());
    let p = g.add_card(0, cid(&probe).unwrap(), Zone::Hand);
    println!("card {id:?} probe {p:?}; first legal {:?}", g.legal_actions());
    for a in g.legal_actions() {
        if format!("{a:?}").contains(&format!("ObjId({})", id.0)) {
            let mut h = g.clone();
            let r = h.apply(a);
            println!(
                "  {a:?}: {:?} -> pending {:?} pool {:?}; cast? {}",
                r.map(|_| ()),
                h.pending,
                h.players[0].pool,
                h.legal_actions().contains(&Action::Cast(p))
            );
        }
    }
    println!("{:#?}", path(&g, p, 3));
}
