//! Cards push 5, lane R (re-sweep). Scripts in src/scripts/w5_r.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn token_def(name: &str) -> usize {
    let s = set("CMD").unwrap();
    (0..s.defs.len())
        .find(|&i| s.defs[i].token && s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

/// A token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, token_def(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn asked(g: &Game, f: impl Fn(&Decision) -> bool) -> bool {
    matches!(g.pending, Pending::Decide(_)) && g.decision.as_ref().is_some_and(f)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

#[test]
fn every_lane_w5_r_card_is_supported() {
    // Parked (re-checked; corrected reasons):
    // Anger of the Gods: [needs:other] exile instead of dying for every creature dealt damage — W4cMassAct has no exile-if-it-would-die rider; ExileIfDiesThisTurn is one slot.
    // Namazu Trader: [needs:choice] surveil order is fine (w3c_k) but "may sacrifice ANOTHER creature or artifact" — MaySacrificeArtifactOrCreature offers the source too.
    // (Mordor Muster, Saruman the White, The Torment of Gollum, Saruman's Trickery, Gothmog and Warg Rider were
    // parked as "the engine picks the Army": w3c_p asks, Decision::W3cPAmassArmy; scripted here.)
    // (Bothersome Noisemaker, Down Down to Goblin-town, Along the Crooked Way, Tidings of War, Rhovanion Rampager,
    // Great Ugly-Looking Goblin, Great Goblin: scripted in part 2 with lane T's goblin_army.)
    // Goblin Plate Mail: [needs:other] "then attach this Equipment to the amassed Army" (no effect knows which Army was amassed onto); the token exists now.
    // Azog, Moria's Ruin: [needs:other] "its controller amasses Goblins X": Effect::Amass is always the ability's controller's.
    // Mordor Trebuchet: [needs:other] "attack with one or more Goblins and/or Orcs" (YouAttackWithSubtype is one subtype; two would trigger twice) and sacrificing the created token at end of combat; ballistic_boulder exists.
    // Ultron the Annihilator: [needs:other] "another artifact is put into your graveyard from the battlefield or an artifact card is put into your graveyard from anywhere else" (no such trigger); robot_villain_2_2_artifact exists.
    // (Age of Ultron, Emperor Mihail II: scripted in part 2 with lane T's tokens.)
    // Creakwood Liege: [needs:other] "other black/green creatures you control get +1/+1" (no Scope for other creatures of a colour; LpPaYourCreaturesOfColor includes the source); worm_1_1_black_green exists.
    // On Wings of Gold: [needs:other] "creatures you control that are Zombies and/or tokens" (two statics would double a Zombie token); zombie_1_1_white exists.
    // Oni-Cult Anvil: [needs:other] "one or more artifacts you control leave the battlefield during your turn", once each turn (no such trigger); construct_1_1_artifact exists.
    // Re-checked, still not coverable by base pieces:
    // Cerebral Download: [needs:count] surveil X by artifacts you control (W3cADo has Scry, not Surveil); the order part is fine.
    // Swallowed by Leviathan: [needs:count] counter unless its controller pays {1} per card in your graveyard (no CounterUnlessPays per graveyard card).
    // Esper Origins // Summon: Esper Maduin: [needs:other] cast from a graveyard: return transformed with a finality counter; the surveil is fine.
    // Ultimecia, Time Sorceress // Ultimecia, Omnipotent: [needs:cost] pay {4}{U}{U}{B}{B} and exile eight graveyard cards to transform; the surveil is fine.
    // Wild Hypothesis: [needs:count] X +1/+1 counters on the created Fractal; the surveil is fine.
    // Spider-Man Noir: [needs:other][needs:count] "attacks alone" trigger that knows the creature; surveil X by its counters.
    // B'Elanna Torres, Scrapper: [needs:branch] reveal the top card, draw if an artifact, else two counters; the surveil is fine.
    // Gravebreaker Lamia: [needs:cost] spells cast from your graveyard only cost {1} less — W3cDSpells has FromGraveyardOrExile only.
    // (Temporal Fissure: scripted after pass 4; the old park was wrong, put_pending_copies asks each storm copy for a new target.)
    // Wrenn and Six: [needs:zone-cast] emblem granting retrace — W3cEGranted has no retrace.
    // The Final Days: [needs:token=2/2 B Horror][needs:count] X tokens by creature cards in your graveyard when cast from a graveyard.
    // Braids, Cabal Minion: [needs:other] W4cP3What has no "artifact, creature, or land".
    // Blech, Loafing Pest: [needs:counters] one counter per creature with any of five subtypes (CountersOnYourSubtype is one subtype).
    // Ashling's Command: [needs:other] 2 damage to each creature target player controls.
    // Armadillo Cloak: [needs:other] a granted DealsDamageAmount trigger would make the creature's controller gain, not the Aura's.
    // Requiem Monolith: [needs:choice][needs:multiplayer] granted dealt-damage draw works (W4cP2), but "that creature's controller may have this deal 1 damage to it" doesn't.
    // Quintessential Katana: [needs:other] no "deals combat damage" (to anything) trigger to grant.
    // Dropkick Bomber: [needs:other] as Quintessential Katana.
    // Sygg, Wanderwine Wisdom // Sygg, Wanderbrine Shield: [needs:other] granted "deals combat damage to a player or planeswalker" trigger; transform on payment.
    // Karn, Scion of Urza: [needs:counters] silver counters on exiled cards (the opponent's pick could be RevealThenPick).
    // Elemental Teachings: [needs:choice] opponent splits a land search onto the battlefield.
    // Memories Returning: [needs:choice][needs:multiplayer] alternating picks with a chosen opponent.
    // Rootweaver Druid: [needs:multiplayer][needs:choice] each opponent's optional search split between two controllers.
    // Mister Hyde, Monster Within: [needs:counters] remove a counter of your choice from a creature you control as a resolution, not a cost (W3cPRemoveCounter is cost-only).
    // Orcish Medicine: [needs:choice] "your choice of lifelink or indestructible" at resolution.
    // Warbeast of Gorgoroth: [needs:other] no "another creature you control with power 4 or greater dies" trigger.
    // Doomskar Warrior: [needs:count] look at that many cards (the damage dealt); backup is fine.
    // Summon: Magus Sisters: [needs:other] random-mode Saga chapters with a fight "up to one" and a shield counter — untried; left for a later sweep.
    // Supper for Spiders: [needs:other] opponents' creature cards that died this turn, returned as Food artifacts.
    // Copies cluster (Iron Man Bleeding Edge, Spinerock Tyrant, Ardyn, Kaya Intangible Slayer, The Jolly Balloon Man, Panoptic Mirror, Grub): earlier copy parks stand (w3c_c has no matching rider).
    for name in bolt_cards::scripts::W5_R_SCRIPTED {
        supported(name);
    }
}

#[test]
fn festergloom_shrinks_only_nonblack_creatures() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let f = hand(&mut g, 0, "Festergloom");
    cast_with(&mut g, f, first);
    assert_eq!(zone(&g, elf), Zone::Graveyard);
    assert_eq!((g.power(bears), g.toughness(bears)), (1, 1));
    assert_eq!((g.power(ghoul), g.toughness(ghoul)), (2, 2));
}

