//! Cards push 3, Standard lane S17. Scripts in src/scripts/w3_s17.rs. Helpers copied from tests/w2_l8.rs.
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
fn every_lane_w3_s17_card_is_supported() {
    // Parked, one line per card:
    // Ral Zarek, Guest Lecturer: [needs:choice] needs surveil order choice
    // Practiced Offense: [needs:choice] double strike or lifelink chosen as it resolves — no such choice
    // Grave Researcher // Reanimate: [needs:branch] an "if" after the surveil in a trigger — the ability's condition is also checked as the upkeep trigger goes off
    // Molten-Core Maestro: [needs:branch] needs opus — an extra effect in the same trigger if five or more mana was spent
    // Berta, Wise Extrapolator: [needs:counters] a Fractal token with X +1/+1 counters, X from the activated ability
    // Resonating Lute: [needs:other] lands you control gain "{T}: Add two mana of any one color" for instants and sorceries only
    // Sundering Archaic: [needs:count] needs converge — a target limited by the colors of mana spent
    // Tester of the Tangential: [needs:counters] pay {X}, then a reflexive trigger moves X +1/+1 counters
    // Lecturing Scornmage: [needs:keyword-trigger] needs repartee trigger — no "whenever you cast an instant or sorcery spell that targets a creature"
    // Aberrant Manawurm: [needs:count] +X/+0 by the mana spent on an instant or sorcery — only the noncreature trigger carries the amount
    // Thornfist Striker: [needs:other] a static that's on as long as you gained life this turn
    // Fractal Tender: [needs:other] "if you put a counter on this creature this turn" condition
    // Paradox Surveyor: [needs:other] look at five for a land card or a card with {X} in its cost — no such pick
    // Snooping Page: [needs:keyword-trigger] needs repartee trigger — no "whenever you cast an instant or sorcery spell that targets a creature"
    // Diary of Dreams: [needs:cost] an activated ability costing {1} less for each page counter
    // Wild Hypothesis: [needs:choice] needs surveil order choice
    // Biblioplex Tomekeeper: [needs:other] prepare or unprepare a target creature — the core effect prepares the source only
    // Donatello's Technique: [needs:cost] a sneak cast also takes 2 life — engine bug in the alternative cost payment
    // Turtles in Time: [needs:choice] each player may shuffle hand and graveyard in, then those who did draw seven
    // April O'Neil, Hacktivist: [needs:count] draw for each card type among the spells you've cast this turn
    // Madame Null, Power Broker: [needs:count] pay life equal to the entering creature's power for that many counters on it
    // Raphael, the Nightwatcher: [needs:cost] needs sneak on a creature — enters tapped and attacking
    // Tokka & Rahzar, Terrible Twos: [needs:keyword-trigger] whenever a player casts a spell for less mana than its mana value
    // Koya, Death from Above: [needs:branch] an exiled card returns at the next end step unless you pay {3}{B}
    // Karai's Technique: [needs:cost] sneak on a modal spell — a sneak cast can't name its modes
    // Jennika's Technique: [needs:cost] a sneak cast also takes 2 life — engine bug in the alternative cost payment
    // April O'Neil, Kunoichi Trainee: [needs:other] can't be blocked by creatures with power 3 or greater — only "power N or less" exists
    // Stomped by the Foot: [needs:cost] kicker of sacrificing an artifact or creature — only a creature exists
    // Purple Dragon Punks: [needs:other] mana only for artifact spells or any ability — the core limit is abilities of artifacts
    // Ice Cream Kitty: [needs:cost] sacrifice another creature or token as a cost
    // Soul Immolation: [needs:cost] blight X as an additional cost, X at most the greatest toughness among your creatures
    // Rhys, the Evermore: [needs:choice] remove any number of counters from a target creature; also grants persist until end of turn
    // Mornsong Aria: [needs:other] players can't draw cards
    // Ashling's Command: [needs:other] 2 damage to each creature target player controls — no such effect
    // Raiding Schemes: [needs:cost] noncreature spells you cast gain conspire
    // Glamer Gifter: [needs:other] a target creature gains all creature types until end of turn
    // Explosive Prodigy: [needs:count] needs vivid damage — damage by the colors among your permanents
    // Thoughtweft Charge: [needs:other] "if a creature entered under your control this turn" condition
    // Auntie's Sentence: [needs:choice] choose a nonland permanent card from a revealed hand — no such choice
    // Merrow Skyswimmer: [needs:token=1/1 WU Merfolk] a 1/1 white and blue Merfolk creature token, no abilities
    // The Legend of Kuruk // Avatar Kuruk: [needs:cost][needs:token=1/1 colorless Spirit with "This token can't block or be blocked by non-Spirit creatures."] exhaust with a waterbend {20} cost
    // The Legend of Kyoshi // Avatar Kyoshi: [needs:count] earthbend X by cards in hand; the land also becomes an Island
    // Avatar Destiny: [needs:count] mill by the enchanted creature's last power, then put a milled creature card onto the battlefield
    // Beifong's Bounty Hunters: [needs:count] earthbend X by the dead creature's power, for nonland creatures only
    // The Lion-Turtle: [needs:count] can't attack or block without three Lesson cards in your graveyard
    // Energybending: [needs:other] lands you control gain all basic land types until end of turn
    // Water Tribe Rallier: [needs:cost] needs waterbend on an activated ability
    // Azula, On the Hunt: [needs:other] needs firebending — mana that lasts until end of combat
    // June, Bounty Hunter: [needs:other] can't be blocked as long as you've drawn two or more cards this turn
    // Kyoshi Island Plaza: [needs:count] search for up to X basic lands, X the Shrines you control
    // Hei Bai, Spirit of Balance: [needs:counters] its counters move as it leaves the battlefield; also "sacrifice another" creature or artifact
    // Geyser Leaper: [needs:cost] needs waterbend on an activated ability
    // Waterbending Lesson: [needs:cost] needs waterbend — discard unless you waterbend {2}
    // Deadly Precision: [needs:cost] pay {4} or sacrifice an artifact or creature — only creature-or-pay exists
    // Bumi Bash: [needs:count] damage equal to the lands you control to a target creature
    // Rough Rhino Cavalry: [needs:other] needs firebending — mana that lasts until end of combat
    // Gwen Stacy // Ghost-Spider: [needs:zone-cast] play the exiled card for as long as you control the source; also a two-counter cost on the back
    // Friendly Neighborhood: [needs:token=1/1 GW Human Citizen] a 1/1 green and white Human Citizen creature token, no abilities
    // Lady Octopus, Inspired Inventor: [needs:zone-cast] cast an artifact from hand free by its counters; also a first-or-second-draw trigger
    // Villainous Wrath: [needs:count] target opponent loses life equal to the creatures they control
    // Radioactive Spider: [needs:other] search for a card that's both a Spider and a Hero
    // Jackal, Genius Geneticist: [needs:copy] cast trigger on mana value equal to its power, with a nonlegendary copy
    // Superior Spider-Man: [needs:copy] enters as a copy of a graveyard card with its own name and a 4/4 body, then exiles it
    // Oscorp Industries: [needs:zone-cast] mayhem on a land; also an enters-from-a-graveyard trigger
    // Sandman's Quicksand: [needs:branch] another effect if the mayhem cost was paid
    // Shocker, Unshakable: [needs:other] 2 damage to a target creature's controller without destroying it
    // Terrific Team-Up: [needs:cost] {2} less if you control a permanent with mana value 4 or greater
    for name in bolt_cards::scripts::W3_S17_SCRIPTED {
        supported(name);
    }
}

