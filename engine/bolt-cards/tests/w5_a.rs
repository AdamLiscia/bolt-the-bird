//! Cards push 5, lane A. Scripts in src/scripts/w5_a.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// Steps until attackers are declared, then declares `attackers` at seat 1; the attack triggers wait.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        let action = if g.multi_combat {
            Action::AttackPlayer(a, 1)
        } else {
            Action::Attack(a)
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

/// Attacks seat 1 with `attackers`, unblocked, through combat, with the first legal answers.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat, with the first legal answers.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Puts a card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Player 0 casts Lightning Bolt at seat `q` and holds priority with it on the stack.
fn bolt_at(g: &mut Game, q: usize) -> ObjId {
    let b = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(b));
    act(g, Action::Target(Target::Player(q)));
    b
}

#[test]
fn every_lane_w5_a_card_is_supported() {
    // Parked:
    // Sanctum Lurker: [needs:other] planeswalkers aren't put into the graveyard for 0 loyalty — no such rule; also empower Jace.
    // The Neutrinos: [needs:other] exile a creature you own and return it tapped and attacking.
    // Theorist's Sanctum: [needs:choice] behold a Jace — the engine beholds by itself; also empower Jace.
    // Bag End Banquet: [needs:count] {C} for each Food you control — mana_per_subtype_with_artifacts counts lands only.
    // Demonic Bargain: [needs:other] exile the top thirteen cards of your library, then tutor.
    // Dionus, Elvish Archdruid: [needs:other] grant Elves a once-each-turn "becomes tapped during your turn: untap it and put a counter" trigger.
    // Underrealm Lich: [needs:other] draw replacement — look at three, one to hand, the rest to the graveyard.
    // Meriadoc Brandybuck: [needs:multiplayer] "one or more Halflings you control attack a player" — YouAttackWithSubtype doesn't tell a player from a planeswalker.
    // Tombstone Stairwell: [needs:count][needs:token=2/2 B Zombie named Tombspawn with haste] tokens per creature card in each graveyard, cumulative upkeep, destroy the linked tokens.
    // Sound the Trumpets: [needs:branch] recruit if the countered spell's mana value was 2 or less.
    // The Wandering Emperor: [needs:other][needs:token=2/2 W Samurai with vigilance] loyalty abilities at instant speed the turn it entered.
    // Stardew Valley: [needs:multiplayer][needs:choice] "another player of your choice may gain control of that permanent".
    // Lunarch Veteran // Luminous Phantom: [needs:other] the back's "another creature you control leaves" — CreatureYouControlLeavesBattlefield fires for itself too.
    // Noble Heritage: [needs:multiplayer][needs:counters] each player may put two counters; protection from each opponent who does.
    // Gilt-Leaf Archdruid: [needs:cost] tap seven untapped Druids you control; gain control of all lands target player controls.
    // Courier of Comestibles: [needs:branch] search for a Food card, else create a Food token.
    // Deadpool, Trading Card: [needs:other] exchange text boxes with another creature.
    // Hoarding Dragon: [needs:other] search for a card and exile it linked to this permanent — and return it on dying.
    // Guiding Hydra: [needs:counters][needs:branch] may remove its own +1/+1 counter; if you do, a counter on each other creature you control.
    // Amalia Benavides Aguirre: [needs:other] explores, then destroy all other creatures if its power is exactly 20.
    // Invoke Calamity: [needs:zone-cast] cast up to two instants/sorceries with total mana value 6 or less from graveyard and/or hand free, exiled after.
    // Essence Channeler: [needs:other][needs:counters] keywords as long as you've lost life this turn (no such static condition); put its counters on target creature on dying.
    // Tainted Treats: [needs:branch] a Food only if the destroyed permanent's mana value was 4 or less.
    // Marwyn, the Preserver: [needs:other] lands you control have hexproof — no land scope.
    // World War Hulk: [needs:cost] the next red or green creature spell this turn is free; also double power and toughness.
    // Fraying Omnipotence: [needs:count] each player loses half their life, discards half their hand, sacrifices half their creatures, rounded up.
    // Matzalantli, the Great Door // The Core: [needs:count] four or more permanent types among graveyard cards; back: X mana by permanent cards in your graveyard.
    // Come Back Wrong: [needs:branch] if a creature card is put into a graveyard this way, return it under your control; sacrifice it at your next end step.
    // Abhorrent Overlord: [needs:count][needs:token=1/1 B Harpy with flying] Harpies equal to your devotion to black.
    // Court of Embereth: [needs:count][needs:token=3/1 R Knight] X damage to each opponent by creatures you control, if you're the monarch.
    // Rabble Rousing: [needs:count][needs:zone-cast] hideaway 5; that many 1/1 G/W Citizens per attackers; play the exiled card with ten creatures.
    // Rakdos, the Muscle: [needs:count][needs:zone-cast] exile cards equal to the sacrificed creature's mana value, playable with any mana until your next end step.
    // Balthor the Defiled: [needs:other] each player returns cards under their own control — W4cMass Reanimate puts them under yours.
    // Revival // Revenge: [needs:other] Revenge's "double your life total" — no such effect.
    // Doppelgang: [needs:copy][needs:count] X token copies of each of X targets.
    // Jade Orb of Dragonkind: [needs:other] a mana rider on a Dragon spell (an extra counter and hexproof until your next turn).
    // Anthropological Mission: [needs:branch][needs:counters] discard unless three quest counters.
    // Overlord of the Balemurk: [needs:other] mill four, then may return a non-Avatar creature or planeswalker card from your graveyard (untargeted).
    // Acererak the Archlich: [needs:other][needs:multiplayer] venture into the dungeon; Zombie per opponent unless they sacrifice.
    // Shilgengar, Sire of Famine: [needs:cost][needs:counters] sacrifice six Blood tokens; finality counters and Vampire type; Blood by an Angel's toughness.
    // The Creation of Avacyn: [needs:other] a face-down exiled card linked across chapters.
    // Dig Up: [needs:cost] cleave that widens a search (only target widening exists).
    // Sulfuric Vortex: [needs:other] damage to the active player each upkeep — no Recipient for the active player.
    // Dreadhound: [needs:keyword-trigger] a creature card put into a graveyard from any library.
    // Heartless Hidetsugu: [needs:count] damage to each player equal to half their life, rounded down.
    // Hexhaven Invigorator: [needs:count] search up to that many lands by the damage dealt.
    // Knight of Grace: [needs:other][needs:count] hexproof from black; +1/+0 while any player controls a black permanent.
    // Kiora, Master of the Depths: [needs:other][needs:token=8/8 U Octopus] emblem with a fight trigger; −2 creature and/or land from the top four.
    // Reality Smasher: [needs:branch] counter the targeting spell unless its controller discards — the trigger can't name that spell.
    // Squall, SeeD Mercenary: [needs:keyword-trigger] a grant to the creature that attacks alone.
    // Swordsman's Steel: [needs:count] draw and +2/+2 for each Equipment you control.
    // Ark of Hunger: [needs:zone-cast] mill then may play that card this turn.
    // Yorvo, Lord of Garenbrig: [needs:branch] another counter if the entering creature's power is greater.
    // Gilgamesh, Master-at-Arms: [needs:count] look at six, any number of Equipment onto the battlefield, then attach one.
    // Ugin's Nexus: [needs:other] exile instead of the graveyard and take an extra turn.
    // Thousand Moons Smithy // Barracks of the Thousand: [needs:cost][needs:token=W Gnome Soldier artifact creature, P/T = artifacts and/or creatures you control] tap five artifacts/creatures to transform.
    // Ironheart, Clever Champion: [needs:cost] improvise, granted to noncreature spells.
    // Stoic Rebuttal: [needs:cost] metalcraft cost reduction on a spell.
    // Koll, the Forgemaster: [needs:branch] return a dead creature if it was enchanted or equipped; anthem for enchanted/equipped tokens.
    // Treasonous Ogre: [needs:keyword-trigger] dethrone on itself only — only Marchesa's grant to all your creatures exists.
    // Thunderkin Awakener: [needs:count] Elemental card with toughness less than its own, tapped and attacking.
    // Mana Echoes: [needs:count] {C} per creature sharing a creature type with the entering one.
    // Runadi, Behemoth Caller: [needs:counters][needs:count] cast creature enters with mana value minus 4 counters; haste with three counters.
    // Quest for Pure Flame: [needs:counters] quest counter on damage to an opponent; damage doubling.
    // The Emperor of Palamecia // The Lord Master of Hell: [needs:branch] four or more mana spent; back's Starfall count.
    // Lich-Knights' Conquest: [needs:count] sacrifice any number, return that many.
    // Valkyrie Aerial Unit: [needs:choice] surveil order choice.
    // Shadow Urchin: [needs:count][needs:zone-cast] exile a card for each counter on the dead creature.
    // Titanbones, Towering Heart: [needs:other] "when you discard this card" trigger.
    // Ashiok, Dream Render: [needs:other] opponents can't search their libraries.
    for name in bolt_cards::scripts::W5_A_SCRIPTED {
        supported(name);
    }
    // Already supported at 31243f33 (keywords only, a new pool row).
    supported("Young Wolf");
}

