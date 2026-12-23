//! Cards push 3, desktop lane D14. Scripts in src/scripts/w3_d14.rs. Helpers copied from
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
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&id));
    id
}

/// Seat 0 attacks with `attackers` (two players), stopping right after attackers are declared.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

fn has(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn t(x: ObjId) -> Target {
    Target::Object(x)
}

#[test]
fn every_lane_w3_d14_card_is_supported() {
    // Parked:
    // Burning Vengeance: needs cast-from-graveyard trigger — only "from anywhere other than your hand" exists
    // Tlincalli Hunter // Retrieve Prey: needs alternative cost from exile — {0} once each turn for a creature spell cast from exile
    // Ashling the Pilgrim: needs counters turned into damage — remove all +1/+1 counters, that much damage to each creature and each player
    // Razorfield Ripper: needs energy-scaled pump — +X/+X by your {E}, and a "{2} or {E}{E}{E}" reconfigure cost
    // Sudden Demise: needs color choice on resolution — X damage to each creature of the chosen color
    // Cyberman Patrol: needs afflict — neither the keyword nor a grant to artifact creatures exists
    // Crystal Chimes: needs mass enchantment return to hand — only a return onto the battlefield exists
    // Power Fist: needs damage-many counters on the equipped creature — no effect puts the trigger's amount of +1/+1 counters there
    // Ursine Monstrosity: needs random forced attack — must attack a random opponent, and a pump per card type in your graveyard
    // Brenard, Ginger Sculptor: needs Food Golem token copies — the 1/1 Food Golem copy with the Food ability, and an anthem for "a Food or a Golem"
    // Stalwart Pathlighter: needs coven condition — three or more creatures with different powers, on a trigger
    // Nurgle's Conscription: needs "that player" for a targeted card's owner — the graveyard's owner can't be named once the card has left it
    // Genestealer Locus: needs "attacks you" trigger without planeswalkers — also no -1/-0 on that attacker
    // Stratus Dancer: needs megamorph — morph puts no +1/+1 counter on as it's turned face up
    // Hunted by The Family: needs villainous choice — become a 1/1 white Human without abilities, or be copied
    // Shattergang Brothers: needs each other player sacrifices an artifact or enchantment — only nontoken or each-player forms exist; no sacrifice-an-enchantment cost
    // Christine Chapel, Combat Medic: needs life per differently named land — no such count for life gain
    // Trumpeting Gnarr: needs mutate — not in the engine
    // Naya Soulbeast: needs revealed cards setting the enters-with X — each player's top card, total mana value
    // Death Kiss: needs "up to X targets" in a trigger — X is the monstrous trigger's amount, which the target word doesn't read; no attack trigger without planeswalkers
    // Ghost of Ramirez DePietro: needs blocking limit by toughness — also a "discarded or put there from a library this turn" card target
    // Audacious Swap: needs shuffle, exile the top card, land or free cast — by the permanent's owner
    // Copy Catchers: needs surveil trigger — only "scry or surveil" exists
    // Mariposa Military Base: needs optional tapped entry for rad counters — also an activation discount per rad counter
    // Arcane Artisan: needs exile-from-hand copies — a target player's exiled creature card copied, and linked tokens exiled when it leaves
    // The Toymaker's Trap: needs secret number and guess — not in the engine
    // Ace, Fearless Rebel: needs optional artifact sacrifice — only "an artifact or creature" exists
    // Nalia de'Arnise: needs full party condition on a trigger — also top-of-library casting for more than one subtype
    // Tasigur, the Golden Fang: needs opponent picks the returned card — a nonland card from your graveyard to your hand
    // Serpent's Soul-Jar: needs cast from among cards exiled with the source — one creature spell this turn; also exiling a dying Elf with the source
    // Cass, Hand of Vengeance: needs attachments remembered as a creature dies — the Auras and Equipment that were attached to it
    // Vault 11: Voter's Dilemma: [needs:other] secret vote for creatures
    // Sentry Bot: needs count of creatures attacking you — for the cost reduction and for the energy
    // True Identity: needs "a permanent you control is turned face up" trigger — only the source's own exists
    // Nerd Rage: needs hand-size condition — "ten or more cards in hand", and no maximum hand size through an Aura
    // Laboratory Drudge: needs graveyard use this turn — "cast a spell from a graveyard or activated a graveyard card's ability"
    // Shatter the Sky: needs per-player conditional draw — each player who controls a creature with power 4 or greater
    // The Grim Captain's Locker: needs granted escape — for the creature cards in your graveyard until end of turn
    // Filigree Racer: needs jump-start — not in the engine
    // Venerable Warsinger: needs target limit by damage dealt — the mana value X filters read the item's X, not the trigger's amount
    // Ajani Steadfast: needs damage prevention emblem — "prevent all but 1 of that damage"
    // Flesh Carver: [needs:count] an X/X token with X the source's last known power (the X/X effects read X or the trigger's amount)
    // Ashcloud Phoenix: needs return face down from the graveyard — to the battlefield, as a morph
    // Summon: Esper Valigarmanda: needs cast from among cards exiled with the source — one instant or sorcery per chapter with mana of any type
    // Caldaia Guardian: needs "mana value 4 or greater dies" trigger — also token "Citizen, green and white, creature, 1/1, no abilities"
    // Graveblade Marauder: needs life loss per creature card in your graveyard — no such effect
    // Winding Constrictor: needs plus-one counters on artifacts — the existing flags cover creatures, planeswalkers and you
    // Damocles Base, Sword of Kang: needs villainous choice — sacrifice a nontoken creature, or lose 2 life and you draw two cards
    // Shelob, Dread Weaver: needs cards exiled with the source as a cost and a target — also exiling an opponent's dying nontoken creature with it
    // Vitality Hunter: needs "up to X targets" in a trigger — X is the monstrous trigger's amount, as Death Kiss
    // Cutthroat Negotiator: needs parley with Treasures — the only parley effect is Selvala's
    // Baron Strucker, HYDRA Overlord: needs a chosen creature connives — only the source connives, or a target connives X by attackers or deaths
    // Ecstatic Beauty: needs time counters on exiled suspend cards — four on each of the three that has suspend
    // Survivor's Med Kit: needs unchosen modes on an activated ability — also losing all rad counters
    // Angel of Salvation: needs divided prevention shield — among any number of targets
    // Cut Short: needs "was activated this turn" filter — for a planeswalker target
    // Dromoka's Command: needs damage prevention by a target spell — also a target player sacrificing any enchantment, tokens included
    // Jason Bright, Glowing Prophet: needs base power as it last existed — "its power was different from its base power"
    // Lucius the Eternal: needs return linked to a chosen creature — when that creature leaves the battlefield
    // Raiders' Karve: needs optional land from the top of the library — declined or not a land, the card must stay on top
    // Cyber Conversion: needs turning a permanent face down — as a 2/2 Cyberman artifact creature
    // The Flood of Mars: needs flood counters — a creature becoming a copy of the source, a land becoming an Island
    // Crystal, Inhuman Princess: needs damage per color of a spell — no count of the cast spell's colors
    // Canoptek Wraith: needs search by a chosen land's name — up to two basics onto the battlefield tapped
    // Sail into the West: needs will of the council vote — return or embark
    // Sontaran General: needs battalion trigger — this creature and at least two others attacking
    // Promise of Aclazotz // Foul Rebirth: needs non-Demon creature sacrifice — also token "Vampire Demon, white and black, creature, 4/3, flying"
    // River Song's Diary: needs resolving spells exiled with the source — also a random one of them cast free
    // Ian Chesterton: needs granted replicate — for Saga spells
    // Souvenir Snatcher: needs mutate — not in the engine
    // Greven, Predator Captain: needs scale by life lost this turn — also life loss by the sacrificed creature's toughness
    // Teferi's Reproach: needs protection for an opponent — protection from everything and a locked life total until that player's next turn
    // Aether Refinery: needs energy doubling — also token "Aetherborn, black, creature, X/X, no abilities"
    // In Too Deep: needs Aura turning a permanent into a Clue — colorless Clue artifact with only its ability
    // Tidal Barracuda: needs flash for every player — only "you may cast" exists
    // Speed, Young Avenger: needs blocking limit by haste — "can't be blocked this turn except by creatures with haste"
    // Slaughter the Strong: needs keep creatures by total power — each player keeps total power 4 or less
    // Paradox Zone: needs doubling the source's growth counters — also a token with that many +1/+1 counters
    // Masterful Replication: needs mass copy of an artifact — each other artifact you control, until end of turn
    // Kianne, Corrupted Memory: needs flash by odd or even power — for noncreature or creature spells
    // Cathedral Acolyte: needs ward for creatures with a counter — no such grant exists
    // Transforming Flourish: needs demonstrate — also a free cast by the destroyed permanent's controller
    // Brago, King Eternal: needs a simultaneous blink of any number of targets — permanents leave and return one at a time, so "another enters" triggers among them are missed
    // Captain America, Team Leader: needs his own counter when the entering Hero has left — the whole trigger does nothing
    for name in bolt_cards::scripts::W3_D14_SCRIPTED {
        supported(name);
    }
}

#[test]
fn sinew_sliver_pumps_every_sliver_even_an_opponents() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Gemhide Sliver");
    let theirs = put(&mut g, 1, "Gemhide Sliver");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let s = put(&mut g, 0, "Sinew Sliver");
    assert_eq!(
        [mine, theirs, bears, s].map(|x| pt(&g, x)),
        [(2, 2), (2, 2), (2, 2), (2, 2)]
    );
    put(&mut g, 1, "Sinew Sliver");
    assert_eq!(
        [mine, theirs, bears, s].map(|x| pt(&g, x)),
        [(3, 3), (3, 3), (2, 2), (3, 3)]
    );
}

