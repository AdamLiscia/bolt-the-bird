//! Cards push 3, desktop lane D15. Scripts in src/scripts/w3_d15.rs. Helpers copied from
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

#[test]
fn every_lane_w3_d15_card_is_supported() {
    // Parked (each needs a bolt-core piece or a new token):
    // Nexus Mentality: no "move all counters" between two targets, and no draw per counter removed.
    // Quicksilver, Speedster: `grants_flash` can't depend on the source being tapped.
    // Sanwell, Avenger Ace: no "while an artifact creature attacks" prevention, no Vehicle cast pick.
    // Lair of the Hydra: no X/X source animation (`BecomeCreatureUntilEotWith` is fixed P/T).
    // All of History, All at Once: no time travel.
    // Nemesis Trap: no alternative cost while a white creature attacks.
    // T'Challa, the Black Panther: no "artifact spell with mana value 4 or greater" trigger.
    // Sin, Unending Cataclysm: no "remove counters from any number as it enters" replacement.
    // Vincent, Vengeful Atoner: no "if its power is 7 or greater" gate on damage to other opponents.
    // Shacklegeist: no "can block only creatures with flying".
    // Robe of Stars: no "equipped creature phases out" (phasing needs a target slot).
    // Banon, the Returners' Leader: no once-a-turn cast of cards put into the graveyard this turn.
    // Celeborn the Wise: no scry trigger carrying the number of cards looked at.
    // Budoka Gardener // Dokai, Weaver of Life: no flip cards; the pool row has no flipped half.
    // Journey to Eternity: returning transformed from the graveyard is tapped only.
    // Bitter Downfall: no cost reduction for a target that was dealt damage this turn.
    // Vault 75: Middle School: no "exile all creatures with power 4 or greater".
    // Baldin, Century Herdmaster: no "each creature assigns by toughness on your turn".
    // Rakdos, Lord of Riots: no cast restriction or discount by life opponents lost.
    // Magus of the Mind: no free play of X exiled cards, X counted from spells cast.
    // Coercive Recruiter: `SlotBecomesSubtypes` lasts for good, not until end of turn.
    // Grime Gorger: no "exile up to one card of each card type" from a graveyard.
    // Lord of the Nazgûl: no Ring-bearer protection; token "Wraith, black, Wraith, 3/3, menace".
    // Falkenrath Gorger: no granted madness.
    // High Sentinels of Arashin: no scale by other creatures you control with a +1/+1 counter.
    // Gunner Conscript: no "was enchanted"/"was equipped" dies condition.
    // Convert to Slime: no total mana value destroyed; three slots which can overlap.
    // Bismuth Mindrender: no exile-until-nonland cast by paying life.
    // Wasteland Raider: no squad.
    // Mage Slayer: no damage to the untargeted player or planeswalker being attacked.
    // Sapling of Colfenor: no top-card reveal with life by toughness and power.
    // Quintorius, Loremaster: no choice among cards exiled with it for a free cast.
    // Zurzoth, Chaos Rider: no first-draw trigger off turn, no random discard by those players.
    // Invincible Hymn: no life total set to the library count.
    // Connive // Concoct: the graveyard pick (`LookPick`) can be declined, but the return isn't optional.
    // Judoon Enforcers: the one-attacker limit works only while the source is tapped (Mirri).
    // Chittering Harvester: no mutate.
    // Summons of Saruman: no amass X, mill X with a free cast, or exile-X flashback cost.
    // Herald of Amity: no free Aura cast from exiled cards.
    // Mistmeadow Skulk: no protection from a mana value.
    // Tivash, Gloom Summoner: no pay-life-equal-to-life-gained-this-turn with an X/X token.
    // Deep-Sea Kraken: no trigger from a suspended card.
    // Admiral Brass, Unsinkable: no return with finality counter, base 4/4 and haste.
    // Obuun, Mul Daya Ancestor: no land animation with X the source's power.
    // Grey Host Reinforcements: no counters per creature card exiled from a target's graveyard.
    // Zuri, Warrior of Wakanda: no "artifact spell with mana value 4 or greater" trigger.
    // The Face of Boe: no cast from hand for the suspend cost.
    // Shuri, the Black Panther: no artifact-count gate inside an effect list (three, then six).
    // Lychguard: no return of all legendary creature cards.
    // The Five Doctors: no library-and/or-graveyard search for up to five cards of a subtype.
    // Ugin's Insight: no scry X by greatest mana value.
    // Dragon Man, Reformed Robot: no such power, no graveyard cast by discarding a card.
    // Hedonist's Trove: no lasting play from exile limited to one spell each turn.
    // Rowan Kenrith: no damage to each tapped creature of a target player, no next-turn attack rule.
    // Leinore, Autumn Sovereign: no coven condition on an effect.
    // She-Hulk, Wallbreaker: no trigger for any Hero becoming blocked, with counters per blocker.
    // Mobilization: the shared 1/1 Soldier is colorless; token "Soldier, white, Soldier, 1/1, none".
    // Bill Potts: no "targets only this" cast or activation trigger.
    // Ezzaroot Channeler: no creature spell discount by life gained this turn.
    // The Fugitive Doctor: flashback is granted for the card's own mana cost only.
    // Raul, Trouble Shooter: no once-a-turn cast from cards milled this turn.
    // Lumbering Megasloth: no cost reduction per counter among players and permanents.
    // Muse Vortex: no exile of the top X with one free cast and the rest split hand/library.
    // Clara Oswald: no color chosen before the game.
    // Tawnos, Solemn Survivor: no token copy of a card exiled as the cost, except an artifact.
    // Martyr's Bond: no "shares a card type with it" sacrifice.
    // Paladin Elizabeth Taggerdy: no battalion trigger, no creature put in by the source's power.
    // The Master, Transcendent: no reanimation as a green 3/3 Mutant of a card milled this turn.
    // Angel of the Dire Hour: no "exile all attacking creatures".
    // Don Andres, the Renegade: no scope for creatures you control but don't own.
    // Primary Research: no "a card left your graveyard this turn" trigger condition.
    // Triarch Stalker: no menace for creatures attacking a chosen player.
    // Karplusan Minotaur: no coin-flip upkeep or coin-flip triggers.
    for name in bolt_cards::scripts::W3_D15_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn untap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = false;
}

