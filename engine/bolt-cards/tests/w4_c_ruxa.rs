//! Cards push 4, engine lane "ruxa". Scripts in src/scripts/w4_c_ruxa.rs; the engine's part is
//! bolt-core game/w4c_ruxa.rs. Helpers copied from tests/w4_c_blockedby.rs.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::w4c_ruxa::{Which, While, Whose, GRANTS};
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::act;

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

/// Kills `victim` with player 0's Murder, answering everything after with `f`.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, f);
}

/// Answers `Yes` to the first `yes` questions asked, then `No` (else the first legal action).
fn answers(yes: usize) -> impl FnMut(&Game) -> Action {
    let mut asked = 0;
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) || l.contains(&Action::No) {
            asked += 1;
            if asked <= yes && l.contains(&Action::Yes) {
                return Action::Yes;
            }
            if l.contains(&Action::No) {
                return Action::No;
            }
        }
        l[0]
    }
}

/// Starts seat `q`'s turn `turn` and passes until the first trigger of its upkeep is choosing a
/// target or the upkeep's stack resolves to `Main1`.
fn to_upkeep_target(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    advance(g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_)) || (g.step == Step::Main1 && g.items.is_empty())
    });
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A Commander game with only these lands per player (none of the five-of-each).
fn bare(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for p in 0..n {
        for l in lands {
            put(&mut g, p, l);
        }
    }
    g
}

/// `n` players without lands (few permanents, so no city's blessing), each with a card in hand.
fn empty(n: usize) -> Game {
    let mut g = bare(n, &[]);
    g.multi_combat = n > 2;
    for p in 0..n {
        hand(&mut g, p, "Plains");
    }
    g
}

/// The seat attacked: 1 of 2, or 2 of 4 (not next to seat 0).
fn attacked(n: usize) -> usize {
    n / 2
}

fn at(g: &Game, c: ObjId, q: usize) -> Action {
    if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    }
}

fn to_attacks(g: &mut Game) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
}

/// The card's rules text without reminder text, which is no rules text (CR 207.2a).
fn rules_text(text: Option<&str>) -> String {
    let mut depth = 0;
    let mut out = String::new();
    for ch in text.unwrap_or("").chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_string()
}

/// The own-text check against the text of every supported creature, front and back faces.
#[test]
fn a_creature_has_no_abilities_exactly_when_its_card_has_no_rules_text() {
    // Its only text is reminder text, but Forest gives it "{T}: Add {G}" (CR 305.6).
    const LAND_TYPE: &[&str] = &["Dryad Arbor"];
    let (mut wrong, mut without) = (Vec::new(), 0);
    let s = set("CMD").unwrap();
    for (c, d) in s.defs.iter().enumerate() {
        let Some(o) = s.oracle_of(c).filter(|_| s.supported[c]) else {
            continue;
        };
        let mut faces = vec![(d, o.oracle_text.as_deref())];
        if let (Some(b), Some(t)) = (&d.back, &o.back) {
            faces.push((&**b, t.oracle_text.as_deref()));
        }
        for (d, text) in faces {
            if !d.types.creature {
                continue;
            }
            let none = rules_text(text).is_empty() && !LAND_TYPE.contains(&d.name.as_str());
            without += usize::from(none);
            if d.w4c_ruxa_no_abilities() != none {
                wrong.push(format!("{}: text {:?}", d.name, text));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
    assert!(without >= 20, "only {without} creatures without abilities");
}

/// Tokens have no card text here: their definition alone tells.
#[test]
fn tokens_are_judged_by_their_definition() {
    let s = set("CMD").unwrap();
    let any = |name: &str, none: bool| {
        (0..s.defs.len())
            .any(|c| s.is_token(c) && s.defs[c].name == name && s.defs[c].w4c_ruxa_no_abilities() == none)
    };
    assert!(any("Saproling", true) && any("Zombie", true));
    assert!(any("Thopter", false) && !any("Thopter", true)); // flying
    assert!(any("Food", false) && !any("Food", true)); // an activated ability
    for (c, d) in s.defs.iter().enumerate() {
        if s.is_token(c) && (d.keywords != Keywords::NONE || !d.triggers.is_empty()) {
            assert!(!d.w4c_ruxa_no_abilities(), "{}", d.name);
        }
    }
    // A face-down creature is a 2/2 without abilities (CR 708.2a).
    assert!(bolt_core::CardDef::creature("", "", 2, 2, Keywords::NONE).w4c_ruxa_no_abilities());
}

/// Seat 0's graveyard, and one creature in seat 2's: the cards Ruxa may return.
fn graveyards(g: &mut Game) -> [ObjId; 2] {
    let fine = [
        graveyard(g, 0, "Grizzly Bears"),
        // The Adventure isn't the creature's ability (CR 715.4).
        graveyard(g, 0, "Embereth Shieldbreaker // Battle Display"),
    ];
    for name in ["Serra Angel", "Llanowar Elves", "Dryad Arbor", "Forest", "Murder"] {
        graveyard(g, 0, name);
    }
    graveyard(g, 2, "Savannah Lions");
    fine
}

#[test]
fn ruxa_returns_a_creature_card_without_abilities_as_it_enters_and_attacks() {
    let mut g = multi(4);
    let fine = graveyards(&mut g);
    let ruxa = hand(&mut g, 0, "Ruxa, Patient Professor");
    act(&mut g, Action::Cast(ruxa));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    let mut offered = object_targets(&g);
    offered.sort_unstable_by_key(|x| x.0);
    assert_eq!(offered, fine);
    act(&mut g, Action::Target(Target::Object(fine[1])));
    run(&mut g, first);
    assert_eq!(g.obj(fine[1]).zone, Zone::Hand);
    assert_eq!(g.obj(fine[0]).zone, Zone::Graveyard);
    // It attacks seat 2: the other one.
    g.objects[ruxa.0 as usize].since_turn = 0;
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(ruxa, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_)) || g.obj(fine[0]).zone == Zone::Hand
    });
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert_eq!(object_targets(&g), [fine[0]]);
        act(&mut g, Action::Target(Target::Object(fine[0])));
        run(&mut g, first);
    }
    assert_eq!(g.obj(fine[0]).zone, Zone::Hand);
}

