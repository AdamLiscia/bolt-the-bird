//! Cards push 3, desktop lane D13. Scripts in src/scripts/w3_d13.rs. Helpers copied from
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

#[test]
fn every_lane_w3_d13_card_is_supported() {
    // Parked, one line each (what is missing in bolt-core, or the exact token).
    // Gwafa Hazid, Profiteer: bribery counters, and "creatures with bribery counters can't attack or block"
    // The Beast, Deathless Prince: "creature deals combat damage to its owner" trigger; enters with stun counters
    // Sacred Mesa: "sacrifice this unless you sacrifice a [subtype]" choice
    // Surge of Brilliance: count of spells cast this turn from anywhere other than your hand
    // Ryan Sinclair: exile-until-nonland free cast capped by the source's power, uncast cards to the bottom
    // Lidless Gaze: each player's top card playable until the end of your next turn with any mana
    // Summon: Magus Sisters: a mode chosen at random; a shield counter on a target
    // Desert Warfare: [needs:other] Desert sacrifice/hand/library graveyard trigger (sand_warrior_1_1_red_green_white exists)
    // Aetherflux Conduit: energy equal to the mana spent; "Pay fifty {E}"; free casts from hand
    // Tegan Jovanka: a historic filter for permanents (`grpd_historic_cards` is for graveyard cards only)
    // Crooked Scales: coin flip with "pay {3} and repeat this process"
    // Mobilizer Mech: "becomes crewed" trigger
    // Trial // Error: return all creatures blocking or blocked by a target
    // Ardbert, Warrior of Darkness: counters and a keyword on each legendary creature you control
    // Erratic Cyclops: self +X/+0 by the cast spell's mana value (only +X/+X exists)
    // Ride the Avalanche: next spell this turn as though it had flash; counters by its mana value
    // Whispering Snitch: "surveil for the first time each turn" trigger
    // Temporal Cleansing: the owner's choice of second from the top or the bottom
    // Moira Brown, Guide Author: Wasteland Survival Guide token; quest counter on a target
    // Silver Surfer, Galactus's Herald: "target creature attacks that player each combat" until your next turn
    // Brave the Elements: protection from a chosen color for your white creatures
    // Narset of the Ancient Way: an effect adding mana only for noncreature spells
    // Curse of Clinging Webs: "nontoken creature enchanted player controls dies" trigger
    // Walking Bulwark: a target attacking despite defender and assigning damage by toughness
    // Immoral Bargain: "sacrifice X creatures" as a spell's additional cost
    // One with the Multiverse: once each turn, a free cast from hand or library top
    // Orochi Soul-Reaver: manifest the top card of that player's library
    // Spellpyre Phoenix: "cycled two or more cards this turn"; filter for cards with a cycling ability
    // Harmonic Sliver: a triggered ability granted to all Slivers, anyone's
    // Akim, the Soaring Wind: "for the first time each turn" also when tokens came before Akim did
    // Nethroi, Apex of Death: mutate
    // Colonel Autumn: exploit
    // Rex, Cyber-Hound: activated abilities of exiled cards with brain counters
    // Azorius Guildmage: a target filter for activated abilities only
    // Elrond of the White Council: this secret council (each voter gives a creature)
    // Spirit of Resilience: become a copy of a card that left your graveyard
    // Molten Disaster: split second only if kicked
    // Selective Adaptation: one revealed card per keyword, then one onto the battlefield
    // Wulfgar of Icewind Dale: the attack-trigger doubler exists only as a Siege's chosen mode
    // Orcish Siegemaster: self +X/+0, X the greatest power among creatures you control
    // Canoptek Tomb Sentinel: "when this enters from a graveyard" condition
    // Gylwain, Casting Director: [needs:token=Sorcerer Role, "Whenever this creature attacks, scry 1."] an Aura's granted attack trigger goes to the Role's controller, not the creature's (monster_role and royal_role exist)
    // Sunken Palace: "exile seven cards from your graveyard" for mana that copies what it's spent on
    // Fathom Fleet Captain: [needs:other] attack trigger condition "if you control another nontoken Pirate" — ControlAnother counts tokens (pirate_2_2_black_menace exists)
    // Nahiri, the Lithomancer: [needs:choice] put an Equipment card from hand or graveyard onto the battlefield (only from hand exists); attach an Equipment you choose to the new token (stoneforged_blade and kor_soldier_1_1_white exist)
    // Insatiable Hemophage: mutate
    // Duggan, Private Detective: damage equal to twice the source's power
    // Altar of the Pantheon: devotion increased by one
    // Armored Skyhunter: an Aura or Equipment from the top six, attached to a creature of your choice
    // The Sea Devils: token "2/2 green Alien Salamander creature token with islandwalk"
    // Gau, Feral Youth: "if a card left your graveyard this turn" as a trigger condition
    // Donna Noble: trigger for damage to it or its soulbond pair
    // MacCready, Lamplight Mayor: skulk; "a creature with power 4 or greater attacks you" trigger
    // Mandate of Abaddon: destroy all creatures with power less than a target's
    // Raphael, the Muscle: [needs:counters] damage doubling only for creatures with counters
    // Pia Nalaar, Chief Mechanic: pay any amount of energy; Nalaar Aetherjet X/X Vehicle token
    // Locke, Treasure Hunter: not blocked by greater power; casting one of the cards just milled
    // The Master, Mesmerist: skulk
    // Dawnhart Wardens: coven condition (three different powers) on a trigger
    // Ezri Dax, Newly Joined: enter as a copy of a card in your graveyard
    // Flatline: opponents' creatures become base 0/1 without losing abilities
    // Street Spasm: X damage to each creature without flying you don't control (overload)
    // Haldan, Avid Arcanist: fetch counters and casting from among those cards
    // Greater Gargadon: an ability activated while suspended in exile
    // Diamond City: enters with a shield counter; moving one
    // Lockjaw, Slobbering Teleporter: "if you've cast a noncreature spell this turn"
    // Raving Dead: an opponent chosen at random that it must attack; half life rounded down
    // Crafty Cutpurse: opponents' tokens created under your control instead
    // Pouncing Shoreshark: mutate
    // Angelic Aberration: [needs:choice] sacrifice any number of creatures with base power or toughness 1 or less, then that many tokens (eldrazi_angel_4_4_flying_vigilance exists)
    // Dark Depths: token "Marit Lage" (legendary 20/20 black Avatar, flying, indestructible); ice-counter lands
    // Graaz, Unstoppable Juggernaut: your Juggernauts must attack and can't be blocked by Walls
    // Okoye, Mighty and Adored: "whenever that creature attacks the monarch this turn"
    // Vault 12: The Necropolis: tokens equal to the total rad counters among players
    // Nissa's Pilgrimage: spell mastery on a search (up to three instead of two)
    // Blowfly Infestation: dies trigger for a creature that had a -1/-1 counter
    // Curse of Unbinding: enchanted player reveals until a creature card, onto your battlefield
    // Genesis of the Daleks: [needs:choice] villainous choice
    // Venerated Loxodon: counters on each creature that convoked it
    for name in bolt_cards::scripts::W3_D13_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

/// A card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != c);
    lib.push(c);
    c
}

