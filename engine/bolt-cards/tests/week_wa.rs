//! Cards week 12-20, lane WA (the generated Oloro deck, NL 3643). Scripts in
//! src/scripts/week_wa.rs. Helpers copied from tests/wanted_a.rs.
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with the first legal one.
fn attack(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

/// Like `run`, answering targets with `t` (else the first), `Yes`/`No` with `yes`.
fn answer(t: Option<Target>, yes: bool) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(t) = t {
            if l.contains(&Action::Target(t)) {
                return Action::Target(t);
            }
        }
        let want = if yes { Action::Yes } else { Action::No };
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    }
}

/// Seat 0 casts Last Kiss at `victim` (2 damage, gain 2 life), answering `Yes`/`No` with `yes`.
fn last_kiss(g: &mut Game, victim: ObjId, yes: bool) {
    let k = hand(g, 0, "Last Kiss");
    cast_with(g, k, answer(Some(Target::Object(victim)), yes));
}

/// Seat 0 gains 4 life: Invoke the Divine on its own Sol Ring.
fn gain_four(g: &mut Game, yes: bool) {
    let ring = put(g, 0, "Sol Ring");
    let c = hand(g, 0, "Invoke the Divine");
    cast_with(g, c, answer(Some(Target::Object(ring)), yes));
}

/// Passes to the end of seat 0's turn (its end step's triggers resolved), answering with `yes`.
fn to_end_of_turn(g: &mut Game, yes: bool) {
    let mut f = answer(None, yes);
    let mut guard = 0;
    while g.active == 0 && g.step != Step::Cleanup {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

#[test]
fn every_lane_week_wa_card_is_supported() {
    // Parked (need engine pieces), so not listed: Commissar Severina Raine, Defiling Daemogoth,
    // Essence Pulse, Glass-Cast Heart, Grave Venerations, Kaito, Dancing Shadow, Ob Nixilis of the
    // Black Oath, Relic Vial, Restless Bloodseeker // Bloodsoaked Reveler, Sigarda's Splendor,
    // Sorin, Grim Nemesis, South Wind Avatar, Unholy Annex // Ritual Chamber (lane WB).
    // Batch 2 parked: Belbe, Corrupted Observer, Creeping Bloodsucker, Devourer of Destiny,
    // Emergent Woodwurm, Leechridden Swamp, Lodestone Golem, Oblivion Sower, Okiba Reckoner Raid,
    // Shadowgrange Archfiend, Shepherd of Rot, Thornbow Archer, Thrull Parasite, Ward of Bones,
    // Wondrous Crucible, Arcane Bombardment, Bloodthirsty Adversary, Crackling Spellslinger, Curse
    // of the Swine, Deep Analysis, Elemental Eruption, Eris, Finale of Revelation, Forger's Foundry,
    // Kaza, Leyline Dowser, Lock and Load, Midnight Clock, Octavia, Pteramander, Pyretic Charge,
    // Radical Idea, Rousing Refrain, Smoldering Stagecoach, Stella Lee, Thunderclap Drake, Volcanic
    // Torrent, Aphotic Wisps, Blood for the Blood God!, Crimson Wisps, Descent into Avernus,
    // Glittering Stockpile, Mana Geyser, Mechanized Warfare, Needle Drop, Ob Nixilis, Captive
    // Kingpin, Obosh, Pestilent Spirit, Risk Factor, Runaway Steam-Kin, Syphon Soul,
    // Tor Wauki the Younger.
    // Batch 3 parked: Return the Favor, Curse of Vitality, Curse of Fool's Wisdom, Trespasser's
    // Curse, Curse of the Restless Dead, Curse of Thirst, Curse of the Forsaken, Curse of
    // Misfortunes, Curse of Exhaustion, Eriette of the Charmed Apple, Spirit Link, Vampiric Link,
    // Soul Link, Hateful Eidolon, Clawing Torment, Realmbreaker's Grasp, Daxos the Returned, Dead
    // Man's Chest, Glistening Oil, Screams from Within, Killian, Ink Duelist, Lurrus of the
    // Dream-Den, Rune of Mortality, Spellbook Vendor, Starfield Mystic, Starnheim Courser, Unholy
    // Indenture, Ghoulish Impetus, Lord Skitter's Blessing, Apex of Power, Behold the Beyond,
    // Crippling Fear, Cruelclaw's Heist, Erebos's Intervention, Final Parting, Fury Storm, Generator
    // Servant, Gogo, Mysterious Mime, Increasing Vengeance, March of Wretched Sorrow, Marshland
    // Bloodcaster, Marvin, Murderous Mimic, Megaton's Fate, Mount Doom, Overmaster, Path of the
    // Pyromancer, Plunge into Darkness, Rowan, Scion of War, Snort, Sorceress's Schemes.
    // Batch 4 parks (NL 1337, 1338): Murderous Rider (no "put it on the bottom" when it dies),
    // Smitten Swordmaster (no "X is the number of Knights" drain), Deeproot Waters, Chivalric
    // Alliance, Xerex Strobe-Knight, Sigiled Sword of Valeron, Aryel, Josu Vess (missing tokens),
    // Fractured Powerstone, Ichor Elixir, Path of the Enigma, Topography Tracker, Hakbal, Merfolk
    // Cave-Diver, Nicanzil, Bygone Marvels, Deeproot Historian, Emperor Mihail II, Herald of Secret
    // Streams, Kopala, Kumena, Llanowar Reborn, Mist Dancer, Singer of Swift Rivers, Svyelun,
    // Thassa, Thieving Skydiver, Xolatoyac, Zegana, Ruinous Intrusion, Acclaimed Contender, Arvad,
    // Conjurer's Mantle, Elenda and Azor, Fell the Mighty, Haakon, Herald of Hoofbeats, Knights of
    // the Black Rose, Liliana's Standard Bearer, Sidar Jabari, Vodalian Wave-Knight, Coralhelm
    // Commander (no level-gated keywords or lord), Locthwain Lancer (no nontoken-Knight-dies
    // trigger), Knights' Charge (no return-all-Knights), Quandrix Command (no shuffle-three mode),
    // Knight of the Last Breath (no sacrifice-another-nontoken cost), Silverwing Squadron (missing
    // Knight token), Syr Elenora (no power-only hand-size P/T).
    // Batch 5 parks (NL 1339, 1334), counter-kind and Villain engine pieces not in bolt-core:
    // Agent's Toolkit, Ajani Unyielding, Angelic Sleuth, Aven Courier, Aven Mimeomancer, Bant
    // Panorama, Bribe Taker, Contractual Safeguard, Crystalline Giant, Declaration in Stone, Denry
    // Klin, Exotic Pets, Family's Favor, Gavel of the Righteous, Kros, Littjara Mirrorlake, Midnight
    // Clock, Oracle's Vault, Perrie, Planar Outburst, Power Conduit, Primal Empathy, Resourceful
    // Defense, Skyboon Evangelist, Skyship Plunderer, Slippery Bogbonder, Storm of Forms, Together
    // Forever, Wickerbough Elder (removes any counter, not a -1/-1 one), Wingspan Mentor; Age of
    // Ultron, Archnemesis, Baron Strucker, Batroc, Damocles Base, Doctor Doom, Doom's Time Platform,
    // Endless Ranks of HYDRA, Extract Power, Glorious Purpose, Helmut Zemo, Iron Monger, Kang
    // Dynasty, Kang Prime, Killmonger, Klaw, Lady Loki, Lethal Scheme, Living Laser, Loki's Scepter,
    // Loki, Madame Hydra, Molecule Man, Progenitor's Icon, Puppet Master, Red Ghost, Stilt-Man,
    // Superior Foes of Spider-Man, Syphon Mind, The Frightful Four, Titan of Littjara, Titania,
    // Tri-Sentinel, Typhoid Mary, Ultron, Villainous Hideout.
    // Batch 6 parks (NL 496): Call the Bloodline, Scuttletide (missing tokens); Hashaton, Bone Miser
    // (discard-type triggers); Psychatog (exile-two cost), Phantatog (sacrifice-an-enchantment
    // cost), Cryptbreaker (tap-N cost excludes the source), Psychic Frog (player-or-planeswalker
    // combat damage), Putrid Imp (threshold "can't block"), Oblivion Crown (granted pump), Grave
    // Researcher ("then if" after surveil), Sphinx of the Final Word, Blazing Archon, Exquisite
    // Archangel, Trickster Mage, Angelic Arbiter, Aquamoeba, Astral Dragon, Chancellor of the Annex,
    // Chancellor of the Spires, Chamber of Manipulation, Charm Peddler, Dread Defiler, Eldrazi
    // Displacer, Fleeting Spirit, Gleaming Overseer, Great Whale, Grozoth, Guardian of New Benalia,
    // Highcliff Felidar, Immobilizing Ink, Jace Reawakened, Kaito Shizuki, Kitsa, Luminate
    // Primordial, Metamorphosis Fanatic, Mister Negative, Oona's Prowler, Platinum Emperion, Pulse of
    // the Grid, Rhet-Tomb Mystic, Shadowgrange Archfiend, Spawnsire of Ulamog, Sphinx of the Second
    // Sun, Tainted Indulgence, Trained Pronghorn. Not in the pool: Key to the City.
    for &name in bolt_cards::scripts::WEEK_WA_SCRIPTED {
        supported(name);
    }
}

#[test]
fn indulging_patrician_drains_each_opponent_three_only_after_three_life_gained() {
    for (gain4, lost) in [(true, 3), (false, 0)] {
        let mut g = multi(4);
        let p = put(&mut g, 0, "Indulging Patrician");
        let kw = g.keywords(p);
        assert!(kw.has(Keywords::FLYING) && kw.has(Keywords::LIFELINK));
        if gain4 {
            gain_four(&mut g, false);
        } else {
            let bears = put(&mut g, 1, "Grizzly Bears");
            last_kiss(&mut g, bears, false); // only 2
        }
        let before = life(&g);
        to_end_of_turn(&mut g, false);
        for q in 1..4 {
            assert_eq!(life(&g)[q], before[q] - lost, "seat {q}");
        }
    }
}

#[test]
fn shroudstomper_drains_two_and_draws_on_enter_and_on_attack() {
    let mut g = multi(4);
    let s = hand(&mut g, 0, "Shroudstomper");
    let (before, cards) = (life(&g), lib(&g, 0));
    cast_with(&mut g, s, first);
    assert_eq!(g.obj(s).zone, Zone::Battlefield);
    assert!(g.keywords(s).has(Keywords::DEATHTOUCH));
    assert_eq!(life(&g)[0], before[0] + 2, "2, not 2 per opponent");
    for q in 1..4 {
        assert_eq!(life(&g)[q], before[q] - 2, "seat {q}");
    }
    assert_eq!(lib(&g, 0), cards - 1);

    let mut g = game2();
    let s = put(&mut g, 0, "Shroudstomper");
    let (before, cards) = (life(&g), lib(&g, 0));
    attack(&mut g, s, 1);
    assert_eq!(life(&g)[0], before[0] + 2);
    assert_eq!(
        life(&g)[1],
        before[1] - 2 - 5,
        "the trigger, then 5 combat damage"
    );
    assert_eq!(lib(&g, 0), cards - 1);
}

#[test]
fn markov_purifier_may_pay_two_to_draw_after_gaining_life() {
    for (gain, yes, drew) in [(true, true, 1), (true, false, 0), (false, true, 0)] {
        let mut g = game2();
        let m = put(&mut g, 0, "Markov Purifier");
        assert!(g.keywords(m).has(Keywords::LIFELINK));
        if gain {
            let bears = put(&mut g, 1, "Grizzly Bears");
            last_kiss(&mut g, bears, yes);
        }
        let cards = lib(&g, 0);
        let mut asked = false;
        let mut guard = 0;
        while g.active == 0 && g.step != Step::Cleanup {
            guard += 1;
            assert!(guard < 2000);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                _ => {
                    let l = g.legal_actions();
                    if l.contains(&Action::Yes) {
                        asked = true;
                    }
                    answer(None, yes)(&g)
                }
            };
            act(&mut g, a);
        }
        assert_eq!(asked, gain, "offered only after gaining life (gain {gain})");
        assert_eq!(lib(&g, 0), cards - drew, "gain {gain}, pay {yes}");
    }
}

#[test]
fn intimidation_campaign_drains_draws_and_may_return_on_a_crime() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Intimidation Campaign");
    let (before, cards) = (life(&g), lib(&g, 0));
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(life(&g)[0], before[0] + 1, "1, not 1 per opponent");
    for q in 1..4 {
        assert_eq!(life(&g)[q], before[q] - 1, "seat {q}");
    }
    assert_eq!(lib(&g, 0), cards - 1);
    // Targeting your own creature is no crime; an opponent's is.
    let mine = put(&mut g, 0, "Grizzly Bears");
    last_kiss(&mut g, mine, true);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "no crime");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    last_kiss(&mut g, theirs, false);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "the player declined");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    last_kiss(&mut g, theirs, true);
    assert_eq!(g.obj(c).zone, Zone::Hand, "returned to its owner's hand");
}