#[test]
fn root_out_destroys_an_artifact_and_investigates() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Root Out");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&bears));
    run(&mut g, pick(vec![t(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn grixis_charm_does_each_of_its_modes() {
    let mut g = game2();
    let land = named(&g, 1, "Island")[0];
    let c = hand(&mut g, 0, "Grixis Charm");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![t(land)]));
    assert_eq!(g.obj(land).zone, Zone::Hand);

    let snapper = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Grixis Charm");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![t(snapper)]));
    assert_eq!(pt(&g, snapper), (2, 2));

    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Grixis Charm");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert_eq!(pt(&g, bears), (4, 2));
    assert_eq!(pt(&g, snapper), (2, 2), "yours only");
}

#[test]
fn sinister_sabotage_counters_then_surveils() {
    let mut g = game2();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 1, "Sinister Sabotage");
    let on_top = top(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(t(bears)));
    let mut asked = false;
    run(&mut g, |g| {
        asked = true;
        let l = g.legal_actions();
        let bin = Action::Pick(on_top);
        if l.contains(&bin) {
            bin
        } else {
            yes_or_first(g)
        }
    });
    assert!(asked, "surveil asks");
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(on_top).zone, Zone::Graveyard);
}

#[test]
fn goblin_burrows_pumps_a_goblin() {
    let mut g = game2();
    let land = put(&mut g, 0, "Goblin Burrows");
    let gob = put(&mut g, 1, "Fanatical Firebrand");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let p = pt(&g, gob);
    act(&mut g, Action::Activate(land, 0));
    assert_eq!(object_targets(&g), vec![gob], "not {bears:?}");
    run(&mut g, pick(vec![t(gob)]));
    assert_eq!(pt(&g, gob), (p.0 + 2, p.1));
    assert!(g.obj(land).tapped);
}