/// Player 0 attacks with `with`; the attack triggers are left on the stack (or being targeted).
fn attack(g: &mut Game, with: &[ObjId]) {
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    for &a in with {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn ray_of_distortion_destroys_and_flashes_back() {
    let mut g = game_with(2, 8);
    let ring = put(&mut g, 1, "Sol Ring");
    let anthem = put(&mut g, 1, "Glorious Anthem");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let ray = hand(&mut g, 0, "Ray of Distortion");
    act(&mut g, Action::Cast(ray));
    let offered = object_targets(&g);
    assert!(offered.contains(&anthem) && !offered.contains(&bear));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(ray).zone, Zone::Graveyard);
    act(&mut g, Action::CastFlashback(ray));
    settle(&mut g);
    assert_eq!(g.obj(anthem).zone, Zone::Graveyard);
    assert_eq!(g.obj(ray).zone, Zone::Exile);
}

#[test]
fn drogskol_captain_leads_other_spirits() {
    let mut g = game2();
    let c = put(&mut g, 0, "Drogskol Captain");
    let d = put(&mut g, 0, "Drogskol Captain");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, c), (3, 3), "from the other Captain only");
    assert!(g.keywords(d).has(Keywords::HEXPROOF));
    assert_eq!(pt(&g, bear), (2, 2));
    assert!(!g.keywords(bear).has(Keywords::HEXPROOF));
    let theirs = put(&mut g, 1, "Drogskol Captain");
    assert_eq!(pt(&g, theirs), (2, 2));
    assert!(!g.keywords(theirs).has(Keywords::HEXPROOF));
}