#[test]
fn syndicate_heavy_extorts_and_investigates_after_four_life() {
    // Extort paid: Last Kiss's 2 and extort's 1 make 3, not enough for a Clue.
    let mut g = game2();
    put(&mut g, 0, "Syndicate Heavy");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let before = life(&g);
    last_kiss(&mut g, bears, true);
    assert_eq!(life(&g), vec![before[0] + 3, before[1] - 1], "extort drained 1");
    to_end_of_turn(&mut g, false);
    assert!(tokens(&g, 0, "Clue").is_empty(), "3 life isn't 4");
    // Four life, extort declined: a Clue at the end step.
    let mut g = game2();
    put(&mut g, 0, "Syndicate Heavy");
    let before = life(&g);
    gain_four(&mut g, false);
    assert_eq!(life(&g), vec![before[0] + 4, before[1]], "extort declined");
    to_end_of_turn(&mut g, false);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn leech_collector_is_prepared_by_the_first_life_gain_and_bloodletting_drains_each_opponent() {
    let mut g = multi(4);
    let l = put(&mut g, 0, "Leech Collector // Bloodletting");
    assert!(!g.is_prepared(l));
    let bears = put(&mut g, 1, "Grizzly Bears");
    last_kiss(&mut g, bears, false);
    assert!(g.is_prepared(l));
    let before = life(&g);
    act(&mut g, Action::CastOmen(l));
    settle(&mut g);
    assert!(!g.is_prepared(l));
    for q in 1..4 {
        assert_eq!(life(&g)[q], before[q] - 2, "seat {q}");
    }
    // Only the first life gain each turn.
    let bears = put(&mut g, 1, "Grizzly Bears");
    last_kiss(&mut g, bears, false);
    assert!(!g.is_prepared(l), "not the first time this turn");
}

#[test]
fn scheming_silvertongue_is_prepared_at_main_two_after_two_life_and_signs_in_blood() {
    for gain in [true, false] {
        let mut g = game2();
        let s = put(&mut g, 0, "Scheming Silvertongue // Sign in Blood");
        let kw = g.keywords(s);
        assert!(kw.has(Keywords::FLYING) && kw.has(Keywords::LIFELINK));
        if gain {
            let bears = put(&mut g, 1, "Grizzly Bears");
            last_kiss(&mut g, bears, false);
        }
        assert!(!g.is_prepared(s), "not before the second main phase");
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
        });
        assert_eq!(g.is_prepared(s), gain);
        if gain {
            let (before, cards) = (life(&g), lib(&g, 1));
            act(&mut g, Action::CastOmen(s));
            run(&mut g, pick(vec![Target::Player(1)]));
            assert_eq!(life(&g)[1], before[1] - 2);
            assert_eq!(lib(&g, 1), cards - 2, "the targeted player draws two");
        }
    }
}

