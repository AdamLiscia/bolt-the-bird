//! Cards push 5, lane MN: Modern meta cards (second half). Scripts in src/scripts/w5_mn.rs. Helpers from handoff/push4/test_helpers.rs.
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

/// Pays mana rather than life for Phyrexian pips if asked, else the first legal answer.
fn mana_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Amount(0)) {
        Action::Amount(0)
    } else {
        l[0]
    }
}

/// A permanent that has been there since an earlier turn (not "entered this turn").
fn old(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

/// Passes to the active player's declare-attackers decision.
fn to_attacks(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
}

fn graveyard_sizes(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].graveyard.len()).collect()
}

#[test]
fn wild_nacatl_grows_with_a_mountain_and_a_plains() {
    let mut g = game_with(2, 0);
    let cat = put(&mut g, 0, "Wild Nacatl");
    assert_eq!((g.power(cat), g.toughness(cat)), (1, 1));
    put(&mut g, 1, "Mountain");
    assert_eq!(g.power(cat), 1, "an opponent's Mountain doesn't count");
    put(&mut g, 0, "Mountain");
    assert_eq!((g.power(cat), g.toughness(cat)), (2, 2));
    put(&mut g, 0, "Mountain");
    assert_eq!(g.power(cat), 2, "one bonus per land type");
    put(&mut g, 0, "Plains");
    assert_eq!((g.power(cat), g.toughness(cat)), (3, 3));
}

#[test]
fn mutagenic_growth_pumps_for_mana_or_two_life() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mutagenic Growth");
    cast_with(&mut g, m, mana_first);
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 4));
    assert_eq!(g.players[0].life, 40);
    // No green: 2 life instead.
    let mut g = game_with(2, 0);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mutagenic Growth");
    act(&mut g, Action::CastAlternative(m));
    run(&mut g, first);
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 4));
    assert_eq!(g.players[0].life, 38);
}

#[test]
fn marrow_shards_hits_only_attacking_creatures() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let shards = hand(&mut g, 0, "Marrow Shards");
    to_attacks(&mut g);
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::FinishAttacks);
    assert_eq!(g.pending, Pending::Priority(0));
    cast_with(&mut g, shards, mana_first);
    assert_eq!(g.obj(a).damage, 1);
    assert_eq!(g.obj(home).damage, 0);
    assert_eq!(g.obj(theirs).damage, 0);
}

#[test]
fn ruin_crab_mills_each_opponent_three_on_landfall() {
    let mut g = game_n(4);
    put(&mut g, 0, "Ruin Crab");
    let land = hand(&mut g, 0, "Island");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(graveyard_sizes(&g), vec![0, 3, 3, 3]);
    // An opponent's land doesn't trigger it.
    put(&mut g, 2, "Island");
    settle(&mut g);
    assert_eq!(graveyard_sizes(&g), vec![0, 3, 3, 3]);
}

#[test]
fn faerie_macabre_exiles_two_graveyard_cards_from_hand() {
    let mut g = game_n(4);
    let fm = hand(&mut g, 0, "Faerie Macabre");
    let a = graveyard(&mut g, 1, "Grizzly Bears");
    let b = graveyard(&mut g, 2, "Lightning Bolt");
    let c = graveyard(&mut g, 2, "Shock");
    act(&mut g, Action::Activate(fm, 0));
    act(&mut g, Action::Target(obj(a)));
    assert!(
        !object_targets(&g).contains(&a),
        "the same card can't be chosen twice"
    );
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!(g.obj(fm).zone, Zone::Graveyard, "discarded as the cost");
    assert_eq!(g.obj(a).zone, Zone::Exile);
    assert_eq!(g.obj(b).zone, Zone::Exile);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn faerie_macabre_exiles_up_to_two_one_target() {
    let mut g = game_n(4);
    let fm = hand(&mut g, 0, "Faerie Macabre");
    let a = graveyard(&mut g, 2, "Grizzly Bears");
    let b = graveyard(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Activate(fm, 0));
    act(&mut g, Action::Target(obj(a)));
    assert!(g.legal_actions().contains(&Action::No), "up to two: stop at one");
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.obj(fm).zone, Zone::Graveyard, "discarded as the cost");
    assert_eq!(g.obj(a).zone, Zone::Exile);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn force_of_despair_destroys_only_creatures_that_entered_this_turn() {
    let mut g = game2();
    let force = hand(&mut g, 0, "Force of Despair");
    let murder = hand(&mut g, 0, "Murder");
    assert!(
        !g.legal_actions().contains(&Action::CastWith(force, murder)),
        "not free on your own turn"
    );
    turn_of(&mut g, 4, 1);
    let stayed = old(&mut g, 1, "Grizzly Bears");
    let mine = old(&mut g, 0, "Grizzly Bears");
    // Cast and resolved this turn, so it really entered this turn.
    let fresh = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, fresh, first);
    assert_eq!(g.obj(fresh).zone, Zone::Battlefield);
    assert_eq!(g.pending, Pending::Priority(1));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    let lands_tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    act(&mut g, Action::CastWith(force, murder));
    settle(&mut g);
    assert_eq!(g.obj(murder).zone, Zone::Exile);
    assert_eq!(g.obj(fresh).zone, Zone::Graveyard);
    assert_eq!(g.obj(stayed).zone, Zone::Battlefield);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    assert_eq!(
        g.permanents(0).filter(|&x| g.obj(x).tapped).count(),
        lands_tapped,
        "no mana paid"
    );
}