#[test]
fn bonescythe_and_striking_slivers_share_their_keywords() {
    for (name, kw, sliver) in [
        ("Bonescythe Sliver", Keywords::DOUBLE_STRIKE, "Striking Sliver"),
        ("Striking Sliver", Keywords::FIRST_STRIKE, "Bonescythe Sliver"),
    ] {
        let mut g = game2();
        let s = put(&mut g, 0, name);
        let other = put(&mut g, 0, sliver);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, sliver);
        assert!(g.keywords(s).has(kw), "{name}: itself");
        assert!(g.keywords(other).has(kw), "{name}: another Sliver");
        assert!(!g.keywords(bear).has(kw));
        assert!(!g.keywords(theirs).has(kw), "{name}: only yours");
    }
}

#[test]
fn chartooth_cougar_pumps_and_mountaincycles() {
    let mut g = game2();
    let c = put(&mut g, 0, "Chartooth Cougar");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(pt(&g, c), (5, 4));
    let m = on_top(&mut g, 0, "Mountain");
    let in_hand = hand(&mut g, 0, "Chartooth Cougar");
    act(&mut g, Action::Activate(in_hand, 1));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l
            .iter()
            .any(|a| matches!(a, Action::Pick(x) if g.def_of(*x).name == "Plains")));
        if l.contains(&Action::Pick(m)) {
            Action::Pick(m)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(in_hand).zone, Zone::Graveyard);
    assert_eq!(g.obj(m).zone, Zone::Hand);
}

#[test]
fn big_game_hunter_kills_big_game_and_has_madness() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Chartooth Cougar");
    let fodder = put(&mut g, 1, "Llanowar Elves");
    let hunter = hand(&mut g, 0, "Big Game Hunter");
    let triumph = hand(&mut g, 0, "Bitter Triumph");
    act(&mut g, Action::CastWith(triumph, hunter)); // discards the Hunter
    let mut offered = vec![];
    let mut cast = false;
    for _ in 0..60 {
        let l = g.legal_actions();
        if l.contains(&Action::CastAlternative(hunter)) {
            assert_eq!(g.obj(hunter).zone, Zone::Exile);
            act(&mut g, Action::CastAlternative(hunter));
            cast = true;
        } else if g.pending == Pending::ChooseTarget(0) {
            let t = object_targets(&g);
            if t.contains(&fodder) {
                act(&mut g, Action::Target(Target::Object(fodder)));
            } else {
                offered = t;
                act(&mut g, Action::Target(Target::Object(big)));
            }
        } else if !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::FreeCast(_))
        {
            act(&mut g, Action::PassPriority);
        }
    }
    assert!(cast, "madness {{B}}");
    assert_eq!(offered, vec![big], "power 4 or greater only");
    assert_eq!(g.obj(hunter).zone, Zone::Battlefield);
    assert_eq!(g.obj(big).zone, Zone::Graveyard);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
}

#[test]
fn qasali_pridemage_exalts_and_destroys() {
    let mut g = game2();
    let q = put(&mut g, 0, "Qasali Pridemage");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    attack(&mut g, &[bear]);
    settle(&mut g);
    assert_eq!(pt(&g, bear), (3, 3), "attacking alone");
    act(&mut g, Action::Activate(q, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(q).zone, Zone::Graveyard);

    let mut g = game2();
    put(&mut g, 0, "Qasali Pridemage");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[a, b]);
    settle(&mut g);
    assert_eq!(pt(&g, a), (2, 2), "not alone");
}