/// Player 0 attacks with `with`; triggers wait on the stack.
fn attack(g: &mut Game, with: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &x in with {
        act(g, Action::Attack(x));
    }
    act(g, Action::FinishAttacks);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

/// Picks `x` when offered, else answers as `pick(want)`.
fn picking(x: Vec<ObjId>, want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut f = pick(want);
    move |g: &Game| {
        let l = g.legal_actions();
        x.iter()
            .map(|&c| Action::Pick(c))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| f(g))
    }
}

#[test]
fn nebelgast_herald_taps_for_itself_and_other_spirits_only() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let h = hand(&mut g, 0, "Nebelgast Herald");
    act(&mut g, Action::Cast(h));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(object_targets(&g), vec![a], "an opponent's creature");
    settle(&mut g);
    assert!(g.obj(a).tapped && !g.obj(mine).tapped);
    untap(&mut g, a);
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert!(!g.obj(a).tapped, "not a Spirit");
    let spirit = hand(&mut g, 0, "Nebelgast Herald");
    cast_with(&mut g, spirit, first);
    assert!(g.obj(a).tapped);
}

#[test]
fn here_comes_a_new_hero_draws_x_and_copies_a_small_enough_creature() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Shivan Dragon");
    let c = hand(&mut g, 0, "Here Comes a New Hero!");
    let (h0, h1) = (hand_len(&g, 0), hand_len(&g, 1));
    act(&mut g, Action::CastX(c, 2));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(object_targets(&g).contains(&bear) && !object_targets(&g).contains(&big));
    act(&mut g, Action::Target(Target::Object(bear)));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (h0 - 1, h1 + 2));
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
    // "Up to one": the draw alone is fine.
    let c = hand(&mut g, 0, "Here Comes a New Hero!");
    let h0 = hand_len(&g, 0);
    act(&mut g, Action::CastX(c, 1));
    act(&mut g, Action::Target(Target::Player(0)));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h0);
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn super_combo_bites_once_more_per_replicate() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let c = hand(&mut g, 0, "Super Combo");
    act(&mut g, Action::CastX(c, 1));
    assert_eq!(object_targets(&g), vec![bear], "yours first");
    act(&mut g, Action::Target(Target::Object(bear)));
    act(&mut g, Action::Target(Target::Object(dragon)));
    settle(&mut g);
    assert_eq!(g.obj(dragon).damage, 4, "two 2-damage bites");
    assert_eq!(g.obj(bear).damage, 0);
}