#[test]
fn goblin_burrows_taps_for_colorless() {
    let mut g = game_with(2, 0);
    let land = put(&mut g, 0, "Goblin Burrows");
    let ring = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(ring));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert!(g.obj(land).tapped);
}

#[test]
fn alchemists_greeting_deals_four_and_is_cast_for_madness() {
    let mut g = game2();
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Alchemist's Greeting");
    cast_with(&mut g, c, pick(vec![t(big)]));
    assert_eq!(g.obj(big).damage, 4);
    assert_eq!(g.obj(big).zone, Zone::Battlefield);

    // Discarded to Faithless Looting: exiled, then cast for {1}{R} at the same moment.
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Alchemist's Greeting");
    let look = hand(&mut g, 0, "Faithless Looting");
    act(&mut g, Action::Cast(look));
    let mut cast = false;
    run_madness(&mut g, |g| {
        let l = g.legal_actions();
        for a in [
            Action::CastAlternative(c),
            Action::Discard(c),
            Action::Target(t(bears)),
        ] {
            if l.contains(&a) {
                cast |= a == Action::CastAlternative(c);
                return a;
            }
        }
        l[0]
    });
    assert!(cast);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

/// `run`, also answering at the madness window.
fn run_madness(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !(g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn akiri_line_slinger_counts_your_artifacts() {
    let mut g = game2();
    let a = put(&mut g, 0, "Akiri, Line-Slinger");
    assert_eq!(pt(&g, a), (0, 3));
    put(&mut g, 1, "Sol Ring");
    assert_eq!(pt(&g, a), (0, 3));
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Manalith");
    assert_eq!(pt(&g, a), (2, 3));
    assert!(has(&g, a, Keywords::FIRST_STRIKE) && has(&g, a, Keywords::VIGILANCE));
}

#[test]
fn adric_copies_your_ability() {
    let mut g = game2();
    let adric = put(&mut g, 0, "Adric, Mathematical Genius");
    let burrows = put(&mut g, 0, "Goblin Burrows");
    let gob = put(&mut g, 0, "Fanatical Firebrand");
    let other = put(&mut g, 0, "Fanatical Firebrand");
    let p = g.power(gob);
    act(&mut g, Action::Activate(burrows, 0));
    act(&mut g, Action::Target(t(gob)));
    act(&mut g, Action::Activate(adric, 0));
    act(&mut g, Action::Target(t(burrows)));
    run(&mut g, pick(vec![t(other)]));
    assert_eq!(
        (g.power(gob), g.power(other)),
        (p + 2, p + 2),
        "the copy's new target"
    );
}

#[test]
fn adric_sacrifices_himself_to_counter_an_opponents_ability() {
    let mut g = game2();
    let adric = put(&mut g, 1, "Adric, Mathematical Genius");
    let burrows = put(&mut g, 0, "Goblin Burrows");
    let gob = put(&mut g, 0, "Fanatical Firebrand");
    let p = g.power(gob);
    act(&mut g, Action::Activate(burrows, 0));
    act(&mut g, Action::Target(t(gob)));
    act(&mut g, Action::PassPriority);
    assert!(
        !g.legal_actions().contains(&Action::Activate(adric, 0)),
        "not yours to copy"
    );
    act(&mut g, Action::Activate(adric, 1));
    act(&mut g, Action::Target(t(burrows)));
    assert_eq!(g.obj(adric).zone, Zone::Graveyard, "the cost");
    settle(&mut g);
    assert_eq!(g.power(gob), p);
}

#[test]
fn bristling_backwoods_enters_tapped_and_pings_the_chosen_opponent() {
    let mut g = multi(3);
    let l = hand(&mut g, 0, "Bristling Backwoods");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    run(&mut g, |g| {
        assert!(!g.legal_actions().contains(&Action::Target(Target::Player(0))));
        Action::Target(Target::Player(2))
    });
    assert_eq!(life(&g), vec![40, 40, 39]);
    g.objects[l.0 as usize].tapped = false;
    g.manual_mana[0] = true;
    let l0 = g.legal_actions();
    for c in 0..5 {
        assert_eq!(l0.contains(&Action::TapForMana(l, c)), c == 3 || c == 4, "{c}");
    }
}

#[test]
fn spawnbed_protector_returns_an_eldrazi_and_makes_two_scions() {
    let mut g = game2();
    put(&mut g, 0, "Spawnbed Protector");
    let eldrazi = graveyard(&mut g, 0, "Artisan of Kozilek");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(g.step, Step::End);
    assert_eq!(object_targets(&g), vec![eldrazi]);
    act(&mut g, Action::Target(t(eldrazi)));
    settle(&mut g);
    assert_eq!(g.obj(eldrazi).zone, Zone::Hand);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Eldrazi Scion").len(), 2);
}

#[test]
fn spawnbed_protector_makes_scions_with_no_target_and_only_on_your_turn() {
    let mut g = game2();
    put(&mut g, 0, "Spawnbed Protector");
    advance(&mut g, |g| g.active == 1);
    assert_eq!(tokens(&g, 0, "Eldrazi Scion").len(), 2);
    advance(&mut g, |g| g.active == 0);
    assert_eq!(tokens(&g, 0, "Eldrazi Scion").len(), 2);
}

#[test]
fn vibranium_strike_gauntlets_attach_and_draw_on_damage() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Vibranium Strike Gauntlets");
    assert!(has(&g, c, Keywords::FLASH));
    cast_with(&mut g, c, |g| {
        assert!(!object_targets(g).contains(&theirs));
        Action::Target(t(bears))
    });
    assert_eq!(pt(&g, bears), (5, 2));
    assert!(has(&g, bears, Keywords::TRAMPLE));
    let n = hand_len(&g, 0);
    declare(&mut g, &[bears]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 35);
    assert_eq!(hand_len(&g, 0), n + 1);
    // Equip {3}.
    let other = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![t(other)]));
    assert_eq!((pt(&g, bears), pt(&g, other)), ((2, 2), (5, 2)));
}