#[test]
fn hydroelectric_specimen_may_redirect_a_single_target_spell_to_itself() {
    for redirect in [true, false] {
        let mut g = game2();
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        let spec = hand(&mut g, 0, "Hydroelectric Specimen // Hydroelectric Laboratory");
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(1));
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(0)));
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(0));
        act(&mut g, Action::Cast(spec));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(obj(bolt))) {
                Action::Target(obj(bolt))
            } else if l.contains(&Action::Yes) {
                if redirect {
                    Action::Yes
                } else {
                    Action::No
                }
            } else {
                l[0]
            }
        });
        let s = g
            .permanents(0)
            .find(|&x| g.def_of(x).name.starts_with("Hydroelectric"))
            .expect("specimen");
        if redirect {
            assert_eq!((g.players[0].life, g.obj(s).damage), (40, 3));
        } else {
            assert_eq!((g.players[0].life, g.obj(s).damage), (37, 0));
        }
    }
    let def = &set("CMD").unwrap().defs[cid("Hydroelectric Specimen // Hydroelectric Laboratory")];
    let back = def.back.as_ref().expect("the land back");
    assert!(def.modal_back && back.shock_land && back.zones.shock_life == 3);
}

#[test]
fn abstergo_entertainment_returns_a_historic_card_then_exiles_all_graveyards() {
    let mut g = game_n(4);
    let ab = put(&mut g, 0, "Abstergo Entertainment");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(
        !object_targets_after(&mut g.clone(), ab).contains(&bear),
        "not historic"
    );
    for q in 1..4 {
        graveyard(&mut g, q, "Lightning Bolt");
    }
    act(&mut g, Action::Activate(ab, 0));
    run(&mut g, pick(vec![obj(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    assert_eq!(g.obj(ab).zone, Zone::Exile);
    assert_eq!(graveyard_sizes(&g), vec![0, 0, 0, 0]);
}

#[test]
fn abstergo_entertainment_with_no_target_still_exiles_all_graveyards() {
    let mut g = game_n(4);
    let ab = put(&mut g, 0, "Abstergo Entertainment");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    for q in 1..4 {
        graveyard(&mut g, q, "Lightning Bolt");
    }
    let hand_before = g.players[0].hand.len();
    act(&mut g, Action::Activate(ab, 0));
    assert!(g.legal_actions().contains(&Action::No), "up to one");
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), hand_before, "nothing returned");
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    assert_eq!(g.obj(ab).zone, Zone::Exile);
    assert_eq!(graveyard_sizes(&g), vec![0, 0, 0, 0]);
}

/// The object targets offered by activating `id`'s first ability.
fn object_targets_after(g: &mut Game, id: ObjId) -> Vec<ObjId> {
    act(g, Action::Activate(id, 0));
    object_targets(g)
}

#[test]
fn bloodchiefs_thirst_kills_small_things_or_anything_kicked() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let thirst = hand(&mut g, 0, "Bloodchief's Thirst");
    act(&mut g, Action::Cast(thirst));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&bear) && !offered.contains(&angel),
        "mana value 2 or less"
    );
    act(&mut g, Action::Target(obj(bear)));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    let thirst = hand(&mut g, 0, "Bloodchief's Thirst");
    act(&mut g, Action::CastKicked(thirst));
    assert!(object_targets(&g).contains(&angel));
    act(&mut g, Action::Target(obj(angel)));
    settle(&mut g);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
}

#[test]
fn glistening_deluge_shrinks_all_and_green_or_white_more() {
    let mut g = game2();
    let red = put(&mut g, 1, "Shivan Dragon");
    let white = put(&mut g, 1, "Serra Angel");
    let green = put(&mut g, 0, "Grizzly Bears");
    let black = put(&mut g, 0, "Gray Merchant of Asphodel");
    let deluge = hand(&mut g, 0, "Glistening Deluge");
    cast_with(&mut g, deluge, first);
    assert_eq!((g.power(red), g.toughness(red)), (4, 4));
    assert_eq!((g.power(white), g.toughness(white)), (1, 1));
    assert_eq!((g.power(black), g.toughness(black)), (1, 3));
    assert_eq!(g.obj(green).zone, Zone::Graveyard);
}