#[test]
fn niv_mizzet_ghost_counsel_drains_one_and_may_pay_the_gained_life_to_draw() {
    for yes in [true, false] {
        let mut g = multi(4);
        let n = put(&mut g, 0, "Niv-Mizzet, Ghost Counsel");
        let (before, cards) = (life(&g), lib(&g, 0));
        act(&mut g, Action::Activate(n, 0));
        run(&mut g, answer(None, yes));
        for q in 1..4 {
            assert_eq!(life(&g)[q], before[q] - 1, "seat {q}");
        }
        let paid = if yes { 1 } else { 0 };
        assert_eq!(life(&g)[0], before[0] + 1 - paid, "gained 1, not 3");
        assert_eq!(lib(&g, 0), cards - paid as usize);
    }
}

// ---- Batch 2: Belbe (NL 1085), Chain Lightning (NL 1316), Tor Wauki (NL 182) ----

/// Seat 0 attacks seat 1 with `attacker` in a four-player game; returns each seat's life change.
fn attack_life_change(name: &str) -> Vec<i32> {
    let mut g = multi(4);
    let c = put(&mut g, 0, name);
    let before = life(&g);
    attack(&mut g, c, 1);
    life(&g).iter().zip(&before).map(|(a, b)| a - b).collect()
}

#[test]
fn pulse_tracker_vicious_conquistador_and_mardu_shadowspear_drain_each_opponent_on_attack() {
    for name in ["Pulse Tracker", "Vicious Conquistador", "Mardu Shadowspear"] {
        assert_eq!(
            attack_life_change(name),
            vec![0, -2, -1, -1],
            "{name}: each opponent loses 1, the defender also takes combat damage"
        );
    }
}

#[test]
fn mardu_shadowspear_dashes_with_haste_and_returns_at_end() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Mardu Shadowspear");
    act(&mut g, Action::CastAlternative(m)); // dash {1}{B}
    settle(&mut g);
    assert!(g.keywords(m).has(Keywords::HASTE), "dashed: haste");
    let before = life(&g);
    attack(&mut g, m, 1);
    assert_eq!(life(&g)[1], before[1] - 2);
    to_end_of_turn(&mut g, false);
    assert_eq!(g.obj(m).zone, Zone::Hand, "returned at the next end step");
}

#[test]
fn night_market_lookout_drains_when_it_becomes_tapped() {
    let mut g = multi(4);
    let n = put(&mut g, 0, "Night Market Lookout");
    let before = life(&g);
    attack(&mut g, n, 1);
    assert_eq!(life(&g)[0], before[0] + 1, "1, not 1 per opponent");
    assert_eq!(life(&g)[2], before[2] - 1);
    assert_eq!(life(&g)[1], before[1] - 2, "drain, then 1 combat damage");
}

#[test]
fn dreg_recycler_and_lampad_sacrifice_the_players_pick_to_drain() {
    // Dreg Recycler: an artifact or a creature, the player's pick.
    let mut g = multi(4);
    let r = put(&mut g, 0, "Dreg Recycler");
    let ring = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::ActivateWith(r, 0, ring)), "an artifact");
    assert!(legal.contains(&Action::ActivateWith(r, 0, bears)), "a creature");
    let before = life(&g);
    act(&mut g, Action::ActivateWith(r, 0, ring));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(life(&g)[0], before[0] + 1);
    for q in 1..4 {
        assert_eq!(life(&g)[q], before[q] - 1);
    }
    // Lampad: a creature, not an artifact.
    let mut g = game2();
    let l = put(&mut g, 0, "Lampad of Death's Vigil");
    let ring = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::ActivateWith(l, 0, ring)),
        "not an artifact"
    );
    assert!(legal.contains(&Action::ActivateWith(l, 0, bears)));
    let before = life(&g);
    act(&mut g, Action::ActivateWith(l, 0, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![before[0] + 1, before[1] - 1]);
}

#[test]
fn god_pharaohs_statue_taxes_opponents_and_drains_at_your_end_step() {
    for statue in [false, true] {
        let mut g = game_with(2, 1); // five lands each
        if statue {
            put(&mut g, 0, "God-Pharaoh's Statue");
        }
        let before = life(&g);
        to_end_of_turn(&mut g, false);
        assert_eq!(life(&g)[1], before[1] - i32::from(statue));
        turn_of(&mut g, 4, 1);
        let dynamo = hand(&mut g, 1, "Thran Dynamo"); // {4}: four, or six with the tax
        assert_eq!(
            g.legal_actions().contains(&Action::Cast(dynamo)),
            !statue,
            "statue {statue}"
        );
    }
}

#[test]
fn loyal_subordinate_drains_three_at_combat_only_with_your_commander() {
    for commander in [false, true] {
        let mut g = multi(4);
        put(&mut g, 0, "Loyal Subordinate");
        if commander {
            let c = put(&mut g, 0, "Bello, Bard of the Brambles");
            g.commanders[0] = Some(c);
        }
        let before = life(&g);
        advance(&mut g, |g| {
            g.step == Step::DeclareAttackers || g.step == Step::Main2
        });
        let lost = if commander { 3 } else { 0 };
        for q in 1..4 {
            assert_eq!(life(&g)[q], before[q] - lost, "commander {commander}");
        }
    }
}

#[test]
fn staff_of_nin_pings_any_target_and_draws_each_upkeep() {
    let mut g = game2();
    let s = put(&mut g, 0, "Staff of Nin");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let before = life(&g);
    act(&mut g, Action::Activate(s, 0));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(Target::Object(bears))));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!(life(&g)[1], before[1] - 1);
    let cards = lib(&g, 0);
    to_end_of_turn(&mut g, false);
    turn_of(&mut g, 4, 1);
    turn_of(&mut g, 5, 0);
    assert_eq!(lib(&g, 0), cards - 2, "the upkeep draw and the draw step");
}

#[test]
fn ulamogs_crusher_annihilates_two_and_must_attack() {
    let mut g = game2();
    let c = put(&mut g, 0, "Ulamog's Crusher");
    assert!(g.def_of(c).must_attack);
    let n = g.permanents(1).count();
    let before = life(&g);
    attack(&mut g, c, 1);
    assert_eq!(g.permanents(1).count(), n - 2, "defending player sacrificed two");
    assert_eq!(life(&g)[1], before[1] - 8);
}

#[test]
fn drossclaw_makes_a_germ_and_drains_when_the_equipped_creature_attacks() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Drossclaw");
    cast_with(&mut g, d, first);
    let germs = tokens(&g, 0, "Phyrexian Germ");
    assert_eq!(germs.len(), 1);
    assert_eq!((g.power(germs[0]), g.toughness(germs[0])), (1, 1), "0/0 plus 1/1");
    let mut g = multi(4);
    let d = put(&mut g, 0, "Drossclaw");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, d, bears);
    assert_eq!(g.power(bears), 3);
    let before = life(&g);
    attack(&mut g, bears, 1);
    assert_eq!(life(&g)[1], before[1] - 1 - 3);
    assert_eq!(life(&g)[2], before[2] - 1);
    assert_eq!(life(&g)[3], before[3] - 1);
}