#[test]
fn star_whale_suspends_and_comes_down_with_haste() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Star Whale");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.obj(w).zone, Zone::Exile);
    assert_eq!(g.obj(w).time_counters, 6);
    for (turn, left) in [(5, 5), (7, 4), (9, 3), (11, 2), (13, 1)] {
        turn_of(&mut g, turn, 0);
        assert_eq!(g.obj(w).time_counters, left);
    }
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
    act(&mut g, Action::Cast(w));
    settle(&mut g);
    assert_eq!(g.obj(w).zone, Zone::Battlefield);
    assert!(has(&g, w, Keywords::HASTE) && has(&g, w, Keywords::FLYING) && has(&g, w, Keywords::VIGILANCE));
}

#[test]
fn star_whale_gives_the_others_ward_two() {
    let mut g = game_with(2, 1);
    let w = put(&mut g, 1, "Star Whale");
    let bears = put(&mut g, 1, "Grizzly Bears");
    // Five lands: {R} for the Bolt, {2} for the ward.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, |g| {
        let l = g.legal_actions();
        let aim = Action::Target(t(bears));
        if l.contains(&aim) {
            aim
        } else {
            assert!(l.contains(&Action::No), "ward asks: {l:?}");
            Action::No
        }
    });
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "countered");
    // The Whale itself has none.
    let mut g = game_with(2, 1);
    let w2 = put(&mut g, 1, "Star Whale");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![t(w2)]));
    assert_eq!(g.obj(w2).damage, 3, "{w:?}");
}

