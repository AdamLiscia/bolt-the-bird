//! Cards push 3, desktop lane D16. Scripts in src/scripts/w3_d16.rs. Helpers copied from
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
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_) => f(g),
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

/// The start of seat `q`'s turn `turn`, played through so cleanup steps happen.
fn begin_turn(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active) == (turn, q)
    });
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
fn every_lane_w3_d16_card_is_supported() {
    // Parked:
    // Thousand Winds: no effect returns all other tapped creatures to their owners' hands.
    // Legate Lanius, Caesar's Ace: no "sacrifices a tenth of their creatures, rounded up".
    // Psychic Battle: no trigger on a player choosing targets, and no reveal contest to change them.
    // ED-E, Lonesome Eyebot: no "more attackers than quest counters" condition, no draw per quest counter.
    // Irma, Part-Time Mutant: a copy keeps only activated abilities of its own card, not a triggered one.
    // Capricious Efreet: no "destroy one of the targets at random".
    // Zimone, Infinite Analyst: no first-spell-with-{X} discount or trigger.
    // Protector of the Wastes: monstrosity only as MonstrosityX, no fixed "Monstrosity 3".
    // Psychomancer: no trigger for a nontoken artifact put into exile from the battlefield.
    // Ruthless Deathfang: no "whenever you sacrifice a creature" trigger (only by color, or with artifacts).
    // True-Name Nemesis: no protection from a chosen player.
    // Haakon, Stromgald Scourge: no "cast from your graveyard but not from anywhere else", no Knight spells from it.
    // Relic Retriever: "a card left your graveyard this turn" is only an activation limit, not a trigger condition.
    // Bile Blight: no -3/-3 to every creature with the target's name.
    // Phyrexian Processor: no "pay any amount of life" as it enters, remembered for its tokens.
    // Wastescape Battlemage: no second kicker ("and/or"), nor cast triggers by which was paid.
    // Summary Dismissal: no "exile all other spells and counter all abilities".
    // King Narfi's Betrayal: no exile from each graveyard linked to a Saga that later lets you cast them.
    // Nashi, Moon Sage's Scion: no "play one of those cards, paying life instead of its mana cost".
    // Treasury Thrull: no graveyard filter for artifact, creature or enchantment cards.
    // Winged Hive Tyrant: the with-counters scope counts only +1/+1 counters and isn't "other".
    // Henzie "Toolbox" Torre: no granting blitz to creature spells, nor its discount.
    // Okaun, Eye of Chaos: no "flip until you lose", no "whenever a player wins a coin flip".
    // Liberty Prime, Recharged: no "sacrifice it unless you pay {E}{E}".
    // Valentin, Dean of the Vein: no exile-instead for opponents' nontoken creatures with its "when you do".
    // Kyler, Sigardian Emissary: no static scale by the counters on the source.
    // Cybermat: skulk isn't implemented; its trigger also misses attacks on planeswalkers.
    // Vernal Sovereign: [needs:token=green and white Elemental with "This token's power and toughness are each equal to the number of creatures you control."][needs:count] such a static only adds to a 0/0 base instead of setting it
    // From Under the Floorboards: madness costs can't have {X}.
    // Sage of the Maze: no "becomes an X/X Citizen, X twice the number of Gates you control".
    // Oath of Jace: no scry X for planeswalkers you control.
    // Lunar Mystic: cast triggers cover instant or sorcery together, not instants only.
    // Silverblade Paladin: soulbond has no "both creatures have [keyword]".
    // Florian, Voldaren Scion: no look at the top X (life opponents lost) exiling one to play this turn.
    // Siona, Captain of the Pyleas: [needs:other] no Aura-becomes-attached trigger.
    // Kresh the Bloodbraided: no counters equal to the dead creature's power.
    // Knight of New Alara: no static scale by the affected creature's own colors.
    // Blaster Hulk: no discount for energy paid or lost, and no optional energy payment.
    // Kopala, Warden of Waves: the targeting taxes don't cover Merfolk you control or abilities.
    // Herald of the Forgotten: no target filter for cards with cycling abilities.
    // Coin of Mastery: mana from artifact sources isn't tracked for entering counters.
    // Shelinda, Yevon Acolyte: no counter on the entering creature if smaller, otherwise on the source.
    // Stinkdrinker Bandit: "attacks and isn't blocked" triggers only for the source itself, not a Rogue.
    // Living Twister: returning a land you control can't be limited to a tapped one.
    // The Sixth Doctor: the historic cast trigger doesn't carry the spell to copy; no "copy isn't legendary".
    // Gift of Doom: no morph cost of sacrificing a creature, nor attaching an Aura as it's turned up.
    // Excise the Imperfect: incubate is only for you, not for the exiled permanent's controller.
    // Neyali, Suns' Vanguard: no tokens-attack-a-player trigger, nor play on turns you attacked with a token.
    // Tromell, Seymour's Butler: no additional counter for other nontoken creatures, no proliferate X times.
    // Drogskol Reinforcements: no granting melee, no noncombat prevention for Spirits only.
    // Valiant Rescuer: [needs:other] no "cycle another card" trigger.
    // Brass Knuckles: no "two or more Equipment attached" condition.
    // Urianger Augurelt: no face-down exile the source later lets you play for {2} less.
    // Assaultron Dominator: no "may pay {E}", nor a choice of counter kind on the attacking creature.
    // Spirit-Sister's Call: no optional sacrifice sharing a type with the chosen card, nor exile-if-it-leaves.
    // Zaffai, Thunder Conductor: magecraft carries no mana value to test; no damage to a random opponent.
    // Realmbreaker, the Invasion Tree: no choice of a land from the target's graveyard with exile-if-it-leaves.
    // Vronos, Masked Inquisitor: no delayed phasing out at the next end step.
    // Wall of Mourning: no cards exiled face down per opponent, returned one by one with coven.
    // Turtle Lair: restricted mana takes one subtype, not "a Ninja or Turtle spell".
    // The Seventh Doctor: no guess about a chosen card's mana value.
    // Casey Jones, Back Alley Brute: "you put +1/+1 counters on a creature you control" can't be told from any player's.
    // Dina, Essence Brewer: no "whenever you sacrifice a creature" trigger once each turn.
    // Thrilling Discovery: no "may discard two cards; if you do, draw three".
    // Romana II: no tapped token copy of a target token.
    // Elsha of the Infinite: no noncreature spells from the top of the library, with flash.
    // Mathas, Fiend Seeker: no bounty counters that give the creature a dies trigger.
    // Gilraen, Dúnedain Protector: no return now or at the end step with vigilance and lifelink counters.
    // Oyobi, Who Split the Heavens: no Spirit-or-Arcane cast trigger; no token "a 3/3 white Spirit creature token with flying".
    // Ethereal Forager: the cards exiled by delve aren't remembered.
    // Augusta, Order Returned: no exile from each graveyard by its player with counters for the nonland cards.
    // Rhoda, Geist Avenger: needs partner with — the target player who may search is always you (merger ruling).
    for name in bolt_cards::scripts::W3_D16_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Scry: keeps the top card and bottoms the rest; the first legal answer to anything else, but
/// yes to a "you may".
fn keep_top_card(g: &Game) -> Action {
    match &g.decision {
        Some(Decision::Scry { kept, .. }) if kept.is_empty() => Action::No,
        _ => yes_or_first(g),
    }
}

/// To the declare attackers step of this turn, then these attackers at the next seat.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Unblocked combat damage, then the second main phase.
fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

#[test]
fn improbable_alliance_makes_a_faerie_on_the_second_draw_only() {
    let mut g = game2();
    let a = put(&mut g, 0, "Improbable Alliance");
    let drawn = g.players[0].hand.len();
    assert_eq!(
        tokens(&g, 0, "Faerie").len(),
        0,
        "one draw so far (the draw step)"
    );
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), drawn, "drew one, discarded one");
    let f = tokens(&g, 0, "Faerie");
    assert_eq!(f.len(), 1);
    assert_eq!((g.power(f[0]), g.toughness(f[0])), (1, 1));
    assert!(g.keywords(f[0]).has(Keywords::FLYING));
    assert_eq!(g.def_of(f[0]).colors, [false, true, false, false, false]);
    let more = hand(&mut g, 0, "Tidings");
    act(&mut g, Action::Cast(more));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Faerie").len(), 1, "the later draws make none");
}

