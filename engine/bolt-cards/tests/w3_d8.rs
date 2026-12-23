//! Cards push 3, desktop lane D8. Scripts in src/scripts/w3_d8.rs. Helpers copied from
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

/// Seat 0 declares `attacker` (at seat `q` in a multiplayer game).
fn declare(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
}

/// `declare`, then on to the second main phase, answering every choice with `f` (no blocks).
fn attack(g: &mut Game, attacker: ObjId, q: usize, mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacker, q);
    while g.step != Step::Main2 {
        match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => {
                let a = f(g);
                act(g, a);
            }
            _ => step(g),
        }
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// An activated ability of `id` that's legal now.
fn ability_of(g: &Game, id: ObjId) -> Option<Action> {
    g.legal_actions().into_iter().find(|a| match a {
        Action::Activate(x, _) | Action::ActivateWith(x, _, _) => *x == id,
        _ => false,
    })
}

#[test]
fn every_lane_w3_d8_card_is_supported() {
    // Parked, one line per card:
    // Polluted Cistern // Dim Oubliette: no life loss per card type among the cards milled.
    // Vizier of the Scorpion: no "Zombie tokens you control" scope for deathtouch.
    // Crypt Incursion: no exile of a player's creature cards with 3 life for each.
    // Forum Filibuster: no return of an Aura or Equipment card attached to the created token.
    // Lavabelly Sliver: no fixed damage dealt by the entering Sliver (`SubtypeYouControlEnters` leaves the trigger's `extra` empty).
    // Uurg, Spawn of Turg: no power equal to the land cards in your graveyard.
    // Fast Forward: no cost reduction for each opponent you attacked this turn.
    // Marang River Prowler: the graveyard cast needs "a black or green permanent"; only a subtype can be asked for.
    // Jailbreak: no reanimation under an opponent's control with a reflexive mana-value-limited return.
    // Village Pillagers: no "creature an opponent controls with a counter on it dies" trigger.
    // Lavabrink Floodgates: no each-player choice to add or remove a counter on the source.
    // Whims of the Fates: no three-pile separation with a random pile.
    // Yuna, Grand Summoner: no counters on the next creature spell, no leaves-with-counters trigger carrying their number.
    // The Mouth of Sauron: no amass X by the instants and sorceries in a player's graveyard.
    // Ground Seal: no "cards in graveyards can't be the targets"
    // Barbara Wright: no read ahead.
    // Read ahead, for whoever builds it: also test it with Doubling Season (CR 715.3b, 702.155a). It
    // enters with twice the chosen number of lore counters, and that turn only a chapter with "exactly the
    // number of lore counters on it" can trigger: choose 1, and II triggers with two counters, not I.
    // Kang, Suspicious Captain: no goad for as long as you control the source, no "goaded creatures attack" trigger.
    // Aid from the Cowl: no reveal-the-top-card permanent put onto the battlefield, else bottom.
    // Brine Elemental: no "each opponent skips their next untap step"
    // Lady Loki, Agent of Chaos: no first-instant, sorcery-or-Villain spell exile with the mana-value difference as damage.
    // Inquisitor Eisenhorn: no first-draw reveal of an instant or sorcery; also needs the token "Cherubael, a legendary 4/4 black Demon creature token with flying"
    // Fire Covenant: X damage can't be divided among any number of targets (only Shatterskull Smashing's doubled X can).
    // Celes, Rune Knight: no "discard any number, draw that many plus one", no entered-or-cast-from-graveyard trigger.
    // Psionic Ritual: no replicate by tapping a Horror, no exile-copy-cast of a graveyard card.
    // Renegade Silent: only target slots or everything can phase out, not the source.
    // Unstable Amulet: no "until you exile another card with this artifact"
    // Nick Valentine, Private Eye: no "can't be blocked except by artifact creatures"
    // Pantlaza, Sun-Favored: discover X reads the source's toughness, not the entering Dinosaur's.
    // Rescue, Pepper Potts: no "if it was an artifact" rider on a bounce.
    // Nicanzil, Current Conductor: no explore triggers.
    // Everett K. Ross, Hapless Attaché: no "commander creatures you control" scope.
    // The Dalek Emperor: [needs:branch] villainous choice: sacrifice a creature, or you create a Dalek (black Dalek with menace grown); also affinity for Daleks.
    // Phantom Nishoba: no prevention that removes one +1/+1 counter (Protean Hydra's removes that many).
    // Vault 112: Sadistic Simulation: no "pay any amount of {E}, exile that many, play one free"
    // Zara, Renegade Recruiter: no look at a hand and put its creature card onto the battlefield attacking.
    // Võx, Child of the Collective: no undaunted for the next artifact creature and Spacecraft spells.
    // Glowstone Recluse: no mutate.
    // Smoke Spirits' Aid: [needs:token=red Aura named Smoke Blessing, "When enchanted creature dies, it deals 1 damage to its controller and you create a Treasure token."][needs:other] a grown token's ability can't name another token (the Treasure), so it isn't grown; the only "create an Aura token attached to" effect also removes your Role from that creature.
    // Sephiroth, Fallen Hero: no base 7/5 for each modified creature, no "sacrifice a modified creature" cost.
    // Sisay, Weatherlight Captain: no scale by colors among other legendary permanents, no search by the source's power.
    // Nacatl War-Pride: no "blocked by exactly one creature", no X attacking copies of the source.
    // Heroes in a Half Shell: no counters on each creature of a one-or-more combat damage trigger.
    // Refuse // Cooperate: no damage to a target spell's controller equal to its mana value.
    // Search for Azcanta: no graveyard check after the surveil (a trigger's own condition is an intervening "if").
    // Fateful Tempest: no past-or-present vote.
    // Spell Swindle: no Treasures equal to the countered spell's mana value.
    // Subjugate the Hobbits: no "gain control of each noncommander creature with mana value 3 or less"
    // Zoanthrope: an enters trigger doesn't know the X it was cast with for its damage.
    // M'Baku, Jabari Chieftain: no "target opponent becomes the monarch"
    // The Lost and the Damned: no "land enters from anywhere other than your hand" trigger.
    // They Came from the Pipes: no "face-down creature you control enters" trigger.
    // Kirol, History Buff: the copy of Pack a Punch passes through the graveyard as it ceases to exist, which prepares Kirol again each time.
    // Fated Return: no lasting indestructible for the reanimated creature.
    // Picklock Prankster // Free the Fae: no mill four that puts an instant, sorcery or Faerie among them into your hand.
    // Boneyard Parley: no piles separated by an opponent.
    // Tectonic Hellion: no "each player who controls the most lands"
    // Call for Aid: no "you can't attack that player" or "can't sacrifice those creatures" this turn.
    // Impulsive Maneuvers: no next-combat-damage doubling or prevention for one creature.
    // Grappling Hook: the equipped-creature-attacks trigger doesn't carry the attacker for "block it if able"
    // Siphon Insight: no look at two of an opponent's cards, exile one face down to play with any mana.
    // Puca's Covenant: no return limited by the dead creature's counters.
    // Sludge Monster: no lose-abilities 2/2 static on creatures with slime counters.
    // Warkite Marauder: no until-end-of-turn "loses all abilities" for one target.
    // Omarthis, Ghostfire Initiate: no "you put counters on another colorless creature" trigger, no manifest X.
    // Holy Avenger: no "equipped creature deals combat damage" put of an Aura card from hand attached to it.
    // Sauron, Lord of the Rings: no "commander an opponent controls dies" trigger.
    // Dan Lewis: no artifacts becoming Equipment.
    // The Nipton Lottery: no creature chosen at random with all others destroyed.
    // Snakeform: no until-end-of-turn "loses all abilities" for one target.
    // Capricopian: no reselecting the attacked player.
    // Wharf Infiltrator: no skulk; also needs the token "a 3/2 colorless Eldrazi Horror creature token"
    // Denethor, Stone Seer: no "target player becomes the monarch"
    // Jenson Carthalion, Druid Exile: no "if that spell was all colors" check.
    // Showdown of the Skalds: needs "until the end of your next turn" that holds with 3+ players — ExileTopToPlayAll closes after a fixed two turns
    for name in bolt_cards::scripts::W3_D8_SCRIPTED {
        supported(name);
    }
}