#[test]
fn bladebrand_expedite_renegade_tactics_and_offer_immortality_grant_and_draw() {
    for (name, k, draws) in [
        ("Bladebrand", Keywords::DEATHTOUCH, 1),
        ("Expedite", Keywords::HASTE, 1),
        ("Renegade Tactics", Keywords::CANT_BLOCK, 1),
        (
            "Offer Immortality",
            Keywords::DEATHTOUCH.with(Keywords::INDESTRUCTIBLE),
            0,
        ),
    ] {
        let mut g = game2();
        let bears = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, name);
        let cards = lib(&g, 0);
        cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
        assert!(g.keywords(bears).has(k), "{name}");
        assert_eq!(lib(&g, 0), cards - draws, "{name}");
    }
}

#[test]
fn crash_through_gives_your_creatures_trample_and_draws() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Crash Through");
    let cards = lib(&g, 0);
    cast_with(&mut g, c, first);
    assert!(g.keywords(mine).has(Keywords::TRAMPLE));
    assert!(!g.keywords(theirs).has(Keywords::TRAMPLE));
    assert_eq!(lib(&g, 0), cards - 1);
}

#[test]
fn barals_expertise_bounces_up_to_three_and_casts_one_free_spell_of_mv_four_or_less() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let angel = put(&mut g, 1, "Serra Angel");
    let study = put(&mut g, 1, "Rhystic Study");
    let archive = hand(&mut g, 0, "Hedron Archive"); // mana value 4
    let lotus = hand(&mut g, 0, "Gilded Lotus"); // mana value 5
    let b = hand(&mut g, 0, "Baral's Expertise");
    act(&mut g, Action::Cast(b));
    assert!(
        !object_targets(&g).contains(&study),
        "an enchantment isn't an artifact or creature"
    );
    for x in [bears, ring, angel] {
        act(&mut g, Action::Target(Target::Object(x)));
    }
    while !matches!(g.pending, Pending::FreeCast(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => answer(None, true)(&g), // the Yes to cast one
        };
        act(&mut g, a);
    }
    for x in [bears, ring, angel] {
        assert_eq!(g.obj(x).zone, Zone::Hand);
    }
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::Cast(lotus)), "mana value 5");
    act(&mut g, Action::Cast(archive));
    settle(&mut g);
    assert_eq!(g.obj(archive).zone, Zone::Battlefield);
}

#[test]
fn galvanic_iteration_copies_the_next_instant_or_sorcery_and_has_flashback() {
    let mut g = game2();
    let gi = hand(&mut g, 0, "Galvanic Iteration");
    cast_with(&mut g, gi, first);
    let before = life(&g);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before[1] - 6, "the Bolt and its copy");
    // Only the next one.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before[1] - 9);
    assert_eq!(g.obj(gi).zone, Zone::Graveyard);
    assert!(g.legal_actions().contains(&Action::CastFlashback(gi)));
    act(&mut g, Action::CastFlashback(gi));
    run(&mut g, first);
    assert_eq!(g.obj(gi).zone, Zone::Exile, "flashed back, then exiled");
}

#[test]
fn winged_boots_give_flying_and_ward_four() {
    let mut g = game_with(2, 1);
    let boots = put(&mut g, 0, "Winged Boots");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, boots, bears);
    assert!(g.keywords(bears).has(Keywords::FLYING));
    to_end_of_turn(&mut g, false);
    turn_of(&mut g, 4, 1);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    cast_with(&mut g, bolt, answer(Some(Target::Object(bears)), false));
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    assert_eq!(
        g.obj(bears).zone,
        Zone::Battlefield,
        "ward {{4}} unpaid: countered"
    );
}

#[test]
fn mirrodin_avenged_and_you_are_already_dead_destroy_only_a_damaged_creature() {
    for name in ["Mirrodin Avenged", "You Are Already Dead"] {
        let mut g = game2();
        let angel = put(&mut g, 1, "Serra Angel");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Object(angel)]));
        assert_eq!(g.obj(angel).zone, Zone::Battlefield, "3 damage to a 4/4");
        let c = hand(&mut g, 0, name);
        let cards = lib(&g, 0);
        act(&mut g, Action::Cast(c));
        let offered = object_targets(&g);
        assert!(offered.contains(&angel), "{name}");
        assert!(!offered.contains(&bears), "{name}: not dealt damage");
        act(&mut g, Action::Target(Target::Object(angel)));
        settle(&mut g);
        assert_eq!(g.obj(angel).zone, Zone::Graveyard, "{name}");
        assert_eq!(lib(&g, 0), cards - 1, "{name}");
    }
}

#[test]
fn sawblade_scamp_oils_up_on_noncreature_spells_and_pings_each_opponent() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Sawblade Scamp");
    assert!(g.keywords(s).has(Keywords::HASTE));
    assert!(
        !g.legal_actions().contains(&Action::Activate(s, 0)),
        "no oil counter yet"
    );
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Expedite"); // a noncreature spell
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    let hill = hand(&mut g, 0, "Grizzly Bears"); // a creature spell: no counter
    cast_with(&mut g, hill, first);
    assert_eq!(g.obj(s).kind_counters, 1);
    let before = life(&g);
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.obj(s).kind_counters, 0);
    assert_eq!(life(&g)[0], before[0]);
    for q in 1..4 {
        assert_eq!(life(&g)[q], before[q] - 1, "seat {q}");
    }
}

// ---- Batch 3: Eerie Augments (NL 451), Rakcity (NL 466) ----

/// Seat `p` casts `name` from hand at `target` and resolves it.
fn cast_at(g: &mut Game, p: usize, name: &str, target: Target) -> ObjId {
    let c = hand(g, p, name);
    cast_with(g, c, answer(Some(target), true));
    c
}

#[test]
fn angelic_gift_draws_and_gives_flying() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let cards = lib(&g, 0);
    let gift = cast_at(&mut g, 0, "Angelic Gift", Target::Object(bears));
    assert_eq!(g.obj(gift).zone, Zone::Battlefield);
    assert!(g.keywords(bears).has(Keywords::FLYING));
    assert_eq!(lib(&g, 0), cards - 1);
}

#[test]
fn curse_of_disturbance_makes_a_zombie_when_its_player_is_attacked() {
    let mut g = multi(4);
    let curse = cast_at(&mut g, 0, "Curse of Disturbance", Target::Player(1));
    assert_eq!(g.obj(curse).enchanted_player, Some(1));
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, bears, 1);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
    for q in 1..4 {
        assert!(tokens(&g, q, "Zombie").is_empty(), "seat {q} didn't attack");
    }
    // Attacking another player: nothing.
    let mut g = multi(4);
    cast_at(&mut g, 0, "Curse of Disturbance", Target::Player(1));
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, bears, 2);
    assert!(tokens(&g, 0, "Zombie").is_empty());
}

#[test]
fn minions_return_brings_the_dead_creature_back_under_your_control() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    cast_at(&mut g, 0, "Minion's Return", Target::Object(bears));
    cast_at(&mut g, 0, "Murder", Target::Object(bears));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "returned");
    assert_eq!(g.obj(bears).controller, 0, "under your control");
}

#[test]
fn vows_pump_grant_and_stop_attacks_on_you() {
    for (name, k) in [
        ("Vow of Malice", Keywords::INTIMIDATE),
        ("Vow of Torment", Keywords::MENACE),
    ] {
        let mut g = game2();
        let bears = put(&mut g, 1, "Grizzly Bears");
        cast_at(&mut g, 0, name, Target::Object(bears));
        assert_eq!((g.power(bears), g.toughness(bears)), (4, 4), "{name}");
        assert!(g.keywords(bears).has(k), "{name}");
        turn_of(&mut g, 4, 1);
        let mut guard = 0;
        while g.step != Step::Main2 {
            guard += 1;
            assert!(guard < 200, "{name}: stuck at {:?}", g.pending);
            if matches!(g.pending, Pending::DeclareAttackers(_)) {
                assert!(
                    !g.legal_actions().contains(&Action::Attack(bears)),
                    "{name}: can't attack you"
                );
            }
            step(&mut g);
        }
        assert_eq!(life(&g)[0], 40, "{name}: never attacked");
    }
}