// ---- behaviour, card by card ----

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Takes the first wanted action that's legal now (else the first legal action).
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn plus(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// Player 0 kills `x` with Murder.
fn murder(g: &mut Game, x: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, at(x));
    run(g, &mut f);
    assert_ne!(zone(g, x), Zone::Battlefield);
}

/// Attacks with `who` (one opponent) and stops with the attack triggers waiting.
fn attack(g: &mut Game, who: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        act(g, Action::Attack(c));
    }
    act(g, Action::FinishAttacks);
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Which colors (WUBRG) the untapped land `l` can be tapped for.
fn makes(g: &mut Game, l: ObjId) -> Vec<u8> {
    g.objects[l.0 as usize].tapped = false;
    g.manual_mana[0] = true;
    (0..5).filter(|&c| can(g, Action::TapForMana(l, c))).collect()
}

#[test]
fn gain_lands_enter_tapped_and_gain() {
    for (name, colors) in [("Los Diablos Missile Base", [3, 4]), ("Dimension X", [0, 3])] {
        let mut g = game2();
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        settle(&mut g);
        assert!(g.obj(l).tapped, "{name}");
        assert_eq!(life(&g), vec![41, 40]);
        assert_eq!(makes(&mut g, l), colors, "{name}");
    }
}

#[test]
fn draw_lands_enter_tapped_and_cash_in() {
    for (name, colors) in [("Airship Engine Room", [1, 3]), ("Serpent's Pass", [1, 2])] {
        let mut g = game2();
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        settle(&mut g);
        assert!(g.obj(l).tapped, "{name}");
        assert!(!can(&g, Action::Activate(l, 0)), "tapped");
        assert_eq!(life(&g), vec![40, 40]);
        g.objects[l.0 as usize].tapped = false;
        let (h, n) = (hand_len(&g, 0), untapped_lands(&g, 0));
        act(&mut g, Action::Activate(l, 0));
        assert_eq!(zone(&g, l), Zone::Graveyard, "sacrificed as a cost");
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), h + 1);
        assert_eq!(untapped_lands(&g, 0), n - 5, "itself and {{4}}");
        let l = put(&mut g, 0, name);
        assert_eq!(makes(&mut g, l), colors, "{name}");
    }
}