#[test]
fn ruxas_trigger_does_nothing_without_such_a_card() {
    let mut g = multi(4);
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let theirs = graveyard(&mut g, 2, "Grizzly Bears");
    let ruxa = hand(&mut g, 0, "Ruxa, Patient Professor");
    cast_with(&mut g, ruxa, first);
    assert_eq!(g.obj(ruxa).zone, Zone::Battlefield);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn every_lane_ruxa_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_RUXA_SCRIPTED {
        supported(name);
    }
}

// ---- Which cards give creatures abilities ----

/// Keyword abilities that aren't `Keywords` bits, as they start in card text. One that's missing here
/// isn't noticed by the test below.
const OTHER_KEYWORDS: &[&str] = &[
    "protection from",
    "hexproof from",
    "ward ",
    "ward.",
    "ward—",
    "ward,",
    "myriad",
    "toxic",
    "infect",
    "prowess",
    "riot",
    "decayed",
    "dethrone",
    "exalted",
    "annihilator",
    "changeling",
    "persist",
    "wither",
    "cascade",
    "plainswalk",
    "mountainwalk",
    "nonbasic landwalk",
    "skulk",
    "bushido",
    "flanking",
    "melee",
    "training",
    "mentor",
    "afflict",
    "battle cry",
    "evolve",
    "extort",
    "exploit",
    "rampage",
    "firebending",
    "fabricate",
    "unleash",
    "undaunted",
    "crew ",
    "equip",
    "evoke",
    "encore",
    "unearth",
    "scavenge",
    "embalm",
    "eternalize",
    "escape",
    "flashback",
    "retrace",
    "dredge",
    "horsemanship",
    "banding",
    "phasing",
    "vanishing",
    "fading",
    "bloodthirst",
    "modular",
    "sunburst",
    "haunt",
    "absorb",
    "provoke",
    "frenzy",
    "poisonous",
    "soulbond",
    "outlast",
    "renown",
    "ingest",
    "afterlife",
    "mobilize",
    "echo",
    "enlist",
    "backup",
    "offspring",
    "suspend",
    "storm",
    "convoke",
    "improvise",
    "delve",
    "affinity",
    "demonstrate",
    "casualty",
    "split second",
    "umbra armor",
    "cycling",
    "foretell",
    "harmonize",
    "miracle",
    "warp",
    "web-slinging",
    "ripple",
    "boast",
    "all activated abilities",
];

