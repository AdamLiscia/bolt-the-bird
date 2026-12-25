//! Cards push 5, lane G. Scripts in src/scripts/w5_g.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// From the main phase: `attackers` attack seat `q`, and their attack triggers resolve with `f`.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "no attack: {:?} {:?}", g.step, g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
    for &a in attackers {
        if g.multi_combat {
            act(g, Action::AttackPlayer(a, q));
        } else {
            act(g, Action::Attack(a));
        }
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// The rest of combat, unblocked, answering with `f`, to the second main phase.
fn unblocked(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 400, "stuck at {:?} {:?}", g.step, g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn has(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn yard(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

/// `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != id);
    lib.push(id);
    id
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// Passes to `p`'s next end step (its triggers resolved with the first legal answer).
fn to_end(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

/// `p` casts Murder on `x` at the next chance (now, with priority) and it resolves with `f` answering.
fn kill(g: &mut Game, x: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    let mut done = false;
    run(g, |g| {
        let t = Action::Target(Target::Object(x));
        if !done && g.legal_actions().contains(&t) {
            done = true;
            return t;
        }
        f(g)
    });
    assert_ne!(zone(g, x), Zone::Battlefield);
}

/// Prefers a pick or target of these objects, then yes, then the first legal action.
fn prefer(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        for &x in &want {
            for a in [
                Action::Target(Target::Object(x)),
                Action::Pick(x),
                Action::Discard(x),
            ] {
                if l.contains(&a) {
                    return a;
                }
            }
        }
        yes_or_first(g)
    }
}

fn tap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = true;
    }
}

#[test]
fn every_lane_w5_g_card_is_supported() {
    // Parked, one line each.
    // Twisted Fealty: [needs:other] the Role's "up to one target creature" may be the creature it steals (two target words), but the engine won't offer an object already chosen for the first slot
    // Already supported with no script: Darksteel Relic (keywords only).
    // Undead Hand Ninja: [needs:keyword-trigger] "one or more creature cards leave your graveyard" (CreatureCardLeavesYourGraveyard fires per card, CardsLeaveYourGraveyard for any card)
    // Thunderous Velocipede: [needs:counters] other Vehicles and creatures enter with one or three extra +1/+1 counters by mana value
    // Repay in Kind: [needs:other] each player's life total becomes the lowest life total among all players
    // Case of the Uneaten Feast: [needs:zone-cast] solved: creature cards in your graveyard gain "you may cast this card from your graveyard" until end of turn
    // Sami, Wildcat Captain: [needs:cost] spells you cast have affinity for artifacts
    // Pyre of Heroes: [needs:other] the found creature must share a creature type with the sacrificed one (SearchCreatureBySacrificedMv has no type check)
    // Kagha, Shadow Archdruid: [needs:zone-cast] once each turn play a land or cast a permanent spell from cards put into your graveyard from your library this turn
    // Alpharael, Stonechosen: [needs:random][needs:keyword-trigger] ward: discard at random; void (a spell was warped this turn)
    // Invisible Woman, Sue Storm: [needs:counters] trigger: you put +1/+1 counters on other Heroes you control (token wall_0_4_defender exists)
    // Baneslayer Angel: [needs:other] protection from two subtypes (Demons and Dragons); protection_from_subtype holds one
    // Kor Haven: [needs:other] prevent all combat damage dealt by target attacking creature (only "to and by" exists)
    // Martyr of Sands: [needs:cost] reveal X white cards from your hand as a cost
    // Fatal Push: [needs:branch] destroy only if mana value 2 or less (4 or less with revolt), checked on resolution
    // Season of Loss: [needs:other] pawprint modes ({P} worth, same mode more than once)
    // Donatello, Mutant Mechanic: [needs:counters] an artifact becomes a 0/0 Robot with counters; move a dying artifact's counters
    // Flamescroll Celebrant // Revel in Silence: [needs:keyword-trigger] an opponent activates a non-mana ability; back face Revel in Silence
    // Decree of Annihilation: [needs:other] exile all artifacts, creatures, lands, graveyards and hands; cycle trigger destroys all lands
    // Márton Stromgald: [needs:count] +1/+1 for each other attacking (blocking) creature
    // Wildgrowth Archaic: [needs:counters] your creature spells enter with counters per color of mana spent on them
    // Michelangelo, Mutant BFF: [needs:other] "can't be blocked by more than one creature" granted to your creatures with counters
    // Norman Osborn // Green Goblin: [needs:other] transform; Green Goblin's mayhem for graveyard cards
    // M.O.D.O.K., Evil Intellect: [needs:other] target opponent sacrifices a nontoken creature (no target-player nontoken sacrifice)
    // Doctor Doom: [needs:branch] indestructible as long as you control an artifact creature or a Plan
    // Glamdring, Foe-hammer // Gleam of Death: [needs:cost] instants and sorceries cost {X} less, X the equipped creature's power
    // Eddie Brock // Venom, Lethal Protector: [needs:other] transform; Venom's sacrifice, draw X, put a permanent with mana value X or less
    // Superior Spider-Man: [needs:copy] enter as a copy of a creature card in any graveyard, then exile it
    // Super Intelligence: [needs:multiplayer] trigger at the upkeep of the enchanted creature's controller, who draws
    // Season of Weaving: [needs:other] pawprint modes
    // Azula, Cunning Usurper: [needs:zone-cast] cast cards exiled with her, with flash and any mana
    // Aether Revolt: [needs:keyword-trigger] revolt noncombat damage +2; whenever you get energy
    // Stonehewer Giant: [needs:other] search an Equipment onto the battlefield attached to a creature you control
    // The Destined White Mage: [needs:count] full party
    // Crypt Rats: [needs:cost] spend only black mana on X
    // Dawnglade Regent: [needs:branch] permanents you control have hexproof while you're the monarch (no monarch static condition)
    // Ral Zarek, Guest Lecturer: [needs:random] flip five coins; any number of target players each discard
    // Standstill: [needs:multiplayer] "when a player casts a spell", that player's opponents draw three
    // The Millennium Calendar: [needs:counters] time counters per permanent untapped, doubling, 1,000 counters
    // Reckless Bushwhacker: [needs:cost] surge
    // Incinerator of the Guilty: [needs:cost] collect evidence X
    // The Enigma Jewel // Locus of Enlightenment: [needs:cost] craft; mana only for activated abilities
    // Spectrum Sentinel: [needs:other] protection from multicolored; a nonbasic land an opponent controls enters
    // Gideon the Oathless: [needs:keyword-trigger] an opponent activates a loyalty ability
    // Call Forth the Tempest // Call Forth the Tempest: [needs:count] damage equal to the total mana value of other spells cast this turn
    // Cecil, Dark Knight // Cecil, Redeemed Paladin: [needs:other] transform on half life (darkness)
    // Devourer of Destiny: [needs:other] reveal from the opening hand; cast trigger exiling a colored permanent
    // Path of Annihilation: [needs:keyword-trigger] you cast a creature spell with mana value 7 or greater
    // Vraska, Golgari Queen: [needs:choice] +2 may sacrifice another permanent of any type
    // Omega, Heartless Evolution: [needs:multiplayer][needs:counters] a target per opponent, X stun counters
    // Raised by Giants: [needs:other] commander creatures you own have base 10/10 and are Giants
    // Transit Mage: [needs:other] search an artifact card with mana value 4 or 5
    // Arwen, Mortal Queen: [needs:counters] indestructible counter cost; lifelink counters
    // Azor's Elocutors: [needs:counters] filibuster counters
    // Sab-Sunen, Luxa Embodied: [needs:counters] even/odd number of counters
    // HYDRA Assault Robot: [needs:keyword-trigger] another Villain and/or artifact you control enters
    // Plunge into Darkness: [needs:other] sacrifice any number; pay any amount of life, look at that many
    // Blech, Loafing Pest: [needs:other] one counter on each Pest, Bat, Insect, Snake and Spider (once for a creature with several)
    // Flamekin Herald: [needs:keyword-trigger] commander spells you cast have cascade
    // Keruga, the Macrosage: [needs:other] companion
    // Urza, Lord Protector: [needs:other] meld
    // Wispdrinker Vampire: [needs:keyword-trigger] another creature you control with power 2 or less enters
    // Bedrock Tortoise: [needs:other] creatures with toughness greater than power assign combat damage by toughness
    // Sigrid, God-Favored: [needs:other] protection from God creatures (subtype protection isn't creature-only); exile until it leaves
    // Flow State: [needs:branch] an instant and a sorcery in your graveyard: two cards instead
    // Joined Researchers // Secret Rendezvous: [needs:other] prepared at end step if an opponent has more cards in hand
    // Aatchik, Emerald Radian: [needs:keyword-trigger] another Insect you control dies (Aatchik is an Insect)
    // Vision of Love: [needs:choice] sacrifice an artifact or discard a card
    // Seasoned Cryomancer: [needs:count] tap up to that many targets for nonland cards discarded
    // Clive, Ifrit's Dominant // Ifrit, Warden of Inferno: [needs:other] transform
    // Super-Adaptoid: [needs:counters] keyword counters for each keyword the target has
    // Chancellor of the Annex: [needs:other] reveal from the opening hand
    // Cursecloth Wrappings: [needs:zone-cast] grant embalm
    // Bombur, Gentle Dreamer: [needs:other] storied (enduring story)
    // Key to the Side-Door: [needs:cost] discard a legendary card with the same name as a legendary permanent you control
    supported("Darksteel Relic");
    for name in bolt_cards::scripts::W5_G_SCRIPTED {
        supported(name);
    }
}

#[test]
fn kozileks_channeler_taps_for_two_colorless() {
    let mut g = game2();
    tap_lands(&mut g, 0);
    let k = put(&mut g, 0, "Kozilek's Channeler");
    let signet = hand(&mut g, 0, "Arcane Signet");
    assert!(
        g.legal_actions().contains(&Action::Cast(signet)),
        "{{C}}{{C}} pays for {{2}}"
    );
    cast_with(&mut g, signet, first);
    assert_eq!(zone(&g, signet), Zone::Battlefield);
    assert!(g.obj(k).tapped);
}

#[test]
fn seal_of_removal_sacrifices_to_bounce() {
    let mut g = game2();
    let seal = put(&mut g, 0, "Seal of Removal");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(seal, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Hand);
    assert_eq!(zone(&g, seal), Zone::Graveyard);
}

#[test]
fn bone_splinters_sacrifices_then_destroys() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 0, "Bone Splinters");
    act(&mut g, Action::CastWith(b, mine));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
}