#[test]
fn quill_blade_laureate_doubles_a_creature_up() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Quill-Blade Laureate // Twofold Intent");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert!(g.is_prepared(c) && g.keywords(c).has(Keywords::DOUBLE_STRIKE));
    act(&mut g, Action::CastOmen(c));
    assert!(!g.is_prepared(c));
    run(&mut g, want(vec![at(b)]));
    assert_eq!(pt(&g, b), (3, 2));
    assert!(g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    assert!(!can(&g, Action::CastOmen(c)), "once");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, b), (2, 2));
    assert!(!g.keywords(b).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn encouraging_aviator_prepares_a_jump_as_it_attacks() {
    let mut g = game2();
    let a = put(&mut g, 0, "Encouraging Aviator // Jump");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.is_prepared(a) && !can(&g, Action::CastOmen(a)));
    attack(&mut g, &[a, b]);
    settle(&mut g);
    assert!(g.is_prepared(a));
    assert_eq!(g.step, Step::DeclareAttackers);
    act(&mut g, Action::CastOmen(a));
    run(&mut g, want(vec![at(b)]));
    assert!(g.keywords(b).has(Keywords::FLYING), "at instant speed");
    assert!(!g.is_prepared(a));
}

#[test]
fn duel_tactics_pings_stops_a_block_and_flashes_back() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let other = put(&mut g, 1, "Angler Turtle");
    let c = hand(&mut g, 0, "Duel Tactics");
    cast_with(&mut g, c, want(vec![at(b)]));
    assert_eq!(g.objects[b.0 as usize].damage, 1);
    attack(&mut g, &[mine]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let block = |blocker| Action::Block {
        blocker,
        attacker: mine,
    };
    assert!(!can(&g, block(b)) && can(&g, block(other)));
    turn_of(&mut g, 5, 0);
    let b = put(&mut g, 1, "Birds of Paradise");
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, want(vec![at(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn elite_interceptor_may_tap_or_untap_then_draws() {
    for (tapped, answer) in [(false, Action::Yes), (true, Action::Yes), (false, Action::No)] {
        let mut g = game2();
        let b = put(&mut g, 1, "Grizzly Bears");
        g.objects[b.0 as usize].tapped = tapped;
        let c = hand(&mut g, 0, "Elite Interceptor // Rejoinder");
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        let h = hand_len(&g, 0);
        act(&mut g, Action::CastOmen(c));
        run(&mut g, want(vec![at(b), answer]));
        assert_eq!(g.obj(b).tapped, tapped ^ (answer == Action::Yes));
        assert_eq!(hand_len(&g, 0), h + 1, "draws either way");
    }
}

#[test]
fn banishing_betrayal_bounces_and_surveils() {
    let mut g = game2();
    let b = put(&mut g, 1, "Sol Ring");
    let top = library(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Banishing Betrayal");
    act(&mut g, Action::Cast(c));
    assert!(object_targets(&g).iter().all(|&x| !g.types_of(x).land), "nonland");
    run(&mut g, want(vec![at(b), Action::Yes]));
    assert_eq!(zone(&g, b), Zone::Hand);
    assert!(g.players[1].hand.contains(&b));
    assert_eq!(zone(&g, top), Zone::Graveyard, "surveilled away");
}

#[test]
fn spellbook_seeker_studies() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Spellbook Seeker // Careful Study");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert!(g.is_prepared(c));
    let (h, l) = (hand_len(&g, 0), g.players[0].library.len());
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h);
    assert_eq!(g.players[0].library.len(), l - 2);
    assert_eq!(g.players[0].graveyard.len(), 2);
}

#[test]
fn pull_from_the_grave_returns_up_to_two() {
    for n in 0..3 {
        let mut g = game2();
        let a = graveyard(&mut g, 0, "Grizzly Bears");
        let b = graveyard(&mut g, 0, "Birds of Paradise");
        graveyard(&mut g, 0, "Sol Ring");
        graveyard(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Pull from the Grave");
        act(&mut g, Action::Cast(c));
        assert_eq!(object_targets(&g), vec![a, b], "creature cards in your graveyard");
        let picks = [at(a), at(b)];
        run(&mut g, |g| {
            let l = g.legal_actions();
            *picks[..n].iter().find(|x| l.contains(x)).unwrap_or(&Action::No)
        });
        let back = [a, b].iter().filter(|&&x| zone(&g, x) == Zone::Hand).count();
        assert_eq!(back, n);
        assert_eq!(life(&g), vec![42, 40]);
    }
}

#[test]
fn rearing_embermare_has_reach_and_haste() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Rearing Embermare");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(pt(&g, c), (4, 5));
    assert!(g.keywords(c).has(Keywords::REACH));
    attack(&mut g, &[c]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 36], "it attacked at once");
}

#[test]
fn efflorescence_infuses_if_you_gained_life() {
    for gained in [true, false] {
        let mut g = game2();
        let b = put(&mut g, 0, "Grizzly Bears");
        if gained {
            let l = hand(&mut g, 0, "Dimension X");
            act(&mut g, Action::PlayLand(l));
            settle(&mut g);
        }
        let c = hand(&mut g, 0, "Efflorescence");
        cast_with(&mut g, c, want(vec![at(b)]));
        assert_eq!(pt(&g, b), (4, 4));
        let k = Keywords::TRAMPLE.with(Keywords::INDESTRUCTIBLE);
        assert_eq!(g.keywords(b).has(k), gained);
        assert_eq!(g.keywords(b).has(Keywords::TRAMPLE), gained);
        turn_of(&mut g, 4, 1);
        assert!(!g.keywords(b).has(Keywords::TRAMPLE));
        assert_eq!(plus(&g, b), 2);
    }
}

#[test]
fn pest_mascot_grows_as_you_gain() {
    let mut g = game2();
    let m = put(&mut g, 0, "Pest Mascot");
    let l = hand(&mut g, 0, "Dimension X");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(pt(&g, m), (3, 4));
    let c = hand(&mut g, 0, "Primordial Pachyderm");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(pt(&g, m), (4, 5), "once for 2 life");
    let theirs = put(&mut g, 1, "Pest Mascot");
    let c = hand(&mut g, 0, "Pull from the Grave");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!((plus(&g, m), plus(&g, theirs)), (3, 0));
}

#[test]
fn krang_arms_your_other_artifact_creatures() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Buzz Bots");
    let theirs = put(&mut g, 1, "Buzz Bots");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let k = Keywords::TRAMPLE
        .with(Keywords::INDESTRUCTIBLE)
        .with(Keywords::HASTE)
        .with(Keywords::FLYING);
    assert!(!g.keywords(mine).has(Keywords::TRAMPLE));
    let krang = put(&mut g, 0, "Krang, Utrom Warlord");
    assert!(g.keywords(krang).has(k) && g.keywords(mine).has(k));
    for x in [theirs, bear, ring] {
        assert!(!g.keywords(x).has(Keywords::INDESTRUCTIBLE));
        assert!(!g.keywords(x).has(Keywords::TRAMPLE));
    }
}

#[test]
fn turtle_power_pumps_your_turtles() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Angler Turtle");
    let theirs = put(&mut g, 1, "Angler Turtle");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Turtle Power!");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(pt(&g, mine), (7, 9), "flash");
    assert_eq!((pt(&g, theirs), pt(&g, bear)), ((5, 7), (2, 2)));
}