#[test]
fn slash_the_ranks_spares_commanders() {
    let mut g = game_n(4);
    let commander = put(&mut g, 2, "Grizzly Bears");
    g.commanders[2] = Some(commander);
    let bears = put(&mut g, 3, "Grizzly Bears");
    let jace = put(&mut g, 1, "Jace Beleren");
    let ring = put(&mut g, 1, "Sol Ring");
    let s = hand(&mut g, 0, "Slash the Ranks");
    cast_with(&mut g, s, first);
    assert_eq!(zone(&g, commander), Zone::Battlefield);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, jace), Zone::Graveyard);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
}

#[test]
fn copperhorn_scout_untaps_the_others_when_it_attacks() {
    let mut g = game2();
    let scout = put(&mut g, 0, "Copperhorn Scout");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    g.objects[theirs.0 as usize].tapped = true;
    declare(&mut g, &[scout]);
    settle(&mut g);
    assert!(!g.obj(bears).tapped);
    assert!(g.obj(scout).tapped, "not itself");
    assert!(g.obj(theirs).tapped, "only yours");
}

#[test]
fn vicious_rivalry_destroys_mana_value_x_or_less() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let stone = put(&mut g, 1, "Mind Stone");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dreadmaw = put(&mut g, 1, "Colossal Dreadmaw");
    let plains = put(&mut g, 1, "Plains");
    let v = hand(&mut g, 0, "Vicious Rivalry");
    assert!(g.legal_actions().contains(&Action::CastX(v, 30)));
    act(&mut g, Action::CastX(v, 2));
    settle(&mut g);
    assert_eq!(g.players[0].life, 38);
    for x in [ring, stone, bears] {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    for x in [dreadmaw, plains] {
        assert_eq!(zone(&g, x), Zone::Battlefield);
    }
}

#[test]
fn notion_rain_orders_the_kept_cards_draws_two_and_hurts() {
    let mut g = game2();
    on_top(&mut g, 0, "Plains");
    let y = on_top(&mut g, 0, "Grizzly Bears");
    let z = on_top(&mut g, 0, "Llanowar Elves");
    let n = hand(&mut g, 0, "Notion Rain");
    act(&mut g, Action::Cast(n));
    let mut ordered = false;
    run(&mut g, |g| {
        if asked(g, |d| matches!(d, Decision::ScryOrder { .. })) {
            ordered = true;
            assert_eq!(picks(g).len(), 2);
            return Action::Pick(y);
        }
        no_or_first(g)
    });
    assert!(ordered, "two kept: their order is asked");
    assert!(g.players[0].hand.contains(&y) && g.players[0].hand.contains(&z));
    assert_eq!(g.players[0].life, 38);
}

#[test]
fn valkyrie_aerial_unit_surveils_two_on_entering() {
    let mut g = game2();
    let keep = on_top(&mut g, 0, "Grizzly Bears");
    let bin = on_top(&mut g, 0, "Llanowar Elves");
    let v = hand(&mut g, 0, "Valkyrie Aerial Unit");
    act(&mut g, Action::Cast(v));
    run(&mut g, |g| {
        if let Some(Decision::Surveil { cards }) = &g.decision {
            return if cards[0] == bin { Action::Yes } else { Action::No };
        }
        first(g)
    });
    assert_eq!(zone(&g, bin), Zone::Graveyard);
    assert_eq!(g.players[0].library.last(), Some(&keep));
    assert!(g.keywords(v).has(Keywords::FLYING));
}

#[test]
fn ruthless_knave_makes_treasures_and_sacrifices_the_three_picked() {
    let mut g = game2();
    let knave = put(&mut g, 0, "Ruthless Knave");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(knave, 0, bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    let mut t = tokens(&g, 0, "Treasure");
    assert_eq!(t.len(), 2);
    t.push(token(&mut g, 0, "Treasure"));
    t.push(token(&mut g, 0, "Treasure"));
    let before = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(knave, 1, t[0]));
    for k in [2, 3] {
        assert!(asked(&g, |d| matches!(d, Decision::PayWithObjects { .. })));
        assert!(!picks(&g).contains(&t[0]));
        act(&mut g, Action::Pick(t[k]));
    }
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure"), [t[1]]);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn pompous_battlemage_enters_prepared_and_its_act_counts_for_prowess() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Pompous Battlemage // Improvised Act");
    cast_with(&mut g, b, first);
    assert!(g.is_prepared(b));
    hand(&mut g, 0, "Plains");
    act(&mut g, Action::CastOmen(b));
    assert!(!g.is_prepared(b));
    run(&mut g, yes_or_first);
    assert_eq!(
        (g.power(b), g.toughness(b)),
        (2, 2),
        "prowess: a noncreature spell"
    );
}

#[test]
fn abigale_prepares_on_a_creature_spell_but_not_on_her_stanza() {
    let mut g = game2();
    let a = put(&mut g, 0, "Abigale, Poet Laureate // Heroic Stanza");
    assert!(!g.is_prepared(a));
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert!(g.is_prepared(a));
    act(&mut g, Action::CastOmen(a));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
    assert!(!g.is_prepared(a), "the copy is a sorcery, not a creature spell");
}