#[test]
fn cling_to_dust_gains_for_a_creature_card_draws_otherwise_and_escapes() {
    let mut g = game2();
    let bear = graveyard(&mut g, 1, "Grizzly Bears");
    let bolt = graveyard(&mut g, 1, "Lightning Bolt");
    let cling = hand(&mut g, 0, "Cling to Dust");
    cast_with(&mut g, cling, pick(vec![obj(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    assert_eq!(g.players[0].life, 43);
    let hand_before = g.players[0].hand.len();
    let cling = hand(&mut g, 0, "Cling to Dust");
    cast_with(&mut g, cling, pick(vec![obj(bolt)]));
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    assert_eq!(g.players[0].life, 43);
    assert_eq!(g.players[0].hand.len(), hand_before + 1, "cast one, drew one");
    // Escape: {3}{B} and five other cards from your graveyard.
    let target = graveyard(&mut g, 1, "Shock");
    for _ in 0..6 {
        graveyard(&mut g, 0, "Plains");
    }
    let before = g.players[0].graveyard.len();
    let cling = g.players[0]
        .graveyard
        .iter()
        .copied()
        .find(|&c| g.def_of(c).name == "Cling to Dust")
        .expect("cling");
    let escape = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastFromGraveyard(c) | Action::CastAlternative(c) | Action::CastFlashback(c) if *c == cling))
        .expect("escape offered");
    act(&mut g, escape);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(target))) {
            Action::Target(obj(target))
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(target).zone, Zone::Exile);
    assert_eq!(
        g.players[0].graveyard.len(),
        before - 5,
        "five others exiled, Cling back"
    );
    assert_eq!(
        g.obj(cling).zone,
        Zone::Graveyard,
        "escape doesn't exile an instant (CR 702.138)"
    );
}