#[test]
fn paramecia_mills_then_may_dig_a_creature_back_up() {
    for take in [true, false] {
        let mut g = game2();
        let c = hand(&mut g, 0, "Paramecia Coloniex");
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(g.players[0].graveyard.len(), 3);
        assert!(g.players[1].graveyard.is_empty());
        let b = graveyard(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, 1, "Grizzly Bears");
        let mut offered = vec![];
        murder(&mut g, c, |g| {
            offered.extend(object_targets(g));
            want(if take {
                vec![Action::Yes, at(b)]
            } else {
                vec![Action::No]
            })(g)
        });
        if take {
            assert_eq!(offered, vec![b], "not itself: it's exiled");
            assert_eq!(zone(&g, c), Zone::Exile);
            assert_eq!(g.players[0].library.last(), Some(&b));
        } else {
            assert_eq!((zone(&g, c), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
        }
    }
}

#[test]
fn saved_by_the_shell_is_cheap_with_a_turtle() {
    for turtle in [true, false] {
        let mut g = game_with(2, 0);
        put(&mut g, 0, "Forest");
        let b = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Angler Turtle");
        let c = hand(&mut g, 0, "Saved by the Shell");
        if !turtle {
            assert!(!can(&g, Action::Cast(c)), "an opponent's Turtle doesn't count");
            continue;
        }
        put(&mut g, 0, "Angler Turtle");
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            assert!(!can(g, at(theirs)));
            at(b)
        });
        assert_eq!(plus(&g, b), 1);
        let k = Keywords::TRAMPLE
            .with(Keywords::HEXPROOF)
            .with(Keywords::INDESTRUCTIBLE);
        assert!(g.keywords(b).has(k));
        turn_of(&mut g, 4, 1);
        assert!(!g.keywords(b).has(Keywords::HEXPROOF));
    }
}

#[test]
fn buzz_bots_draw_as_they_die() {
    let mut g = game2();
    let b = put(&mut g, 0, "Buzz Bots");
    let h = hand_len(&g, 0);
    murder(&mut g, b, first);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn anchovy_and_banana_pizza_kills_then_feeds() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Anchovy & Banana Pizza");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![at(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 40]);
}

#[test]
fn primordial_pachyderm_gains_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Primordial Pachyderm");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(life(&g), vec![42, 40]);
    assert!(g.keywords(c).has(Keywords::REACH.with(Keywords::TRAMPLE)));
}