#[test]
fn soul_snuffers_shrinks_every_creature_itself_included() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Shivan Dragon");
    let s = hand(&mut g, 0, "Soul Snuffers");
    cast_with(&mut g, s, first);
    assert_eq!(pt(&g, mine), (1, 1));
    assert_eq!(pt(&g, theirs), (4, 4));
    assert_eq!(pt(&g, s), (2, 2));
}

#[test]
fn omnath_locus_of_the_roil_hits_for_elementals_and_draws_at_eight_lands() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Soul Snuffers"); // an Elemental Shaman
    let o = hand(&mut g, 0, "Omnath, Locus of the Roil");
    cast_with(&mut g, o, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 38, "itself and the Snuffers");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let land = |g: &mut Game| {
        let l = hand(g, 0, "Forest");
        g.players[0].lands_played = 0;
        let before = hand_len(g, 0) - 1;
        act(g, Action::PlayLand(l));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(g, Action::PassPriority);
        }
        assert!(!object_targets(g).contains(&bear), "Elementals only");
        run(g, pick(vec![Target::Object(o)]));
        hand_len(g, 0) - before
    };
    assert_eq!(land(&mut g), 0, "six lands");
    assert_eq!(land(&mut g), 0, "seven lands");
    assert_eq!(land(&mut g), 1, "eight lands");
    assert_eq!(pt(&g, o), (6, 6));
}

#[test]
fn blade_sliver_pumps_every_players_slivers() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Capricious Sliver");
    let theirs = put(&mut g, 1, "Capricious Sliver");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Blade Sliver");
    for x in [mine, theirs] {
        assert_eq!(pt(&g, x), (4, 3));
    }
    assert_eq!(pt(&g, b), (3, 2));
    assert_eq!(pt(&g, bear), (2, 2));
}

#[test]
fn goliath_truck_stows_two_counters_on_another_attacker() {
    let mut g = game2();
    let truck = put(&mut g, 0, "Goliath Truck");
    let crew = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(truck, 0, crew));
    settle(&mut g);
    assert!(g.obj(crew).tapped);
    assert!(g.types_of(truck).creature, "crewed");
    attack(&mut g, &[truck, other]);
    assert_eq!(object_targets(&g), vec![other], "another attacking creature");
    settle(&mut g);
    assert_eq!(pt(&g, other), (4, 4));
    assert_eq!(pt(&g, truck), (4, 4));
}

#[test]
fn capricious_sliver_exiles_a_playable_card_per_sliver_hit() {
    let mut g = game2();
    let c = put(&mut g, 0, "Capricious Sliver");
    let b = put(&mut g, 0, "Blade Sliver");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let n = g.players[0].library.len();
    let top: Vec<ObjId> = g.players[0].library.iter().rev().take(3).copied().collect();
    attack(&mut g, &[c, b, bear]);
    to_main2(&mut g);
    assert_eq!(g.players[0].library.len(), n - 2, "two Slivers hit");
    for &x in &top[..2] {
        assert_eq!(g.obj(x).zone, Zone::Exile);
        assert_eq!(g.obj(x).playable, Some((0, g.turn)));
    }
    assert!(g.legal_actions().contains(&Action::PlayLand(top[0])));
}