#[test]
fn underworld_connections_lets_the_land_tap_and_pay_a_life_to_draw() {
    let mut g = game2();
    let swamp = put(&mut g, 0, "Swamp");
    let c = cast_at(&mut g, 0, "Underworld Connections", Target::Object(swamp));
    let (before, cards) = (life(&g), lib(&g, 0));
    let draw = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == c))
        .expect("the granted ability");
    act(&mut g, draw);
    settle(&mut g);
    assert_eq!(life(&g)[0], before[0] - 1);
    assert_eq!(lib(&g, 0), cards - 1);
    assert!(g.obj(swamp).tapped, "the land taps");
    assert!(!g.legal_actions().contains(&draw), "tapped: once");
}

#[test]
fn nurgles_rot_returns_to_hand_and_makes_a_plaguebearer_when_the_creature_dies() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let r = hand(&mut g, 0, "Nurgle's Rot");
    act(&mut g, Action::Cast(r));
    assert!(!object_targets(&g).contains(&mine), "an opponent's creature");
    act(&mut g, Action::Target(Target::Object(bears)));
    settle(&mut g);
    cast_at(&mut g, 0, "Murder", Target::Object(bears));
    assert_eq!(g.obj(r).zone, Zone::Hand);
    let p = tokens(&g, 0, "Plaguebearer of Nurgle");
    assert_eq!(p.len(), 1);
    assert_eq!((g.power(p[0]), g.toughness(p[0])), (1, 3));
}

#[test]
fn dwarven_ruins_and_ebon_stronghold_enter_tapped_and_sacrifice_for_two() {
    for (name, color) in [("Dwarven Ruins", 3), ("Ebon Stronghold", 2)] {
        let mut g = game2();
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        assert!(g.obj(l).tapped, "{name} enters tapped");
        assert!(g.def_of(l).mana.unwrap().colors[color]);
        let l = put(&mut g, 0, name);
        act(&mut g, Action::Activate(l, 0));
        settle(&mut g);
        assert_eq!(g.obj(l).zone, Zone::Graveyard);
        let pool = &g.players[0].pool;
        assert_eq!(pool.len(), 2, "{name}");
        assert!(pool.iter().all(|m| m.colors[color]), "{name}");
    }
}

#[test]
fn pirates_pillage_discards_then_draws_two_and_makes_two_treasures() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Pirate's Pillage");
    let fodder = hand(&mut g, 0, "Grizzly Bears");
    let cards = lib(&g, 0);
    act(&mut g, Action::CastWith(p, fodder));
    settle(&mut g);
    assert_eq!(
        g.obj(fodder).zone,
        Zone::Graveyard,
        "the discard, the player's pick"
    );
    assert_eq!(lib(&g, 0), cards - 2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn reckless_charge_pumps_hastes_and_flashes_back() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = cast_at(&mut g, 0, "Reckless Charge", Target::Object(bears));
    assert_eq!(g.power(bears), 5);
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 8);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn reverberate_copies_a_spell_on_the_stack() {
    let mut g = game2();
    let before = life(&g);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    let r = hand(&mut g, 0, "Reverberate");
    act(&mut g, Action::Cast(r));
    run(&mut g, pick(vec![Target::Object(bolt), Target::Player(1)]));
    assert_eq!(life(&g)[1], before[1] - 6, "the Bolt and its copy");
}

#[test]
fn inspired_tinkering_exiles_three_to_play_and_makes_three_treasures() {
    let mut g = game2();
    let top = top_cards(&g, 0, 3);
    let c = hand(&mut g, 0, "Inspired Tinkering");
    cast_with(&mut g, c, first);
    for x in &top {
        assert_eq!(g.obj(*x).zone, Zone::Exile);
    }
    assert_eq!(tokens(&g, 0, "Treasure").len(), 3);
    // They're Plains: one may be played this turn.
    assert!(g.legal_actions().contains(&Action::PlayLand(top[0])));
}

#[test]
fn wall_of_blood_pays_life_to_grow() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wall of Blood");
    let before = life(&g);
    for _ in 0..3 {
        act(&mut g, Action::Activate(w, 0));
        settle(&mut g);
    }
    assert_eq!((g.power(w), g.toughness(w)), (3, 5));
    assert_eq!(life(&g)[0], before[0] - 3);
}

#[test]
fn patriars_seal_untaps_only_a_legendary_creature_you_control() {
    let mut g = game2();
    let seal = put(&mut g, 0, "Patriar's Seal");
    let bello = put(&mut g, 0, "Bello, Bard of the Brambles");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Ms. Bumbleflower");
    for x in [bello, bears, theirs] {
        g.objects[x.0 as usize].tapped = true;
    }
    act(&mut g, Action::Activate(seal, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&bello));
    assert!(!offered.contains(&bears), "not legendary");
    assert!(!offered.contains(&theirs), "not yours");
    act(&mut g, Action::Target(Target::Object(bello)));
    settle(&mut g);
    assert!(!g.obj(bello).tapped);
    assert!(g.def_of(seal).mana.unwrap().colors == [true; 5]);
}

#[test]
fn skirk_prospector_sacrifices_a_goblin_for_red() {
    let mut g = game2();
    let s = put(&mut g, 0, "Skirk Prospector");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::ActivateWith(s, 0, bears)),
        "not a Goblin"
    );
    act(&mut g, Action::ActivateWith(s, 0, s));
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(g.players[0].pool.len(), 1);
    assert!(g.players[0].pool[0].colors[3]);
}

#[test]
fn searing_touch_pings_and_returns_with_buyback() {
    let mut g = game2();
    let before = life(&g);
    let t = hand(&mut g, 0, "Searing Touch");
    act(&mut g, Action::CastKicked(t));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before[1] - 1);
    assert_eq!(g.obj(t).zone, Zone::Hand, "bought back");
    cast_with(&mut g, t, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before[1] - 2);
    assert_eq!(g.obj(t).zone, Zone::Graveyard, "no buyback");
}

#[test]
fn ramunap_ruins_sacrifices_a_desert_to_hit_each_opponent() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Ramunap Ruins");
    let m = g.def_of(r).mana.unwrap();
    assert!(m.colorless && m.colors[3] && g.def_of(r).mana_ext.colored_life_cost);
    let before = life(&g);
    act(&mut g, Action::ActivateWith(r, 0, r));
    settle(&mut g);
    assert_eq!(g.obj(r).zone, Zone::Graveyard, "itself, a Desert");
    assert_eq!(life(&g)[0], before[0]);
    for q in 1..4 {
        assert_eq!(life(&g)[q], before[q] - 2, "seat {q}");
    }
}

#[test]
fn ifnir_deadlands_puts_two_minus_counters_on_an_opponents_creature() {
    let mut g = game2();
    let i = put(&mut g, 0, "Ifnir Deadlands");
    let m = g.def_of(i).mana.unwrap();
    assert!(m.colorless && m.colors[2] && g.def_of(i).mana_ext.colored_life_cost);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::ActivateWith(i, 0, i));
    let offered = object_targets(&g);
    assert!(offered.contains(&theirs) && !offered.contains(&mine));
    act(&mut g, Action::Target(Target::Object(theirs)));
    settle(&mut g);
    assert_eq!((g.power(theirs), g.toughness(theirs)), (2, 2));
}

#[test]
fn street_wraith_cycles_for_two_life() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Street Wraith");
    assert!(g.keywords(w).has(Keywords::SWAMPWALK));
    let (before, n) = (life(&g), g.players[0].hand.len());
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.obj(w).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), n, "discarded, then drew");
    assert_eq!(life(&g)[0], before[0] - 2);
}