#[test]
fn tempestra_copies_another_creature_until_the_next_end_step() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tempestra, Dame of Games");
    let legend = put(&mut g, 0, "Riku of Two Reflections");
    let theirs = put(&mut g, 1, "Serra Angel");
    let ring = put(&mut g, 0, "Sol Ring");
    let a = ability_of(&g, t).expect("an artifact to sacrifice");
    act(&mut g, a);
    let offered = object_targets(&g);
    assert!(offered.contains(&legend) && !offered.contains(&t) && !offered.contains(&theirs));
    run(&mut g, pick(vec![Target::Object(legend)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard, "sacrificed");
    let both = named(&g, 0, "Riku of Two Reflections");
    assert_eq!(both.len(), 2, "the copy isn't legendary");
    let copy = *both.iter().find(|&&x| x != legend).unwrap();
    assert!(g.keywords(copy).has(Keywords::HASTE));
    advance(&mut g, |g| g.turn > 3);
    assert_eq!(
        named(&g, 0, "Riku of Two Reflections"),
        vec![legend],
        "sacrificed"
    );
}

#[test]
fn thaumatic_compass_fetches_a_basic_and_turns_over_at_seven_lands() {
    let mut g = game2();
    let c = put(&mut g, 0, "Thaumatic Compass");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1, "a basic land");
    advance(&mut g, |g| g.turn > 3);
    assert_eq!(g.def_of(c).name, "Spires of Orazca", "25 lands");
    // The opponent's attacker leaves combat untapped and deals no damage.
    let bear = put(&mut g, 1, "Grizzly Bears");
    let idle = put(&mut g, 1, "Serra Angel");
    g.objects[c.0 as usize].tapped = false;
    let before = life(&g)[0];
    while !matches!(g.pending, Pending::DeclareAttackers(1)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    while g.pending != Pending::Priority(0) {
        step(&mut g);
    }
    let a = ability_of(&g, c).expect("an attacking creature");
    act(&mut g, a);
    assert!(!object_targets(&g).contains(&idle), "not attacking");
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(!g.obj(bear).tapped);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[0], before);
}