#[test]
fn kirol_prepares_when_cards_leave_your_graveyard_and_punches() {
    for name in ["Kirol, History Buff", "Kirol, History Buff // Pack a Punch"] {
        let mut g = game2();
        let k = put(&mut g, 0, name);
        let bears = put(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, 0, "Llanowar Elves");
        let bog = hand(&mut g, 0, "Bojuka Bog");
        act(&mut g, Action::PlayLand(bog));
        run(&mut g, pick(vec![Target::Player(0)]));
        assert!(g.is_prepared(k), "{name}");
        let library = g.players[0].library.len();
        act(&mut g, Action::CastOmen(k));
        run(&mut g, pick(vec![Target::Object(bears)]));
        assert_eq!(g.players[0].library.len(), library - 1, "mills a card");
        assert_eq!(g.obj(bears).counters, 2);
        assert!(g.keywords(bears).has(Keywords::TRAMPLE));
        assert!(
            !g.is_prepared(k),
            "the copy ceasing to exist isn't a card leaving"
        );
    }
}

#[test]
fn pigment_wranglers_palette_copies_the_next_instant() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Pigment Wrangler // Striking Palette");
    cast_with(&mut g, w, first);
    assert!(g.is_prepared(w));
    act(&mut g, Action::CastOmen(w));
    settle(&mut g);
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(1))) {
            Action::Target(Target::Player(1))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.players[1].life, 34);
}

#[test]
fn sanar_makes_a_treasure_only_after_an_instant_or_sorcery_and_its_idea_counts() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Sanar, Unfinished Genius // Wild Idea");
    cast_with(&mut g, s, first);
    g.objects[s.0 as usize].since_turn = 0;
    assert!(g.is_prepared(s));
    assert!(!g.legal_actions().contains(&Action::Activate(s, 0)));
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::CastOmen(s));
    run(&mut g, |g| {
        if picks(g).contains(&bolt) {
            Action::Pick(bolt)
        } else {
            first(g)
        }
    });
    assert!(g.players[0].hand.contains(&bolt));
    assert!(g.legal_actions().contains(&Action::Activate(s, 0)));
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

/// Two Orc Armies for seat 0, a +1/+1 counter on each (a 0/0 would die): the next amass asks which one.
fn two_armies(g: &mut Game) -> [ObjId; 2] {
    [0, 1].map(|_| {
        let a = token(g, 0, "Orc Army");
        g.objects[a.0 as usize].counters = 1;
        a
    })
}

/// Answers the Army question with `army` (and asserts it was asked), the first legal answer to the rest.
fn army_pick(army: ObjId, asked_it: &mut bool) -> impl FnMut(&Game) -> Action + '_ {
    move |g: &Game| {
        if asked(g, |d| matches!(d, Decision::W3cPAmassArmy { .. })) {
            *asked_it = true;
            return Action::Pick(army);
        }
        first(g)
    }
}

#[test]
fn mordor_muster_draws_loses_and_amasses_on_the_army_picked() {
    let mut g = game2();
    let a = two_armies(&mut g);
    let before = hand_len(&g, 0);
    let m = hand(&mut g, 0, "Mordor Muster");
    let mut was = false;
    cast_with(&mut g, m, army_pick(a[1], &mut was));
    assert!(was);
    assert_eq!((g.obj(a[0]).counters, g.obj(a[1]).counters), (1, 2));
    assert_eq!(hand_len(&g, 0), before + 1, "drew one");
    assert_eq!(g.players[0].life, 39);
}

#[test]
fn mordor_muster_with_no_army_makes_an_orc_army() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Mordor Muster");
    cast_with(&mut g, m, first);
    let army = tokens(&g, 0, "Orc Army");
    assert_eq!(army.len(), 1);
    assert_eq!(g.obj(army[0]).counters, 1);
    assert!(g.has_subtype(army[0], "Orc"));
}

#[test]
fn saruman_the_white_amasses_two_on_the_second_spell() {
    let mut g = game2();
    put(&mut g, 0, "Saruman the White");
    let a = two_armies(&mut g);
    let one = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, one, first);
    assert_eq!(g.obj(a[0]).counters + g.obj(a[1]).counters, 2);
    let two = hand(&mut g, 0, "Llanowar Elves");
    let mut was = false;
    cast_with(&mut g, two, army_pick(a[1], &mut was));
    assert!(was);
    assert_eq!((g.obj(a[0]).counters, g.obj(a[1]).counters), (1, 3));
}

#[test]
fn the_torment_of_gollum_strips_a_non_adjacent_opponent_and_amasses() {
    let mut g = game_n(4);
    let a = two_armies(&mut g);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    let land = hand(&mut g, 2, "Plains");
    let t = hand(&mut g, 0, "The Torment of Gollum");
    act(&mut g, Action::Cast(t));
    let mut was = false;
    run(&mut g, |g| {
        if asked(g, |d| matches!(d, Decision::W3cPAmassArmy { .. })) {
            was = true;
            return Action::Pick(a[0]);
        }
        let l = g.legal_actions();
        for want in [Action::Target(Target::Player(2)), Action::Pick(bolt)] {
            if l.contains(&want) {
                assert!(!l.contains(&Action::Pick(land)), "nonland only");
                return want;
            }
        }
        l[0]
    });
    assert!(was);
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
    assert_eq!(zone(&g, land), Zone::Hand);
    assert_eq!((g.obj(a[0]).counters, g.obj(a[1]).counters), (3, 1));
}

#[test]
fn sarumans_trickery_counters_and_amasses() {
    let mut g = game2();
    let a = two_armies(&mut g);
    let b = bolt_at(&mut g, 1);
    let t = hand(&mut g, 0, "Saruman's Trickery");
    act(&mut g, Action::Cast(t));
    act(&mut g, Action::Target(obj(b)));
    let mut was = false;
    run(&mut g, army_pick(a[1], &mut was));
    assert!(was);
    assert_eq!(g.players[1].life, 40);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(g.obj(a[1]).counters, 2);
}