#[test]
fn murderous_compulsion_kills_a_tapped_creature_and_has_madness() {
    let mut g = game2();
    let up = put(&mut g, 1, "Grizzly Bears");
    let down = put(&mut g, 1, "Grizzly Bears");
    g.objects[down.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Murderous Compulsion");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![down], "tapped creatures only");
    settle(&mut g);
    assert_eq!(g.obj(down).zone, Zone::Graveyard);
    assert_eq!(g.obj(up).zone, Zone::Battlefield);
    // Discarded to a loot, it's cast for its madness cost.
    let mut g = game2();
    let a = put(&mut g, 0, "Improbable Alliance");
    let down = put(&mut g, 1, "Grizzly Bears");
    g.objects[down.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Murderous Compulsion");
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for a in [
            Action::Pick(c),
            Action::Discard(c),
            Action::CastAlternative(c),
            Action::Yes,
        ] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.obj(down).zone, Zone::Graveyard, "cast for madness");
}

#[test]
fn elven_farsight_draws_only_a_revealed_creature() {
    for (top, drawn) in [("Grizzly Bears", true), ("Lightning Bolt", false)] {
        let mut g = game2();
        let c = hand(&mut g, 0, "Elven Farsight");
        let t = g.add_card(0, cid(top), Zone::Library);
        cast_with(&mut g, c, keep_top_card);
        assert_eq!(g.obj(t).zone == Zone::Hand, drawn, "{top}");
    }
    let mut g = game2();
    let c = hand(&mut g, 0, "Elven Farsight");
    let t = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if g.decision == Some(Decision::May) {
            assert!(l.contains(&Action::No));
            Action::No
        } else {
            keep_top_card(g)
        }
    });
    assert_eq!(g.obj(t).zone, Zone::Library, "not revealed, not drawn");
}