#[test]
fn scavenged_brawler_hands_on_its_counters() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Scavenged Brawler");
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(b).zone, Zone::Exile);
    assert_eq!(pt(&g, bear), (6, 6));
    for kw in [
        Keywords::FLYING,
        Keywords::VIGILANCE,
        Keywords::TRAMPLE,
        Keywords::LIFELINK,
    ] {
        assert!(g.keywords(bear).has(kw));
    }
    let b2 = graveyard(&mut g, 0, "Scavenged Brawler");
    assert!(g.legal_actions().contains(&Action::Activate(b2, 0)));
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority); // player 0 has priority on the opponent's turn
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(
        !g.legal_actions().contains(&Action::Activate(b2, 0)),
        "only as a sorcery"
    );
}

#[test]
fn ethersworn_sphinx_has_affinity_and_cascades() {
    // {7}{W}{U}: with five lands it needs four artifacts.
    let mut g = game_with(2, 1);
    let bear = on_top(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Ethersworn Sphinx");
    for _ in 0..3 {
        put(&mut g, 0, "Tormod's Crypt");
    }
    assert!(!g.legal_actions().contains(&Action::Cast(s)));
    put(&mut g, 0, "Tormod's Crypt");
    act(&mut g, Action::Cast(s));
    for _ in 0..50 {
        if g.legal_actions().contains(&Action::Cast(bear)) {
            act(&mut g, Action::Cast(bear));
            break;
        }
        act(&mut g, Action::PassPriority);
    }
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield, "cascaded into");
    assert_eq!(g.obj(s).zone, Zone::Battlefield);
}

#[test]
fn lokhust_heavy_destroyer_edicts_everyone_and_unearths() {
    let mut g = game_with(2, 8);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Llanowar Elves");
    let l = graveyard(&mut g, 0, "Lokhust Heavy Destroyer");
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        for x in [mine, b] {
            if l.contains(&Action::Pick(x)) {
                return Action::Pick(x);
            }
        }
        l[0]
    });
    assert_eq!(g.obj(l).zone, Zone::Battlefield);
    assert!(g.keywords(l).has(Keywords::HASTE));
    assert_eq!(g.obj(mine).zone, Zone::Graveyard, "each player, you too");
    assert_eq!(g.obj(b).zone, Zone::Graveyard, "their choice");
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.obj(l).zone, Zone::Exile, "unearthed");
}

#[test]
fn backdraft_hellkite_gives_flashback() {
    let mut g = game2();
    let h = put(&mut g, 0, "Backdraft Hellkite");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    assert!(!g.legal_actions().contains(&Action::CastFlashback(bolt)));
    attack(&mut g, &[h]);
    settle(&mut g);
    let before = life(&g)[1];
    act(&mut g, Action::CastFlashback(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before - 3);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
}

#[test]
fn bessie_makes_another_legend_unblockable() {
    let mut g = game2();
    let bessie = put(&mut g, 0, "Bessie, the Doctor's Roadster");
    let crew = put(&mut g, 0, "Grizzly Bears");
    let legend = put(&mut g, 0, "Teysa Karlov");
    assert!(!g.types_of(bessie).creature);
    act(&mut g, Action::ActivateWith(bessie, 0, crew));
    settle(&mut g);
    assert!(g.types_of(bessie).creature);
    assert!(g.obj(crew).tapped);
    attack(&mut g, &[bessie]);
    // One legal target: the other legend.
    if g.pending == Pending::ChooseTarget(0) {
        assert_eq!(object_targets(&g), vec![legend]);
    }
    settle(&mut g);
    assert!(g.keywords(legend).has(Keywords::UNBLOCKABLE));
    assert!(!g.keywords(crew).has(Keywords::UNBLOCKABLE));
    assert!(!g.keywords(bessie).has(Keywords::UNBLOCKABLE));
}

#[test]
fn intelligence_bobblehead_draws_per_bobblehead() {
    let mut g = game2();
    let b = put(&mut g, 0, "Intelligence Bobblehead");
    put(&mut g, 0, "Intelligence Bobblehead");
    put(&mut g, 1, "Intelligence Bobblehead");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 2, "yours only");
    assert!(g.obj(b).tapped);

    let mut g = game2();
    let b = put(&mut g, 0, "Intelligence Bobblehead");
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(b, 1));
    assert!(g.players[0].pool[0].colors[1]);
}