#[test]
fn claim_returns_a_cheap_creature_and_fame_is_cast_from_the_graveyard() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Claim // Fame");
    assert!(
        !g.legal_actions().contains(&Action::CastOmen(c)),
        "Fame: only from the graveyard"
    );
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&bears) && !offered.contains(&angel),
        "mana value 2 or less"
    );
    act(&mut g, Action::Target(Target::Object(bears)));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    act(&mut g, Action::CastOmen(c));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 4);
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert_eq!(g.obj(c).zone, Zone::Exile, "aftermath: then exile it");
}

// ---- Batch 4: Explorers of the Deep (NL 1337), Cavalry Charge (NL 1338) ----

#[test]
fn branching_evolution_doubles_counters_on_your_creatures() {
    for evolution in [false, true] {
        let mut g = game2();
        if evolution {
            put(&mut g, 0, "Branching Evolution");
        }
        let bears = put(&mut g, 0, "Grizzly Bears");
        cast_at(
            &mut g,
            0,
            "Revitalizing Repast // Old-Growth Grove",
            Target::Object(bears),
        );
        let want = if evolution { 4 } else { 3 };
        assert_eq!(g.power(bears), want, "evolution {evolution}");
    }
}

#[test]
fn merfolk_lords_pump_other_merfolk_and_grant_what_they_say() {
    let mut g = game2();
    let mist = put(&mut g, 0, "Merfolk Mistbinder");
    let sov = put(&mut g, 0, "Merfolk Sovereign");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(mist), 3, "Sovereign's +1/+1");
    assert_eq!(g.power(sov), 3, "Mistbinder's +1/+1");
    assert_eq!(g.power(bears), 2, "not a Merfolk");
    let pearl = put(&mut g, 0, "Master of the Pearl Trident");
    assert_eq!(g.power(mist), 4);
    assert!(g.keywords(mist).has(Keywords::ISLANDWALK));
    assert!(!g.keywords(pearl).has(Keywords::ISLANDWALK), "other Merfolk");
    // Merfolk Sovereign: a Merfolk creature can't be blocked.
    act(&mut g, Action::Activate(sov, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&mist) && !offered.contains(&bears));
    act(&mut g, Action::Target(Target::Object(mist)));
    settle(&mut g);
    assert!(g.keywords(mist).has(Keywords::UNBLOCKABLE));
}

#[test]
fn merrow_reejerey_taps_or_untaps_when_you_cast_a_merfolk_spell() {
    let mut g = game2();
    put(&mut g, 0, "Merrow Reejerey");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Merfolk Mistbinder");
    cast_with(&mut g, m, answer(Some(Target::Object(theirs)), true));
    assert!(g.obj(theirs).tapped);
    let b = hand(&mut g, 0, "Grizzly Bears"); // not a Merfolk
    let n = g.items.len();
    act(&mut g, Action::Cast(b));
    assert_eq!(g.items.len(), n + 1, "no trigger for a non-Merfolk");
    settle(&mut g);
}

#[test]
fn knight_exemplar_pumps_other_knights_and_makes_them_indestructible() {
    let mut g = game2();
    let ex = put(&mut g, 0, "Knight Exemplar");
    let corpse = put(&mut g, 0, "Corpse Knight");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(corpse), g.toughness(corpse)), (3, 3));
    assert!(g.keywords(corpse).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(ex).has(Keywords::INDESTRUCTIBLE), "other Knights");
    assert_eq!(g.power(bears), 2);
}

#[test]
fn corpse_knight_drains_on_another_creature_and_worthy_knight_makes_humans_for_knights() {
    let mut g = multi(4);
    put(&mut g, 0, "Corpse Knight");
    put(&mut g, 0, "Worthy Knight");
    let before = life(&g);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    for q in 1..4 {
        assert_eq!(life(&g)[q], before[q] - 1, "seat {q}");
    }
    assert!(tokens(&g, 0, "Human").is_empty(), "not a Knight spell");
    let k = hand(&mut g, 0, "Corpse Knight");
    cast_with(&mut g, k, first);
    let humans = tokens(&g, 0, "Human");
    assert_eq!(humans.len(), 1);
    assert_eq!((g.power(humans[0]), g.toughness(humans[0])), (1, 1));
    // The Knight and the Human each entered: two more each.
    for q in 1..4 {
        assert_eq!(life(&g)[q], before[q] - 3, "seat {q}");
    }
}

#[test]
fn maul_of_the_skyclaves_attaches_on_entering() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, 0, "Maul of the Skyclaves", Target::Object(bears));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    assert!(g
        .keywords(bears)
        .has(Keywords::FLYING.with(Keywords::FIRST_STRIKE)));
}

#[test]
fn thriving_moor_enters_tapped_and_makes_black() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Thriving Moor");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(g.def_of(l).thriving_color, Some(bolt_core::Color::Black));
}

#[test]
fn tishana_draws_per_creature_and_is_as_big_as_your_hand() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Tishana, Voice of Thunder");
    let cards = lib(&g, 0);
    cast_with(&mut g, t, first);
    assert_eq!(lib(&g, 0), cards - 3, "two Bears and Tishana");
    let n = g.players[0].hand.len() as i32;
    assert_eq!((g.power(t), g.toughness(t)), (n, n));
    assert!(g.def_of(t).no_max_hand_size);
}

#[test]
fn seafloor_oracle_draws_when_a_merfolk_connects() {
    for (name, draws) in [("Merfolk Mistbinder", 1), ("Grizzly Bears", 0)] {
        let mut g = game2();
        put(&mut g, 0, "Seafloor Oracle");
        let c = put(&mut g, 0, name);
        let cards = lib(&g, 0);
        attack(&mut g, c, 1);
        assert_eq!(lib(&g, 0), cards - draws, "{name}");
    }
}

#[test]
fn surgespanner_may_pay_to_bounce_when_it_becomes_tapped() {
    for yes in [true, false] {
        let mut g = game2();
        let s = put(&mut g, 0, "Surgespanner");
        let theirs = put(&mut g, 1, "Serra Angel");
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            step(&mut g);
        }
        act(&mut g, Action::Attack(s));
        act(&mut g, Action::FinishAttacks);
        let mut f = answer(Some(Target::Object(theirs)), yes);
        while g.step != Step::Main2 {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => f(&g),
            };
            act(&mut g, a);
        }
        let zone = if yes { Zone::Hand } else { Zone::Battlefield };
        assert_eq!(g.obj(theirs).zone, zone, "paid {yes}");
    }
}

#[test]
fn hero_of_bladehold_makes_two_attacking_soldiers() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hero of Bladehold");
    let before = life(&g);
    attack(&mut g, h, 1);
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!(soldiers.len(), 2);
    for s in &soldiers {
        assert!(g.obj(*s).tapped);
    }
    let lost = before[1] - life(&g)[1];
    assert!(
        lost == 5 || lost == 7,
        "3 from the Hero, 1 or 2 from each Soldier (battle cry's order): {lost}"
    );
}

#[test]
fn cold_eyed_selkie_may_draw_as_many_as_its_combat_damage() {
    for yes in [true, false] {
        let mut g = game2();
        let s = put(&mut g, 0, "Cold-Eyed Selkie");
        assert!(g.keywords(s).has(Keywords::ISLANDWALK));
        cast_at(&mut g, 0, "Reckless Charge", Target::Object(s)); // 4 power
        let cards = lib(&g, 0);
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            step(&mut g);
        }
        act(&mut g, Action::Attack(s));
        act(&mut g, Action::FinishAttacks);
        to_end_of_turn_from_combat(&mut g, yes);
        let drew = if yes { 4 } else { 0 };
        assert_eq!(lib(&g, 0), cards - drew, "yes {yes}");
    }
}