#[test]
fn tomebound_lich_loots_on_entering() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Tomebound Lich");
    let (h, y) = (hand_len(&g, 0), yard(&g, 0));
    cast_with(&mut g, l, first);
    assert_eq!(zone(&g, l), Zone::Battlefield);
    assert_eq!((hand_len(&g, 0), yard(&g, 0)), (h - 1, y + 1));
}

#[test]
fn tomebound_lich_loots_on_combat_damage_at_four_seats() {
    let mut g = multi(4);
    let l = put(&mut g, 0, "Tomebound Lich");
    let lens = |g: &Game| (0..4).map(|p| (hand_len(g, p), yard(g, p))).collect::<Vec<_>>();
    let before = lens(&g);
    attack(&mut g, &[l], 2, first);
    unblocked(&mut g, |g| {
        assert_eq!(g.pending, Pending::Decide(0), "you discard");
        first(g)
    });
    assert_eq!(life(&g), vec![41, 40, 39, 40], "lifelink; the attacked player");
    let after = lens(&g);
    assert_eq!(after[0], (before[0].0, before[0].1 + 1));
    assert_eq!(after[1..], before[1..]);
}

#[test]
fn data_makes_two_blue_faeries_on_the_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Data, Professor of Humanities");
    // Turn 3's draw step was this turn's first card.
    let c = hand(&mut g, 0, "Curate");
    cast_with(&mut g, c, first);
    let f = tokens(&g, 0, "Faerie");
    assert_eq!(f.len(), 2);
    for x in f {
        assert_eq!(g.colors_of(x), [false, true, false, false, false]);
        assert!(has(&g, x, Keywords::FLYING));
        assert_eq!((g.power(x), g.toughness(x)), (1, 1));
    }
    let c2 = hand(&mut g, 0, "Curate");
    cast_with(&mut g, c2, first);
    assert_eq!(tokens(&g, 0, "Faerie").len(), 2, "not the third");
}