#[test]
fn contemplation_gains_a_life_per_spell() {
    let mut g = game2();
    put(&mut g, 0, "Contemplation");
    bolt_at(&mut g, 1);
    settle(&mut g);
    assert_eq!(life(&g), vec![41, 37]);
}

/// Passes priority until seat `q` has it, with whatever is on the stack still there.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

#[test]
fn didnt_say_please_mills_the_countered_spells_controller() {
    let mut g = game_n(4);
    // Seat 0's Bolt at seat 1 stays below; seat 2 answers with its own Bolt at seat 3.
    bolt_at(&mut g, 1);
    priority_to(&mut g, 2);
    let theirs = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(theirs));
    act(&mut g, Action::Target(Target::Player(3)));
    priority_to(&mut g, 0);
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    let dsp = hand(&mut g, 0, "Didn't Say Please");
    act(&mut g, Action::Cast(dsp));
    act(&mut g, Action::Target(Target::Object(theirs)));
    settle(&mut g);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 37, 40, 40], "only seat 0's Bolt resolved");
    let now: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(now, vec![libs[0], libs[1], libs[2] - 3, libs[3]]);
}

#[test]
fn icy_manipulator_taps_a_land() {
    let mut g = game2();
    let icy = put(&mut g, 0, "Icy Manipulator");
    let land = put(&mut g, 1, "Island");
    act(&mut g, Action::Activate(icy, 0));
    run(&mut g, pick(vec![Target::Object(land)]));
    assert!(g.obj(land).tapped);
    assert!(g.obj(icy).tapped);
}