#[test]
fn blood_rites_sacrifices_a_creature_for_two_damage() {
    let mut g = game2();
    let b = put(&mut g, 0, "Blood Rites");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(b, 0, bear));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 38]);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
}

#[test]
fn abraded_bluffs_enters_tapped_and_pings_the_opponent() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Abraded Bluffs");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(life(&g), vec![40, 39]);
    untap(&mut g, l);
    g.manual_mana[0] = true;
    let l0 = g.legal_actions();
    assert!(l0.contains(&Action::TapForMana(l, 0)) && l0.contains(&Action::TapForMana(l, 3)));
    assert!(!l0.contains(&Action::TapForMana(l, 1)));
}

#[test]
fn rix_maadi_makes_each_player_choose_a_discard_as_a_sorcery() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rix Maadi, Dungeon Palace");
    let mine = hand(&mut g, 0, "Grizzly Bears");
    let theirs = hand(&mut g, 1, "Shivan Dragon");
    let (h0, h1) = (hand_len(&g, 0), hand_len(&g, 1));
    act(&mut g, Action::Activate(r, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        [mine, theirs]
            .iter()
            .flat_map(|&c| [Action::Discard(c), Action::Pick(c)])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (h0 - 1, h1 - 1));
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    untap(&mut g, r);
    assert!(g.legal_actions().contains(&Action::Activate(r, 0)));
    advance(&mut g, |g| g.step == Step::BeginCombat);
    assert!(
        !g.legal_actions().contains(&Action::Activate(r, 0)),
        "sorcery timing"
    );
}

#[test]
fn military_intelligence_draws_once_for_two_or_more_attackers() {
    for (n, drawn) in [(1, 0), (2, 1), (3, 1)] {
        let mut g = game2();
        put(&mut g, 0, "Military Intelligence");
        let bears: Vec<ObjId> = (0..n).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let h = hand_len(&g, 0);
        attack(&mut g, &bears);
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), h + drawn, "{n} attackers");
    }
}

#[test]
fn raugrin_crystal_taps_for_three_colors_and_cycles() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Raugrin Crystal");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h, "one discarded, one drawn");
    let c = put(&mut g, 0, "Raugrin Crystal");
    g.manual_mana[0] = true;
    let l = g.legal_actions();
    let taps: Vec<bool> = (0..5).map(|i| l.contains(&Action::TapForMana(c, i))).collect();
    assert_eq!(taps, [true, true, false, true, false]);
}

#[test]
fn kellogg_makes_treasure_and_spends_five_to_steal_while_he_stays() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kellogg, Dangerous Mind");
    let theirs = put(&mut g, 1, "Shivan Dragon");
    attack(&mut g, &[k]);
    settle(&mut g);
    let first_treasure = tokens(&g, 0, "Treasure");
    assert_eq!(first_treasure.len(), 1);
    to_main2(&mut g);
    let def = g.obj(first_treasure[0]).def;
    for _ in 0..3 {
        g.add_card(0, def, Zone::Battlefield);
    }
    let one = first_treasure[0];
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(k, 0, one)),
        "four Treasures"
    );
    g.add_card(0, def, Zone::Battlefield);
    act(&mut g, Action::ActivateWith(k, 0, one));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert!(tokens(&g, 0, "Treasure").is_empty());
    assert_eq!(g.obj(theirs).controller, 0);
    let bolt = hand(&mut g, 0, "Murder");
    cast_with(&mut g, bolt, pick(vec![Target::Object(k)]));
    assert_eq!(g.obj(k).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).controller, 1, "only while you control Kellogg");
}