/// The card's sentences, reminder text left out and each quoted ability written "@".
fn sentences(text: Option<&str>) -> Vec<String> {
    let (mut out, mut quote, mut quoted) = (String::new(), String::new(), false);
    for ch in rules_text(text).chars() {
        match (ch, quoted) {
            ('"', false) => quoted = true,
            ('"', true) => {
                out.push('@');
                match quote.chars().last() {
                    Some('.' | '!') => out.push('.'),
                    Some(',') => out.push(','),
                    _ => {}
                }
                quote.clear();
                quoted = false;
            }
            (c, true) => quote.push(c),
            ('•', false) => out.push('\n'),
            (c, false) => out.push(c),
        }
    }
    out.lines()
        .flat_map(|l| l.split(". "))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// For each place where the text says that something has (or `gain`: gains) an ability that isn't a
/// `Keywords` bit: what's before the verb, in lower case.
fn givers(text: Option<&str>, gain: bool) -> Vec<String> {
    let verbs = if gain {
        [" gains ", " gain "]
    } else {
        [" has ", " have "]
    };
    let mut v = Vec::new();
    for s in sentences(text) {
        let s = s.to_lowercase();
        for verb in verbs {
            let found = s.match_indices(verb).find(|(i, _)| {
                let rest = format!("{}.", &s[i + verb.len()..]);
                rest.contains('@') || OTHER_KEYWORDS.iter().any(|k| rest.contains(k))
            });
            v.extend(found.map(|(i, _)| s[..i].trim().to_string()));
        }
    }
    v
}

/// Whether `who` (before "has" or "have") isn't about other creatures: the card itself, spells, lands,
/// players, cards in hand.
fn not_about_creatures(card: &str, who: &str) -> bool {
    const NOT: &[&str] = &[
        "spell",
        "lands you control",
        "all lands",
        "enchanted land",
        "land cards",
        "planeswalkers",
        "auras attached",
        "treasures you",
        "foods you",
        "vehicles you",
        "equipment you",
        "in your hand",
        "instant and sorcery card",
        "those tokens",
        "this creature",
        "an opponent",
        "the aetherspark is",
        // Noncreature permanents, which have text of their own (and it gives haste besides).
        "each non-equipment artifact",
    ];
    let name = card.split(" // ").next().unwrap_or(card);
    let name = name.split(',').next().unwrap_or(name).to_lowercase();
    NOT.iter().any(|n| who.contains(n))
        || (who.ends_with(" it") && !who.ends_with(" on it"))
        || matches!(who, "it" | "they" | "you" | "you may")
        || [" they", " that", " you", " you may", "doesn't"]
            .iter()
            .any(|e| who.ends_with(e))
        || who.starts_with("it ")
        || who.ends_with(&name)
}

/// The cards that make something gain an ability, and that `Game::w4c_ruxa_gained` (or the check of
/// copies, or `Game::keywords`) reads where the engine keeps it.
const CREATURES_GAIN: &[&str] = &[
    "Afterlife Insurance",
    "Akroma's Will",
    "Alseid of Life's Bounty",
    "Banishing Knack",
    "Benevolent Bodyguard",
    "Bloodlord of Vaasgoth",
    "Cartel Aristocrat",
    "Choreographed Sparks",
    "Desdemona, Freedom's Edge",
    "Fake Your Own Death",
    "Feign Death",
    "Fire Nation Palace",
    "Flayer of Loyalties",
    "Gisa, Glorious Resurrector",
    "Giver of Runes",
    "Herd Heirloom",
    "Hideous Taskmaster",
    "Jareth, Leonine Titan",
    "Jaxis, the Troublemaker",
    "Legolas's Quick Reflexes",
    "Malakir Rebirth // Malakir Mire",
    "Mother of Runes",
    "Nalfeshnee",
    "Not Dead After All",
    "Olivia, Crimson Bride",
    "Open into Wonder",
    "Pain 101",
    "Perigee Beckoner",
    "Pippin, Guard of the Citadel",
    "Pristine Skywise",
    "Retraction Helix",
    "Rivaz of the Claw",
    "Seasoned Dungeoneer",
    "Serra Paragon",
    "Skrelv, Defector Mite",
    "Sokrates, Athenian Teacher",
    "Subterfuge",
    "Tainted Strike",
    "The Book of Exalted Deeds",
    "The Eighth Doctor",
    "The Grand Evolution",
    "Tower of the Magistrate",
    "Triumph of the Hordes",
    "Undying Malice",
    "Veil of Summer",
    "Vincent's Limit Break",
    "Yidris, Maelstrom Wielder",
    "Zinnia, Valley's Voice",
];

/// The cards that make something else gain one: players, lands, planeswalkers, instants and sorceries,
/// cards in exile, or the card itself, which has text of its own.
const OTHERS_GAIN: &[&str] = &[
    "Animate Dead",
    "Backdraft Hellkite",
    "Dance of the Dead",
    "Delay",
    "Emrakul, the Exigent Doom",
    "Eon Frolicker",
    "Epochrasite",
    "Flashback",
    "Kellan, Planar Trailblazer",
    "Kwia Vigorbloom",
    "Past in Flames",
    "Perch Protection",
    "Rain of Filth",
    "Snapcaster Mage",
    "Songcrafter Mage",
    "Sphinx of Forgotten Lore",
    "Stingcaster Mage",
    "Taigam, Master Opportunist",
    "Teferi's Protection",
    "The One Ring",
    "Urza's Saga",
];

/// The words are there, but they give no creature an ability: double strike is a `Keywords` bit
/// (Equipment), its own bushido, "if it didn't have decayed", artifacts that aren't creatures.
const GIVES_NONE: &[&str] = &[
    "Brass Knuckles",
    "Dan Lewis",
    "Fumiko the Lowblood",
    "Gavel of the Righteous",
    "Wilhelt, the Rotcleaver",
];

/// A card (or face) that says creatures have or gain an ability that isn't a `Keywords` bit is in
/// `GRANTS` (has) or in one of the lists above (gains). A card added later that fails here needs, for
/// "have", a row in bolt-core game/w4c_ruxa.rs `GRANTS`; for "gain", a line in `w4c_ruxa_gained` if
/// it uses a list that function doesn't read yet, and then its name above.
#[test]
fn every_card_that_gives_creatures_abilities_is_known() {
    let s = set("CMD").unwrap();
    let mut missing = Vec::new();
    for (c, d) in s.defs.iter().enumerate() {
        let Some(o) = s.oracle_of(c).filter(|_| s.supported[c]) else {
            continue;
        };
        let mut texts = vec![(d.name.as_str(), o.oracle_text.as_deref())];
        if let Some(b) = &o.back {
            texts.push((b.name.as_str(), b.oracle_text.as_deref()));
        }
        for half in o.omen.iter().chain(&o.split) {
            texts.push((d.name.as_str(), half.oracle_text.as_deref()));
        }
        for (name, text) in texts {
            for who in givers(text, false) {
                let known = GRANTS.iter().any(|g| g.card == name) || GIVES_NONE.contains(&name);
                if !not_about_creatures(name, &who) && !known {
                    missing.push(format!("GRANTS: {name}: {who} has ..."));
                }
            }
            let known = CREATURES_GAIN.contains(&name) || OTHERS_GAIN.contains(&name);
            if !known {
                missing.extend(
                    givers(text, true)
                        .iter()
                        .map(|who| format!("w4c_ruxa_gained: {name}: {who} gains ...")),
                );
            }
        }
    }
    assert!(
        missing.is_empty(),
        "{} missing:\n{}",
        missing.len(),
        missing.join("\n")
    );
}

#[test]
fn every_row_names_a_card_face_or_token_once() {
    let s = set("CMD").unwrap();
    for (i, g) in GRANTS.iter().enumerate() {
        let is = |n: &str| n == g.card;
        assert!(
            s.defs
                .iter()
                .any(|d| is(&d.name) || d.back.as_ref().is_some_and(|b| is(&b.name))),
            "{} is no card",
            g.card
        );
        assert!(GRANTS[..i].iter().all(|h| h.card != g.card), "{} twice", g.card);
    }
}

// ---- Creatures with and without abilities ----

/// Four seats; seat 0 has Ruxa and a Grizzly Bears, which is returned.
fn with_bears() -> (Game, ObjId) {
    let mut g = multi(4);
    put(&mut g, 0, "Ruxa, Patient Professor");
    let bears = put(&mut g, 0, "Grizzly Bears");
    (g, bears)
}

fn size(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

/// Attaches the Aura or Equipment `a` to `c`, as if it had been there.
fn attach(g: &mut Game, a: ObjId, c: ObjId) {
    let zcc = g.obj(c).zcc;
    g.objects[a.0 as usize].attached_to = Some((c, zcc));
}

#[test]
fn games_without_ruxa_leave_the_hook_off() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w4c_ruxa.on);
    assert_eq!(size(&g, bears), (2, 2));
    put(&mut g, 2, "Ruxa, Patient Professor");
    assert!(g.w4c_ruxa.on);
    assert_eq!(size(&g, bears), (2, 2)); // another player's Ruxa
}