#[test]
fn jamie_mccrimmon_grows_by_a_historic_spells_mana_value() {
    let mut g = game2();
    let j = put(&mut g, 0, "Jamie McCrimmon");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(pt(&g, j), (2, 2), "not historic");
    let m = hand(&mut g, 0, "Manalith");
    cast_with(&mut g, m, first);
    assert_eq!(pt(&g, j), (5, 5), "an artifact, mana value 3");
    // Legendary and an artifact: once.
    let a = hand(&mut g, 0, "Akroma's Memorial");
    cast_with(&mut g, a, first);
    assert_eq!(pt(&g, j), (12, 12));
    advance(&mut g, |g| g.active == 1);
    assert_eq!(pt(&g, j), (2, 2));
}

#[test]
fn fireflux_squad_trades_an_attacker_for_the_next_creature() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fireflux Squad");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Grizzly Bears");
    let big = top(&mut g, 0, "Colossal Dreadmaw");
    let ring = top(&mut g, 0, "Sol Ring");
    declare(&mut g, &[f, bears]);
    assert_eq!(object_targets(&g), vec![bears], "not itself, not {home:?}");
    act(&mut g, Action::Target(t(bears)));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(g.obj(big).zone, Zone::Battlefield);
    assert!(g.obj(big).tapped);
    assert_eq!(g.players[0].library.first(), Some(&ring), "on the bottom");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 40 - 4 - 6);
}

#[test]
fn fireflux_squad_may_decline() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fireflux Squad");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let big = top(&mut g, 0, "Colossal Dreadmaw");
    declare(&mut g, &[f, bears]);
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(big).zone, Zone::Library);
}