#[test]
fn auron_exiles_a_weaker_creature_until_he_leaves() {
    let mut g = game2();
    let a = put(&mut g, 0, "Auron, Venerated Guardian");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let three = put(&mut g, 1, "Capricious Sliver");
    let mine = put(&mut g, 0, "Llanowar Elves");
    attack(&mut g, &[a]);
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.power(a), 3, "the counter comes first");
    let t = object_targets(&g);
    assert!(t.contains(&bear) && !t.contains(&three) && !t.contains(&mine));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    to_main2(&mut g);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
}

#[test]
fn atraxi_warden_exiles_a_tapped_creature_and_suspends_with_haste() {
    let mut g = game2();
    let untapped = put(&mut g, 1, "Grizzly Bears");
    let tapped = put(&mut g, 1, "Shivan Dragon");
    g.objects[tapped.0 as usize].tapped = true;
    let w = hand(&mut g, 0, "Atraxi Warden");
    act(&mut g, Action::Cast(w));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(object_targets(&g), vec![tapped]);
    run(&mut g, pick(vec![Target::Object(tapped)]));
    assert_eq!(g.obj(tapped).zone, Zone::Exile);
    assert_eq!(g.obj(untapped).zone, Zone::Battlefield);

    let mut g = game2();
    let w = hand(&mut g, 0, "Atraxi Warden");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!((g.obj(w).zone, g.obj(w).time_counters), (Zone::Exile, 5));
    for t in 0..5 {
        assert_eq!(g.obj(w).zone, Zone::Exile);
        g.start_turn(5 + 2 * t, 0);
        let mut guard = 0;
        while g.step != Step::Main1 || !g.items.is_empty() || g.pending != Pending::Priority(0) {
            guard += 1;
            assert!(guard < 200);
            let l = g.legal_actions();
            let cast = Action::Cast(w);
            let a = if l.contains(&Action::Yes) {
                Action::Yes
            } else if l.contains(&cast) {
                cast
            } else if matches!(g.pending, Pending::Priority(_)) {
                Action::PassPriority
            } else {
                l[0]
            };
            act(&mut g, a);
        }
    }
    assert_eq!(g.obj(w).zone, Zone::Battlefield, "cast as the last counter goes");
    assert!(g.keywords(w).has(Keywords::HASTE));
}

#[test]
fn voldaren_pariah_transforms_for_three_others_and_has_madness() {
    let mut g = game2();
    let v = put(&mut g, 0, "Voldaren Pariah");
    let two: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    assert!(!g.legal_actions().contains(&Action::Activate(v, 0)), "two others");
    let third = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (0..4).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    for x in [two[0], two[1], third] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    assert_eq!(g.def_of(v).name, "Abolisher of Bloodlines");
    assert_eq!(pt(&g, v), (6, 5));
    let left = theirs
        .iter()
        .filter(|&&x| g.obj(x).zone == Zone::Battlefield)
        .count();
    assert_eq!(left, 1, "the opponent sacrifices three");

    // Madness: discarded to Stromkirk Condemned, cast for {B}{B}{B}.
    let mut g = game2();
    let s = put(&mut g, 0, "Stromkirk Condemned");
    let v = hand(&mut g, 0, "Voldaren Pariah");
    act(&mut g, Action::ActivateWith(s, 0, v));
    assert_eq!(g.obj(v).zone, Zone::Exile);
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    let before = lands(&g);
    while !g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Cast(x) | Action::CastAlternative(x) if *x == v))
    {
        act(&mut g, Action::PassPriority);
    }
    let cast = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Cast(x) | Action::CastAlternative(x) if *x == v));
    act(&mut g, cast.expect("the madness cast"));
    settle(&mut g);
    assert_eq!(g.obj(v).zone, Zone::Battlefield);
    assert_eq!(lands(&g) - before, 3);
}