#[test]
fn hop_to_it_makes_three_white_rabbits() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Hop to It");
    cast_with(&mut g, h, first);
    let r = tokens(&g, 0, "Rabbit");
    assert_eq!(r.len(), 3);
    for x in r {
        assert_eq!(g.colors_of(x), [true, false, false, false, false]);
        assert_eq!((g.power(x), g.toughness(x)), (1, 1));
    }
}

#[test]
fn goblin_offensive_makes_x_red_goblins() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Goblin Offensive");
    act(&mut g, Action::CastX(o, 3));
    settle(&mut g);
    let gob = tokens(&g, 0, "Goblin");
    assert_eq!(gob.len(), 3);
    assert_eq!(g.colors_of(gob[0]), [false, false, false, true, false]);
}

#[test]
fn sunscorched_desert_pings_a_far_player_at_four_seats() {
    let mut g = multi(4);
    let d = hand(&mut g, 0, "Sunscorched Desert");
    act(&mut g, Action::PlayLand(d));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(l.contains(&Action::Target(Target::Player(2))));
        Action::Target(Target::Player(2))
    });
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert!(g.def_of(d).mana.unwrap().colorless);
}

#[test]
fn phyrexian_crusader_is_protected_and_infects() {
    let mut g = game2();
    let c = put(&mut g, 0, "Phyrexian Crusader");
    assert!(has(&g, c, Keywords::FIRST_STRIKE));
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    assert!(object_targets(&g).contains(&c), "black Murder can target it");
    act(&mut g, Action::Target(Target::Object(c)));
    // Shock (red) can't.
    let mut g = game2();
    let c = put(&mut g, 0, "Phyrexian Crusader");
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    assert!(!object_targets(&g).contains(&c), "protection from red");
    let mut g = game2();
    let c = put(&mut g, 0, "Phyrexian Crusader");
    attack(&mut g, &[c], 1, first);
    unblocked(&mut g, first);
    assert_eq!(life(&g), vec![40, 40]);
    assert_eq!(g.players[1].poison, 2);
}