#[test]
fn thaumatic_compass_stays_with_six_lands() {
    for lands in [6, 7] {
        let mut g = game_with(2, 1);
        for _ in 5..lands {
            put(&mut g, 0, "Plains");
        }
        let c = put(&mut g, 0, "Thaumatic Compass");
        advance(&mut g, |g| g.turn > 3);
        let turned = g.def_of(c).name != "Thaumatic Compass";
        assert_eq!(turned, lands == 7, "{lands} lands");
    }
}

#[test]
fn hedron_detonator_pings_and_turns_two_artifacts_into_a_card() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hedron Detonator");
    let r = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, r, first);
    assert_eq!(life(&g), vec![40, 39]);
    assert!(ability_of(&g, h).is_none(), "one artifact isn't enough");
    let m = put(&mut g, 0, "Manalith");
    let top = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let a = ability_of(&g, h).expect("two artifacts");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!((g.obj(r).zone, g.obj(m).zone), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(g.obj(top).zone, Zone::Exile);
    assert!(g.legal_actions().contains(&Action::Cast(top)), "this turn");
    turn_of(&mut g, 5, 0);
    assert!(!g.legal_actions().contains(&Action::Cast(top)), "only that turn");
}

#[test]
fn purify_the_grave_exiles_a_card_from_any_graveyard_twice() {
    let mut g = game2();
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Island");
    let p = hand(&mut g, 0, "Purify the Grave");
    cast_with(&mut g, p, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    assert_eq!(g.obj(p).zone, Zone::Graveyard);
    act(&mut g, Action::CastFlashback(p));
    run(&mut g, pick(vec![Target::Object(mine)]));
    assert_eq!(g.obj(mine).zone, Zone::Exile);
    assert_eq!(g.obj(p).zone, Zone::Exile, "flashback");
}

#[test]
fn morkrut_banshee_shrinks_a_creature_only_with_morbid() {
    for morbid in [false, true] {
        let mut g = game2();
        let angel = put(&mut g, 1, "Serra Angel");
        if morbid {
            let bear = put(&mut g, 1, "Grizzly Bears");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![Target::Object(bear)]));
        }
        let b = hand(&mut g, 0, "Morkrut Banshee");
        cast_with(&mut g, b, pick(vec![Target::Object(angel)]));
        let dead = g.obj(angel).zone == Zone::Graveyard;
        assert_eq!(dead, morbid);
    }
}