#[test]
fn pilfered_plans_mills_the_target_and_draws_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Pilfered Plans");
    let (h, gy) = (hand_len(&g, 0), g.players[1].graveyard.len());
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(hand_len(&g, 0), h - 1 + 2);
    assert_eq!(g.players[1].graveyard.len(), gy + 2);
}

#[test]
fn pristine_skywise_untaps_and_gains_the_chosen_protection() {
    let mut g = game2();
    let s = put(&mut g, 0, "Pristine Skywise");
    g.objects[s.0 as usize].tapped = true;
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert!(g.obj(s).tapped, "a creature spell");
    let ring = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(ring));
    let mut asked = false;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::ProtectionColor { .. })) {
            asked = true;
            return l[2]; // black
        }
        l[0]
    });
    assert!(asked, "the color is chosen");
    assert!(!g.obj(s).tapped);
    let murder = hand(&mut g, 1, "Murder");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(murder)) && l.contains(&Action::Cast(bolt)));
    act(&mut g, Action::Cast(murder));
    assert!(!object_targets(&g).contains(&s), "protection from black");
}

#[test]
fn sisterhood_of_karn_doubles_on_a_flashback_cast_only() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Sisterhood of Karn");
    cast_with(&mut g, s, first);
    assert_eq!(pt(&g, s), (1, 1));
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert_eq!(pt(&g, s), (1, 1), "from hand");
    for want in [2, 4] {
        let f = graveyard(&mut g, 0, "Faithless Looting");
        act(&mut g, Action::CastFlashback(f));
        settle(&mut g);
        assert_eq!(pt(&g, s), (want, want));
    }
}

#[test]
fn madame_vastra_must_be_blocked_and_makes_a_clue_and_a_food() {
    let mut g = game2();
    let jenny = g.add_card(0, cid("Jenny Flint"), Zone::Library);
    let v = hand(&mut g, 0, "Madame Vastra");
    cast_with(&mut g, v, |g: &Game| {
        let l = g.legal_actions();
        [Action::Yes, Action::Pick(jenny)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(jenny).zone, Zone::Hand, "partner with");
    let bear = put(&mut g, 1, "Grizzly Bears");
    g.objects[v.0 as usize].since_turn = 0;
    attack(&mut g, &[v]);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(&g)
        };
        act(&mut g, a);
    }
    assert!(
        !g.legal_actions().contains(&Action::FinishBlocks),
        "able to block, so it must"
    );
    act(
        &mut g,
        Action::Block {
            blocker: bear,
            attacker: v,
        },
    );
    act(&mut g, Action::FinishBlocks);
    to_main2(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    let other = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(other)]));
    assert_eq!(tokens(&g, 0, "Clue").len(), 1, "not damaged by Vastra");
}

#[test]
fn stromkirk_condemned_discards_to_pump_vampires_once_a_turn() {
    let mut g = game2();
    let s = put(&mut g, 0, "Stromkirk Condemned");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Sol Ring");
    let b = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::ActivateWith(s, 0, a));
    settle(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(pt(&g, s), (3, 3));
    assert_eq!(pt(&g, bear), (2, 2));
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(s, 0, b)),
        "once each turn"
    );
}