#[test]
fn dauthi_embrace_grants_shadow() {
    let mut g = game2();
    let e = put(&mut g, 0, "Dauthi Embrace");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(has(&g, bear, Keywords::SHADOW));
}

#[test]
fn hissing_quagmire_animates_into_a_deathtouch_elemental() {
    let mut g = game2();
    let q = put(&mut g, 0, "Hissing Quagmire");
    assert!(g.def_of(q).enters_tapped);
    act(&mut g, Action::Activate(q, 0));
    settle(&mut g);
    assert!(g.types_of(q).creature && g.types_of(q).land);
    assert_eq!((g.power(q), g.toughness(q)), (2, 2));
    assert!(has(&g, q, Keywords::DEATHTOUCH));
    assert!(g.has_subtype(q, "Elemental"));
    assert_eq!(g.colors_of(q), [false, false, true, false, true]);
}

#[test]
fn cephalopod_sentry_counts_artifacts() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cephalopod Sentry");
    assert_eq!((g.power(c), g.toughness(c)), (1, 5), "itself");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 1, "Sol Ring");
    assert_eq!(g.power(c), 2, "yours only");
}

#[test]
fn seedguide_ash_finds_forests_tapped_when_it_dies() {
    let mut g = game2();
    let a = put(&mut g, 0, "Seedguide Ash");
    let f1 = top(&mut g, 0, "Forest");
    let f2 = top(&mut g, 0, "Forest");
    kill(&mut g, a, prefer(vec![f1, f2]));
    for f in [f1, f2] {
        assert_eq!(zone(&g, f), Zone::Battlefield);
        assert!(g.obj(f).tapped);
    }
}