#[test]
fn syphon_and_galerider_slivers_share_their_keywords() {
    let mut g = game2();
    let s = put(&mut g, 0, "Syphon Sliver");
    let f = put(&mut g, 0, "Galerider Sliver");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Manaweft Sliver");
    for x in [s, f] {
        let k = g.keywords(x);
        assert!(k.has(Keywords::LIFELINK) && k.has(Keywords::FLYING));
    }
    for x in [bear, theirs] {
        let k = g.keywords(x);
        assert!(!k.has(Keywords::LIFELINK) && !k.has(Keywords::FLYING));
    }
}

#[test]
fn spirit_cairn_pays_for_a_spirit_on_any_players_discard() {
    for pay in [true, false] {
        let mut g = game_n(3);
        put(&mut g, 0, "Spirit Cairn");
        // Each player discards one card, then draws seven.
        for p in 0..3 {
            g.players[p].hand.clear();
            hand(&mut g, p, "Island");
        }
        let w = hand(&mut g, 0, "Wheel of Fortune");
        cast_with(&mut g, w, if pay { yes_or_first } else { no_or_first });
        let s = tokens(&g, 0, "Spirit");
        assert_eq!(s.len(), if pay { 3 } else { 0 }, "one for each player's discard");
        if let Some(&s) = s.first() {
            assert_eq!(pt(&g, s), (1, 1));
            assert!(g.keywords(s).has(Keywords::FLYING));
            assert_eq!(g.def_of(s).colors, [true, false, false, false, false]);
        }
    }
}

#[test]
fn oonas_grace_draws_for_a_player_and_retraces() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Oona's Grace");
    let (mine, theirs) = (hand_len(&g, 0), hand_len(&g, 1));
    cast_with(&mut g, o, pick(vec![Target::Player(1)]));
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (mine - 1, theirs + 1));
    let land = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::CastWith(o, land));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(g.obj(land).zone, Zone::Graveyard, "discarded for retrace");
    assert_eq!(hand_len(&g, 0), mine, "drew one");
    assert_eq!(g.obj(o).zone, Zone::Graveyard, "castable again");
}

#[test]
fn enterprise_c_refills_the_hand_and_flies_at_three_charge_counters() {
    for yes in [true, false] {
        let mut g = game_with(2, 10);
        let e = hand(&mut g, 0, "U.S.S. Enterprise-C, Time-Tossed");
        let marked = hand(&mut g, 0, "Grizzly Bears");
        let n = hand_len(&g, 0) - 1;
        cast_with(&mut g, e, if yes { yes_or_first } else { no_or_first });
        assert_eq!(hand_len(&g, 0), n);
        assert_eq!(g.obj(marked).zone == Zone::Graveyard, yes);
        assert!(!g.types_of(e).creature);
        // Station with a creature of power 4.
        let angel = put(&mut g, 0, "Serra Angel");
        act(&mut g, Action::ActivateWith(e, 0, angel));
        settle(&mut g);
        assert!(g.obj(angel).tapped);
        assert_eq!(g.obj(e).kind_counters, 4);
        assert!(g.types_of(e).creature && g.keywords(e).has(Keywords::FLYING));
        assert_eq!(pt(&g, e), (6, 6));
        // It dies: again.
        let again = hand(&mut g, 0, "Grizzly Bears");
        let kill = hand(&mut g, 0, "Disenchant");
        let n = hand_len(&g, 0) - 1;
        let mut answer = pick(vec![Target::Object(e)]);
        cast_with(&mut g, kill, |g| match yes_or_first(g) {
            Action::Yes if yes => Action::Yes,
            Action::Yes => Action::No,
            _ => answer(g),
        });
        assert_eq!(g.obj(e).zone, Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), n);
        assert_eq!(g.obj(again).zone == Zone::Graveyard, yes);
    }
}