#[test]
fn inundate_returns_only_nonblue_creatures() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let blue = put(&mut g, 1, "Tidespout Tyrant");
    let inundate = hand(&mut g, 0, "Inundate");
    cast_with(&mut g, inundate, first);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(g.obj(mine).zone, Zone::Hand);
    assert_eq!(g.obj(blue).zone, Zone::Battlefield);
}

#[test]
fn champion_of_the_parish_grows_on_another_human() {
    let mut g = game2();
    let c = put(&mut g, 0, "Champion of the Parish");
    let other = hand(&mut g, 0, "Champion of the Parish");
    cast_with(&mut g, other, first);
    assert_eq!(g.obj(c).counters, 1);
    assert_eq!(g.obj(other).counters, 0);
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.obj(c).counters, 1, "not a Human");
}

#[test]
fn tidespout_tyrant_bounces_a_permanent_per_spell() {
    let mut g = game2();
    put(&mut g, 0, "Tidespout Tyrant");
    let bears = put(&mut g, 1, "Grizzly Bears");
    bolt_at(&mut g, 1);
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(life(&g), vec![40, 37]);
}

#[test]
fn union_of_the_third_path_gains_life_per_card_in_hand() {
    let mut g = game2();
    hand(&mut g, 0, "Plains");
    hand(&mut g, 0, "Plains");
    let u = hand(&mut g, 0, "Union of the Third Path");
    let before = hand_len(&g, 0);
    cast_with(&mut g, u, first);
    assert_eq!(hand_len(&g, 0), before);
    assert_eq!(life(&g)[0], 40 + before as i32);
}