#[test]
fn master_of_death_surveils_and_buys_itself_back_for_a_life() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Master of Death");
    act(&mut g, Action::Cast(m));
    let mut looked = 0;
    run(&mut g, |g: &Game| {
        if let Some(Decision::Surveil { cards }) = &g.decision {
            looked = looked.max(cards.len());
        }
        first(g)
    });
    assert_eq!(looked, 2);
    for (yes, zone, lost) in [(false, Zone::Graveyard, 0), (true, Zone::Hand, 1)] {
        let mut g = game2();
        let m = graveyard(&mut g, 0, "Master of Death");
        g.start_turn(5, 0);
        let mut guard = 0;
        while g.step != Step::Main1 {
            guard += 1;
            assert!(guard < 100);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ if yes => yes_or_first(&g),
                _ => no_or_first(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(g.obj(m).zone, zone);
        assert_eq!(life(&g)[0], 40 - lost);
    }
}

#[test]
fn crushing_vines_destroys_a_flier_or_an_artifact() {
    let mut g = game2();
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let a = hand(&mut g, 0, "Crushing Vines");
    act(&mut g, Action::CastModal(a, 0));
    assert!(!object_targets(&g).contains(&bear), "with flying");
    run(&mut g, pick(vec![Target::Object(dragon)]));
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard);
    let b = hand(&mut g, 0, "Crushing Vines");
    act(&mut g, Action::CastModal(b, 1));
    assert_eq!(object_targets(&g), vec![ring]);
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn quagmire_druid_trades_a_creature_for_an_enchantment() {
    let mut g = game2();
    let q = put(&mut g, 0, "Quagmire Druid");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ench = put(&mut g, 1, "Military Intelligence");
    put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::ActivateWith(q, 0, bear));
    assert_eq!(object_targets(&g), vec![ench], "enchantments only");
    run(&mut g, pick(vec![Target::Object(ench)]));
    assert_eq!(g.obj(ench).zone, Zone::Graveyard);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert!(g.obj(q).tapped);
}

#[test]
fn sword_of_the_chosen_pumps_a_legendary_creature() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sword of the Chosen");
    put(&mut g, 0, "Grizzly Bears");
    let k = put(&mut g, 0, "Kellogg, Dangerous Mind");
    act(&mut g, Action::Activate(s, 0));
    assert_eq!(object_targets(&g), vec![k], "legendary creatures only");
    run(&mut g, pick(vec![Target::Object(k)]));
    assert_eq!(pt(&g, k), (5, 4));
    assert!(g.obj(s).tapped);
}

#[test]
fn beregond_pumps_your_team_for_each_human() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 0, "Beregond of the Guard");
    cast_with(&mut g, b, first);
    assert_eq!(pt(&g, bear), (3, 3));
    assert_eq!(pt(&g, b), (4, 4));
    assert!(g.keywords(bear).has(Keywords::VIGILANCE));
    let elf = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elf, first);
    assert_eq!(pt(&g, bear), (3, 3), "not a Human");
    let human = hand(&mut g, 0, "Soul Warden");
    cast_with(&mut g, human, first);
    assert_eq!(pt(&g, bear), (4, 4));
    assert_eq!(pt(&g, theirs), (2, 2));
}

#[test]
fn echo_mage_copies_once_then_twice_as_it_levels() {
    let mut g = game_with(2, 12);
    let e = put(&mut g, 0, "Echo Mage");
    let bolt_and_copy = |g: &mut Game, n: usize| {
        let bolt = hand(g, 0, "Lightning Bolt");
        act(g, Action::Cast(bolt));
        run_target(g);
        act(g, Action::Activate(e, n));
        run(g, |g: &Game| {
            let l = g.legal_actions();
            let player = Action::Target(Target::Player(1));
            if l.contains(&player) {
                player
            } else {
                l[0]
            }
        });
        untap(g, e);
    };
    fn run_target(g: &mut Game) {
        act(g, Action::Target(Target::Player(1)));
    }
    assert_eq!(pt(&g, e), (2, 3));
    for _ in 0..2 {
        act(&mut g, Action::Activate(e, 0));
        settle(&mut g);
    }
    assert_eq!(pt(&g, e), (2, 4));
    bolt_and_copy(&mut g, 1);
    assert_eq!(life(&g)[1], 40 - 6);
    for _ in 0..2 {
        act(&mut g, Action::Activate(e, 0));
        settle(&mut g);
    }
    assert_eq!(pt(&g, e), (2, 5));
    bolt_and_copy(&mut g, 2);
    assert_eq!(life(&g)[1], 40 - 6 - 9);
}