#[test]
fn flock_impostor_may_return_another_creature() {
    for take in [true, false] {
        let mut g = game2();
        let b = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Flock Impostor");
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            assert_eq!(object_targets(g), vec![b], "another creature you control");
            if take {
                at(b)
            } else {
                Action::No
            }
        });
        assert_eq!(zone(&g, b), if take { Zone::Hand } else { Zone::Battlefield });
        assert!(
            g.has_subtype(c, "Goblin") && g.has_subtype(c, "Elf"),
            "changeling"
        );
    }
}

#[test]
fn tanufel_draws_for_big_spells() {
    let mut g = game2();
    put(&mut g, 0, "Tanufel Rimespeaker");
    let h = hand_len(&g, 0);
    let c = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h, "mana value 2");
    let c = hand(&mut g, 0, "Primordial Pachyderm");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 1, "mana value 4");
}

#[test]
fn mudbutton_cursetosser_beholds_or_pays_and_curses() {
    // One Swamp: only by beholding a Goblin.
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Swamp");
    let c = hand(&mut g, 0, "Mudbutton Cursetosser");
    assert!(!can(&g, Action::Cast(c)) && !can(&g, Action::CastKicked(c)));
    hand(&mut g, 0, "Gristle Glutton");
    assert!(!can(&g, Action::Cast(c)), "{{2}} more without beholding");
    act(&mut g, Action::CastKicked(c));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    // Or pay {2}.
    let mut g = game2();
    let n = untapped_lands(&g, 0);
    let c = hand(&mut g, 0, "Mudbutton Cursetosser");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(untapped_lands(&g, 0), n - 3);
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Angler Turtle");
    let mine = put(&mut g, 0, "Birds of Paradise");
    let mut offered = vec![];
    murder(&mut g, c, |g| {
        offered.extend(object_targets(g));
        at(small)
    });
    assert_eq!(offered, vec![small]);
    assert_eq!(zone(&g, small), Zone::Graveyard);
    assert!(zone(&g, big) == Zone::Battlefield && zone(&g, mine) == Zone::Battlefield);
}

#[test]
fn mudbutton_cursetosser_cant_block() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let m = put(&mut g, 1, "Mudbutton Cursetosser");
    let b = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[a]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let block = |blocker| Action::Block { blocker, attacker: a };
    assert!(can(&g, block(b)) && !can(&g, block(m)));
}

#[test]
fn four_players_sting_slinger_blights_and_burns_each_opponent() {
    let mut g = game_n(4);
    let s = put(&mut g, 0, "Sting-Slinger");
    let b = put(&mut g, 0, "Angler Turtle");
    let theirs = put(&mut g, 2, "Angler Turtle");
    assert!(can(&g, Action::ActivateWith(s, 0, s)), "itself too");
    assert!(!can(&g, Action::ActivateWith(s, 0, theirs)));
    act(&mut g, Action::ActivateWith(s, 0, b));
    assert_eq!(pt(&g, b), (4, 6), "a -1/-1 counter as a cost");
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    assert!(g.obj(s).tapped);
}

#[test]
fn sting_slinger_burns_the_opponent() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sting-Slinger");
    act(&mut g, Action::ActivateWith(s, 0, s));
    settle(&mut g);
    assert_eq!(pt(&g, s), (2, 2));
    assert_eq!(life(&g), vec![40, 38]);
}

#[test]
fn gristle_glutton_blights_to_rummage() {
    let mut g = game2();
    let s = put(&mut g, 0, "Gristle Glutton");
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Island");
    let (h, l) = (hand_len(&g, 0), g.players[0].library.len());
    act(&mut g, Action::ActivateWith(s, 0, b));
    assert_eq!(pt(&g, b), (1, 1));
    run(&mut g, |g| {
        assert!(!can(g, Action::No), "not optional");
        Action::Discard(x)
    });
    assert_eq!(zone(&g, x), Zone::Graveyard);
    assert_eq!((hand_len(&g, 0), g.players[0].library.len()), (h, l - 1));
    // Nothing to discard: no draw.
    let mut g = game2();
    let s = put(&mut g, 0, "Gristle Glutton");
    for c in g.players[0].hand.clone() {
        g.move_card(c, Zone::Exile);
    }
    act(&mut g, Action::ActivateWith(s, 0, s));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), 0);
}

#[test]
fn noggle_robber_steals_twice() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Noggle Robber");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    murder(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn goldmeadow_nomad_leaves_a_kithkin() {
    let mut g = game2();
    let live = put(&mut g, 0, "Goldmeadow Nomad");
    let c = graveyard(&mut g, 0, "Goldmeadow Nomad");
    assert!(!can(&g, Action::Activate(live, 0)), "only from the graveyard");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(zone(&g, c), Zone::Exile);
    settle(&mut g);
    let t = tokens(&g, 0, "Kithkin");
    assert_eq!(t.len(), 1);
    assert_eq!(pt(&g, t[0]), (1, 1));
    assert_eq!(g.def_of(t[0]).colors, [true, false, false, false, true]);
    let c = graveyard(&mut g, 0, "Goldmeadow Nomad");
    attack(&mut g, &[live]);
    settle(&mut g);
    assert!(!can(&g, Action::Activate(c, 0)), "only as a sorcery");
}