#[test]
fn enterprise_c_has_no_flying_below_three_charge_counters() {
    let mut g = game2();
    let e = put(&mut g, 0, "U.S.S. Enterprise-C, Time-Tossed");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(e, 0, bear));
    settle(&mut g);
    assert_eq!(g.obj(e).kind_counters, 2);
    assert!(!g.types_of(e).creature && !g.keywords(e).has(Keywords::FLYING));
}

#[test]
fn riku_copies_a_spell_and_a_creature_when_paid() {
    for yes in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Riku of Two Reflections");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let answer = if yes { yes_or_first } else { no_or_first };
        cast_with(&mut g, bolt, |g| match g.pending {
            Pending::ChooseTarget(_) => Action::Target(Target::Player(1)),
            _ => answer(g),
        });
        assert_eq!(life(&g)[1], if yes { 34 } else { 37 });
        let bear = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bear, answer);
        assert_eq!(named(&g, 0, "Grizzly Bears").len(), if yes { 2 } else { 1 });
        assert_eq!(
            tokens(&g, 0, "Grizzly Bears").len(),
            yes as usize,
            "the token doesn't trigger it"
        );
    }
}

#[test]
fn stormsurge_kraken_grows_and_draws_with_its_commander_around() {
    for commander in [true, false] {
        let mut g = game2();
        let k = put(&mut g, 0, "Stormsurge Kraken");
        assert_eq!(pt(&g, k), (5, 5));
        if commander {
            let c = *g.command.iter().find(|&&c| g.obj(c).owner == 0).unwrap();
            act(&mut g, Action::Cast(c));
            settle(&mut g);
            assert_eq!(pt(&g, k), (7, 7));
        }
        assert!(g.keywords(k).has(Keywords::HEXPROOF));
        let wall = put(&mut g, 1, "Serra Angel");
        declare(&mut g, k, 1);
        while !matches!(g.pending, Pending::DeclareBlockers(_)) {
            step(&mut g);
        }
        let n = hand_len(&g, 0);
        act(
            &mut g,
            Action::Block {
                blocker: wall,
                attacker: k,
            },
        );
        act(&mut g, Action::FinishBlocks);
        run(&mut g, yes_or_first);
        assert_eq!(hand_len(&g, 0), if commander { n + 2 } else { n });
    }
}

