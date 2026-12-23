//! Cards push 3, lane L7. Scripts in src/scripts/w3_l7.rs. Helpers copied from tests/w2_l8.rs.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Attacks with `attackers` and runs combat to the second main phase, answering every `may` yes.
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() || !g.triggered.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

fn tap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = true;
}

#[test]
fn every_lane_w3_l7_card_is_supported() {
    // Parked (each needs a bolt-core piece): Octavia, Living Thesis (no "8 less with eight
    // instants/sorceries in graveyard" reduction), Winding Way (no reveal-four creature-or-land
    // choice; only Mulch's lands), Cleaver Skaab (no copies of the sacrificed creature), Endless
    // Evil (no 1/1 copy of the enchanted creature), Myr Galvanizer (no untap each other Myr),
    // Inquisitor's Flail (no double combat damage by/to the equipped creature), Prosperous Thief
    // (no "one or more Ninja or Rogue" two-subtype batch trigger), Suppression Field (no tax on
    // every player's activated abilities), Aven Interrupter (no exile-a-spell-plotted), Elven
    // Passage (no behold-to-untap the fetched land), Edgar, Charmed Groom (no return transformed
    // on death; bloodline-counter back), Waterlogged Teachings (no instant-or-flash search),
    // Mercadia's Downfall (no pump per defending player's nonbasic lands), Flamerush Rider (no
    // tapped-and-attacking copy of another attacker), Hostile Desert (no exile-a-land-card cost),
    // Stitcher Geralf (no each-player mill then exile two for an X/X), Brazen Borrower (no "can
    // block only creatures with flying"), Sword of Hours (no d12 counter doubling), Sphinx of the
    // Second Sun (no extra beginning phase), Rampant Rejuvenator (no "up to X basics, X its
    // power"), Korok (no per-opponent-attacked pump), Cait Sith (no exile-top reflexive pump by
    // mana value), Summon: Yojimbo (no until-your-next-turn attack tax; no treasures per opponent
    // with a power-4 creature), Brass Infiniscope (no next-X-spell rider on mana), Umaro (no
    // random mode), Osgood (no cast-trigger nonlegendary self copy), Nakia (no commander-enters-
    // only trigger), Pack Leader (no prevent combat damage to Dogs), The War Doctor (no
    // phase-out/exile time counters), Klaw (no face-down exile you may play), Dennick (no
    // graveyard-target ban), Ellivere (no Virtuous Role token), Soothsaying (no look-at-X reorder),
    // Mutalith Vortex Beast (no coin flip per opponent), Crater Hellion (no damage to each other
    // creature), Solemn Doomguide (no granted unearth), Leori (no planeswalker-ability copies),
    // Plargg and Nassari (no opponent-chosen exile cascade), Exploding Barrel (no pressure-counter
    // cost reduction), Too Greedily, Too Deep (no power damage to each other creature only),
    // Goddric (no celebration type/base P/T change), Tajic (no battalion trigger), Bighorner
    // Rancher (no {G} by greatest power; no life by greatest other toughness), Aspiring Champion
    // (no sacrifice-then-reveal-until-creature onto the battlefield), Crypt Sliver (no granted
    // regenerate ability), Lord Jyscal Guado (no "put a counter on a creature this turn"
    // condition), Mister Fantastic (no copy target triggered ability), Waste Management (no
    // single-graveyard two targets with a kicked alternative and Rogue per creature exiled), Kaust
    // (no turned-face-up-this-turn trigger; no turn-face-up-target ability).
    // Token parks (f3 grows): Company Commander ("1/1 white Soldier creature tokens": t.soldier is
    // colourless), Vault 101: Birthday Party ("a 1/1 white Human Soldier creature token" plus a
    // Food; also no Aura/Equipment from hand or graveyard), Break Down ("a Junk token": colourless
    // artifact, "{T}, Sacrifice this token: Exile the top card of your library. You may play that
    // card this turn. Activate only as a sorcery.").
    for name in bolt_cards::scripts::W3_L7_SCRIPTED {
        supported(name);
    }
}

#[test]
fn legion_leadership_doubles_power_and_gives_first_strike_with_a_tapped_land_back() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Legion Leadership // Legion Stronghold");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 4);
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE));
    let d = &g.defs[cid("Legion Leadership // Legion Stronghold")];
    assert!(d.modal_back && d.back.as_ref().unwrap().enters_tapped);
}

#[test]
fn srams_expertise_makes_three_servos_and_offers_a_free_spell() {
    let mut g = game2();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sram's Expertise");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(tokens(&g, 0, "Servo").len(), 3);
    assert_eq!(g.pending, Pending::FreeCast(0));
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn chakram_retriever_untaps_a_creature_when_you_cast_on_your_turn() {
    let mut g = game2();
    put(&mut g, 0, "Chakram Retriever");
    let b = put(&mut g, 0, "Grizzly Bears");
    tap(&mut g, b);
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert!(!g.obj(b).tapped);
}

#[test]
fn goblin_dark_dwellers_casts_a_cheap_instant_free_and_exiles_it() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let gdd = hand(&mut g, 0, "Goblin Dark-Dwellers");
    cast_with(&mut g, gdd, pick(vec![Target::Object(bolt)]));
    assert_eq!(g.pending, Pending::FreeCast(0));
    let before = life(&g);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before[1] - 3);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
}