#[test]
fn wanderbrine_preacher_gains_as_it_taps() {
    let mut g = game2();
    let p = put(&mut g, 0, "Wanderbrine Preacher");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[p, b]);
    settle(&mut g);
    assert_eq!(life(&g)[0], 42);
}

#[test]
fn boneclub_berserker_counts_other_goblins() {
    let mut g = game2();
    let b = put(&mut g, 0, "Boneclub Berserker");
    put(&mut g, 1, "Gristle Glutton");
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, b), (2, 4), "alone");
    put(&mut g, 0, "Gristle Glutton");
    assert_eq!(pt(&g, b), (4, 4));
    let two = put(&mut g, 0, "Boneclub Berserker");
    assert_eq!((pt(&g, b), pt(&g, two)), ((6, 4), (6, 4)));
}

#[test]
fn safewright_cavalry_is_hard_to_gang_up_on() {
    let mut g = game2();
    let c = put(&mut g, 0, "Safewright Cavalry");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let two = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(object_targets(&g), vec![c], "an Elf you control");
    run(&mut g, want(vec![at(c)]));
    assert_eq!((pt(&g, c), pt(&g, bear)), ((6, 6), (2, 2)));
    attack(&mut g, &[c, bear]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let block = |blocker, attacker| Action::Block { blocker, attacker };
    act(&mut g, block(theirs, c));
    assert!(!can(&g, block(two, c)), "one blocker at most");
    assert!(can(&g, block(two, bear)));
}

#[test]
fn the_mechanist_makes_clues_and_animates_them() {
    let mut g = game2();
    let m = put(&mut g, 0, "The Mechanist, Aerial Artisan");
    let ring = put(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert!(tokens(&g, 0, "Clue").is_empty(), "a creature spell");
    let c = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let clue = tokens(&g, 0, "Clue");
    assert_eq!(clue.len(), 1);
    act(&mut g, Action::Activate(m, 0));
    assert_eq!(object_targets(&g), clue, "an artifact token, not {ring:?}");
    run(&mut g, want(vec![at(clue[0])]));
    let t = g.types_of(clue[0]);
    assert!(t.creature && t.artifact && !t.land);
    assert_eq!(pt(&g, clue[0]), (3, 1));
    assert!(g.keywords(clue[0]).has(Keywords::FLYING) && g.has_subtype(clue[0], "Construct"));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(clue[0]).creature, "until end of turn");
}

#[test]
fn the_fire_nation_drill_may_tap_to_destroy() {
    for take in [true, false] {
        let mut g = game2();
        let b = put(&mut g, 1, "Grizzly Bears");
        let big = put(&mut g, 1, "Angler Turtle");
        let c = hand(&mut g, 0, "The Fire Nation Drill");
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            assert!(!can(g, at(big)), "power 4 or less");
            want(if take {
                vec![Action::Yes, at(b)]
            } else {
                vec![Action::No]
            })(g)
        });
        assert_eq!(g.obj(c).tapped, take);
        assert_eq!(
            zone(&g, b),
            if take { Zone::Graveyard } else { Zone::Battlefield }
        );
    }
}

#[test]
fn the_fire_nation_drill_crews_two() {
    let mut g = game2();
    let d = put(&mut g, 0, "The Fire Nation Drill");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.types_of(d).creature);
    act(&mut g, Action::ActivateWith(d, 1, b));
    settle(&mut g);
    assert!(g.types_of(d).creature && g.obj(b).tapped);
    assert_eq!(pt(&g, d), (6, 3));
    assert!(g.keywords(d).has(Keywords::TRAMPLE));
}

#[test]
fn four_players_fire_nation_drill_strips_each_opponent() {
    let mut g = game_n(4);
    let d = put(&mut g, 0, "The Fire Nation Drill");
    let k: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Krang, Utrom Warlord")).collect();
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    let has: Vec<bool> = k
        .iter()
        .map(|&x| g.keywords(x).has(Keywords::INDESTRUCTIBLE))
        .collect();
    assert_eq!(has, vec![true, false, false, false]);
    murder(&mut g, k[2], first);
    turn_of(&mut g, 4, 1);
    assert!(
        g.keywords(k[1]).has(Keywords::INDESTRUCTIBLE),
        "until end of turn"
    );
}

#[test]
fn gather_the_white_lotus_counts_plains() {
    let mut g = game2();
    put(&mut g, 0, "Plains");
    let c = hand(&mut g, 0, "Gather the White Lotus");
    let mut asked = 0;
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        asked += 1;
        first(g)
    });
    let t = tokens(&g, 0, "Ally");
    assert_eq!((t.len(), tokens(&g, 1, "Ally").len()), (6, 0));
    assert_eq!(pt(&g, t[0]), (1, 1));
    assert!(asked > 0, "scry 2");
}