#[test]
fn methods_of_the_mighty_does_each_chosen_mode() {
    // Mode k is the set k + 1: bit 0 the artifact, bit 1 the tapped creature, bit 2 the counters.
    for k in 0..7u8 {
        let mut g = game2();
        let ring = put(&mut g, 1, "Sol Ring");
        let angel = put(&mut g, 1, "Serra Angel");
        g.objects[angel.0 as usize].tapped = true;
        let up = put(&mut g, 1, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let m = hand(&mut g, 0, "Methods of the Mighty");
        act(&mut g, Action::CastModal(m, k));
        let mut answer = pick(vec![Target::Object(ring), Target::Object(angel)]);
        run(&mut g, |g| {
            assert!(!object_targets(g).contains(&up), "it's untapped");
            answer(g)
        });
        let set = k + 1;
        assert_eq!(g.obj(ring).zone == Zone::Graveyard, set & 1 != 0, "set {set}");
        assert_eq!(g.obj(angel).zone == Zone::Graveyard, set & 2 != 0, "set {set}");
        assert_eq!(g.obj(mine).counters, (set & 4 != 0) as i32, "set {set}");
        assert_eq!(g.obj(up).counters, 0);
    }
}

#[test]
fn galepowder_mage_exiles_another_creature_until_the_end_step() {
    let mut g = game2();
    let m = put(&mut g, 0, "Galepowder Mage");
    let angel = put(&mut g, 1, "Serra Angel");
    attack(&mut g, m, 1, |g| {
        assert!(!object_targets(g).contains(&m), "another");
        Action::Target(Target::Object(angel))
    });
    assert_eq!(g.obj(angel).zone, Zone::Exile);
    assert_eq!(life(&g)[1], 37);
    advance(&mut g, |g| g.turn > 3);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    assert_eq!(g.obj(angel).controller, 1, "its owner's");
}

#[test]
fn aberrant_is_ravenous_and_smashes_that_players_artifact() {
    for x in [4u8, 5] {
        let mut g = game_n(3);
        g.multi_combat = true;
        let a = hand(&mut g, 0, "Aberrant");
        let n = hand_len(&g, 0) - 1;
        act(&mut g, Action::CastX(a, x));
        settle(&mut g);
        assert_eq!(pt(&g, a), (x as i32, x as i32));
        assert_eq!(hand_len(&g, 0), n + (x >= 5) as usize);
        g.objects[a.0 as usize].since_turn = 0;
        let (mine, hit, other) = (
            put(&mut g, 0, "Sol Ring"),
            put(&mut g, 2, "Sol Ring"),
            put(&mut g, 1, "Sol Ring"),
        );
        attack(&mut g, a, 2, |g| {
            let o = object_targets(g);
            assert!(!o.contains(&mine) && !o.contains(&other), "that player's only");
            first(g)
        });
        assert_eq!(g.obj(hit).zone, Zone::Graveyard);
        assert_eq!(
            (g.obj(mine).zone, g.obj(other).zone),
            (Zone::Battlefield, Zone::Battlefield)
        );
    }
}

#[test]
fn thalias_lieutenant_grows_with_the_humans() {
    let mut g = game2();
    let old = put(&mut g, 0, "Riku of Two Reflections");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Riku of Two Reflections");
    let t = hand(&mut g, 0, "Thalia's Lieutenant");
    cast_with(&mut g, t, no_or_first);
    assert_eq!(
        (g.obj(old).counters, g.obj(bear).counters, g.obj(theirs).counters),
        (1, 0, 0)
    );
    assert_eq!(g.obj(t).counters, 0, "each other Human");
    let second = hand(&mut g, 0, "Thalia's Lieutenant");
    cast_with(&mut g, second, no_or_first);
    assert_eq!(g.obj(t).counters, 2, "one from each ability");
    assert_eq!(g.obj(second).counters, 0);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, no_or_first);
    assert_eq!(g.obj(t).counters, 2, "not a Human");
}

#[test]
fn stronghold_assassin_trades_a_creature_for_a_nonblack_one() {
    let mut g = game2();
    let a = put(&mut g, 0, "Stronghold Assassin");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let black = put(&mut g, 1, "Morkrut Banshee");
    act(&mut g, Action::ActivateWith(a, 0, bear));
    let offered = object_targets(&g);
    assert!(offered.contains(&angel) && !offered.contains(&black) && !offered.contains(&a));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(
        (g.obj(angel).zone, g.obj(bear).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert!(g.obj(a).tapped);
}

#[test]
fn dalek_drone_destroys_and_drains_that_player() {
    let mut g = game_n(3);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 2, "Serra Angel");
    let d = hand(&mut g, 0, "Dalek Drone");
    cast_with(&mut g, d, |g| {
        assert!(!object_targets(g).contains(&mine));
        Action::Target(Target::Object(angel))
    });
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 37], "its controller only");
}

#[test]
fn cleric_class_adds_one_life_then_counters_then_a_creature() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cleric Class");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let gain = |g: &mut Game| {
        let v = hand(g, 0, "Tranquil Cove");
        g.players[0].lands_played = 0;
        act(g, Action::PlayLand(v));
        run(g, pick(vec![Target::Object(bear)]));
    };
    gain(&mut g);
    assert_eq!(life(&g)[0], 42, "1 plus 1");
    assert_eq!(g.obj(bear).counters, 0, "level 1");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.class_level(c), 2);
    gain(&mut g);
    assert_eq!((life(&g)[0], g.obj(bear).counters), (44, 1));
    let angel = graveyard(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(c, 1));
    run(&mut g, pick(vec![Target::Object(angel), Target::Object(bear)]));
    assert_eq!(g.class_level(c), 3);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    assert_eq!(life(&g)[0], 44 + 5, "toughness 4, plus 1");
    assert_eq!(g.obj(angel).counters, 1, "that life gain too");
}