#[test]
fn dream_trawler_draws_on_attack_and_grows_per_draw() {
    let mut g = game2();
    let t = put(&mut g, 0, "Dream Trawler");
    let before = hand_len(&g, 0);
    declare(&mut g, &[t]);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before + 1);
    assert_eq!(g.power(t), 4);
    let card = hand(&mut g, 0, "Plains");
    act(&mut g, Action::ActivateWith(t, 0, card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert!(g.keywords(t).has(Keywords::HEXPROOF));
}

#[test]
fn moments_peace_fogs_and_flashes_back() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let mp = hand(&mut g, 0, "Moment's Peace");
    cast_with(&mut g, mp, first);
    assert_eq!(g.obj(mp).zone, Zone::Graveyard);
    attack(&mut g, &[bears]);
    assert_eq!(life(&g), vec![40, 40]);
    act(&mut g, Action::CastFlashback(mp));
    settle(&mut g);
    assert_eq!(g.obj(mp).zone, Zone::Exile);
}

#[test]
fn cadaver_imp_returns_a_creature_card() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let imp = hand(&mut g, 0, "Cadaver Imp");
    cast_with(&mut g, imp, yes_or_first);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
}

#[test]
fn promising_vein_fetches_a_basic_tapped() {
    let mut g = game2();
    let v = put(&mut g, 0, "Promising Vein");
    let lib = g.players[0].library.len();
    let lands = g.permanents(0).count();
    let before: Vec<ObjId> = g.permanents(0).collect();
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert_eq!(g.obj(v).zone, Zone::Graveyard);
    assert_eq!(g.players[0].library.len(), lib - 1);
    assert_eq!(g.permanents(0).count(), lands);
    let fetched: Vec<ObjId> = g.permanents(0).filter(|&x| !before.contains(&x)).collect();
    assert_eq!(fetched.len(), 1);
    assert!(g.types_of(fetched[0]).land);
    assert!(g.obj(fetched[0]).tapped, "enters tapped");
}

#[test]
fn reiterate_copies_a_spell_and_buys_itself_back() {
    let mut g = game2();
    let b = bolt_at(&mut g, 1);
    let r = hand(&mut g, 0, "Reiterate");
    act(&mut g, Action::CastKicked(r));
    run(&mut g, pick(vec![Target::Object(b), Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 34]);
    assert_eq!(g.obj(r).zone, Zone::Hand, "bought back");
}

#[test]
fn hunters_talent_bites_then_levels_up() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let ht = hand(&mut g, 0, "Hunter's Talent");
    cast_with(
        &mut g,
        ht,
        pick(vec![Target::Object(mine), Target::Object(theirs)]),
    );
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    act(&mut g, Action::Activate(ht, 0));
    settle(&mut g);
    declare(&mut g, &[mine]);
    run(&mut g, pick(vec![Target::Object(mine)]));
    assert_eq!(g.power(mine), 3);
    assert!(g.keywords(mine).has(Keywords::TRAMPLE));
}

#[test]
fn hunters_talent_level_three_draws_with_a_big_creature() {
    let mut g = game2();
    let ht = put(&mut g, 0, "Hunter's Talent");
    put(&mut g, 0, "Tidespout Tyrant");
    act(&mut g, Action::Activate(ht, 0));
    settle(&mut g);
    act(&mut g, Action::Activate(ht, 1));
    settle(&mut g);
    let before = hand_len(&g, 0);
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn == 4);
    assert_eq!(
        hand_len(&g, 0),
        before + 1,
        "Dream Trawler is 3/5: not big enough"
    );
}