#[test]
fn verdurous_gearhulk_distributes_four_counters() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let v = hand(&mut g, 0, "Verdurous Gearhulk");
    act(&mut g, Action::Cast(v));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(Target::Object(theirs))));
        for x in [a, b] {
            if l.contains(&Action::Target(Target::Object(x))) {
                return Action::Target(Target::Object(x));
            }
        }
        if l.contains(&Action::Amount(3)) {
            return Action::Amount(3);
        }
        if l.contains(&Action::No) {
            return Action::No;
        }
        l[0]
    });
    let (x, y, z) = (g.obj(a).counters, g.obj(b).counters, g.obj(v).counters);
    assert_eq!(x + y + z, 4, "{x} {y} {z}");
    assert_eq!((x, y), (3, 1));
}

#[test]
fn rampaging_war_mammoth_cycles_and_destroys_up_to_x() {
    let mut g = game2();
    let arts: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, "Sol Ring")).collect();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Rampaging War Mammoth");
    let h = hand_len(&g, 0);
    act(
        &mut g,
        Action::ActivateX {
            id: m,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    let want = arts.clone();
    run(&mut g, move |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(Target::Object(bear))));
        want.iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    let dead = arts.iter().filter(|&&x| g.obj(x).zone == Zone::Graveyard).count();
    assert_eq!(dead, 2, "up to X");
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h, "the Mammoth out, a card in");
}

#[test]
fn colossal_whale_swallows_a_creature_until_it_leaves() {
    let mut g = game2();
    let w = put(&mut g, 0, "Colossal Whale");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 1, "Llanowar Elves");
    let b = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(w).has(Keywords::ISLANDWALK));
    attack(&mut g, &[w]);
    let t = object_targets(&g);
    assert!(t.contains(&a) && t.contains(&b) && !t.contains(&mine));
    act(&mut g, Action::Target(Target::Object(b)));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(b).zone, Zone::Exile);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(w)]));
    assert_eq!(g.obj(w).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Battlefield, "back when the Whale leaves");
    assert_eq!(g.obj(b).controller, 1);

    // "You may".
    let mut g = game2();
    let w = put(&mut g, 0, "Colossal Whale");
    let b = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[w]);
    run(&mut g, |g| {
        let l = g.legal_actions();
        let t = Action::Target(Target::Object(b));
        if l.contains(&t) {
            t
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
}

#[test]
fn colossal_whale_takes_only_the_defending_players() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Colossal Whale");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 2, "Grizzly Bears");
    while g.pending != Pending::DeclareAttackers(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(w, 2));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, |g| {
        assert!(!g.legal_actions().contains(&Action::Target(Target::Object(a))));
        yes_or_first(g)
    });
    assert_eq!(g.obj(b).zone, Zone::Exile);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
}

#[test]
fn yavimaya_enchantress_counts_every_enchantment() {
    let mut g = game2();
    let y = put(&mut g, 0, "Yavimaya Enchantress");
    assert_eq!(pt(&g, y), (2, 2));
    put(&mut g, 0, "Mass Hysteria");
    put(&mut g, 1, "Mass Hysteria");
    put(&mut g, 1, "Sol Ring");
    assert_eq!(pt(&g, y), (4, 4));
}