#[test]
fn waker_of_the_wilds_awakens_a_land() {
    let mut g = game2();
    let w = put(&mut g, 0, "Waker of the Wilds");
    let land = put(&mut g, 0, "Wastes");
    let theirs = put(&mut g, 1, "Wastes");
    act(
        &mut g,
        Action::ActivateX {
            id: w,
            n: 0,
            victim: None,
            x: 3,
        },
    );
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![Target::Object(land)]));
    let t = g.types_of(land);
    assert!(t.creature && t.land);
    assert_eq!(pt(&g, land), (3, 3));
    assert!(g.keywords(land).has(Keywords::HASTE) && g.has_subtype(land, "Elemental"));
    turn_of(&mut g, 5, 0);
    assert!(g.types_of(land).creature, "not only this turn");
}

#[test]
fn weirding_wood_investigates_and_its_land_makes_two_of_a_color() {
    let mut g = game2();
    let land = put(&mut g, 0, "Mountain");
    let w = hand(&mut g, 0, "Weirding Wood");
    cast_with(&mut g, w, pick(vec![Target::Object(land)]));
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    g.objects[land.0 as usize].tapped = false;
    let a = ability_of(&g, w).expect("the granted mana ability");
    act(&mut g, a);
    assert!(g.items.is_empty(), "a mana ability");
    act(&mut g, Action::Mode(1));
    assert!(g.obj(land).tapped);
    let blue = g.players[0]
        .pool
        .iter()
        .filter(|m| m.colors == [false, true, false, false, false]);
    assert_eq!(blue.count(), 2, "{:?}", g.players[0].pool);
    assert!(ability_of(&g, w).is_none(), "the land is tapped");
}

#[test]
fn trenchpost_mills_for_each_locus() {
    let mut g = game2();
    let t = put(&mut g, 0, "Trenchpost");
    put(&mut g, 0, "Trenchpost");
    put(&mut g, 0, "Glimmerpost");
    put(&mut g, 1, "Glimmerpost");
    assert!(g.def_of(t).mana.unwrap().colorless);
    let before = (g.players[0].library.len(), g.players[1].library.len());
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    let after = (g.players[0].library.len(), g.players[1].library.len());
    assert_eq!(after, (before.0, before.1 - 3), "three Loci of yours");
}

#[test]
fn shefet_dunes_sacrifices_a_desert_to_pump_at_sorcery_speed() {
    let mut g = game_with(2, 10);
    let d = put(&mut g, 0, "Shefet Dunes");
    let m = g.def_of(d).mana.unwrap();
    assert!(m.colorless && m.colors[0] && g.def_of(d).mana_ext.colored_life_cost);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(d, 0, d));
    settle(&mut g);
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
    assert_eq!((pt(&g, mine), pt(&g, theirs)), ((3, 3), (2, 2)));
    let again = put(&mut g, 0, "Shefet Dunes");
    assert!(ability_of(&g, again).is_some());
    advance(&mut g, |g| {
        g.step == Step::End && g.pending == Pending::Priority(0)
    });
    assert!(ability_of(&g, again).is_none(), "only as a sorcery");
}

#[test]
fn nantuko_shade_pumps_for_black_mana() {
    let mut g = game_with(2, 2);
    let n = put(&mut g, 0, "Nantuko Shade");
    for k in 1..=2 {
        act(&mut g, Action::Activate(n, 0));
        settle(&mut g);
        assert_eq!(pt(&g, n), (2 + k, 1 + k));
    }
    assert!(ability_of(&g, n).is_none(), "two Swamps");
    advance(&mut g, |g| g.turn > 3);
    assert_eq!(pt(&g, n), (2, 1), "until end of turn");
}