#[test]
fn spiteful_sliver_sends_damage_to_a_player() {
    let mut g = game2();
    put(&mut g, 0, "Spiteful Sliver");
    let other = put(&mut g, 0, "Two-Headed Sliver");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(other), Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 37], "the other Sliver dealt it on");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(bears)]));
    assert_eq!(life(&g), vec![40, 37], "the Bears aren't a Sliver");
}

#[test]
fn two_headed_sliver_gives_every_sliver_menace() {
    let mut g = game2();
    let t = put(&mut g, 0, "Two-Headed Sliver");
    let theirs = put(&mut g, 1, "Spiteful Sliver");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(t).has(Keywords::MENACE));
    assert!(g.keywords(theirs).has(Keywords::MENACE));
    assert!(!g.keywords(b).has(Keywords::MENACE));
}

#[test]
fn fools_demise_takes_the_dead_creature_and_comes_back() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fool's Demise");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert_eq!(g.obj(b).controller, 0, "under your control");
    assert_eq!(g.obj(c).zone, Zone::Hand);
}

#[test]
fn royal_warden_makes_two_tapped_necron_warriors_and_has_unearth() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Royal Warden");
    cast_with(&mut g, c, first);
    let w = tokens(&g, 0, "Necron Warrior");
    assert_eq!(w.len(), 2);
    for &x in &w {
        assert!(g.obj(x).tapped);
        assert_eq!(pt(&g, x), (2, 2));
        assert!(g.def_of(x).types.artifact && g.def_of(x).types.creature);
        assert_eq!(g.def_of(x).colors, [false, false, true, false, false]);
    }
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Royal Warden");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.keywords(c).has(Keywords::HASTE));
    assert_eq!(tokens(&g, 0, "Necron Warrior").len(), 2, "it entered");
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(c).zone, Zone::Exile, "gone at the end step");
}

#[test]
fn tidings_draws_four() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Tidings");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), before - 1 + 4);
}

#[test]
fn volcanic_fallout_hits_everyone_and_cant_be_countered() {
    let mut g = game2();
    let bears = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears")];
    let bird = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Volcanic Fallout");
    let counter = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(counter));
    settle(&mut g);
    assert_eq!(g.obj(counter).zone, Zone::Graveyard);
    for b in bears {
        assert_eq!(g.obj(b).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(bird).damage, 2);
    assert_eq!(life(&g), vec![38, 38]);
}