#[test]
fn circle_of_the_land_druid_mills_four_and_returns_a_land() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Circle of the Land Druid");
    let y = yard(&g, 0);
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(yard(&g, 0), y + 4);
    let f = graveyard(&mut g, 0, "Forest");
    kill(&mut g, c, prefer(vec![f]));
    assert_eq!(zone(&g, f), Zone::Hand);
}

#[test]
fn greater_auramancy_shrouds_other_enchantments_and_enchanted_creatures() {
    let mut g = game2();
    let a = put(&mut g, 0, "Greater Auramancy");
    let seal = put(&mut g, 0, "Seal of Removal");
    assert!(has(&g, seal, Keywords::SHROUD));
    assert!(!has(&g, a, Keywords::SHROUD));
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let tb = hand(&mut g, 0, "Twinblade Blessing");
    cast_with(&mut g, tb, pick(vec![Target::Object(bear)]));
    assert!(has(&g, bear, Keywords::SHROUD));
    assert!(!has(&g, other, Keywords::SHROUD));
}

#[test]
fn shoreline_looter_loots_without_threshold_at_four_seats() {
    let mut g = multi(4);
    let l = put(&mut g, 0, "Shoreline Looter");
    assert!(has(&g, l, Keywords::UNBLOCKABLE));
    let (h, y) = (hand_len(&g, 0), yard(&g, 0));
    attack(&mut g, &[l], 2, first);
    unblocked(&mut g, |g| {
        assert_eq!(g.pending, Pending::Decide(0), "you discard");
        first(g)
    });
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!((hand_len(&g, 0), yard(&g, 0)), (h, y + 1));
}

#[test]
fn shoreline_looter_only_draws_with_threshold() {
    let mut g = multi(4);
    let l = put(&mut g, 0, "Shoreline Looter");
    for _ in 0..7 {
        graveyard(&mut g, 0, "Forest");
    }
    let (h, y) = (hand_len(&g, 0), yard(&g, 0));
    attack(&mut g, &[l], 2, first);
    unblocked(&mut g, |g| panic!("no discard with threshold: {:?}", g.pending));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!((hand_len(&g, 0), yard(&g, 0)), (h + 1, y));
}

#[test]
fn grimgrin_untaps_by_sacrifice_and_kills_a_far_defender_at_four_seats() {
    let mut g = multi(4);
    let gr = put(&mut g, 0, "Grimgrin, Corpse-Born // Grimgrin, Corpse-Born");
    assert!(g.def_of(gr).enters_tapped && g.def_of(gr).doesnt_untap);
    g.objects[gr.0 as usize].tapped = true;
    let fodder = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(gr, 0, fodder));
    settle(&mut g);
    assert_eq!(zone(&g, fodder), Zone::Graveyard);
    assert!(!g.obj(gr).tapped);
    assert_eq!(counters(&g, gr), 1);
    let near = put(&mut g, 1, "Grizzly Bears");
    let far = put(&mut g, 2, "Grizzly Bears");
    attack(&mut g, &[gr], 2, |g| {
        let t = object_targets(g);
        assert!(
            t.contains(&far) && !t.contains(&near),
            "the defending player's: {t:?}"
        );
        Action::Target(Target::Object(far))
    });
    assert_eq!(zone(&g, far), Zone::Graveyard);
    assert_eq!(zone(&g, near), Zone::Battlefield);
    assert_eq!(counters(&g, gr), 2);
}