#[test]
fn gothmog_amasses_and_gives_creature_tokens_deathtouch() {
    let mut g = game2();
    let a = two_armies(&mut g);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let gm = hand(&mut g, 0, "Gothmog, Morgul Lieutenant");
    let mut was = false;
    cast_with(&mut g, gm, army_pick(a[0], &mut was));
    assert!(was);
    assert_eq!(g.obj(a[0]).counters, 2);
    assert!(g.keywords(a[1]).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(bears).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(gm).has(Keywords::DEATHTOUCH));
}

#[test]
fn warg_rider_amasses_at_combat_and_lends_menace() {
    let mut g = game2();
    let w = put(&mut g, 0, "Warg Rider");
    let a = two_armies(&mut g);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let mut was = false;
    let mut f = army_pick(a[1], &mut was);
    while g.step != Step::BeginCombat
        || !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_))
    {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(&g),
        };
        act(&mut g, a);
    }
    drop(f);
    assert!(was);
    assert_eq!(g.obj(a[1]).counters, 3);
    assert!(g.keywords(w).has(Keywords::MENACE));
    assert!(g.keywords(a[0]).has(Keywords::MENACE), "an Orc Army");
    assert!(!g.keywords(bears).has(Keywords::MENACE));
}

#[test]
fn call_to_the_grave_makes_the_upkeep_player_sacrifice_a_non_zombie() {
    let mut g = game_n(4);
    put(&mut g, 0, "Call to the Grave");
    let one = put(&mut g, 1, "Grizzly Bears");
    let two = put(&mut g, 2, "Grizzly Bears");
    let ghoul = put(&mut g, 2, "Hungry Ghoul");
    let three = put(&mut g, 3, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, one), Zone::Graveyard);
    assert_eq!(zone(&g, two), Zone::Battlefield, "not seat 2's upkeep yet");
    turn_of(&mut g, 5, 2);
    assert_eq!(
        zone(&g, two),
        Zone::Graveyard,
        "the non-adjacent seat on its own upkeep"
    );
    assert_eq!(zone(&g, ghoul), Zone::Battlefield, "a Zombie");
    assert_eq!(zone(&g, three), Zone::Battlefield);
}

#[test]
fn call_to_the_grave_goes_once_no_creatures_are_left() {
    let mut g = game2();
    let c = put(&mut g, 0, "Call to the Grave");
    let mut kept = g.clone();
    put(&mut kept, 1, "Hungry Ghoul");
    turn_of(&mut kept, 4, 1);
    assert_eq!(zone(&kept, c), Zone::Battlefield);
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn danitha_casts_one_equipment_from_the_graveyard_each_of_your_turns() {
    let mut g = game2();
    put(&mut g, 0, "Danitha, New Benalia's Light");
    let boots = graveyard(&mut g, 0, "Swiftfoot Boots");
    let bones = graveyard(&mut g, 0, "Bonesplitter");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let way = |g: &Game, c: ObjId| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
    };
    assert!(way(&g, bears).is_none(), "not a creature");
    let a = way(&g, boots).expect("an Equipment");
    act(&mut g, a);
    act(&mut g, Action::Cast(boots));
    settle(&mut g);
    assert_eq!(zone(&g, boots), Zone::Battlefield);
    assert!(way(&g, bones).is_none(), "once each turn");
    turn_of(&mut g, 4, 1);
    assert!(way(&g, bones).is_none(), "only on your turns");
    turn_of(&mut g, 5, 0);
    assert!(way(&g, bones).is_some());
}

/// Answers a surveil keeping both, records that their order was asked; the first legal answer to the rest.
fn keep_and_order(ordered: &mut bool) -> impl FnMut(&Game) -> Action + '_ {
    move |g: &Game| {
        if asked(g, |d| matches!(d, Decision::ScryOrder { .. })) {
            *ordered = true;
            return Action::Pick(picks(g)[1]);
        }
        if matches!(g.decision, Some(Decision::Surveil { .. })) {
            return Action::No;
        }
        first(g)
    }
}

/// `p`'s top two library cards (the top last).
fn top_two(g: &mut Game, p: usize) -> [ObjId; 2] {
    [on_top(g, p, "Grizzly Bears"), on_top(g, p, "Llanowar Elves")]
}

/// Casts `name` from seat 0's hand keeping both surveilled cards, and checks their order was asked and is the
/// one picked (the second offered on top).
fn surveil_order_on_cast(name: &str) -> (Game, ObjId) {
    let mut g = game2();
    top_two(&mut g, 0);
    let c = hand(&mut g, 0, name);
    act(&mut g, Action::Cast(c));
    let mut ordered = false;
    run(&mut g, keep_and_order(&mut ordered));
    assert!(ordered, "{name}: the order of two kept cards is asked");
    (g, c)
}

#[test]
fn aim_synthoids_and_wreckage_wickerfolk_surveil_two_in_order() {
    for name in ["A.I.M. Synthoids", "Wreckage Wickerfolk"] {
        let (g, c) = surveil_order_on_cast(name);
        assert_eq!(zone(&g, c), Zone::Battlefield);
    }
}

#[test]
fn textbook_tabulator_surveils_and_increments() {
    let (mut g, t) = surveil_order_on_cast("Textbook Tabulator");
    let s = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, s, first);
    assert_eq!(g.obj(t).counters, 1, "two mana spent, more than its power 0");
}

#[test]
fn starbreach_whale_surveils_and_can_warp() {
    let (_, w) = surveil_order_on_cast("Starbreach Whale");
    let mut g = game2();
    let w2 = hand(&mut g, 0, "Starbreach Whale");
    assert!(g.legal_actions().contains(&Action::CastAlternative(w2)), "warp");
    let _ = w;
}

#[test]
fn unwelcome_sprite_surveils_only_for_spells_on_an_opponents_turn() {
    let mut g = game_n(4);
    put(&mut g, 0, "Unwelcome Sprite");
    let lib = g.players[0].library.len();
    let mine = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(mine));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(g.players[0].library.len(), lib, "my own turn: nothing");
    turn_of(&mut g, 5, 2);
    top_two(&mut g, 0);
    let b = hand(&mut g, 0, "Lightning Bolt");
    // Seat 2 passes priority to us in its main phase.
    act(&mut g, Action::PassPriority);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Player(2)));
    let mut ordered = false;
    run(&mut g, keep_and_order(&mut ordered));
    assert!(ordered, "seat 2's turn: surveil 2");
    assert_eq!(g.players[2].life, 34);
}