#[test]
fn every_lane_w5_mn_card_is_supported() {
    // Parked, one line per card (the rest of the list is scripted in src/scripts/w5_mn.rs):
    // Salvage Titan: [needs:cost][needs:choice] "sacrifice three artifacts rather than pay" (alt_cost_ext sacrifices creatures, engine-picked); exiling three artifact cards from your graveyard as a cost.
    // Ajani, Nacatl Pariah // Ajani, Nacatl Avenger: [needs:token=2/1 white Cat Warrior][needs:choice] not grown; the back's 0 has a reflexive red-permanent check and its -4 has each opponent keep one artifact, creature, enchantment and planeswalker.
    // Fallaji Archaeologist: [needs:branch] may put a noncreature, nonland card from among the milled cards into your hand, a +1/+1 counter if you don't.
    // Celestial Purge: [needs:other] no "black or red permanent" target filter (Filter::color is one color; LpPdCheck::RedOrGreen is for spells).
    // The Wandering Emperor: [needs:other] loyalty abilities at instant speed only the turn it entered (loyalty_at_instant_speed has no condition); samurai_2_2_white_vigilance is grown.
    // Detective's Phoenix: [needs:zone-cast][needs:cost] bestow with collect evidence 6, cast from the graveyard using bestow.
    // Fear of Missing Out: [needs:count][needs:other] delirium first-attack trigger with an additional combat; the enters discard-then-draw is a non-cycling discard-draw.
    // Hollow One: [needs:cost] {2} less for each card cycled or discarded this turn (no such Reduction).
    // Gemstone Mine: [needs:counters] "if there are no mining counters, sacrifice it" inside the mana ability (a last-counter trigger would use the stack).
    // Chancellor of the Annex: [needs:other] reveal from the opening hand.
    // Chancellor of the Tangle: [needs:other] reveal from the opening hand for {G} at the first main phase.
    // Providence: [needs:other] reveal from the opening hand; "your life total becomes 26".
    // Plunge into Darkness: [needs:count][needs:cost] sacrifice any number, pay any amount of life and look at that many; entwine.
    // Spoils of the Vault: [needs:choice] choose a card name; reveal until it.
    // Serum Powder: [needs:other] exile your hand and draw that many any time you could mulligan.
    // Indomitable Creativity: [needs:count] X targets; each controller reveals until an artifact or creature card and puts it onto the battlefield.
    // Transmogrify: [needs:other] the exiled creature's controller reveals until a creature card, the rest shuffled in (RevealUntilCreatureOntoBattlefield is yours, rest on the bottom).
    // Iona, Shield of Emeria: [needs:choice][needs:other] choose a color as it enters; opponents can't cast spells of that color.
    // Fable of the Mirror-Breaker // Reflection of Kiki-Jiki: [needs:token=2/2 red Goblin Shaman with "Whenever this token attacks, create a Treasure token."] not grown (chapter II and the back's copy look available).
    // Ketramose, the New Dawn: [needs:count][needs:keyword-trigger] can't attack or block unless seven or more cards are in exile; "cards put into exile from graveyards and/or the battlefield during your turn" trigger.
    // Waterlogged Teachings // Inundated Archive: [needs:other] no SearchFor "an instant card or a card with flash".
    // Suppression Ray // Orderly Plaza: [needs:counters][needs:choice] pay any amount of {E}, then choose up to that many of the tapped creatures for stun counters.
    // Goblin Charbelcher: [needs:count][needs:branch] reveal until a land, damage per nonland revealed, doubled for a Mountain, bottom in any order.
    // Tameshi, Reality Architect: [needs:other] "noncreature permanents returned to hand" once-a-turn trigger; return a land as a cost.
    // Unable to Scream: [needs:other] the Aura adds the artifact type and Toy "in addition to its other types" (enchanted_card_types_become replaces them); a face-down creature can't be turned face up.
    // Unholy Heat: [needs:branch] delirium checked on resolution (no delirium Condition or W3cBCond).
    // Dragon's Rage Channeler: [needs:other] delirium "attacks each combat if able" (must_attack isn't conditional); the surveil trigger and the delirium pump exist.
    // Violent Urge: [needs:branch] delirium double strike checked on resolution.
    // Lava Dart: [needs:cost] flashback "sacrifice a Mountain" (flashback_sacrifice is creatures; W3cEWay::sacrifice_land is any land).
    // Ensnaring Bridge: [needs:count] creatures with power greater than your hand size can't attack.
    // Sundering Titan: [needs:choice] its controller chooses a land of each basic land type to destroy.
    // Thought Distortion: [needs:other] exile all noncreature, nonland cards from target opponent's hand and graveyard.
    // March of Wretched Sorrow: [needs:cost] exile any number of black cards from your hand, {2} less for each.
    // Illness in the Ranks: [needs:other] no static scope for every creature token (anyone's).
    // Ashiok, Dream Render: [needs:other] "can't cause their controller to search their library" (opponents_cant_search also stops searches your spells make them do).
    // Drown in the Loch: [needs:count] mana value at most the cards in the target's controller's graveyard.
    // Goryo's Vengeance: [needs:other] splice onto Arcane.
    // Seasoned Pyromancer: [needs:count] an Elemental token for each nonland card discarded this way.
    // Nethergoyf: [needs:cost][needs:choice] escape exiling any number of other cards with four or more card types among them (the CDA exists as W3cA cda).
    // Break the Ice: [needs:other] no "land that is snow or could produce {C}" target filter.
    // Dreams of Steel and Oil: [needs:choice] choose an artifact or creature card from the revealed hand and another from their graveyard.
    // Wasteland Strangler: [needs:branch][needs:choice] may put a card an opponent owns from exile into its owner's graveyard; if you do, -3/-3.
    // Liliana of the Veil: [needs:choice] -6 separates all permanents target player controls into two piles.
    // Ob Nixilis, the Adversary: [needs:copy][needs:cost] casualty X, the copy with starting loyalty X.
    // Extirpate: [needs:other] split second; search graveyard, hand and library for cards with the same name.
    // Shelldock Isle: [needs:branch] PlayHideaway has no "a library has twenty or fewer cards" condition.
    // Tasha's Hideous Laughter: [needs:count] exile until total mana value 20 or greater.
    // Archive Trap: [needs:cost] free if an opponent searched their library this turn (no such record).
    // Emrakul, the Aeons Torn: [needs:other] protection from spells that are one or more colors (annihilator, the extra-turn cast trigger and the shuffle exist).
    // The Stone Brain: [needs:choice] choose a card name.
    // Lantern of Insight: [needs:other] "Target player shuffles" (the revealed top card is information only, as Courser of Kruphix's).
    // Pyxis of Pandemonium: [needs:other] face-down exile per player, later the permanent cards onto the battlefield.
    // Void Mirror: [needs:other] "if no colored mana was spent to cast it" for any player's spell.
    // The Filigree Sylex: [needs:counters] destroy by its oil counters; remove ten oil counters from among permanents you control.
    // Portent of Calamity: [needs:zone-cast][needs:choice] exile one card per card type, a free cast with four or more.
    for name in bolt_cards::scripts::W5_MN_SCRIPTED {
        supported(name);
    }
}