#[test]
fn everything_pizza_does_everything() {
    let mut g = game_n(4);
    let p = hand(&mut g, 0, "Everything Pizza");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(p));
    run(&mut g, yes_or_first);
    assert_eq!(hand_len(&g, 0), h, "the Pizza out, a basic in");
    let bear = put(&mut g, 0, "Grizzly Bears");
    for q in 1..4 {
        hand(&mut g, q, "Grizzly Bears");
    }
    let hands: Vec<usize> = (0..4).map(|q| hand_len(&g, q)).collect();
    act(&mut g, Action::Activate(p, 0));
    act(&mut g, Action::Target(Target::Player(0)));
    act(&mut g, Action::Target(Target::Player(2)));
    act(&mut g, Action::Target(Target::Object(bear)));
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 40, 37, 40]);
    assert_eq!(hand_len(&g, 0), hands[0] + 1);
    for q in 1..4 {
        assert_eq!(hand_len(&g, q), hands[q] - 1, "seat {q} discards");
    }
    assert_eq!(pt(&g, bear), (5, 5));
    assert_eq!(g.obj(p).zone, Zone::Graveyard);
}

#[test]
fn raffines_guidance_comes_back_from_the_graveyard() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let r = graveyard(&mut g, 0, "Raffine's Guidance"); // alone in the graveyard
    act(&mut g, Action::CastAlternative(r));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(pt(&g, bear), (3, 3));
    let untapped = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count();
    assert_eq!(untapped, 22, "{{2}}{{W}}");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(r).zone, Zone::Graveyard, "not exiled");
    let elf = put(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::CastAlternative(r));
    run(&mut g, pick(vec![Target::Object(elf)]));
    assert_eq!(pt(&g, elf), (2, 2));

    // From hand it costs {W}.
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let r = hand(&mut g, 0, "Raffine's Guidance");
    assert!(!g.legal_actions().contains(&Action::CastAlternative(r)));
    cast_with(&mut g, r, pick(vec![Target::Object(bear)]));
    assert_eq!(pt(&g, bear), (3, 3));
    let untapped = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count();
    assert_eq!(untapped, 24);
}

#[test]
fn tervigon_is_ravenous() {
    for (x, drawn) in [(5, 1), (4, 0)] {
        let mut g = game2();
        let t = hand(&mut g, 0, "Tervigon");
        let h = hand_len(&g, 0);
        act(&mut g, Action::CastX(t, x));
        settle(&mut g);
        assert_eq!(pt(&g, t), (x as i32, x as i32));
        assert_eq!(hand_len(&g, 0), h - 1 + drawn, "X is {x}");
    }
}