#[test]
fn rogue_artificial_intelligence_gains_or_surveils() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Rogue Artificial Intelligence");
    act(&mut g, Action::Cast(r));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(0)) {
            Action::Mode(0)
        } else {
            l[0]
        }
    });
    assert_eq!(g.players[0].life, 43);
    let mut g = game2();
    top_two(&mut g, 0);
    let r = hand(&mut g, 0, "Rogue Artificial Intelligence");
    act(&mut g, Action::Cast(r));
    let mut ordered = false;
    let mut f = keep_and_order(&mut ordered);
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else {
            f(g)
        }
    });
    drop(f);
    assert!(ordered);
    let mut g = game2();
    let r = hand(&mut g, 0, "Rogue Artificial Intelligence");
    assert!(
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Activate(x, _) if *x == r)),
        "landcycling"
    );
}

#[test]
fn lore_makes_a_creature_unblockable_or_surveils() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "Lore, Positronic Provocateur");
    act(&mut g, Action::Cast(l));
    run(&mut g, |g| {
        let l = g.legal_actions();
        for a in [Action::Mode(0), Action::Target(obj(bears))] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.power(bears), 3);
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
    let mut g = game2();
    top_two(&mut g, 0);
    let l = hand(&mut g, 0, "Lore, Positronic Provocateur");
    act(&mut g, Action::Cast(l));
    let mut ordered = false;
    let mut f = keep_and_order(&mut ordered);
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else {
            f(g)
        }
    });
    drop(f);
    assert!(ordered);
}

#[test]
fn muses_encouragement_makes_a_flying_elemental_and_surveils() {
    let (g, _) = surveil_order_on_cast("Muse's Encouragement");
    let e = tokens(&g, 0, "Elemental");
    assert_eq!(e.len(), 1);
    assert_eq!((g.power(e[0]), g.toughness(e[0])), (3, 3));
    assert!(g.keywords(e[0]).has(Keywords::FLYING));
}

#[test]
fn grim_bauble_shrinks_an_opponents_creature_and_sacrifices_to_surveil() {
    let mut g = game_n(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let mine = put(&mut g, 0, "Llanowar Elves");
    let b = hand(&mut g, 0, "Grim Bauble");
    act(&mut g, Action::Cast(b));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        let t = object_targets(g);
        if !t.is_empty() {
            offered = t;
            return Action::Target(obj(theirs));
        }
        first(g)
    });
    assert!(!offered.contains(&mine), "an opponent's creature only");
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    g.objects[b.0 as usize].since_turn = 0;
    top_two(&mut g, 0);
    act(&mut g, Action::Activate(b, 0));
    let mut ordered = false;
    run(&mut g, keep_and_order(&mut ordered));
    assert!(ordered);
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn test_of_priorities_surveils_and_draws_or_blinks() {
    let mut g = game2();
    top_two(&mut g, 0);
    let t = hand(&mut g, 0, "Test of Priorities");
    let before = hand_len(&g, 0);
    act(&mut g, Action::CastModal(t, 0));
    let mut ordered = false;
    run(&mut g, keep_and_order(&mut ordered));
    assert!(ordered);
    assert_eq!(hand_len(&g, 0), before);
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Test of Priorities");
    act(&mut g, Action::CastModal(t, 1));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(zone(&g, bears), Zone::Exile);
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    let back = named(&g, 0, "Grizzly Bears");
    assert_eq!(back.len(), 1, "back at the end step");
}

#[test]
fn emergency_holographic_crew_returns_a_spacecraft_or_surveils() {
    let mut g = game2();
    let ship = graveyard(&mut g, 0, "Wurmwall Sweeper");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Emergency Holographic Crew");
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(0)) {
            return Action::Mode(0);
        }
        let t = object_targets(g);
        if !t.is_empty() {
            offered = t;
            return Action::Target(obj(ship));
        }
        l[0]
    });
    assert!(!offered.contains(&bears), "a Spacecraft card only");
    assert_eq!(zone(&g, ship), Zone::Hand);
    let mut g = game2();
    top_two(&mut g, 0);
    let c = hand(&mut g, 0, "Emergency Holographic Crew");
    act(&mut g, Action::Cast(c));
    let mut ordered = false;
    let mut f = keep_and_order(&mut ordered);
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else {
            f(g)
        }
    });
    drop(f);
    assert!(ordered);
}

#[test]
fn wurmwall_sweeper_surveils_and_flies_once_stationed_to_four() {
    let (mut g, w) = surveil_order_on_cast("Wurmwall Sweeper");
    assert!(!g.types_of(w).creature);
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::ActivateWith(w, 0, big));
    settle(&mut g);
    assert!(g.obj(big).tapped);
    assert!(g.types_of(w).creature, "six charge counters");
    assert!(g.keywords(w).has(Keywords::FLYING));
}

#[test]
fn book_of_mazarbul_amasses_one_then_two_then_pumps() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Book of Mazarbul");
    cast_with(&mut g, b, first);
    let army = tokens(&g, 0, "Orc Army");
    assert_eq!(army.len(), 1);
    assert_eq!(g.obj(army[0]).counters, 1);
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(army[0]).counters, 3);
    let bears = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 7, 0);
    assert_eq!(g.power(bears), 3);
    assert!(g.keywords(bears).has(Keywords::MENACE));
    assert_eq!(g.power(army[0]), 4);
}

#[test]
fn easterling_vanguard_amasses_when_it_dies() {
    let mut g = game2();
    let v = put(&mut g, 0, "Easterling Vanguard");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    run(&mut g, pick(vec![Target::Object(v)]));
    assert_eq!(zone(&g, v), Zone::Graveyard);
    let army = tokens(&g, 0, "Orc Army");
    assert_eq!(army.len(), 1);
    assert_eq!(g.obj(army[0]).counters, 1);
}