#[test]
fn four_knocks_draws_each_turn_until_it_vanishes() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Four Knocks");
    cast_with(&mut g, c, first);
    let mut draws = 0;
    let mut turn = 3;
    while g.obj(c).zone == Zone::Battlefield {
        turn += 2;
        assert!(turn < 20);
        let before = hand_len(&g, 0).min(7);
        turn_of(&mut g, turn, 0);
        // The turn's own draw, and Four Knocks's.
        if g.obj(c).zone == Zone::Battlefield {
            assert_eq!(hand_len(&g, 0), before + 2);
            draws += 1;
        } else {
            assert_eq!(hand_len(&g, 0), before + 1);
        }
    }
    assert_eq!(draws, 3, "four time counters: sacrificed on the fourth upkeep");
}

#[test]
fn coercive_impetus_goads_and_pays_its_controller() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Coercive Impetus");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(pt(&g, b), (3, 3));
    turn_of(&mut g, 4, 1);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(
        !g.legal_actions().contains(&Action::FinishAttacks),
        "goaded: it must attack"
    );
    let (cards, theirs) = (hand_len(&g, 0), hand_len(&g, 1));
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (cards + 1, theirs));
    assert_eq!(life(&g)[0], 39);
    to_main2(&mut g);
    assert_eq!(life(&g), vec![36, 40]);
}

#[test]
fn baleful_force_draws_on_every_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Baleful Force");
    advance(&mut g, |g| g.step == Step::End);
    let before = hand_len(&g, 0).min(7);
    turn_of(&mut g, 4, 1);
    assert_eq!(hand_len(&g, 0), before + 1, "an opponent's upkeep");
    assert_eq!(life(&g), vec![39, 40]);
    turn_of(&mut g, 5, 0);
    assert_eq!(hand_len(&g, 0), before + 3, "your upkeep, and your draw step");
    assert_eq!(life(&g), vec![38, 40]);
}

#[test]
fn circle_of_loyalty_costs_less_for_knights_and_makes_more() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = put(&mut g, 0, "The Circle of Loyalty");
    assert_eq!(pt(&g, bears), (3, 3));
    assert_eq!(pt(&g, theirs), (2, 2));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    let k = tokens(&g, 0, "Knight");
    assert_eq!(k.len(), 1);
    assert_eq!(pt(&g, k[0]), (3, 3), "2/2 and the bonus");
    assert!(g.keywords(k[0]).has(Keywords::VIGILANCE));
    assert_eq!(g.def_of(k[0]).colors, [true, false, false, false, false]);
    assert!(g.obj(c).tapped);
    let plain = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, plain, first);
    assert_eq!(tokens(&g, 0, "Knight").len(), 1, "not legendary");
    let legend = hand(&mut g, 0, "Kalakscion, Hunger Tyrant");
    cast_with(&mut g, legend, first);
    assert_eq!(tokens(&g, 0, "Knight").len(), 2);
    // Affinity: {4}{W}{W} with exactly four lands needs two Knights.
    for (knights, castable) in [(1, false), (2, true)] {
        let mut g = game_with(2, 0);
        for _ in 0..4 {
            put(&mut g, 0, "Plains");
        }
        for _ in 0..knights {
            put(&mut g, 0, "Knight of the White Orchid");
        }
        let c = hand(&mut g, 0, "The Circle of Loyalty");
        assert_eq!(
            g.legal_actions().contains(&Action::Cast(c)),
            castable,
            "{knights}"
        );
    }
}

#[test]
fn flight_of_equenauts_can_be_convoked() {
    for (helpers, castable) in [(0, false), (8, true)] {
        let mut g = game_with(2, 0);
        for _ in 0..helpers {
            put(&mut g, 0, "Savannah Lions");
        }
        let c = hand(&mut g, 0, "Flight of Equenauts");
        assert_eq!(g.legal_actions().contains(&Action::Cast(c)), castable);
        if castable {
            cast_with(&mut g, c, first);
            assert_eq!(g.obj(c).zone, Zone::Battlefield);
            assert!(g.keywords(c).has(Keywords::FLYING));
        }
    }
}