#[test]
fn oboro_breezecaller_returns_a_land_to_untap_one() {
    let mut g = game2();
    let o = put(&mut g, 0, "Oboro Breezecaller");
    let lands: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Forest")
        .collect();
    let f = lands[0];
    g.objects[f.0 as usize].tapped = true;
    let h = hand_len(&g, 0);
    let back = g.permanents(0).find(|&x| g.def_of(x).name == "Plains").unwrap();
    act(&mut g, Action::ActivateWith(o, 0, back));
    run(&mut g, |g| {
        let t = Action::Target(Target::Object(f));
        if g.legal_actions().contains(&t) {
            t
        } else {
            first(g)
        }
    });
    assert_eq!(hand_len(&g, 0), h + 1, "a land returned");
    assert_eq!(zone(&g, back), Zone::Hand);
    assert!(!g.obj(f).tapped);
}

#[test]
fn vesperlark_evoked_returns_a_small_creature() {
    let mut g = game2();
    let elf = graveyard(&mut g, 0, "Llanowar Elves");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let v = hand(&mut g, 0, "Vesperlark");
    act(&mut g, Action::CastAlternative(v));
    let mut seen = false;
    run(&mut g, |g| {
        let t = object_targets(g);
        if t.contains(&elf) {
            assert!(!t.contains(&bear), "power 2 isn't 1 or less");
            seen = true;
            return Action::Target(Target::Object(elf));
        }
        first(g)
    });
    assert!(seen);
    assert_eq!(zone(&g, v), Zone::Graveyard, "evoked");
    assert_eq!(zone(&g, elf), Zone::Battlefield);
}

#[test]
fn liliana_vess_makes_a_far_player_discard_at_four_seats() {
    let mut g = game_n(4);
    let l = put(&mut g, 0, "Liliana Vess // Liliana Vess");
    g.objects[l.0 as usize].loyalty = 5;
    hand(&mut g, 2, "Forest");
    let hands = |g: &Game| (0..4).map(|p| hand_len(g, p)).collect::<Vec<_>>();
    let before = hands(&g);
    act(&mut g, Action::Loyalty(l, 0));
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            Action::Target(Target::Player(2))
        } else {
            assert_eq!(g.pending, Pending::Decide(2), "seat 2 chooses");
            first(g)
        }
    });
    let after = hands(&g);
    assert_eq!(after[2], before[2] - 1);
    assert_eq!((after[0], after[1], after[3]), (before[0], before[1], before[3]));
    assert_eq!(g.obj(l).loyalty, 6);
}

#[test]
fn liliana_vess_tutors_to_the_top_and_reanimates_everything() {
    let mut g = game2();
    let l = put(&mut g, 0, "Liliana Vess // Liliana Vess");
    g.objects[l.0 as usize].loyalty = 5;
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    act(&mut g, Action::Loyalty(l, 1));
    run(&mut g, prefer(vec![ring]));
    assert_eq!(*g.players[0].library.last().unwrap(), ring);
    let mut g = game2();
    let l = put(&mut g, 0, "Liliana Vess // Liliana Vess");
    g.objects[l.0 as usize].loyalty = 8;
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::Loyalty(l, 2));
    settle(&mut g);
    for x in [mine, theirs] {
        assert_eq!(zone(&g, x), Zone::Battlefield);
        assert_eq!(g.obj(x).controller, 0);
    }
}