#[test]
fn tervigon_spawns_as_many_tyranids_as_the_damage_it_dealt() {
    // Four seats, attacking seat 2: its controller gets the Tyranids.
    let mut g = multi(4);
    let t = put(&mut g, 0, "Tervigon");
    g.objects[t.0 as usize].counters = 4;
    let before = life(&g);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(t, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    let after = life(&g);
    assert_eq!(after, [before[0], before[1], before[2] - 4, before[3]]);
    let made: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Tyranid").len()).collect();
    assert_eq!(made, [4, 0, 0, 0]);
    let one = tokens(&g, 0, "Tyranid")[0];
    assert_eq!(pt(&g, one), (1, 1));
    assert_eq!(g.colors_of(one), [false, false, false, false, true]);
}

#[test]
fn tervigon_tramples_and_counts_only_damage_to_the_player() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tervigon");
    g.objects[t.0 as usize].counters = 5;
    let bears = put(&mut g, 1, "Grizzly Bears");
    let before = life(&g);
    attack(&mut g, &[t]);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(
        &mut g,
        Action::Block {
            blocker: bears,
            attacker: t,
        },
    );
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(life(&g)[1], before[1] - 3);
    assert_eq!(tokens(&g, 0, "Tyranid").len(), 3);
}

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn play_to_turn(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Player 0's `who` attack seat 2, unblocked, up to the second main phase.
fn hit_seat_2(g: &mut Game, who: &[ObjId]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &a in who {
        act(g, Action::AttackPlayer(a, 2));
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

#[test]
fn four_players_tyranid_harridan_spawns_a_gargoyle_per_tyranid_that_connects() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Tyranid Harridan");
    let guard = put(&mut g, 0, "Tyrant Guard");
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 2, "Tyranid Harridan");
    assert!(g.keywords(h).has(Keywords::FLYING));
    hit_seat_2(&mut g, &[h, guard, bear]);
    let damage: i32 = [h, guard, bear].iter().map(|&x| g.power(x)).sum();
    assert_eq!(life(&g), vec![40, 40, 40 - damage, 40]);
    let made = tokens(&g, 0, "Tyranid Gargoyle");
    assert_eq!(made.len(), 2, "itself and the Guard, not the Bears");
    assert_eq!(pt(&g, made[0]), (1, 1));
    assert!(g.keywords(made[0]).has(Keywords::FLYING));
    assert!((1..4).all(|p| tokens(&g, p, "Tyranid Gargoyle").is_empty()));
    // The Gargoyles are Tyranids too.
    play_to_turn(&mut g, 7, 0);
    hit_seat_2(&mut g, &[made[0]]);
    assert_eq!(tokens(&g, 0, "Tyranid Gargoyle").len(), 3);
}

#[test]
fn tyranid_harridan_has_ward_four() {
    for pays in [false, true] {
        let mut g = game2();
        let h = put(&mut g, 0, "Tyranid Harridan");
        act(&mut g, Action::PassPriority);
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(obj(h)));
        let mut asked = 0;
        run(&mut g, |g| {
            if let Some(Decision::PayWard { cost, .. }) = &g.decision {
                asked = cost.mana_value();
            }
            if pays {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(asked, 4);
        assert_eq!(g.obj(h).damage, if pays { 3 } else { 0 });
    }
}

#[test]
fn four_players_sand_scout_fetches_a_desert_if_any_opponent_has_more_lands() {
    for behind in [true, false] {
        let mut g = game_n(4);
        if behind {
            put(&mut g, 2, "Plains");
        }
        let desert = g.add_card(0, cid("Desert"), Zone::Library);
        let scout = hand(&mut g, 0, "Sand Scout");
        cast_with(&mut g, scout, |g| {
            let picks: Vec<Action> = g
                .legal_actions()
                .into_iter()
                .filter(|a| matches!(a, Action::Pick(_)))
                .collect();
            assert_eq!(picks, vec![Action::Pick(desert)], "only a Desert card");
            picks[0]
        });
        let o = g.obj(desert);
        if behind {
            assert!(o.zone == Zone::Battlefield && o.tapped && o.controller == 0);
        } else {
            assert_eq!(o.zone, Zone::Library, "nobody has more lands");
        }
    }
}

#[test]
fn sand_scout_makes_one_warrior_a_turn_as_your_lands_hit_the_graveyard() {
    let mut g = game2();
    put(&mut g, 0, "Sand Scout");
    let scour = |g: &mut Game, p: usize, card: &str| {
        on_top(g, p, card);
        on_top(g, p, card);
        let c = hand(g, 0, "Thought Scour");
        cast_with(g, c, pick(vec![Target::Player(p)]));
    };
    scour(&mut g, 1, "Plains");
    scour(&mut g, 0, "Grizzly Bears");
    assert!(
        tokens(&g, 0, "Sand Warrior").is_empty(),
        "their lands, or no land"
    );
    scour(&mut g, 0, "Plains");
    let w = tokens(&g, 0, "Sand Warrior");
    assert_eq!(w.len(), 1, "one for both lands");
    assert_eq!(pt(&g, w[0]), (1, 1));
    assert_eq!(g.def_of(w[0]).colors, [true, false, false, true, true]);
    scour(&mut g, 0, "Plains");
    assert_eq!(tokens(&g, 0, "Sand Warrior").len(), 1, "once each turn");
    // On the next turn, an opponent's.
    play_to_turn(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    scour(&mut g, 0, "Plains");
    assert_eq!(tokens(&g, 0, "Sand Warrior").len(), 2);
}