#[test]
fn primaris_chaplain_has_battle_cry_and_turns_indestructible() {
    let mut g = game2();
    let p = put(&mut g, 0, "Primaris Chaplain");
    let b = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Grizzly Bears");
    let power = g.power(p);
    assert!(!g.keywords(p).has(Keywords::INDESTRUCTIBLE));
    attack(&mut g, &[p, b]);
    settle(&mut g);
    assert!(g.keywords(p).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(g.power(p), power, "each other attacker");
    assert_eq!(pt(&g, b), (3, 2));
    assert_eq!(pt(&g, home), (2, 2), "not attacking");
    advance(&mut g, |g| g.active == 1);
    assert!(!g.keywords(p).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn taste_of_death_makes_everyone_sacrifice_three() {
    let mut g = multi(3);
    for (p, n) in [(0, 1), (1, 4), (2, 3)] {
        for _ in 0..n {
            put(&mut g, p, "Grizzly Bears");
        }
    }
    let keep = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Taste of Death");
    let mut asked = Vec::new();
    cast_with(&mut g, c, |g: &Game| {
        if let (Some(Decision::SacrificeCreatures { .. }), Pending::Decide(p)) = (&g.decision, g.pending) {
            asked.push(p);
        }
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|&a| a != Action::Pick(keep))
            .unwrap_or(l[0])
    });
    assert!(asked.contains(&1), "its controller chooses");
    let left: Vec<usize> = (0..3).map(|p| named(&g, p, "Grizzly Bears").len()).collect();
    assert_eq!(left, vec![0, 1, 0]);
    assert_eq!(g.obj(keep).zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Food").len(), 3);
}

#[test]
fn titan_of_eternal_fire_arms_humans() {
    let mut g = game2();
    let t = put(&mut g, 0, "Titan of Eternal Fire");
    let human = put(&mut g, 0, "Dragon Sniper");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Dragon Sniper");
    let l = g.legal_actions();
    assert!(l.contains(&Action::Activate(human, 0)));
    for x in [t, bears, theirs] {
        assert!(!l.contains(&Action::Activate(x, 0)));
    }
    act(&mut g, Action::Activate(human, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 39]);
    assert!(g.obj(human).tapped);
    // The Human deals the damage: one with lifelink gains the life.
    let linked = put(&mut g, 0, "Charity Extractor");
    act(&mut g, Action::Activate(linked, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![41, 38]);
}

#[test]
fn encroaching_wastes_destroys_a_nonbasic_land() {
    let mut g = game2();
    let w = put(&mut g, 0, "Encroaching Wastes");
    let target = put(&mut g, 1, "Command Tower");
    let n = g.def_of(w).activated.len() - 1;
    act(&mut g, Action::Activate(w, n));
    let t = object_targets(&g);
    assert!(t.contains(&target));
    assert!(t.iter().all(|&x| !g.def_of(x).types.basic), "nonbasic only");
    run(&mut g, pick(vec![Target::Object(target)]));
    assert_eq!(g.obj(target).zone, Zone::Graveyard);
    assert_eq!(g.obj(w).zone, Zone::Graveyard, "sacrificed");
}

#[test]
fn lashwrithe_counts_swamps_and_can_be_moved_for_life() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Lashwrithe");
    cast_with(&mut g, c, first);
    let germ = tokens(&g, 0, "Phyrexian Germ");
    assert_eq!(germ.len(), 1);
    assert_eq!(pt(&g, germ[0]), (5, 5), "five Swamps");
    put(&mut g, 0, "Swamp");
    put(&mut g, 1, "Swamp");
    assert_eq!(pt(&g, germ[0]), (6, 6), "yours only");
    // With black mana to spare, how many pips to pay with life is the player's choice.
    let cat = put(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::Activate(c, 0));
    let mut asked = false;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::LpEcPipsAsLife { .. })) {
            asked = true;
            assert!([0, 1, 2].iter().all(|&k| l.contains(&Action::Amount(k))));
            return Action::Amount(1);
        }
        pick(vec![Target::Object(cat)])(g)
    });
    assert!(asked);
    assert_eq!(pt(&g, cat), (2 + 6, 1 + 6));
    assert_eq!(life(&g), vec![38, 40]);
    let b = put(&mut g, 0, "Grizzly Bears");
    // No black mana: the equip cost is paid with 4 life.
    let swamps = named(&g, 0, "Swamp");
    for s in swamps {
        g.objects[s.0 as usize].tapped = true;
    }
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(pt(&g, b), (8, 8));
    assert_eq!(life(&g), vec![34, 40]);
    assert_ne!(g.obj(germ[0]).zone, Zone::Battlefield, "a 0/0 again");
}