#[test]
fn bilbo_loots_at_four_seats_and_plots_a_swap() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Bilbo, Luckwearer // Burglar's Plot");
    assert!(has(&g, b, Keywords::UNBLOCKABLE));
    let (h, y) = (hand_len(&g, 0), yard(&g, 0));
    attack(&mut g, &[b], 2, first);
    unblocked(&mut g, first);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!((hand_len(&g, 0), yard(&g, 0)), (h, y + 1));
    // Burglar's Plot: an artifact for an artifact, not a creature.
    let mut g = game2();
    let mine = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Arcane Signet");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Bilbo, Luckwearer // Burglar's Plot");
    act(&mut g, Action::CastOmen(p));
    act(&mut g, Action::Target(Target::Object(mine)));
    let t = object_targets(&g);
    assert!(
        t.contains(&theirs) && !t.contains(&bear) && !t.contains(&mine),
        "{t:?}"
    );
    act(&mut g, Action::Target(Target::Object(theirs)));
    settle(&mut g);
    assert_eq!(g.obj(mine).controller, 1);
    assert_eq!(g.obj(theirs).controller, 0);
    assert_eq!(zone(&g, p), Zone::Exile, "on an adventure");
}

#[test]
fn recruitment_drive_rolls_for_soldiers_or_knights() {
    let mut g = game2();
    let (mut s0, mut k0) = (0, 0);
    for _ in 0..5 {
        let lands: Vec<ObjId> = g.permanents(0).collect();
        for x in lands {
            g.objects[x.0 as usize].tapped = false;
        }
        let r = hand(&mut g, 0, "Recruitment Drive");
        cast_with(&mut g, r, first);
        let s = tokens(&g, 0, "Soldier");
        let k = tokens(&g, 0, "Knight");
        match (s.len() - s0, k.len() - k0) {
            (2, 0) => assert_eq!((g.power(s[s0]), g.colors_of(s[s0])[0]), (1, true)),
            (0, 2) | (0, 3) => assert_eq!(
                (g.power(k[k0]), g.toughness(k[k0]), g.colors_of(k[k0])[0]),
                (2, 2, true)
            ),
            other => panic!("{other:?}"),
        }
        (s0, k0) = (s.len(), k.len());
    }
}

#[test]
fn breathe_your_last_gains_a_life_per_color() {
    let mut g = game2();
    let lich = put(&mut g, 1, "Tomebound Lich");
    let b = hand(&mut g, 0, "Breathe Your Last");
    cast_with(&mut g, b, pick(vec![Target::Object(lich)]));
    assert_eq!(zone(&g, lich), Zone::Graveyard);
    assert_eq!(life(&g), vec![42, 40], "blue and black");
    let relic = put(&mut g, 1, "Kozilek's Channeler");
    let b = hand(&mut g, 0, "Breathe Your Last");
    cast_with(&mut g, b, pick(vec![Target::Object(relic)]));
    assert_eq!(zone(&g, relic), Zone::Graveyard);
    assert_eq!(life(&g), vec![42, 40], "colorless");
}

#[test]
fn saheeli_copies_as_an_artifact_with_haste_until_the_end_step() {
    let mut g = game2();
    let s = put(&mut g, 0, "Saheeli, the Sun's Brilliance");
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, |g| {
        let t = object_targets(g);
        assert!(!t.contains(&s), "another");
        assert_eq!(t, vec![bear], "yours only");
        Action::Target(Target::Object(bear))
    });
    let copy = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(copy.len(), 1);
    assert!(g.types_of(copy[0]).artifact && g.types_of(copy[0]).creature);
    assert!(has(&g, copy[0], Keywords::HASTE));
    to_end(&mut g);
    settle(&mut g);
    assert!(tokens(&g, 0, "Grizzly Bears").is_empty());
}

#[test]
fn minion_reflector_pays_two_for_a_hasty_copy_that_leaves_at_end() {
    let mut g = game2();
    put(&mut g, 0, "Minion Reflector");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, yes_or_first);
    let copy = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(copy.len(), 1);
    assert!(has(&g, copy[0], Keywords::HASTE));
    assert!(!g.types_of(copy[0]).artifact);
    // A token entering doesn't trigger it again.
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 2);
    to_end(&mut g);
    settle(&mut g);
    assert!(tokens(&g, 0, "Grizzly Bears").is_empty());
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
}