/// From declared attacks to the second main phase, answering `Yes`/`No` with `yes`.
fn to_end_of_turn_from_combat(g: &mut Game, yes: bool) {
    let mut f = answer(None, yes);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn foulmire_knight_adventure_draws_and_costs_one_life() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Foulmire Knight // Profane Insight");
    let (before, cards) = (life(&g), lib(&g, 0));
    act(&mut g, Action::CastOmen(k));
    settle(&mut g);
    assert_eq!(life(&g)[0], before[0] - 1);
    assert_eq!(lib(&g, 0), cards - 1);
    assert_eq!(g.obj(k).zone, Zone::Exile, "on an adventure");
}

#[test]
fn order_of_midnight_cant_block_and_its_adventure_returns_a_creature_card() {
    let mut g = game2();
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    let o = hand(&mut g, 0, "Order of Midnight // Alter Fate");
    act(&mut g, Action::CastOmen(o));
    run(&mut g, pick(vec![Target::Object(dead)]));
    assert_eq!(g.obj(dead).zone, Zone::Hand);
    assert_eq!(g.obj(o).zone, Zone::Exile);
    assert!(g.def_of(o).cant_block);
}

#[test]
fn ravenform_exiles_and_gives_its_controller_a_bird() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Serra Angel");
    let r = cast_at(&mut g, 0, "Ravenform", Target::Object(theirs));
    assert!(g.def_of(r).mana_ext.foretell.is_some());
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    let birds = tokens(&g, 1, "Bird");
    assert_eq!(birds.len(), 1);
    assert!(g.keywords(birds[0]).has(Keywords::FLYING));
    assert!(tokens(&g, 0, "Bird").is_empty());
}

#[test]
fn deeproot_elite_counters_a_merfolk_when_another_merfolk_enters() {
    let mut g = game2();
    let e = put(&mut g, 0, "Deeproot Elite");
    let m = hand(&mut g, 0, "Merfolk Mistbinder");
    cast_with(&mut g, m, answer(Some(Target::Object(e)), true));
    assert_eq!(g.obj(e).counters, 1);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, answer(Some(Target::Object(e)), true));
    assert_eq!(g.obj(e).counters, 1, "not a Merfolk");
}

#[test]
fn merfolk_skydiver_counters_on_entering_and_proliferates() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let s = cast_at(&mut g, 0, "Merfolk Skydiver", Target::Object(bears));
    assert_eq!(g.obj(bears).counters, 1);
    for name in ["Forest", "Island", "Forest", "Island", "Forest"] {
        put(&mut g, 0, name);
    }
    act(&mut g, Action::Activate(s, 0));
    while !matches!(g.pending, Pending::Decide(0)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Pick(bears));
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!(g.obj(bears).counters, 2);
}

#[test]
fn benthic_biomancer_adapts_and_loots() {
    let mut g = game2();
    let b = put(&mut g, 0, "Benthic Biomancer");
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    let (cards, hand_n) = (lib(&g, 0), g.players[0].hand.len());
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, first);
    assert_eq!(g.obj(b).counters, 1);
    assert_eq!(lib(&g, 0), cards - 1, "drew");
    assert_eq!(g.players[0].hand.len(), hand_n, "and discarded");
}

#[test]
fn valiant_knight_pumps_and_gives_knights_double_strike() {
    let mut g = game2();
    let v = put(&mut g, 0, "Valiant Knight");
    let k = put(&mut g, 0, "Corpse Knight");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(k), 3);
    assert_eq!(g.power(v), 3, "other Knights");
    for _ in 0..5 {
        put(&mut g, 0, "Plains");
    }
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert!(g.keywords(v).has(Keywords::DOUBLE_STRIKE));
    assert!(g.keywords(k).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn exsanguinator_cavalry_grows_the_knight_that_connected_and_makes_blood() {
    let mut g = game2();
    put(&mut g, 0, "Exsanguinator Cavalry");
    let k = put(&mut g, 0, "Corpse Knight");
    attack(&mut g, k, 1);
    assert_eq!(g.obj(k).counters, 1);
    assert_eq!(tokens(&g, 0, "Blood").len(), 1);
}

#[test]
fn wintermoor_commander_counts_knights_and_shields_another_on_attack() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wintermoor Commander");
    assert_eq!((g.power(w), g.toughness(w)), (2, 1));
    let k = put(&mut g, 0, "Corpse Knight");
    assert_eq!(g.toughness(w), 2);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(w));
    act(&mut g, Action::FinishAttacks);
    let offered = object_targets(&g);
    assert!(offered.contains(&k) && !offered.contains(&w), "another Knight");
    act(&mut g, Action::Target(Target::Object(k)));
    settle(&mut g);
    assert!(g.keywords(k).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn tributary_instructor_draws_when_a_countered_creature_dies() {
    for counter in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Tributary Instructor");
        let bears = put(&mut g, 0, "Grizzly Bears");
        if counter {
            cast_at(&mut g, 0, "Merfolk Skydiver", Target::Object(bears));
            assert_eq!(g.obj(bears).counters, 1);
        }
        let cards = lib(&g, 0);
        last_kiss(&mut g, bears, true);
        settle(&mut g);
        let want = if counter { 1 } else { 0 };
        // Last Kiss at a 3/3 bear: kill it with a second one.
        if g.obj(bears).zone == Zone::Battlefield {
            last_kiss(&mut g, bears, true);
            settle(&mut g);
        }
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert_eq!(lib(&g, 0), cards - want, "counter {counter}");
    }
}

// ---- Batch 5: Bedecked Brokers (NL 1339), Doom Prevails (NL 1334) ----

/// Answers `target` when offered, else picks `pick` for a proliferate, else `Yes`.
fn target_then_proliferate(target: ObjId, pick: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        [
            Action::Target(Target::Object(target)),
            Action::Pick(pick),
            Action::Yes,
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0])
    }
}

#[test]
fn bant_charm_tucks_a_creature_and_offers_only_legal_modes() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Bant Charm");
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::CastModal(c, 1)));
    assert!(!legal.contains(&Action::CastModal(c, 0)), "no artifact");
    assert!(!legal.contains(&Action::CastModal(c, 2)), "no instant spell");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Library);
    assert_eq!(g.players[1].library[0], angel, "the bottom");
}

#[test]
fn brokers_charm_bites_with_the_extra_power_or_draws_two() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let ogre = put(&mut g, 1, "Prowler, Clawed Thief"); // 2/3
    let c = hand(&mut g, 0, "Brokers Charm");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(mine), Target::Object(ogre)]));
    assert_eq!(g.obj(ogre).zone, Zone::Graveyard, "3 damage from a 3/2");
    assert_eq!(g.power(mine), 3, "until end of turn");
    let cards = lib(&g, 0);
    let c = hand(&mut g, 0, "Brokers Charm");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert_eq!(lib(&g, 0), cards - 2);
}

#[test]
fn jenara_grows_itself() {
    let mut g = game2();
    let j = put(&mut g, 0, "Jenara, Asura of War");
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Plains");
    act(&mut g, Action::Activate(j, 0));
    settle(&mut g);
    assert_eq!(g.obj(j).counters, 1);
}

#[test]
fn urban_evolution_draws_three_and_allows_a_second_land() {
    let mut g = game2();
    let cards = lib(&g, 0);
    let u = hand(&mut g, 0, "Urban Evolution");
    cast_with(&mut g, u, first);
    assert_eq!(lib(&g, 0), cards - 3);
    let (a, b) = (hand(&mut g, 0, "Forest"), hand(&mut g, 0, "Forest"));
    act(&mut g, Action::PlayLand(a));
    settle(&mut g);
    assert!(g.legal_actions().contains(&Action::PlayLand(b)));
}