#[test]
fn kami_of_ancient_law_sacrifices_to_destroy_an_enchantment() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kami of Ancient Law");
    let e = put(&mut g, 1, "Rhystic Study");
    act(&mut g, Action::Activate(k, 0));
    run(&mut g, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
    assert_eq!(g.obj(k).zone, Zone::Graveyard);
}

#[test]
fn mask_of_avacyn_gives_plus_one_plus_two_and_hexproof() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mask of Avacyn");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 4));
    assert!(g.keywords(b).has(Keywords::HEXPROOF));
}

#[test]
fn ephemeral_shields_has_convoke_and_gives_indestructible() {
    let mut g = game2();
    assert!(g.defs[cid("Ephemeral Shields")].mana_ext.convoke);
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ephemeral Shields");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn spoils_of_victory_puts_a_basic_typed_land_onto_the_battlefield_untapped() {
    let mut g = game2();
    let before = named(&g, 0, "Plains");
    let c = hand(&mut g, 0, "Spoils of Victory");
    cast_with(&mut g, c, yes_or_first);
    let new: Vec<ObjId> = named(&g, 0, "Plains")
        .into_iter()
        .filter(|x| !before.contains(x))
        .collect();
    assert_eq!(new.len(), 1);
    assert!(!g.obj(new[0]).tapped);
}

#[test]
fn cleaving_sliver_pumps_itself_and_other_slivers() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cleaving Sliver");
    let m = put(&mut g, 0, "Megantic Sliver");
    let theirs = put(&mut g, 1, "Megantic Sliver");
    assert_eq!((g.power(c), g.toughness(c)), (7, 5), "2/2, +2/+0 and +3/+3");
    assert_eq!((g.power(m), g.toughness(m)), (8, 6), "3/3, +3/+3 and +2/+0");
    assert_eq!(
        (g.power(theirs), g.toughness(theirs)),
        (6, 6),
        "only its own lord"
    );
}

#[test]
fn megantic_sliver_pumps_only_slivers() {
    let mut g = game2();
    let m = put(&mut g, 0, "Megantic Sliver");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(m), g.toughness(m)), (6, 6));
    assert_eq!(g.power(b), 2);
}

#[test]
fn celestial_ancient_puts_counters_on_your_creatures_for_an_enchantment_spell() {
    let mut g = game2();
    let a = put(&mut g, 0, "Celestial Ancient");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let e = hand(&mut g, 0, "Rhystic Study");
    cast_with(&mut g, e, first);
    assert_eq!(g.power(a), 4);
    assert_eq!(g.power(b), 3);
    assert_eq!(g.power(theirs), 2);
}

#[test]
fn exalted_angel_gains_the_damage_it_deals() {
    let mut g = game2();
    assert!(g.defs[cid("Exalted Angel")].morph.is_some());
    let a = put(&mut g, 0, "Exalted Angel");
    attack_with(&mut g, &[a]);
    assert_eq!(life(&g), vec![44, 36]);
}

#[test]
fn susan_foreman_taps_for_green() {
    let mut g = game2();
    let s = put(&mut g, 0, "Susan Foreman");
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(s, 4));
    assert!(g.players[0].pool[0].colors[4]);
}

#[test]
fn charnelhoard_wurm_returns_a_card_when_it_damages_an_opponent() {
    let mut g = game2();
    let w = put(&mut g, 0, "Charnelhoard Wurm");
    let x = graveyard(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[w]);
    assert_eq!(life(&g)[1], 34);
    assert_eq!(g.obj(x).zone, Zone::Hand);
}

#[test]
fn wayfaring_temple_counts_creatures_and_populates() {
    let mut g = game2();
    let t = put(&mut g, 0, "Wayfaring Temple");
    let c = hand(&mut g, 0, "Sram's Expertise");
    cast_with(&mut g, c, first);
    act(&mut g, Action::PassPriority); // no free spell
    assert_eq!(g.power(t), 4);
    attack_with(&mut g, &[t]);
    assert_eq!(tokens(&g, 0, "Servo").len(), 4);
    assert_eq!(life(&g)[1], 36);
}

#[test]
fn winter_soldier_returns_a_creature_card_up_to_its_power_on_attack() {
    let mut g = game2();
    let w = put(&mut g, 0, "Winter Soldier, Reborn Avenger");
    let big = graveyard(&mut g, 0, "Exalted Angel");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(w));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let offered = object_targets(&g);
    assert!(offered.contains(&b));
    assert!(!offered.contains(&big), "mana value 6 is more than its power 3");
    act(&mut g, Action::Target(Target::Object(b)));
    run(&mut g, first);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert_eq!(g.power(b), 2, "not a Hero: no counter");
}

#[test]
fn aberrant_return_reanimates_from_any_graveyard_with_a_minus_counter() {
    let mut g = game2();
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Exalted Angel");
    let c = hand(&mut g, 0, "Aberrant Return");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(mine)));
    assert!(!object_targets(&g).contains(&mine), "one card per slot");
    act(&mut g, Action::Target(Target::Object(theirs)));
    run(&mut g, no_or_first);
    for x in [mine, theirs] {
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
        assert_eq!(g.obj(x).controller, 0);
    }
    assert_eq!((g.power(theirs), g.toughness(theirs)), (3, 4));
    assert_eq!(g.power(mine), 1);
}