#[test]
fn dirge_of_dread_gives_fear_and_cycles() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dirge of Dread");
    cast_with(&mut g, c, first);
    assert!(g.keywords(mine).has(Keywords::FEAR) && g.keywords(theirs).has(Keywords::FEAR));
    advance(&mut g, |g| g.active == 1);
    assert!(!g.keywords(mine).has(Keywords::FEAR));
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dirge of Dread");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        [Action::Yes, Action::Target(Target::Object(mine))]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), before, "cycled for a card");
    assert!(g.keywords(mine).has(Keywords::FEAR));
    assert!(!g.keywords(other).has(Keywords::FEAR));
}

#[test]
fn bad_river_enters_tapped_and_fetches() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Bad River");
    act(&mut g, Action::PlayLand(c));
    settle(&mut g);
    assert!(g.obj(c).tapped);
    g.objects[c.0 as usize].tapped = false;
    let sea = g.add_card(0, cid("Watery Grave"), Zone::Library);
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(forest)));
        if l.contains(&Action::Pick(sea)) {
            Action::Pick(sea)
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(g.obj(sea).zone, Zone::Battlefield);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], 40, "no life for the fetch");
}

#[test]
fn colossal_might_pumps_and_tramples() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Colossal Might");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(pt(&g, b), (6, 4));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    advance(&mut g, |g| g.active == 1);
    assert_eq!(pt(&g, b), (2, 2));
}

#[test]
fn bonesplitter_moves_for_one() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    let e = put(&mut g, 0, "Bonesplitter");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(pt(&g, b), (4, 2));
}

#[test]
fn servant_of_the_conduit_makes_mana_for_energy() {
    let mut g = game2();
    let c = put(&mut g, 0, "Servant of the Conduit");
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "no energy to pay"
    );
    let mut g = game_with(2, 0);
    for land in ["Forest", "Forest"] {
        put(&mut g, 0, land);
    }
    let c = hand(&mut g, 0, "Servant of the Conduit");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].energy, 2);
    g.objects[c.0 as usize].since_turn = 0;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(3)) {
            Action::Mode(3)
        } else {
            l[0]
        }
    });
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 37, "red from the Servant");
    assert_eq!(g.players[0].energy, 1);
    assert!(g.obj(c).tapped);
}

#[test]
fn gift_of_paradise_gains_life_and_doubles_the_land() {
    let mut g = game_with(2, 0);
    let lands: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Forest")).collect();
    let c = hand(&mut g, 0, "Gift of Paradise");
    cast_with(&mut g, c, pick(vec![Target::Object(lands[0])]));
    assert_eq!(life(&g), vec![43, 40]);
    assert_eq!(g.obj(c).attached_to.map(|x| x.0), Some(lands[0]));
    g.objects[lands[0].0 as usize].tapped = false;
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else {
            l[0]
        }
    });
    assert!(g.obj(lands[0]).tapped, "the land is tapped for it");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert!(!g.legal_actions().contains(&Action::Cast(bears)), "both are blue");
    for _ in 0..2 {
        let turtle = hand(&mut g, 0, "Aegis Turtle");
        act(&mut g, Action::Cast(turtle));
        settle(&mut g);
        assert_eq!(g.obj(turtle).zone, Zone::Battlefield);
    }
    let third = hand(&mut g, 0, "Aegis Turtle");
    assert!(!g.legal_actions().contains(&Action::Cast(third)), "two mana only");
}