#[test]
fn vivid_meadow_enters_tapped_and_makes_white() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Vivid Meadow");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(
        g.def_of(l).gr_pd.charge_free_color,
        Some(bolt_core::Color::White as u8)
    );
}

#[test]
fn roalesk_counters_another_creature_and_proliferates_twice_on_dying() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let r = cast_at(&mut g, 0, "Roalesk, Apex Hybrid", Target::Object(bears));
    assert_eq!(g.obj(bears).counters, 2);
    assert_eq!(g.obj(r).counters, 0, "another creature");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, target_then_proliferate(r, bears));
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).counters, 4);
}

#[test]
fn avenging_huntbonder_gives_another_attacker_a_double_strike_counter() {
    let mut g = game2();
    let h = put(&mut g, 0, "Avenging Huntbonder");
    let bears = put(&mut g, 0, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(h));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    let offered = object_targets(&g);
    assert!(
        offered.contains(&bears) && !offered.contains(&h),
        "another attacker"
    );
    let before = life(&g)[1];
    to_end_of_turn_from_combat(&mut g, true);
    assert!(g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
    assert_eq!(life(&g)[1], before - 6 - 4, "both deal damage twice");
}

#[test]
fn park_heights_maverick_proliferates_when_it_dies() {
    let mut g = game2();
    let p = put(&mut g, 0, "Park Heights Maverick");
    assert_eq!(g.def_of(p).not_blocked_by_power_at_most, Some(2));
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, 0, "Merfolk Skydiver", Target::Object(bears));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, target_then_proliferate(p, bears));
    assert_eq!(g.obj(bears).counters, 2);
}

#[test]
fn the_squadron_sinister_pumps_other_villains_and_both_have_mayhem() {
    let mut g = game2();
    let sq = put(&mut g, 0, "The Squadron Sinister");
    let tomb = put(&mut g, 0, "Tombstone, Career Criminal");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(tomb), g.toughness(tomb)), (4, 4));
    assert!(g.keywords(tomb).has(Keywords::FLYING.with(Keywords::HASTE)));
    assert_eq!(g.power(sq), 5, "other Villains");
    assert_eq!(g.power(bears), 2);
    assert!(g.def_of(sq).lp_pb.mayhem.is_some());
    let a = put(&mut g, 0, "Abomination, World Ravager");
    assert!(g.def_of(a).lp_pb.mayhem.is_some());
}

#[test]
fn kang_drains_on_your_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Kang, Temporal Tyrant");
    let before = life(&g);
    let u = hand(&mut g, 0, "Urban Evolution");
    cast_with(&mut g, u, first);
    assert_eq!(life(&g)[1], before[1] - 1);
    assert_eq!(life(&g)[0], before[0] + 1);
}

#[test]
fn prowler_connives_when_another_villain_enters() {
    for (name, connives) in [("Tombstone, Career Criminal", true), ("Grizzly Bears", false)] {
        let mut g = game2();
        put(&mut g, 0, "Prowler, Clawed Thief");
        let c = hand(&mut g, 0, name);
        let (cards, yard) = (lib(&g, 0), g.players[0].graveyard.len());
        cast_with(&mut g, c, first);
        let n = usize::from(connives);
        assert_eq!(lib(&g, 0), cards - n, "{name}");
        assert_eq!(g.players[0].graveyard.len(), yard + n, "{name}");
    }
}

#[test]
fn tombstone_returns_a_villain_card() {
    let mut g = game2();
    let prowler = graveyard(&mut g, 0, "Prowler, Clawed Thief");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Tombstone, Career Criminal");
    act(&mut g, Action::Cast(t));
    while object_targets(&g).is_empty() {
        act(&mut g, Action::PassPriority);
    }
    let offered = object_targets(&g);
    assert!(offered.contains(&prowler) && !offered.contains(&bears));
    run(&mut g, pick(vec![Target::Object(prowler)]));
    assert_eq!(g.obj(prowler).zone, Zone::Hand);
    assert_eq!(g.def_of(t).lp_f.spell_discount_subtypes, &["Villain"]);
}

// ---- Batch 6: Hashaton (NL 496) ----

#[test]
fn discard_outlets_grant_or_pump_until_end_of_turn() {
    let mut g = game2();
    let dragoon = put(&mut g, 0, "Olivia's Dragoon");
    let hound = put(&mut g, 0, "Patrol Hound");
    let tribe = put(&mut g, 0, "Tireless Tribe");
    let cabal = put(&mut g, 0, "Cabal Initiate");
    let blade = put(&mut g, 0, "Seasoned Hallowblade");
    for (src, kw) in [
        (dragoon, Keywords::FLYING),
        (hound, Keywords::FIRST_STRIKE),
        (cabal, Keywords::LIFELINK),
        (blade, Keywords::INDESTRUCTIBLE),
    ] {
        let c = hand(&mut g, 0, "Grizzly Bears");
        assert!(
            !g.legal_actions().contains(&Action::Activate(src, 0)),
            "needs a card"
        );
        act(&mut g, Action::ActivateWith(src, 0, c));
        settle(&mut g);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        assert!(g.keywords(src).has(kw));
    }
    assert!(g.obj(blade).tapped, "Hallowblade taps itself");
    let c = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(tribe, 0, c));
    settle(&mut g);
    assert_eq!(g.toughness(tribe), 5);
    advance(&mut g, |g| g.active == 1);
    assert!(!g.keywords(dragoon).has(Keywords::FLYING), "until end of turn");
    assert_eq!(g.toughness(tribe), 1);
}

#[test]
fn cabal_initiate_has_threshold() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cabal Initiate");
    for _ in 0..7 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    assert_eq!((g.power(c), g.toughness(c)), (3, 3));
}

#[test]
fn mental_discipline_and_compulsion_draw() {
    let mut g = game2();
    let md = put(&mut g, 0, "Mental Discipline");
    let comp = put(&mut g, 0, "Compulsion");
    for _ in 0..6 {
        put(&mut g, 0, "Island");
    }
    let cards = lib(&g, 0);
    let c = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(md, 0, c));
    settle(&mut g);
    let c = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(comp, 0, c));
    settle(&mut g);
    act(&mut g, Action::Activate(comp, 1));
    settle(&mut g);
    assert_eq!(lib(&g, 0), cards - 3);
    assert_eq!(g.obj(comp).zone, Zone::Graveyard);
}

#[test]
fn faithful_mending_gains_draws_and_discards_with_flashback() {
    let mut g = game2();
    let (before, cards) = (life(&g)[0], lib(&g, 0));
    let m = hand(&mut g, 0, "Faithful Mending");
    let hand_n = g.players[0].hand.len();
    cast_with(&mut g, m, first);
    assert_eq!(life(&g)[0], before + 2);
    assert_eq!(lib(&g, 0), cards - 2);
    assert_eq!(g.players[0].hand.len(), hand_n - 1 + 2 - 2);
    assert!(g.def_of(m).flashback.is_some());
}

#[test]
fn the_underworld_cookbook_makes_food_and_returns_a_creature_card() {
    let mut g = game2();
    let book = put(&mut g, 0, "The Underworld Cookbook");
    let c = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(book, 0, c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    g.objects[book.0 as usize].tapped = false;
    for _ in 0..4 {
        put(&mut g, 0, "Swamp");
    }
    act(&mut g, Action::Activate(book, 1));
    run(&mut g, pick(vec![Target::Object(c)]));
    assert_eq!(g.obj(c).zone, Zone::Hand);
    assert_eq!(g.obj(book).zone, Zone::Graveyard);
}

#[test]
fn the_walls_of_ba_sing_se_make_other_permanents_indestructible() {
    let mut g = game2();
    let w = put(&mut g, 0, "The Walls of Ba Sing Se");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    assert!(g.keywords(ring).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(w).has(Keywords::INDESTRUCTIBLE), "other permanents");
}