#[test]
fn angrath_gives_menace_and_amasses_zombies() {
    let mut g = game2();
    let a = put(&mut g, 0, "Angrath, Captain of Chaos");
    g.objects[a.0 as usize].loyalty = 5;
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(bears).has(Keywords::MENACE));
    assert!(!g.keywords(theirs).has(Keywords::MENACE));
    act(&mut g, Action::Loyalty(a, 0));
    settle(&mut g);
    let army = g
        .permanents(0)
        .filter(|&x| g.is_token(x) && g.has_subtype(x, "Army"))
        .collect::<Vec<_>>();
    assert_eq!(army.len(), 1);
    assert_eq!(g.obj(army[0]).counters, 2);
    assert!(g.has_subtype(army[0], "Zombie"));
}

#[test]
fn cult_of_skaro_does_one_random_mode_when_it_attacks() {
    let mut seen = [false; 4];
    for seed in 0..40u64 {
        let mut g = multi(4);
        g.w3cg_seed(seed);
        let cult = put(&mut g, 0, "Cult of Skaro");
        let hand0 = hand_len(&g, 0);
        attack_seat(&mut g, &[cult], 2);
        let counters = g.obj(cult).counters == 1;
        let drew = hand_len(&g, 0) == hand0 + 2;
        let dalek = !tokens(&g, 0, "Dalek").is_empty();
        let lost = (1..4).all(|q| g.players[q].life == 36 - 4 * (q == 2) as i32);
        let done = [counters, drew, dalek, lost];
        assert_eq!(done.iter().filter(|&&x| x).count(), 1, "seed {seed}: {done:?}");
        for k in 0..4 {
            seen[k] |= done[k];
        }
    }
    assert!(seen.iter().all(|&x| x), "every mode comes up: {seen:?}");
}

#[test]
fn archpriest_backs_up_with_deathtouch_and_the_reanimating_hit() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dead = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let a = hand(&mut g, 0, "Archpriest of Shadows");
    act(&mut g, Action::Cast(a));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
    assert!(g.keywords(bears).has(Keywords::DEATHTOUCH));
    // The backed creature hits the non-adjacent seat: its gained trigger returns the card.
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::AttackPlayer(bears, 2));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::ChooseTarget(_) if object_targets(&g).contains(&dead) => Action::Target(obj(dead)),
            _ => match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => first(&g),
            },
        };
        act(&mut g, a);
    }
    assert_eq!(g.players[2].life, 37);
    assert_eq!(zone(&g, dead), Zone::Battlefield);
    assert!(g.keywords(a).has(Keywords::DEATHTOUCH));
}

/// Casts `name` (it enters with -1/-1 counters), adds a stun counter, activates ability 0 and answers
/// the kind of counter with the stun counter; returns the game and the card, the -1/-1 counters kept.
fn remove_the_stun_counter(name: &str, target: Option<ObjId>, g: &mut Game) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, first);
    let minus = g.obj(c).counters;
    assert!(minus < 0, "{name} enters with -1/-1 counters");
    g.objects[c.0 as usize].stun = 1;
    act(g, Action::Activate(c, 0));
    let mut asked_kind = false;
    run(g, |g| {
        if let Some(Decision::W3cPRemoveCounter { kinds, .. }) = &g.decision {
            asked_kind = true;
            assert!(kinds.len() >= 2);
            return Action::Mode(2);
        }
        if let Some(t) = target {
            if object_targets(g).contains(&t) {
                return Action::Target(obj(t));
            }
        }
        first(g)
    });
    assert!(asked_kind, "{name}: which kind of counter is asked");
    assert_eq!(g.obj(c).stun, 0);
    assert_eq!(g.obj(c).counters, minus, "the -1/-1 counters stay");
    c
}

#[test]
fn burdened_stoneback_removes_the_counter_picked_for_indestructible() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let s = remove_the_stun_counter("Burdened Stoneback", Some(bears), &mut g);
    assert_eq!(g.obj(s).counters, -2);
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn moonlit_lamenter_removes_the_counter_picked_to_draw() {
    let mut g = game2();
    let before = hand_len(&g, 0);
    let m = remove_the_stun_counter("Moonlit Lamenter", None, &mut g);
    assert_eq!(g.obj(m).counters, -1);
    assert_eq!(hand_len(&g, 0), before + 1, "one drawn");
}

#[test]
fn hovel_hurler_removes_the_counter_picked_to_lift_another() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let h = remove_the_stun_counter("Hovel Hurler", Some(bears), &mut g);
    assert_eq!(g.obj(h).counters, -2);
    assert_eq!(g.power(bears), 3);
    assert!(g.keywords(bears).has(Keywords::FLYING));
}

#[test]
fn double_major_copies_a_legendary_creature_spell_as_a_nonlegendary_token() {
    let mut g = game2();
    let lyra = hand(&mut g, 0, "Lyra Dawnbringer");
    act(&mut g, Action::Cast(lyra));
    let d = hand(&mut g, 0, "Double Major");
    act(&mut g, Action::Cast(d));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(lyra))) {
            Action::Target(obj(lyra))
        } else {
            no_or_first(g)
        }
    });
    let both = named(&g, 0, "Lyra Dawnbringer");
    assert_eq!(both.len(), 2, "the legend rule doesn't apply");
    let token = both
        .iter()
        .copied()
        .find(|&x| g.is_token(x))
        .expect("a token copy");
    assert!(!g.types_of(token).legendary);
    assert!(g.types_of(lyra).legendary);
}

// ---- Part 2: the Goblin Army ----

fn goblin_army(g: &Game, p: usize) -> ObjId {
    let a = tokens(g, p, "Goblin Army");
    assert_eq!(a.len(), 1, "one Goblin Army");
    a[0]
}

#[test]
fn bothersome_noisemaker_amasses_goblins_on_noncreature_spells_only() {
    let mut g = game2();
    put(&mut g, 0, "Bothersome Noisemaker");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert!(tokens(&g, 0, "Goblin Army").is_empty());
    bolt_at(&mut g, 1);
    settle(&mut g);
    let army = goblin_army(&g, 0);
    assert_eq!(g.obj(army).counters, 1);
    assert!(g.has_subtype(army, "Goblin") && g.has_subtype(army, "Army"));
    assert!(g.types_of(army).creature);
    assert_eq!(g.def_of(army).colors, [false, false, true, false, false], "black");
    assert_eq!((g.def_of(army).power, g.def_of(army).toughness), (0, 0));
}