#[test]
fn gravelighter_draws_after_a_death_else_everyone_sacrifices() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let gl = hand(&mut g, 0, "Gravelighter");
    cast_with(&mut g, gl, pick(vec![Target::Object(mine)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).creature).count(), 1);

    let gl2 = hand(&mut g, 0, "Gravelighter");
    let before = hand_len(&g, 0);
    cast_with(&mut g, gl2, first);
    assert_eq!(hand_len(&g, 0), before, "drew a card for the death");
    assert_eq!(g.obj(gl2).zone, Zone::Battlefield);
}

#[test]
fn dark_tutelage_reveals_and_costs_life() {
    let mut g = game2();
    put(&mut g, 0, "Dark Tutelage");
    turn_of(&mut g, 4, 1);
    let top = on_top(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(top).zone, Zone::Hand);
    assert_eq!(life(&g)[0], 38);
}

#[test]
fn permission_denied_counters_and_locks_opponents_out() {
    let mut g = game_n(4);
    let b = bolt_at(&mut g, 1);
    let pd = hand(&mut g, 0, "Permission Denied");
    act(&mut g, Action::Cast(pd));
    act(&mut g, Action::Target(Target::Object(b)));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 40, 40]);
    let theirs = hand(&mut g, 2, "Lightning Bolt");
    let coatl = hand(&mut g, 2, "Winged Coatl");
    let mine = hand(&mut g, 0, "Lightning Bolt");
    assert!(g.legal_actions().contains(&Action::Cast(mine)), "not you");
    priority_to(&mut g, 2);
    assert!(
        !g.legal_actions().contains(&Action::Cast(theirs)),
        "no noncreature spells this turn"
    );
    assert!(
        g.legal_actions().contains(&Action::Cast(coatl)),
        "a creature spell is fine"
    );
    turn_of(&mut g, 4, 1);
    priority_to(&mut g, 2);
    assert!(
        g.legal_actions().contains(&Action::Cast(theirs)),
        "only this turn"
    );
}

#[test]
fn forerunner_of_the_legion_tops_a_vampire_and_pumps() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Forerunner of the Legion");
    let vamp = on_top(&mut g, 0, "Forerunner of the Legion");
    on_top(&mut g, 0, "Plains");
    cast_with(&mut g, f, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&Action::Pick(vamp)) {
            Action::Pick(vamp)
        } else {
            l[0]
        }
    });
    assert_eq!(*g.players[0].library.last().unwrap(), vamp);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let f2 = hand(&mut g, 0, "Forerunner of the Legion");
    cast_with(&mut g, f2, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            Action::No
        } else if l.contains(&Action::Target(Target::Object(bears))) {
            Action::Target(Target::Object(bears))
        } else {
            l[0]
        }
    });
    assert_eq!(g.power(bears), 3);
}

#[test]
fn mirkwood_meditator_becomes_4_2_on_landfall() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mirkwood Meditator");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, yes_or_first);
    assert_eq!((g.power(m), g.toughness(m)), (4, 2));
    turn_of(&mut g, 4, 1);
    assert_eq!((g.power(m), g.toughness(m)), (2, 4));
}

#[test]
fn chalice_of_life_transforms_at_ten_over_and_drains_a_player() {
    let mut g = game_n(4);
    let c = put(&mut g, 0, "Chalice of Life // Chalice of Death");
    g.players[0].life = 49;
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 50);
    assert_eq!(g.def_of(c).name, "Chalice of Death");
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![50, 40, 35, 40]);
}

#[test]
fn song_of_creation_draws_two_per_spell_and_discards_at_end_step() {
    let mut g = game2();
    put(&mut g, 0, "Song of Creation");
    let before = hand_len(&g, 0);
    bolt_at(&mut g, 1);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before + 2);
    let l1 = hand(&mut g, 0, "Forest");
    let l2 = hand(&mut g, 0, "Island");
    act(&mut g, Action::PlayLand(l1));
    assert!(
        g.legal_actions().contains(&Action::PlayLand(l2)),
        "an additional land"
    );
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(hand_len(&g, 0), 0);
}