#[test]
fn advanced_reconstruction_levels_up() {
    let mut g = game2();
    let c = put(&mut g, 0, "Advanced Reconstruction");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let old = graveyard(&mut g, 0, "Grizzly Bears");
    let milled = g.add_card(0, cid("Shock"), Zone::Library);
    let drawn = g.add_card(0, cid("Opt"), Zone::Library);
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(drawn).zone, Zone::Hand);
    let exiled: Vec<ObjId> = [old, milled]
        .into_iter()
        .filter(|&x| g.obj(x).zone == Zone::Exile)
        .collect();
    assert_eq!(exiled.len(), 1, "one of the two at random");
    assert_eq!(life(&g)[1], 40, "level 1: no damage");
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(exiled[0])), "playable this turn");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    // Level 2: a card leaving the graveyard deals 2.
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g)[1], 38);
    act(&mut g, Action::Activate(c, 1));
    settle(&mut g);
    // Level 3: spells from exile cost {2} less, spells from hand don't.
    let mut n = 0;
    for p in [exiled[0], bolt] {
        n += usize::from(g.obj(p).zone == Zone::Hand);
    }
    assert_eq!(n, 1);
    for l in g.battlefield.clone() {
        if g.obj(l).controller == 0 && g.def_of(l).types.land {
            g.objects[l.0 as usize].tapped = true;
        }
    }
    let island = named(&g, 0, "Forest")[0];
    g.objects[island.0 as usize].tapped = false;
    let from_hand = hand(&mut g, 0, "Alpine Grizzly");
    let zone_card = g.add_card(0, cid("Alpine Grizzly"), Zone::Exile);
    let turn = g.turn;
    g.objects[zone_card.0 as usize].playable = Some((0, turn));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(zone_card)), "{{2}}{{G}} for {{G}}");
    assert!(!l.contains(&Action::Cast(from_hand)));
}

#[test]
fn vorapede_comes_back_once() {
    let mut g = game2();
    let v = put(&mut g, 0, "Vorapede");
    assert!(g.keywords(v).has(Keywords::VIGILANCE) && g.keywords(v).has(Keywords::TRAMPLE));
    assert_eq!(pt(&g, v), (5, 4));
    let kill = hand(&mut g, 1, "Murder");
    act(&mut g, Action::PassPriority);
    cast_with(&mut g, kill, pick(vec![Target::Object(v)]));
    assert_eq!(g.obj(v).zone, Zone::Battlefield, "undying");
    assert_eq!(pt(&g, v), (6, 5), "with a +1/+1 counter");
    let kill = hand(&mut g, 0, "Murder");
    cast_with(&mut g, kill, pick(vec![Target::Object(v)]));
    assert_eq!(g.obj(v).zone, Zone::Graveyard, "it had a counter");
}

/// Seat 0's end step on `turn`: the bead modes offered, and `m` chosen and resolved.
fn bead(g: &mut Game, turn: u32, m: u8) -> Vec<Action> {
    begin_turn(g, turn, 0);
    advance(g, |g| {
        matches!(g.decision, Some(Decision::ChooseMode)) || g.active != 0
    });
    assert_eq!((g.active, g.step), (0, Step::End));
    let offered = g.legal_actions();
    act(g, Action::Mode(m));
    settle(g);
    offered
}

#[test]
fn kimoyo_beads_uses_each_bead_once_until_it_returns() {
    let mode = Action::Mode;
    let mut g = game2();
    let beads = put(&mut g, 0, "Kimoyo Beads");
    let before = life(&g);
    assert_eq!(bead(&mut g, 3, 1), [mode(0), mode(1), mode(2)]);
    let made = tokens(&g, 0, "Soldier");
    assert_eq!(made.len(), 2);
    assert_eq!(pt(&g, made[0]), (1, 1));
    assert_eq!(g.colors_of(made[0]), [true, false, false, false, false]);

    begin_turn(&mut g, 5, 0);
    advance(&mut g, |g| matches!(g.decision, Some(Decision::ChooseMode)));
    assert_eq!(
        g.legal_actions(),
        [mode(0), mode(2)],
        "not the Communication Bead again"
    );
    let h = hand_len(&g, 0);
    act(&mut g, mode(0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 1);

    let zcc = g.obj(beads).zcc;
    assert_eq!(bead(&mut g, 7, 2), [mode(2)]);
    assert_eq!(life(&g), [before[0] + 3, before[1]]);
    assert_eq!(g.obj(beads).zone, Zone::Battlefield);
    assert!(g.obj(beads).zcc > zcc, "a new object");

    assert_eq!(
        bead(&mut g, 9, 1),
        [mode(0), mode(1), mode(2)],
        "every bead again"
    );
    assert_eq!(tokens(&g, 0, "Soldier").len(), 4);
}

#[test]
fn kimoyo_beads_waits_for_your_own_end_step() {
    let mut g = game2();
    put(&mut g, 0, "Kimoyo Beads");
    begin_turn(&mut g, 4, 1);
    advance(&mut g, |g| {
        assert!(
            !matches!(g.decision, Some(Decision::ChooseMode)),
            "on turn {}",
            g.turn
        );
        g.active == 0
    });
}