#[test]
fn knowledge_seeker_grows_on_the_second_draw_and_leaves_a_clue() {
    let mut g = game2();
    turn_of(&mut g, 5, 0);
    let k = put(&mut g, 0, "Knowledge Seeker");
    // The draw step drew one; the first of these is the second, the next the third.
    let c = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(plus(&g, k), 1);
    murder(&mut g, k, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn the_cave_of_two_lovers_tells_its_story() {
    let mut g = game2();
    let m = library(&mut g, 0, "Mountain");
    let c = hand(&mut g, 0, "The Cave of Two Lovers");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Ally").len(), 2);
    // Keep the Mountain in the library through the draw step.
    g.move_card(m, Zone::Library);
    library(&mut g, 0, "Plains");
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    let mut offered = vec![];
    run(&mut g, |g| {
        offered = g.legal_actions();
        want(vec![Action::Pick(m)])(g)
    });
    assert_eq!(zone(&g, m), Zone::Hand);
    let picks: Vec<_> = offered.iter().filter(|a| matches!(a, Action::Pick(_))).collect();
    assert_eq!(picks, vec![&Action::Pick(m)], "only the Mountain");
    g.start_turn(7, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    let land = named(&g, 0, "Forest")[0];
    run(&mut g, want(vec![at(land)]));
    assert!(g.types_of(land).creature && g.types_of(land).land);
    assert_eq!(pt(&g, land), (3, 3));
    assert!(g.keywords(land).has(Keywords::HASTE));
    assert_eq!(zone(&g, c), Zone::Graveyard, "sacrificed after III");
}

#[test]
fn jets_brainwashing_stops_or_steals() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let other = put(&mut g, 1, "Angler Turtle");
    let c = hand(&mut g, 0, "Jet's Brainwashing");
    cast_with(&mut g, c, want(vec![at(b)]));
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    assert_eq!(g.obj(b).controller, 1, "not kicked");
    attack(&mut g, &[a]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let block = |blocker| Action::Block { blocker, attacker: a };
    assert!(!can(&g, block(b)) && can(&g, block(other)));
    // Kicked.
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Jet's Brainwashing");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, want(vec![at(b)]));
    assert_eq!(g.obj(b).controller, 0);
    assert!(!g.obj(b).tapped && g.keywords(b).has(Keywords::HASTE));
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    attack(&mut g, &[b]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 38]);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(b).controller, 1, "back");
}

#[test]
fn allies_at_last_bites_with_up_to_two() {
    for n in 0..3 {
        let mut g = game2();
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Llanowar Elves");
        let t = put(&mut g, 1, "Angler Turtle");
        g.objects[t.0 as usize].tapped = false;
        let bear = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Allies at Last");
        let picks = [at(a), at(b)];
        act(&mut g, Action::Cast(c));
        let o = object_targets(&g);
        assert!(o.contains(&bear) && !o.contains(&a) && !o.contains(&b));
        act(&mut g, at(bear));
        run(&mut g, |g| {
            let l = g.legal_actions();
            assert!(!l.contains(&at(t)));
            *picks[..n].iter().find(|x| l.contains(x)).unwrap_or(&Action::No)
        });
        // 0, 2, then 2 + 1 damage.
        assert_eq!(zone(&g, bear) == Zone::Graveyard, n > 0);
        assert_eq!(g.objects[a.0 as usize].damage, 0, "not a fight");
    }
}

#[test]
fn allies_at_last_adds_up_and_costs_less_per_ally() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Forest");
    let a = put(&mut g, 0, "Geyser Leaper");
    let c = hand(&mut g, 0, "Allies at Last");
    let t = put(&mut g, 1, "Primordial Pachyderm");
    assert!(!can(&g, Action::Cast(c)), "one Ally: {{1}}{{G}}");
    let b = put(&mut g, 0, "Water Tribe Rallier");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![at(t), at(a), at(b)]));
    assert_eq!(zone(&g, t), Zone::Graveyard, "4 + 2 damage");
    // Two small ones together kill what neither could.
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let t = put(&mut g, 1, "Primordial Pachyderm");
    let c = hand(&mut g, 0, "Allies at Last");
    cast_with(&mut g, c, want(vec![at(t), at(a), at(b)]));
    assert_eq!(zone(&g, t), Zone::Graveyard, "2 + 2 damage");
}

#[test]
fn air_nomad_legacy_lifts_your_fliers() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Buzz Bots");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Buzz Bots");
    let c = hand(&mut g, 0, "Air Nomad Legacy");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    assert_eq!(pt(&g, mine), (2, 2));
    assert_eq!((pt(&g, bear), pt(&g, theirs)), ((2, 2), (1, 1)));
}