#[test]
fn bothersome_noisemaker_asks_which_army_and_it_becomes_a_goblin() {
    let mut g = game2();
    put(&mut g, 0, "Bothersome Noisemaker");
    let a = two_armies(&mut g);
    bolt_at(&mut g, 1);
    let mut was = false;
    run(&mut g, army_pick(a[1], &mut was));
    assert!(was);
    assert_eq!((g.obj(a[0]).counters, g.obj(a[1]).counters), (1, 2));
    assert!(g.has_subtype(a[1], "Goblin"));
    assert!(!g.has_subtype(a[0], "Goblin"));
    assert!(tokens(&g, 0, "Goblin Army").is_empty());
}

#[test]
fn down_down_to_goblin_town_discards_amasses_and_drains_a_non_adjacent_opponent() {
    let mut g = game_n(4);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    let land = hand(&mut g, 2, "Plains");
    let s = hand(&mut g, 0, "Down, Down to Goblin-town");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g| {
        let l = g.legal_actions();
        for want in [Action::Target(Target::Player(2)), Action::Pick(bolt)] {
            if l.contains(&want) {
                assert!(!l.contains(&Action::Pick(land)), "nonland only");
                return want;
            }
        }
        l[0]
    });
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
    assert_eq!(zone(&g, land), Zone::Hand);
    turn_of(&mut g, 7, 0);
    assert_eq!(g.obj(goblin_army(&g, 0)).counters, 1);
    for turn in [11, 15] {
        advance(&mut g, |g| {
            g.turn == turn && matches!(g.pending, Pending::ChooseTarget(_))
        });
        run(&mut g, pick(vec![Target::Player(2)]));
    }
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
    assert_eq!(zone(&g, s), Zone::Graveyard, "sacrificed after IV");
}

#[test]
fn along_the_crooked_way_returns_a_creature_amasses_and_lends_menace() {
    let mut g = game2();
    let gy = graveyard(&mut g, 0, "Grizzly Bears");
    let acw = hand(&mut g, 0, "Along the Crooked Way");
    act(&mut g, Action::Cast(acw));
    run(&mut g, pick(vec![Target::Object(gy)]));
    assert_eq!(zone(&g, gy), Zone::Hand);
    let army = goblin_army(&g, 0);
    assert_eq!(
        g.obj(army).counters,
        1,
        "the returned creature card left the graveyard"
    );
    let orc = token(&mut g, 0, "Orc Army");
    g.objects[orc.0 as usize].counters = 1;
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(acw, 0));
    settle(&mut g);
    assert!(g.keywords(army).has(Keywords::MENACE));
    assert!(g.keywords(orc).has(Keywords::MENACE));
    assert!(!g.keywords(bears).has(Keywords::MENACE));
}

#[test]
fn tidings_of_war_amasses_one_or_three_from_the_graveyard() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Tidings of War");
    cast_with(&mut g, t, first);
    let army = goblin_army(&g, 0);
    assert_eq!(g.obj(army).counters, 1);
    assert_eq!(zone(&g, t), Zone::Graveyard);
    act(&mut g, Action::CastFlashback(t));
    settle(&mut g);
    assert_eq!(g.obj(army).counters, 4);
    assert_eq!(zone(&g, t), Zone::Exile);
}

#[test]
fn rhovanion_rampager_eats_another_for_counters_and_amasses_its_power_on_death() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rhovanion Rampager");
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[r]);
    let mut asked_it = false;
    run(&mut g, |g| {
        if picks(g).contains(&bears) {
            asked_it = true;
            return Action::Pick(bears);
        }
        first(g)
    });
    assert!(asked_it);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(g.obj(r).counters, 2);
    assert_eq!(g.power(r), 5);
    while g.step != Step::Main2 {
        step(&mut g);
    }
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    run(&mut g, pick(vec![Target::Object(r)]));
    assert_eq!(zone(&g, r), Zone::Battlefield, "5/4 now");
    // The base 3/2 dies to a Bolt: amass Goblins 3.
    let r2 = put(&mut g, 0, "Rhovanion Rampager");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    run(&mut g, pick(vec![Target::Object(r2)]));
    assert_eq!(zone(&g, r2), Zone::Graveyard);
    assert_eq!(g.obj(goblin_army(&g, 0)).counters, 3);
}

#[test]
fn rhovanion_rampager_may_decline_the_sacrifice() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rhovanion Rampager");
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[r]);
    run(&mut g, no_or_first);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.obj(r).counters, 0);
}

#[test]
fn great_ugly_looking_goblin_claps_for_an_army_then_lends_menace_to_countered_creatures() {
    let mut g = game2();
    let gob = hand(&mut g, 0, "Great Ugly-Looking Goblin // Clap! Snap!");
    act(&mut g, Action::CastOmen(gob));
    settle(&mut g);
    let army = goblin_army(&g, 0);
    assert_eq!(g.obj(army).counters, 2);
    assert_eq!(zone(&g, gob), Zone::Exile, "on an adventure");
    assert!(!g.keywords(army).has(Keywords::MENACE));
    act(&mut g, Action::Cast(gob));
    settle(&mut g);
    assert_eq!(zone(&g, gob), Zone::Battlefield);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].counters = 1;
    assert!(g.keywords(army).has(Keywords::MENACE));
    assert!(!g.keywords(bears).has(Keywords::MENACE));
    assert!(!g.keywords(theirs).has(Keywords::MENACE));
}

#[test]
fn great_goblin_amasses_three_on_entering_and_attacking_and_tramples_armies() {
    let mut g = game2();
    let gg = hand(&mut g, 0, "Great Goblin, Foul-Hearted");
    cast_with(&mut g, gg, first);
    let army = goblin_army(&g, 0);
    assert_eq!(g.obj(army).counters, 3);
    assert!(g.keywords(army).has(Keywords::TRAMPLE));
    assert!(!g.keywords(gg).has(Keywords::TRAMPLE));
    let orc = token(&mut g, 1, "Orc Army");
    g.objects[orc.0 as usize].counters = 1;
    assert!(!g.keywords(orc).has(Keywords::TRAMPLE), "yours only");
    let mut g = game2();
    let gg = put(&mut g, 0, "Great Goblin, Foul-Hearted");
    attack(&mut g, &[gg]);
    assert_eq!(g.obj(goblin_army(&g, 0)).counters, 3, "attacking amasses too");
}