#[test]
fn burn_down_the_house_sweeps_or_makes_hasty_devils() {
    let mut g = game2();
    let big = put(&mut g, 1, "Tidespout Tyrant");
    let small = put(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Burn Down the House");
    act(&mut g, Action::CastModal(b, 0));
    settle(&mut g);
    assert_eq!(g.obj(big).zone, Zone::Graveyard);
    assert_eq!(g.obj(small).zone, Zone::Graveyard);
    let b = hand(&mut g, 0, "Burn Down the House");
    act(&mut g, Action::CastModal(b, 1));
    settle(&mut g);
    let devils = tokens(&g, 0, "Devil");
    assert_eq!(devils.len(), 3);
    assert_eq!(g.colors_of(devils[0]), [false, false, false, true, false]);
    assert!(g.keywords(devils[0]).has(Keywords::HASTE));
}

#[test]
fn dragonlord_silumgar_steals_while_you_control_it() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Dragonlord Silumgar // Dragonlord Silumgar");
    cast_with(&mut g, s, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).controller, 0);
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(s)));
    settle(&mut g);
    assert_eq!(g.obj(bears).controller, 1);
}

#[test]
fn aura_of_dominion_untaps_by_tapping_a_creature() {
    let mut g = game2();
    let enchanted = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Aura of Dominion");
    cast_with(&mut g, a, pick(vec![Target::Object(enchanted)]));
    g.objects[enchanted.0 as usize].tapped = true;
    let n = g
        .legal_actions()
        .into_iter()
        .find(|x| matches!(x, Action::Activate(id, 0) | Action::ActivateWith(id, 0, _) if *id == a))
        .expect("the untap ability");
    act(&mut g, n);
    run(&mut g, pick(vec![Target::Object(other)]));
    assert!(!g.obj(enchanted).tapped);
    assert!(g.obj(other).tapped);
}

#[test]
fn slaughter_pact_destroys_then_demands_payment() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Slaughter Pact");
    cast_with(&mut g, p, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    turn_of(&mut g, 5, 0);
    assert!(!g.players[0].lost, "paid {{2}}{{B}}");
}

#[test]
fn primordial_gnawer_discovers_on_dying() {
    let mut g = game2();
    let pg = put(&mut g, 0, "Primordial Gnawer");
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(pg)));
    settle(&mut g);
    assert_ne!(g.obj(bears).zone, Zone::Library, "discovered");
}

#[test]
fn ulvenwald_oddity_transforms_into_an_anthem() {
    let mut g = game_with(2, 7);
    let o = put(&mut g, 0, "Ulvenwald Oddity // Ulvenwald Behemoth");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(o, 0));
    settle(&mut g);
    assert_eq!(g.def_of(o).name, "Ulvenwald Behemoth");
    assert_eq!((g.power(o), g.power(bears)), (8, 3));
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn jace_arcane_strategist_counters_on_the_second_draw() {
    let mut g = game2();
    let j = put(&mut g, 0, "Jace, Arcane Strategist");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Loyalty(j, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).counters, 1, "the +1 drew the turn's second card");
}

#[test]
fn heat_shimmer_copies_with_haste_and_exiles_it() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let h = hand(&mut g, 0, "Heat Shimmer");
    cast_with(&mut g, h, pick(vec![Target::Object(bears)]));
    let copy = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(copy.len(), 1);
    assert!(g.keywords(copy[0]).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert!(tokens(&g, 0, "Grizzly Bears").is_empty());
}

#[test]
fn urza_prince_of_kroog_pumps_artifact_creatures_and_copies_artifacts() {
    let mut g = game_with(2, 7);
    let u = put(&mut g, 0, "Urza, Prince of Kroog");
    let icy = put(&mut g, 0, "Icy Manipulator");
    act(&mut g, Action::Activate(u, 0));
    run(&mut g, pick(vec![Target::Object(icy)]));
    let copy = tokens(&g, 0, "Icy Manipulator");
    assert_eq!(copy.len(), 1);
    assert!(g.types_of(copy[0]).creature);
    assert!(g.has_subtype(copy[0], "Soldier"));
    assert_eq!((g.power(copy[0]), g.toughness(copy[0])), (3, 3));
}