#[test]
fn your_creatures_without_abilities_get_plus_one() {
    let (mut g, bears) = with_bears();
    let walker = put(&mut g, 0, "Phyrexian Walker");
    let knight = put(&mut g, 0, "Embereth Shieldbreaker // Battle Display");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    let arbor = put(&mut g, 0, "Dryad Arbor");
    let ruxa = named(&g, 0, "Ruxa, Patient Professor")[0];
    assert_eq!(size(&g, bears), (3, 3));
    assert_eq!(size(&g, walker), (1, 4));
    assert_eq!(size(&g, knight), (3, 2)); // the Adventure isn't its ability
    assert_eq!(size(&g, theirs), (2, 2));
    assert_eq!(size(&g, angel), (4, 4));
    assert_eq!(size(&g, arbor), (1, 1)); // "{T}: Add {G}", from Forest
    assert_eq!(size(&g, ruxa), (4, 4));
    murder(&mut g, ruxa, first);
    assert_eq!(size(&g, bears), (2, 2));
}

/// Each row, by putting the card there. The rows that need more than being there have their own tests
/// below, and those are left out here.
#[test]
fn a_creature_given_an_ability_by_a_permanent_has_one() {
    let (g, bears) = with_bears();
    let pool = set("CMD").unwrap();
    let mut wrong = Vec::new();
    for row in GRANTS {
        let Some(card) = pool.index_of(row.card) else {
            continue; // a back face or a token
        };
        if row.which != Which::Any || row.when != While::Always {
            continue;
        }
        let mut g = g.clone();
        let a = g.add_card(0, card, Zone::Battlefield);
        let theirs = put(&mut g, 2, "Grizzly Bears");
        let mine = match row.whose {
            Whose::Attached => {
                if !g.w4c_ruxa_has_no_abilities(bears) {
                    wrong.push(format!("{}: before it's attached", row.card));
                }
                attach(&mut g, a, bears);
                true
            }
            Whose::Yours | Whose::YourOthers | Whose::Everyones | Whose::EveryonesOthers => true,
            Whose::Paired | Whose::OwnedByYou | Whose::YourGraveyard => continue,
        };
        let all = matches!(row.whose, Whose::Everyones | Whose::EveryonesOthers);
        if g.w4c_ruxa_has_no_abilities(bears) == mine {
            wrong.push(format!("{}: yours", row.card));
        }
        if g.w4c_ruxa_has_no_abilities(theirs) == all {
            wrong.push(format!("{}: seat 2's", row.card));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn rows_for_some_creatures_count_only_for_those() {
    let (g, bears) = with_bears();
    // (The card, a creature without abilities it gives one to; the bears get none.)
    for (card, given) in [
        ("Elder Owyn Lyons", "Phyrexian Walker"),
        ("Kataki, War's Wage", "Phyrexian Walker"),
        ("Cybermen Squadron", "Phyrexian Walker"),
        ("Colonel Autumn", "Yargle, Glutton of Urborg"),
        ("Flowering of the White Tree", "Yargle, Glutton of Urborg"),
        ("Locutus of Borg", "Phyrexian Walker"),
        ("Goblin King", "Swab Goblin"),
        ("Feline Sovereign", "Savannah Lions"),
        ("Herald of Hoofbeats", "Embereth Shieldbreaker // Battle Display"),
        (
            "Titan of Eternal Fire",
            "Embereth Shieldbreaker // Battle Display",
        ),
    ] {
        let mut g = g.clone();
        put(&mut g, 0, card);
        let x = put(&mut g, 0, given);
        assert!(!g.w4c_ruxa_has_no_abilities(x), "{card}: {given}");
        assert!(g.w4c_ruxa_has_no_abilities(bears), "{card}: the bears");
    }
    // A counter, and Rishkar's "{T}: Add {G}".
    let mut h = g.clone();
    put(&mut h, 0, "Rishkar, Peema Renegade");
    assert_eq!(size(&h, bears), (3, 3));
    h.objects[bears.0 as usize].counters = 1;
    assert!(!h.w4c_ruxa_has_no_abilities(bears));
    assert_eq!(size(&h, bears), (3, 3)); // the counter's, no longer Ruxa's
                                         // Skyhunter Strike Force: only while you control your commander (lieutenant).
    let mut h = g.clone();
    put(&mut h, 0, "Skyhunter Strike Force");
    assert!(h.w4c_ruxa_has_no_abilities(bears));
    let commander = h.commanders[0].unwrap();
    h.move_card(commander, Zone::Battlefield);
    assert!(!h.w4c_ruxa_has_no_abilities(bears));
    // Sorcerer Class: from level 2.
    let mut h = g.clone();
    let class = put(&mut h, 0, "Sorcerer Class");
    assert!(h.w4c_ruxa_has_no_abilities(bears));
    h.objects[class.0 as usize].class_level = 2;
    assert!(!h.w4c_ruxa_has_no_abilities(bears));
    // Helm of the Ghastlord: a black creature, not a green one.
    let mut h = g.clone();
    let vampire = put(&mut h, 0, "Highborn Vampire");
    let helm = put(&mut h, 0, "Helm of the Ghastlord");
    attach(&mut h, helm, bears);
    assert!(h.w4c_ruxa_has_no_abilities(bears));
    attach(&mut h, helm, vampire);
    assert!(!h.w4c_ruxa_has_no_abilities(vampire));
    assert!(h.w4c_ruxa_has_no_abilities(bears));
}

#[test]
fn a_keyword_from_elsewhere_is_an_ability() {
    let (mut g, bears) = with_bears();
    let boots = put(&mut g, 0, "Swiftfoot Boots"); // hexproof and haste
    assert_eq!(size(&g, bears), (3, 3));
    attach(&mut g, boots, bears);
    assert_eq!(size(&g, bears), (2, 2));
}

/// Casts seat 0's `card` at `c`.
fn cast_at(g: &mut Game, card: &str, c: ObjId) {
    let x = hand(g, 0, card);
    cast_with(g, x, pick(vec![Target::Object(c)]));
}

#[test]
fn an_ability_gained_until_end_of_turn_counts_until_then() {
    let (g, bears) = with_bears();
    for (card, bonus) in [
        ("Feign Death", 0),
        ("Undying Malice", 0),
        ("Not Dead After All", 0),
        ("Fake Your Own Death", 2),
        ("Pain 101", 0),
        ("Tainted Strike", 1),
        ("Banishing Knack", 0),
        ("Retraction Helix", 0),
    ] {
        let mut g = g.clone();
        cast_at(&mut g, card, bears);
        assert_eq!(size(&g, bears), (2 + bonus, 2), "{card}");
        advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
        assert_eq!(size(&g, bears), (3, 3), "{card}: the next turn");
    }
}

#[test]
fn being_unblockable_or_unable_to_block_this_turn_is_no_ability() {
    let (g, bears) = with_bears();
    for card in ["Enter the Enigma", "Renegade Tactics"] {
        let mut g = g.clone();
        cast_at(&mut g, card, bears);
        assert_eq!(size(&g, bears), (3, 3), "{card}");
    }
}

#[test]
fn a_suspected_creature_has_abilities() {
    let (mut g, bears) = with_bears();
    let zcc = g.obj(bears).zcc;
    g.lpo.suspected.push((bears, zcc));
    assert_eq!(size(&g, bears), (2, 2));
}

#[test]
fn a_creature_that_lost_its_abilities_has_none() {
    let (mut g, _) = with_bears();
    let angel = put(&mut g, 0, "Serra Angel");
    let ruxa = named(&g, 0, "Ruxa, Patient Professor")[0];
    let aura = put(&mut g, 2, "Kenrith's Transformation");
    attach(&mut g, aura, angel);
    assert_eq!(size(&g, angel), (4, 4)); // an Elk 3/3, and Ruxa
                                         // Ruxa's own abilities lost: nobody gets a bonus.
    attach(&mut g, aura, ruxa);
    assert_eq!(size(&g, ruxa), (3, 3));
    assert_eq!(size(&g, angel), (4, 4)); // as printed
                                         // Abilities lost, and one given by the same Aura (indestructible).
    let mutation = put(&mut g, 2, "Darksteel Mutation");
    attach(&mut g, aura, angel);
    attach(&mut g, mutation, angel);
    assert!(!g.w4c_ruxa_has_no_abilities(angel));
}

#[test]
fn trample_for_all_your_creatures_ends_the_bonus() {
    let (mut g, _) = with_bears();
    let elemental = put(&mut g, 0, "Fire Elemental"); // 5/4
    let cub = put(&mut g, 0, "Alpine Grizzly"); // 4/2
    put(&mut g, 0, "Garruk's Uprising"); // trample
    assert!(!g.w4c_ruxa_has_no_abilities(elemental));
    assert_eq!(size(&g, elemental), (5, 4));
    assert_eq!(size(&g, cub), (4, 2));
}

#[test]
fn a_graveyard_card_that_was_given_an_ability_isnt_returned() {
    let mut g = multi(4);
    put(&mut g, 0, "Young Deathclaws"); // "Each creature card in your graveyard has scavenge."
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 2, "Grizzly Bears");
    assert!(!g.w4c_ruxa_has_no_abilities(mine));
    assert!(g.w4c_ruxa_has_no_abilities(theirs));
    let ruxa = hand(&mut g, 0, "Ruxa, Patient Professor");
    cast_with(&mut g, ruxa, first);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
}

#[test]
fn a_creature_cast_with_an_ability_it_gained_keeps_it() {
    let (mut g, _) = with_bears();
    put(&mut g, 0, "Zinnia, Valley's Voice"); // "Creature spells you cast gain offspring {2} ..."
    let c = hand(&mut g, 0, "Alpine Grizzly");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(!g.w4c_ruxa_has_no_abilities(c));
}

// ---- Combat damage as though it weren't blocked ----

/// Seat 0 attacks seat 2 with `attacker`, seat 2 blocks with `blocker`; on to the damage, answering
/// `yes` if asked. Whether it was asked.
fn blocked_attack(g: &mut Game, attacker: ObjId, blocker: ObjId, yes: bool) -> bool {
    to_attacks(g);
    act(g, Action::AttackPlayer(attacker, 2));
    advance(g, |g| g.pending == Pending::DeclareBlockers(2));
    act(g, Action::Block { blocker, attacker });
    let mut asked = false;
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match (&g.decision, g.pending) {
            (Some(Decision::AssignAsThoughUnblocked { card, .. }), _) => {
                assert_eq!((*card, g.pending), (attacker, Pending::Decide(0)));
                asked = true;
                if yes {
                    Action::Yes
                } else {
                    Action::No
                }
            }
            (_, Pending::Priority(_)) => Action::PassPriority,
            (_, Pending::DeclareBlockers(_)) => Action::FinishBlocks,
            _ => first(g),
        };
        act(g, a);
    }
    asked
}

#[test]
fn a_creature_without_abilities_may_assign_its_damage_as_though_unblocked() {
    let (mut g, bears) = with_bears();
    let wall = put(&mut g, 2, "Wall of Omens"); // 0/4
    let mut h = g.clone();
    let before = life(&g);
    assert!(blocked_attack(&mut g, bears, wall, true));
    let mut after = before.clone();
    after[2] -= 3;
    assert_eq!(life(&g), after);
    assert_eq!(g.obj(wall).damage, 0);
    // "You may": no.
    assert!(blocked_attack(&mut h, bears, wall, false));
    assert_eq!(life(&h), before);
    assert_eq!(h.obj(wall).damage, 3);
}

#[test]
fn a_creature_with_abilities_isnt_asked_about() {
    let (mut g, bears) = with_bears();
    let wall = put(&mut g, 2, "Wall of Omens");
    let blade = put(&mut g, 0, "Paladin's Arms"); // +2/+1, ward {1}
    attach(&mut g, blade, bears);
    let before = life(&g);
    assert!(!blocked_attack(&mut g, bears, wall, true));
    assert_eq!(life(&g), before);
}