#[test]
fn gathering_of_darkness_returns_up_to_one_and_amasses_three() {
    let mut g = game2();
    let gy = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gathering of Darkness");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![Target::Object(gy)]));
    assert_eq!(zone(&g, gy), Zone::Hand);
    assert_eq!(g.obj(goblin_army(&g, 0)).counters, 3);
    let c = hand(&mut g, 0, "Gathering of Darkness");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(goblin_army(&g, 0)).counters, 6, "no target: still amasses");
}

#[test]
fn misty_mountains_raider_amasses_two_whenever_you_attack() {
    let mut g = game2();
    let m = put(&mut g, 0, "Misty Mountains Raider");
    attack(&mut g, &[m]);
    assert_eq!(g.obj(goblin_army(&g, 0)).counters, 2);
}

#[test]
fn fearsome_goblin_pair_amasses_four_when_it_dies() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fearsome Goblin Pair");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    run(&mut g, pick(vec![Target::Object(f)]));
    assert_eq!(zone(&g, f), Zone::Graveyard);
    assert_eq!(g.obj(goblin_army(&g, 0)).counters, 4);
}

#[test]
fn rage_into_the_valley_draws_loses_and_amasses_two() {
    let mut g = game2();
    let before = hand_len(&g, 0);
    let r = hand(&mut g, 0, "Rage into the Valley");
    cast_with(&mut g, r, first);
    assert_eq!(hand_len(&g, 0), before + 1);
    assert_eq!(g.players[0].life, 39);
    assert_eq!(g.obj(goblin_army(&g, 0)).counters, 2);
}

#[test]
fn goblin_town_flunkies_has_haste_and_amasses_one() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Goblin-town Flunkies");
    cast_with(&mut g, f, first);
    assert!(g.keywords(f).has(Keywords::HASTE));
    assert_eq!(g.obj(goblin_army(&g, 0)).counters, 1);
}

#[test]
fn age_of_ultron_destroys_one_per_opponent_makes_robots_and_arms_artifacts() {
    let mut g = game_n(4);
    let b1 = put(&mut g, 1, "Grizzly Bears");
    let b2 = put(&mut g, 2, "Grizzly Bears");
    let b3 = put(&mut g, 3, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Age of Ultron");
    act(&mut g, Action::Cast(s));
    // One target per opponent: seat 2's Bears, none for seats 1 and 3.
    let mut offered_mine = false;
    let mut chose = false;
    run(&mut g, |g| {
        let objs = object_targets(g);
        offered_mine |= objs.contains(&mine);
        if !chose && objs.contains(&b2) {
            chose = true;
            return Action::Target(Target::Object(b2));
        }
        no_or_first(g)
    });
    assert!(!offered_mine);
    assert_eq!(zone(&g, b2), Zone::Graveyard);
    turn_of(&mut g, 7, 0);
    let robots = tokens(&g, 0, "Robot Villain");
    assert_eq!(robots.len(), 3, "one per opponent");
    assert!(g.types_of(robots[0]).artifact && g.types_of(robots[0]).creature);
    let _ = (b1, b3);
    advance(&mut g, |g| {
        g.turn == 11 && g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    for &r in &robots {
        assert_eq!(g.obj(r).counters, 1);
        assert!(g.keywords(r).has(Keywords::DEATHTOUCH));
    }
    assert_eq!(g.obj(mine).counters, 0);
    assert!(!g.keywords(mine).has(Keywords::DEATHTOUCH));
}

#[test]
fn emperor_mihail_casts_merfolk_from_the_top_and_pays_for_a_merfolk() {
    let mut g = game2();
    put(&mut g, 0, "Emperor Mihail II");
    let top = on_top(&mut g, 0, "Cursecatcher");
    assert!(g.legal_actions().contains(&Action::Cast(top)));
    act(&mut g, Action::Cast(top));
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, top), Zone::Battlefield);
    let folk = tokens(&g, 0, "Merfolk");
    assert_eq!(folk.len(), 1);
    assert_eq!(g.def_of(folk[0]).colors, [false, true, false, false, false]);
    // Not a Merfolk: not from the top, and no token.
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    assert!(!g.legal_actions().contains(&Action::Cast(bears)));
}

#[test]
fn temporal_fissure_storms_and_each_copy_takes_a_new_target() {
    supported("Temporal Fissure");
    let mut g = game_n(4);
    let ring2 = put(&mut g, 2, "Sol Ring");
    let forest3 = named(&g, 3, "Forest")[0];
    let ring1 = put(&mut g, 1, "Sol Ring");
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    let opt2 = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt2, first);
    let tf = hand(&mut g, 0, "Temporal Fissure");
    // The original at seat 2's Sol Ring (chosen on cast), then two storm copies: seat 3's Forest
    // (any permanent, lands too) and seat 1's Sol Ring.
    let mut aims = vec![obj(ring1), obj(forest3), obj(ring2)];
    let mut asked = 0;
    cast_with(&mut g, tf, |g: &Game| {
        let l = g.legal_actions();
        if l.iter().any(|a| matches!(a, Action::Target(Target::Object(..)))) {
            asked += 1;
            let aim = aims.pop().expect("three target choices");
            assert!(l.contains(&Action::Target(aim)));
            return Action::Target(aim);
        }
        l[0]
    });
    assert_eq!(asked, 3, "each copy chose its own target");
    assert_eq!(zone(&g, ring2), Zone::Hand);
    assert_eq!(zone(&g, forest3), Zone::Hand);
    assert_eq!(zone(&g, ring1), Zone::Hand);
    assert!(
        g.players[2].hand.contains(&ring2) && g.players[3].hand.contains(&forest3),
        "to the owner's hand"
    );
    assert_eq!(zone(&g, tf), Zone::Graveyard);
}