#[test]
fn shambling_vent_enters_tapped_and_wakes_until_end_of_turn() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Shambling Vent");
    act(&mut g, Action::PlayLand(v));
    assert!(g.obj(v).tapped);
    let m = g.def_of(v).mana.unwrap();
    assert_eq!(m.colors, [true, false, true, false, false]);
    g.objects[v.0 as usize].tapped = false;
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    let t = g.types_of(v);
    assert!(t.creature && t.land && !t.artifact);
    assert_eq!(pt(&g, v), (2, 3));
    assert!(g.keywords(v).has(Keywords::LIFELINK) && g.has_subtype(v, "Elemental"));
    assert_eq!(g.colors_of(v), [true, false, true, false, false]);
    advance(&mut g, |g| g.turn > 3);
    assert!(!g.types_of(v).creature);
}

/// Seat `q`'s turn `turn`, at its first main phase with priority, every step before it played.
fn play_to_turn(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

#[test]
fn mages_attendants_wizard_taxes_a_noncreature_spell() {
    // Seat 1 pays {1}, then doesn't.
    for pays in [true, false] {
        let mut g = game2();
        let c = hand(&mut g, 0, "Mage's Attendant");
        cast_with(&mut g, c, first);
        let w = tokens(&g, 0, "Wizard");
        assert_eq!(w.len(), 1);
        let w = w[0];
        assert_eq!(
            (pt(&g, w), g.colors_of(w)),
            ((1, 1), [false, true, false, false, false])
        );
        assert!(ability_of(&g, w).is_none(), "no spell to target");
        play_to_turn(&mut g, 4, 1);
        // A creature spell can't be targeted.
        let b = hand(&mut g, 1, "Grizzly Bears");
        act(&mut g, Action::Cast(b));
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(0));
        assert!(ability_of(&g, w).is_none(), "noncreature");
        settle(&mut g);
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(0)));
        act(&mut g, Action::PassPriority);
        let a = ability_of(&g, w).expect("the Wizard's ability");
        act(&mut g, a);
        let mut asked = false;
        run(&mut g, |g| {
            if let (Pending::Decide(p), Some(Decision::PayOrCountered { cost, .. })) =
                (&g.pending, &g.decision)
            {
                asked = true;
                assert_eq!((*p, cost.mana_value()), (1, 1), "its controller pays {{1}}");
                return if pays { Action::Yes } else { Action::No };
            }
            first(g)
        });
        assert!(asked);
        assert!(tokens(&g, 0, "Wizard").is_empty(), "sacrificed");
        assert_eq!(g.players[0].life, if pays { 37 } else { 40 });
        assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    }
}

#[test]
fn marsh_flitter_eats_a_goblin_to_become_three_three() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Marsh Flitter");
    cast_with(&mut g, c, first);
    let r = tokens(&g, 0, "Goblin Rogue");
    assert_eq!(r.len(), 2);
    assert!(g.has_subtype(r[0], "Goblin") && g.has_subtype(r[0], "Rogue"));
    assert_eq!(
        (pt(&g, r[0]), g.colors_of(r[0])),
        ((1, 1), [false, false, true, false, false])
    );
    assert_eq!(pt(&g, c), (1, 1));
    g.objects[c.0 as usize].counters = 1;
    let theirs = put(&mut g, 1, "Siege-Gang Commander");
    let l = g.legal_actions();
    for (x, ok) in [(r[0], true), (r[1], true), (c, false), (theirs, false)] {
        assert_eq!(
            l.contains(&Action::ActivateWith(c, 0, x)),
            ok,
            "a Goblin you control"
        );
    }
    act(&mut g, Action::ActivateWith(c, 0, r[1]));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Goblin Rogue"), vec![r[0]]);
    assert_eq!(pt(&g, c), (4, 4), "base 3/3 and a +1/+1 counter");
    // Nothing else about it changes.
    assert!(g.keywords(c).has(Keywords::FLYING));
    assert!(g.has_subtype(c, "Faerie") && g.has_subtype(c, "Rogue") && !g.types_of(c).artifact);
    assert_eq!(g.colors_of(c), [false, false, true, false, false]);
    play_to_turn(&mut g, 4, 1);
    assert_eq!(pt(&g, c), (2, 2), "until end of turn");
}