#[test]
fn tolls_of_war_pays_once_each_of_your_turns() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Tolls of War");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let clue = tokens(&g, 0, "Clue");
    assert_eq!(clue.len(), 1);
    act(&mut g, Action::Activate(clue[0], 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Ally").len(), 1);
    let p = put(&mut g, 0, "Anchovy & Banana Pizza");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Ally").len(), 1, "once each turn");
    // Not on an opponent's turn.
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let p = put(&mut g, 0, "Anchovy & Banana Pizza");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Ally").len(), 1, "their turn");
    turn_of(&mut g, 5, 0);
    let p = put(&mut g, 0, "Anchovy & Banana Pizza");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Ally").len(), 2, "a new turn");
}

#[test]
fn airbending_lesson_lets_the_owner_recast_for_two() {
    let mut g = game2();
    let b = put(&mut g, 1, "Primordial Pachyderm");
    let c = hand(&mut g, 0, "Airbending Lesson");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    assert!(object_targets(&g).iter().all(|&x| !g.types_of(x).land));
    run(&mut g, want(vec![at(b)]));
    assert_eq!(zone(&g, b), Zone::Exile);
    assert_eq!(hand_len(&g, 0), h, "drew a card");
    assert!(!can(&g, Action::Cast(b)), "its owner may");
    turn_of(&mut g, 4, 1);
    let n = untapped_lands(&g, 1);
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 1), n - 2);
}

#[test]
fn rabaroo_troop_flies_on_landfall_and_plainscycles() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rabaroo Troop");
    let l = hand(&mut g, 0, "Island");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.keywords(r).has(Keywords::FLYING));
    assert_eq!(life(&g), vec![41, 40]);
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(r).has(Keywords::FLYING));
    let l = hand(&mut g, 1, "Island");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(life(&g), vec![41, 40], "not an opponent's land");
    let mut g = game2();
    let c = hand(&mut g, 0, "Rabaroo Troop");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, yes_or_first);
    assert_eq!((zone(&g, c), hand_len(&g, 0)), (Zone::Graveyard, h));
    let found = *g.players[0].hand.last().unwrap();
    assert_eq!(g.def_of(found).name, "Plains");
}

#[test]
fn rebellious_captives_exhaust_once() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rebellious Captives");
    let land = named(&g, 0, "Forest")[0];
    act(&mut g, Action::Activate(r, 0));
    assert!(object_targets(&g)
        .iter()
        .all(|&x| g.types_of(x).land && g.obj(x).controller == 0));
    run(&mut g, want(vec![at(land)]));
    assert_eq!((pt(&g, r), pt(&g, land)), ((4, 4), (2, 2)));
    assert!(g.types_of(land).creature && g.types_of(land).land);
    turn_of(&mut g, 5, 0);
    assert!(!can(&g, Action::Activate(r, 0)), "only once");
    murder(&mut g, r, first);
    // It returns tapped when it dies.
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    run(&mut g, want(vec![at(land)]));
    assert_eq!(zone(&g, land), Zone::Battlefield);
    assert!(g.obj(land).tapped && !g.types_of(land).creature);
}

#[test]
fn earth_village_ruffians_bend_as_they_die() {
    let mut g = game2();
    let r = put(&mut g, 0, "Earth Village Ruffians");
    let land = named(&g, 0, "Forest")[0];
    murder(&mut g, r, want(vec![at(land)]));
    assert_eq!(pt(&g, land), (2, 2));
    assert!(g.types_of(land).creature && g.keywords(land).has(Keywords::HASTE));
}

#[test]
fn web_shooters_tap_a_creature_as_the_wearer_attacks() {
    let mut g = game2();
    let w = put(&mut g, 0, "Web-Shooters");
    let a = put(&mut g, 0, "Grizzly Bears");
    let mine = put(&mut g, 0, "Birds of Paradise");
    let t = put(&mut g, 1, "Angler Turtle");
    let b = put(&mut g, 1, "Grizzly Bears");
    let n = untapped_lands(&g, 0);
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, want(vec![at(a)]));
    assert_eq!(untapped_lands(&g, 0), n - 2);
    assert_eq!(pt(&g, a), (3, 3));
    assert!(g.keywords(a).has(Keywords::REACH));
    attack(&mut g, &[a]);
    let mut offered = vec![];
    run(&mut g, |g| {
        offered = object_targets(g);
        at(b)
    });
    assert!(
        offered.contains(&b) && !offered.contains(&mine),
        "{t:?} has hexproof"
    );
    assert!(g.obj(b).tapped && !g.obj(mine).tapped);
}

#[test]
fn four_players_web_shooters_reach_any_opponent() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Web-Shooters");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, want(vec![at(a)]));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(a, 2));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, |g| {
        assert!(
            b.iter().all(|&x| can(g, at(x))),
            "not only the defending player's"
        );
        at(b[2])
    });
    let tapped: Vec<bool> = b.iter().map(|&x| g.obj(x).tapped).collect();
    assert_eq!(tapped, vec![false, false, true]);
}