#[test]
fn itzquinth_pays_for_a_dinosaur_to_bite_another_creature() {
    let mut g = game2();
    let big = put(&mut g, 0, "Rotting Regisaur");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let i = hand(&mut g, 0, "Itzquinth, Firstborn of Gishath");
    act(&mut g, Action::Cast(i));
    while !g.legal_actions().contains(&Action::Yes) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Yes);
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let mut dinos = object_targets(&g);
    dinos.sort();
    let mut both = vec![big, i];
    both.sort();
    assert_eq!(dinos, both);
    act(&mut g, Action::Target(t(big)));
    let l = object_targets(&g);
    assert!(!l.contains(&big), "another creature");
    assert!(l.contains(&i) && l.contains(&bears));
    act(&mut g, Action::Target(t(bears)));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!((g.obj(big).damage, g.obj(i).damage), (0, 0), "not a fight");
}

#[test]
fn itzquinth_alone_or_unpaid_bites_nothing() {
    // Alone: no other creature to target.
    let mut g = game2();
    let i = hand(&mut g, 0, "Itzquinth, Firstborn of Gishath");
    cast_with(&mut g, i, yes_or_first);
    assert_eq!(g.obj(i).damage, 0);
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let i = hand(&mut g, 0, "Itzquinth, Firstborn of Gishath");
    cast_with(&mut g, i, no_or_first);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(g.triggered.is_empty() && g.items.is_empty());
}

#[test]
fn royal_talon_fighter_jet_brings_soldiers_as_it_enters_and_attacks() {
    let mut g = game2();
    let jet = hand(&mut g, 0, "Royal Talon Fighter Jet");
    act(&mut g, Action::CastX(jet, 2));
    settle(&mut g);
    assert_eq!(g.obj(jet).counters, 2);
    assert!(!g.types_of(jet).creature);
    let made = tokens(&g, 0, "Soldier");
    assert_eq!(made.len(), 2);
    assert_eq!(pt(&g, made[0]), (1, 1));
    assert_eq!(g.colors_of(made[0]), [true, false, false, false, false]);
    // It may attack this turn if it's been here since before it; one more counter first.
    g.objects[jet.0 as usize].since_turn = 0;
    g.objects[jet.0 as usize].counters = 3;
    let crew = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(jet, 0, crew));
    settle(&mut g);
    assert!(g.types_of(jet).creature && has(&g, jet, Keywords::FLYING));
    assert_eq!(pt(&g, jet), (4, 4));
    declare(&mut g, &[jet]);
    // Destroyed in response: the counters it last had.
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    run(&mut g, pick(vec![t(jet)]));
    assert_eq!(g.obj(jet).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 2 + 3);
}

#[test]
fn royal_talon_fighter_jet_for_zero_brings_nobody() {
    let mut g = game2();
    let jet = hand(&mut g, 0, "Royal Talon Fighter Jet");
    act(&mut g, Action::CastX(jet, 0));
    settle(&mut g);
    assert_eq!(g.obj(jet).zone, Zone::Battlefield, "a Vehicle, not a creature");
    assert!(tokens(&g, 0, "Soldier").is_empty());
}

#[test]
fn one_dozen_eyes_makes_a_beast_or_insects_or_both_entwined() {
    // (mode, Beasts, Insects, lands tapped)
    for (mode, beasts, insects, mana) in [(0, 1, 0, 6), (1, 0, 5, 6), (2, 1, 5, 9)] {
        let mut g = game2();
        let c = hand(&mut g, 0, "One Dozen Eyes");
        act(&mut g, Action::CastModal(c, mode));
        settle(&mut g);
        let (b, i) = (tokens(&g, 0, "Beast"), tokens(&g, 0, "Insect"));
        assert_eq!((b.len(), i.len()), (beasts, insects));
        assert!(b.iter().all(|&x| pt(&g, x) == (5, 5)));
        assert!(i.iter().all(|&x| pt(&g, x) == (1, 1)));
        for &x in b.iter().chain(&i) {
            assert_eq!(g.def_of(x).colors, [false, false, false, false, true]);
        }
        let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
        assert_eq!(tapped, mana);
    }
}
