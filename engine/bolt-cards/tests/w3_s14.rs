//! Cards push 3, Standard lane S14. Scripts in src/scripts/w3_s14.rs. Helpers copied from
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

/// The top card of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn at(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// Does `a`, then resolves everything, answering with `f`.
fn go(g: &mut Game, a: Action, f: impl FnMut(&Game) -> Action) {
    act(g, a);
    run(g, f);
}

/// Attacks with `who`, all at seat 1, and resolves the attack triggers answering with `f`.
fn attack(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 1)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// Finishes the combat with no blocks.
fn after_combat(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

/// Discards `card` with a Merfolk Looter-like cost: Thrill of Possibility (its cost), resolved.
fn discard_it(g: &mut Game, card: ObjId) {
    let t = hand(g, 0, "Thrill of Possibility");
    go(g, Action::CastWith(t, card), first);
    assert_eq!(at(g, card), Zone::Graveyard);
}

#[test]
fn every_lane_w3_s14_card_is_supported() {
    // Parked:
    // Silvergill Mentor: [needs:choice] behold a Merfolk or pay {2}: the engine never asks which Merfolk is beheld (its token merfolk_1_1_white_blue exists)
    // Unbury: [needs:other] needs targets that share a creature type — two graveyard targets checked against each other
    // Prismabasher: [needs:count] needs pump by colors among your permanents — "up to X" targets and +X/+X on a trigger
    // Glister Bairn: [needs:count] needs pump by colors among your permanents — +X/+X for one target
    // The Legend of Yangchen // Avatar Yangchen: [needs:choice] needs each-player choice of one of your opponents' permanents — chapter I
    // The Legend of Roku // Avatar Roku: [needs:multiplayer] needs ExileTopToPlayAll fix — "until the end of your next turn" closes too early with 3+ players
    // Boiling Rock Rioter: [needs:zone-cast] needs cards exiled with this creature castable on attack — and a tap-an-Ally graveyard exile link
    // Ran and Shaw: [needs:copy] needs "three or more Dragon and/or Lesson cards in your graveyard" condition — plus a nonlegendary self-copy token
    // Aang, Swift Savior // Aang and La, Ocean's Fury: [needs:cost] needs waterbend activation cost — and airbend on "creature or spell"
    // Team Avatar: [needs:keyword-trigger] needs attacks-alone trigger with the lone attacker — exalted only gives +1/+1
    // Invasion Submersible: [needs:cost] needs waterbend activation cost — artifacts and creatures tapped to help pay
    // Teo, Spirited Glider: [needs:other] needs "one or more of your fliers attack" trigger — with a rider on discarding a nonland card
    // Heartless Act: [needs:counters] needs "no counters on it" target filter — and a choice of up to three counters to remove
    // Wolfbat: [needs:counters] needs second-draw trigger from the graveyard — returning with a finality counter
    // White Lotus Hideout: [needs:cost] needs mana restricted to two card types — only one subtype (Lesson or Shrine) can be named
    // Flexible Waterbender: [needs:cost] needs waterbend activation cost — artifacts and creatures tapped to help pay
    // Swampsnare Trap: [needs:cost] needs cost reduction for targeting a creature with flying — no such CostReduction
    // Eddie Brock // Venom, Lethal Protector: [needs:count] needs sacrifice with X = its mana value — Venom's draw X, then a permanent of mana value X or less
    // Mister Negative: [needs:other] needs exchange of life totals between players — and "life lost this way"
    // Morlun, Devourer of Spiders: [needs:count] needs enters-trigger damage equal to the X it was cast with — DamageX reads the trigger's own X, which is 0
    // Kraven's Last Hunt: [needs:other] needs damage by greatest power among creature cards in your graveyard — chapter I
    // Carnage, Crimson Chaos: [needs:other] needs lasting granted abilities on the returned creature — must attack, and sacrifice on combat damage
    // Peter Parker's Camera: [needs:choice] needs a target choice among abilities on the stack — the engine takes a source's topmost ability
    // Spider-UK: [needs:cost] needs web-slinging as the card's own cost — only granted to other spells
    // Spiders-Man, Heroic Horde: [needs:cost] needs web-slinging as the card's own cost — and "cast using web-slinging"
    // Moonlit Meditation: [needs:copy] needs first-token-creation replacement — tokens that copy the enchanted permanent
    // Terminal Velocity: [needs:other] needs granted leaves-the-battlefield and end-step triggers — on a permanent put in from hand
    // Genemorph Imago: [needs:other] needs "if you control six or more lands" checked only on resolution — a trigger's condition would also stop the 3/3
    // Mechan Assembler: [needs:other] trigger: another artifact you control enters, only once each turn; the engine's artifact trigger also counts the source entering (robot_2_2_artifact exists)
    // Vaultguard Trooper: [needs:branch] needs "two or more tapped creatures" condition — and discard-hand-then-draw-two
    // Seedship Impact: [needs:branch] needs "if its mana value was 2 or less" check — on the destroyed permanent
    // Seedship Broodtender: [needs:other] needs "creature or Spacecraft card" graveyard filter — no combined filter
    // Radiant Strike: [needs:other] needs "artifact or tapped creature" target filter — tapped_only applies to both
    // Cryoshatter: [needs:other] needs "enchanted creature becomes tapped or is dealt damage" trigger — no such When
    // Mental Modulation: [needs:cost] needs cost reduction during your turn — no such CostReduction
    // Decode Transmissions: [needs:keyword-trigger] needs void — a nonland permanent left or a spell was warped this turn
    // Kavaron Skywarden: [needs:keyword-trigger] needs void — a nonland permanent left or a spell was warped this turn
    // Ancient Adamantoise: [needs:other] needs damage redirection to this creature — and damage that stays through cleanup
    // From Father to Son: [needs:zone-cast] needs "if cast from a graveyard" else-branch on a search — hand or battlefield
    // Louisoix's Sacrifice: [needs:choice] needs a target choice among abilities on the stack — and a sacrifice-or-pay-{2} cost
    // Summon: Brynhildr: [needs:zone-cast] needs play permission tied to lore counters — "any turn you put a lore counter on this Saga"
    // Joshua, Phoenix's Dominant // Phoenix, Warden of Fire: [needs:count] needs targets with a total mana value cap — chapter III on the back
    // Ambrosia Whiteheart: [needs:choice] needs return-another-permanent choice — the engine's choice also offers Ambrosia
    // Summon: Shiva: [needs:other] needs draw by opponents' tapped creatures — chapter III
    // Sidequest: Hunt the Mark // Yiazmat, Ultimate Mark: [needs:branch] needs "a creature died under an opponent's control" condition — only yours or anyone's
    // Unexpected Request: [needs:other] needs optional attach with unattach at the end step — no such effect
    // Torgal, A Fine Hound: [needs:counters] needs counters added to a cast creature as it enters — counted by Dogs and Wolves
    // Garnet, Princess of Alexandria: [needs:counters] needs removing lore counters from chosen Sagas — any number, counted
    // Rufus Shinra: [needs:token=Darkstar, legendary 2/2 white and black Dog] needs token "Darkstar, legendary 2/2 white and black Dog" — not in the token list
    // PuPu UFO: [needs:count] needs base power set to a count of Towns — until end of turn
    // Coeurl: [needs:other] needs "nonenchantment" target filter — no such Filter field
    // Vayne's Treachery: [needs:cost] needs kicker of sacrificing an artifact or creature — only a creature can be sacrificed
    // Mu Yanling, Wind Rider: [needs:token=3/2 colorless Vehicle artifact with crew 1] needs token "3/2 colorless Vehicle artifact with crew 1" — not in the token list
    // Ketramose, the New Dawn: [needs:other] needs "seven or more cards in exile" attack and block restriction — and a cards-exiled trigger
    // Basri, Tomorrow's Champion: [needs:cost] needs exert as an activation cost — only exert effects exist
    // Possession Engine: [needs:other] needs "can't attack or block for as long as you control this" — on the stolen creature
    // Gonti, Night Minister: [needs:choice] needs a look-and-exile chosen by the damaging creature's controller — plus "a spell they don't own" trigger
    // Afterburner Expert: [needs:other] needs "whenever you activate an exhaust ability" trigger — from the graveyard
    // Far Fortune, End Boss: [needs:keyword-trigger] needs speed — "Start your engines!" and max speed
    // Lifecraft Engine: [needs:other] needs Vehicles gaining the chosen creature type — a static over chosen_type
    // Gloryheath Lynx: [needs:keyword-trigger] needs "attacks while saddled" condition — saddled is only read by The Gitrog's effect
    // Aether Syphon: [needs:keyword-trigger] needs speed — "Start your engines!" and max speed
    // Spikeshell Harrier: [needs:keyword-trigger] needs speed — reducing an opponent's speed
    // Intimidation Tactics: [needs:choice] needs "artifact or creature card" hand choice — ChooseExileFromHand offers any nonland card
    // Dracosaur Auxiliary: [needs:keyword-trigger] needs "attacks while saddled" condition — saddled is only read by The Gitrog's effect
    // Road Rage: [needs:count] needs damage of 2 plus a count of Mounts and Vehicles — only one subtype can be counted
    // Embalmed Ascendant: [needs:keyword-trigger] needs speed — "Start your engines!" and max speed
    // Skyserpent Seeker: [needs:other] needs reveal until two land cards — only until one
    // Collision Course: [needs:count] needs a count of creatures and/or Vehicles — for the damage
    // Loxodon Surveyor: [needs:keyword-trigger] needs speed — "Start your engines!" and max speed
    // Death Baron: [needs:other] needs one static over Skeletons and other Zombies — two statics would pump a creature with both types twice
    // Mystical Teachings: [needs:other] needs search for an instant card or a card with flash — no such SearchFor
    // Obliterating Bolt: [needs:other] needs exile-if-it-would-die for planeswalkers — the engine only exiles creatures
    // Scorching Dragonfire: [needs:other] needs exile-if-it-would-die for planeswalkers — the engine only exiles creatures
    // Sanguine Indulgence: [needs:cost] needs cost reduction for life gained this turn — no such CostReduction
    for n in bolt_cards::scripts::W3_S14_SCRIPTED {
        supported(n);
    }
}

#[test]
fn gnarlbark_elm_removes_two_counters_to_shrink() {
    let mut g = game2();
    let elm = hand(&mut g, 0, "Gnarlbark Elm");
    cast_with(&mut g, elm, first);
    assert_eq!(g.obj(elm).counters, -2);
    let bear = put(&mut g, 1, "Grizzly Bears");
    go(&mut g, Action::Activate(elm, 0), pick(vec![obj(bear)]));
    assert_eq!(at(&g, bear), Zone::Graveyard);
    assert_eq!(g.obj(elm).counters, 0);
    assert!(!can(&g, Action::Activate(elm, 0)), "no counters left to remove");
}

#[test]
fn appeal_to_eirdu_pumps_one_or_two_and_convokes() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    let ours: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Appeal to Eirdu");
    assert!(
        can(&g, Action::Cast(c)),
        "three creatures and a Plains pay {{3}}{{W}}"
    );
    cast_with(&mut g, c, pick(vec![obj(ours[0]), obj(ours[1])]));
    assert_eq!(
        (pt(&g, ours[0]), pt(&g, ours[1]), pt(&g, ours[2])),
        ((4, 3), (4, 3), (2, 2))
    );
    assert!(ours.iter().all(|&x| g.obj(x).tapped));
    // One target is enough, none isn't.
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Appeal to Eirdu");
    act(&mut g, Action::Cast(c));
    assert!(
        !can(&g, Action::No) && !can(&g, Action::PassPriority),
        "at least one target"
    );
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(pt(&g, bear), (4, 3));
}

#[test]
fn team_pumps_of_timid_shieldbearer_and_dawnwing_marshal() {
    for name in ["Timid Shieldbearer", "Dawnwing Marshal"] {
        let mut g = game2();
        let s = put(&mut g, 0, name);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let was = pt(&g, s);
        go(&mut g, Action::Activate(s, 0), first);
        assert_eq!(pt(&g, bear), (3, 3), "{name}");
        assert_eq!(pt(&g, s), (was.0 + 1, was.1 + 1), "{name}");
        assert_eq!(pt(&g, theirs), (2, 2), "{name}");
    }
}

/// Destroys `c` (seat 0's) with a Murder of seat 0's own, answering with `f`.
fn kill(g: &mut Game, c: ObjId, f: impl FnMut(&Game) -> Action) {
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(c)));
    run(g, f);
    assert_ne!(at(g, c), Zone::Battlefield);
}

#[test]
fn summit_sentinel_draws_when_it_dies() {
    let mut g = game2();
    let s = put(&mut g, 0, "Summit Sentinel");
    let n = hand_len(&g, 0);
    kill(&mut g, s, first);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn heirloom_auntie_surveils_and_loses_a_minus_counter() {
    let mut g = game2();
    let a = hand(&mut g, 0, "Heirloom Auntie");
    cast_with(&mut g, a, first);
    assert_eq!(g.obj(a).counters, -2);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let t = top(&mut g, 0, "Forest");
    kill(&mut g, bear, yes_or_first);
    assert_eq!(at(&g, t), Zone::Graveyard, "surveilled away");
    assert_eq!(g.obj(a).counters, -1);
}

#[test]
fn flame_chain_mauler_pumps_with_menace() {
    let mut g = game2();
    let m = put(&mut g, 0, "Flame-Chain Mauler");
    let was = pt(&g, m);
    go(&mut g, Action::Activate(m, 0), first);
    assert_eq!(pt(&g, m), (was.0 + 1, was.1));
    assert!(g.keywords(m).has(Keywords::MENACE));
}

#[test]
fn lys_alana_informant_surveils_entering_and_dying() {
    let mut g = game2();
    let a = top(&mut g, 0, "Forest");
    let i = hand(&mut g, 0, "Lys Alana Informant");
    cast_with(&mut g, i, yes_or_first);
    assert_eq!(at(&g, a), Zone::Graveyard);
    let b = top(&mut g, 0, "Forest");
    kill(&mut g, i, yes_or_first);
    assert_eq!(at(&g, b), Zone::Graveyard);
}

/// Yes to a "may", then `card` for the discard.
fn yes_then_discard(card: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        for a in [Action::Discard(card), Action::Pick(card), Action::Yes] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    }
}

#[test]
fn flaring_cinder_rummages_entering_and_for_big_spells() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Flaring Cinder");
    let a = hand(&mut g, 0, "Forest");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, yes_then_discard(a));
    assert_eq!(at(&g, a), Zone::Graveyard);
    assert_eq!(
        hand_len(&g, 0),
        n - 1,
        "the Cinder cast, one discarded, one drawn"
    );
    let b = hand(&mut g, 0, "Forest");
    let small = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, small, yes_then_discard(b));
    assert_eq!(at(&g, b), Zone::Hand, "mana value 2");
    let big = hand(&mut g, 0, "Serra Angel");
    let n = hand_len(&g, 0);
    cast_with(&mut g, big, yes_then_discard(b));
    assert_eq!(at(&g, b), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n - 1);
}

#[test]
fn katara_the_fearless_doubles_ally_triggers() {
    let mut g = game2();
    put(&mut g, 0, "Katara, the Fearless");
    let ally = hand(&mut g, 0, "Kyoshi Warriors");
    cast_with(&mut g, ally, first);
    assert_eq!(tokens(&g, 0, "Ally").len(), 2);
    // Not a non-Ally's.
    let n = hand_len(&g, 0);
    let s = put(&mut g, 0, "Summit Sentinel");
    kill(&mut g, s, first);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn jasmine_dragon_tea_shop_makes_allies_and_ally_mana() {
    let mut g = game2();
    let t = put(&mut g, 0, "Jasmine Dragon Tea Shop");
    go(&mut g, Action::Activate(t, 0), first);
    let ally = tokens(&g, 0, "Ally");
    assert_eq!(ally.len(), 1);
    assert_eq!(pt(&g, ally[0]), (1, 1));
    // Colorless for anything, any color for an Ally spell only.
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Jasmine Dragon Tea Shop");
    for _ in 0..3 {
        put(&mut g, 0, "Wastes");
    }
    let ally = hand(&mut g, 0, "Kyoshi Warriors");
    let lion = hand(&mut g, 0, "Savannah Lions");
    assert!(can(&g, Action::Cast(ally)));
    assert!(!can(&g, Action::Cast(lion)), "{{W}}, not an Ally");
}

#[test]
fn earth_kingdom_protectors_guards_another_ally() {
    let mut g = game2();
    let p = put(&mut g, 0, "Earth Kingdom Protectors");
    put(&mut g, 0, "Grizzly Bears");
    let ally = put(&mut g, 0, "Kyoshi Warriors");
    act(&mut g, Action::Activate(p, 0));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert_eq!(object_targets(&g), vec![ally]);
    }
    run(&mut g, first);
    assert_eq!(at(&g, p), Zone::Graveyard);
    assert!(g.keywords(ally).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn irohs_demonstration_sweeps_opponents_or_hits_one() {
    let mut g = game_n(3);
    let mine = put(&mut g, 0, "Memnite");
    let theirs = [put(&mut g, 1, "Memnite"), put(&mut g, 2, "Memnite")];
    let c = hand(&mut g, 0, "Iroh's Demonstration");
    go(&mut g, Action::CastModal(c, 0), first);
    assert_eq!(at(&g, mine), Zone::Battlefield);
    assert!(theirs.iter().all(|&x| at(&g, x) == Zone::Graveyard));
    assert_eq!(life(&g), vec![40, 40, 40]);
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Iroh's Demonstration");
    go(&mut g, Action::CastModal(c, 1), pick(vec![obj(angel)]));
    assert_eq!(at(&g, angel), Zone::Graveyard);
}

#[test]
fn war_balloon_becomes_a_creature_at_three_fire_counters_or_crewed() {
    let mut g = game2();
    let b = put(&mut g, 0, "War Balloon");
    for n in 1..=3 {
        assert!(!g.types_of(b).creature, "{n}");
        go(&mut g, Action::Activate(b, 0), first);
    }
    assert!(g.types_of(b).creature && g.types_of(b).artifact);
    let mut g = game2();
    let b = put(&mut g, 0, "War Balloon");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !can(&g, Action::ActivateWith(b, 1, bear)),
        "power 2 is too little for crew 3"
    );
    let angel = put(&mut g, 0, "Serra Angel");
    go(&mut g, Action::ActivateWith(b, 1, angel), first);
    assert!(g.types_of(b).creature && g.obj(angel).tapped);
}

#[test]
fn haru_earthbends_for_each_other_ally_and_the_land_returns() {
    let mut g = game2();
    let haru = hand(&mut g, 0, "Haru, Hidden Talent");
    cast_with(&mut g, haru, first);
    assert!(
        g.permanents(0)
            .all(|x| !(g.types_of(x).land && g.types_of(x).creature)),
        "not for itself"
    );
    let ally = hand(&mut g, 0, "Otter-Penguin"); // not an Ally
    cast_with(&mut g, ally, first);
    assert!(g
        .permanents(0)
        .all(|x| !(g.types_of(x).land && g.types_of(x).creature)));
    let forest = put(&mut g, 0, "Forest");
    let shop = put(&mut g, 0, "Jasmine Dragon Tea Shop");
    go(&mut g, Action::Activate(shop, 0), pick(vec![obj(forest)]));
    assert!(g.types_of(forest).creature && g.types_of(forest).land);
    assert_eq!(pt(&g, forest), (1, 1));
    assert!(g.keywords(forest).has(Keywords::HASTE));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(forest)]));
    assert_eq!(at(&g, forest), Zone::Battlefield, "returned");
    assert!(g.obj(forest).tapped && !g.types_of(forest).creature);
}

#[test]
fn true_ancestry_returns_a_permanent_card_and_makes_a_clue() {
    let mut g = game2();
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let murder = graveyard(&mut g, 0, "Murder");
    let c = hand(&mut g, 0, "True Ancestry");
    act(&mut g, Action::Cast(c));
    assert!(!can(&g, Action::Target(obj(murder))), "not a permanent card");
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(at(&g, bear), Zone::Hand);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn guru_pathik_finds_a_shrine_and_grows_another_creature() {
    let mut g = game2();
    let shrine = top(&mut g, 0, "Sanctum of Tranquil Light");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let guru = hand(&mut g, 0, "Guru Pathik");
    act(&mut g, Action::Cast(guru));
    run(&mut g, |g| {
        if can(g, Action::Pick(shrine)) {
            Action::Pick(shrine)
        } else {
            first(g)
        }
    });
    assert_eq!(at(&g, shrine), Zone::Hand);
    act(&mut g, Action::Cast(shrine));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert!(!object_targets(&g).contains(&guru), "another");
    }
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(g.obj(bear).counters, 1);
    let s = hand(&mut g, 0, "Summit Sentinel");
    cast_with(&mut g, s, first);
    assert_eq!(g.obj(bear).counters, 1);
}

#[test]
fn suki_counts_creatures_and_brings_an_attacking_ally() {
    let mut g = multi(3);
    let suki = put(&mut g, 0, "Suki, Kyoshi Warrior");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    assert_eq!(g.power(suki), 2);
    attack(&mut g, &[suki], first);
    let ally = tokens(&g, 0, "Ally");
    assert_eq!(ally.len(), 1);
    assert!(g.obj(ally[0]).tapped);
    assert_eq!(g.power(suki), 3);
    after_combat(&mut g);
    assert_eq!(
        life(&g).iter().sum::<i32>(),
        120 - 4,
        "3 from Suki and 1 from the Ally"
    );
}

#[test]
fn otter_penguin_grows_and_slips_by_on_the_second_draw() {
    let mut g = game2();
    let o = put(&mut g, 0, "Otter-Penguin");
    let was = pt(&g, o);
    g.players[0].hand.clear();
    // The turn's draw was the first card, so this is the second and third.
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(pt(&g, o), (was.0 + 1, was.1 + 2));
    assert!(g.keywords(o).has(Keywords::UNBLOCKABLE));
}

#[test]
fn corrupt_court_official_makes_the_target_opponent_discard() {
    let mut g = game_n(3);
    for p in 0..3 {
        hand(&mut g, p, "Forest");
    }
    let n = (hand_len(&g, 0), hand_len(&g, 1), hand_len(&g, 2));
    let c = hand(&mut g, 0, "Corrupt Court Official");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert!(!can(g, Action::Target(Target::Player(0))));
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(
        (hand_len(&g, 0), hand_len(&g, 1), hand_len(&g, 2)),
        (n.0, n.1, n.2 - 1)
    );
}

#[test]
fn how_to_start_a_riot_menaces_one_and_pumps_a_players_team() {
    let mut g = game_n(3);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    let team = [put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Memnite")];
    let c = hand(&mut g, 0, "How to Start a Riot");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(mine)));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert!(g.keywords(mine).has(Keywords::MENACE) && !g.keywords(team[0]).has(Keywords::MENACE));
    assert_eq!((g.power(mine), g.power(other)), (2, 2));
    assert_eq!((g.power(team[0]), g.power(team[1])), (4, 3));
}

#[test]
fn ostrich_horse_takes_a_milled_land_or_grows() {
    for take in [true, false] {
        let mut g = game2();
        let land = top(&mut g, 0, "Forest");
        let o = hand(&mut g, 0, "Ostrich-Horse");
        let grave = g.players[0].graveyard.len();
        act(&mut g, Action::Cast(o));
        run(&mut g, |g| {
            if take && can(g, Action::Pick(land)) {
                Action::Pick(land)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(at(&g, land), if take { Zone::Hand } else { Zone::Graveyard });
        assert_eq!(g.obj(o).counters, if take { 0 } else { 1 });
        assert_eq!(g.players[0].graveyard.len(), grave + if take { 2 } else { 3 });
    }
}

#[test]
fn earth_kingdom_soldier_grows_up_to_two() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Memnite");
    let s = hand(&mut g, 0, "Earth Kingdom Soldier");
    cast_with(&mut g, s, pick(vec![obj(a), obj(b)]));
    assert_eq!(
        (g.obj(a).counters, g.obj(b).counters, g.obj(s).counters),
        (1, 1, 0)
    );
}

#[test]
fn barrels_of_blasting_jelly_filters_once_a_turn_and_explodes() {
    let mut g = game2();
    let b = put(&mut g, 0, "Barrels of Blasting Jelly");
    let angel = put(&mut g, 1, "Serra Angel");
    go(&mut g, Action::Activate(b, 0), pick(vec![obj(angel)]));
    assert_eq!((at(&g, b), at(&g, angel)), (Zone::Graveyard, Zone::Graveyard));
    // {1} from a colorless land makes one colored mana, once.
    let mut g = game_with(2, 0);
    for _ in 0..4 {
        put(&mut g, 0, "Wastes");
    }
    let one = hand(&mut g, 0, "Llanowar Elves");
    let two = hand(&mut g, 0, "Llanowar Elves");
    assert!(!can(&g, Action::Cast(one)));
    put(&mut g, 0, "Barrels of Blasting Jelly");
    assert!(can(&g, Action::Cast(one)));
    cast_with(&mut g, one, first);
    assert!(!can(&g, Action::Cast(two)), "only once each turn");
}

#[test]
fn tapped_duals_and_their_sacrifice_or_surveil() {
    for (name, colors) in [
        ("Omashu City", [3, 4]),
        ("Suburban Sanctuary", [4, 0]),
        ("Insomnia, Crown City", [0, 2]),
    ] {
        let mut g = game2();
        let l = hand(&mut g, 0, name);
        go(&mut g, Action::PlayLand(l), first);
        assert!(g.obj(l).tapped, "{name}");
        g.manual_mana[0] = true;
        g.objects[l.0 as usize].tapped = false;
        for c in 0..6u8 {
            assert_eq!(
                can(&g, Action::TapForMana(l, c)),
                colors.contains(&c),
                "{name} {c}"
            );
        }
    }
    let mut g = game2();
    let l = put(&mut g, 0, "Omashu City");
    let n = hand_len(&g, 0);
    go(&mut g, Action::Activate(l, 0), first);
    assert_eq!((at(&g, l), hand_len(&g, 0)), (Zone::Graveyard, n + 1));
    let l = put(&mut g, 0, "Suburban Sanctuary");
    let t = top(&mut g, 0, "Forest");
    go(&mut g, Action::Activate(l, 0), yes_or_first);
    assert_eq!(at(&g, t), Zone::Graveyard);
}

#[test]
fn hide_on_the_ceiling_blinks_exactly_x_until_the_end_step() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Hide on the Ceiling");
    act(&mut g, Action::CastX(c, 2));
    act(&mut g, Action::Target(obj(ring)));
    assert!(
        matches!(g.pending, Pending::ChooseTarget(_)),
        "a second target is required"
    );
    act(&mut g, Action::Target(obj(bear)));
    settle(&mut g);
    assert_eq!((at(&g, ring), at(&g, bear)), (Zone::Exile, Zone::Exile));
    advance(&mut g, |g| {
        g.step == Step::End && g.items.is_empty() && at(g, ring) == Zone::Battlefield
    });
    assert_eq!(at(&g, bear), Zone::Battlefield);
    assert_eq!(g.obj(bear).controller, 1);
}

#[test]
fn spider_woman_taps_opponents_entering_artifacts_and_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Spider-Woman, Stunning Savior");
    let mine = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, mine, first);
    assert!(!g.obj(mine).tapped);
    turn_of(&mut g, 4, 1);
    let ring = hand(&mut g, 1, "Sol Ring");
    let bear = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, ring, first);
    cast_with(&mut g, bear, first);
    assert!(g.obj(ring).tapped && g.obj(bear).tapped);
}

#[test]
fn spider_byte_and_exclusion_mage_bounce() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Spider-Byte, Web Warden");
    cast_with(&mut g, c, pick(vec![obj(ring)]));
    assert_eq!(at(&g, ring), Zone::Hand);
    put(&mut g, 0, "Grizzly Bears");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Exclusion Mage");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert_eq!(object_targets(g), vec![bear]);
        }
        first(g)
    });
    assert_eq!(at(&g, bear), Zone::Hand);
}

#[test]
fn molten_man_finds_a_mountain_counts_them_and_costs_a_land() {
    let mut g = game2();
    let basic = top(&mut g, 0, "Mountain");
    let m = hand(&mut g, 0, "Molten Man, Inferno Incarnate");
    act(&mut g, Action::Cast(m));
    run(&mut g, |g| {
        if can(g, Action::Pick(basic)) {
            Action::Pick(basic)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(at(&g, basic), Zone::Battlefield);
    assert!(g.obj(basic).tapped);
    let base = g.def_of(m).power;
    assert_eq!(g.power(m), base + 6);
    put(&mut g, 0, "Mountain");
    assert_eq!(g.power(m), base + 7);
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let n = lands(&g);
    let b = hand(&mut g, 0, "Into the Roil");
    cast_with(&mut g, b, pick(vec![obj(m)]));
    assert_eq!(at(&g, m), Zone::Hand);
    assert_eq!(lands(&g), n - 1);
}

#[test]
fn scarlet_spider_grows_for_a_discard_and_has_mayhem() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Scarlet Spider, Kaine");
    let f = hand(&mut g, 0, "Forest");
    cast_with(&mut g, s, yes_then_discard(f));
    assert_eq!((g.obj(s).counters, at(&g, f)), (1, Zone::Graveyard));
    let mut g = game2();
    let s = hand(&mut g, 0, "Scarlet Spider, Kaine");
    discard_it(&mut g, s);
    go(&mut g, Action::CastAlternative(s), no_or_first);
    assert_eq!((g.obj(s).counters, at(&g, s)), (0, Zone::Battlefield));
}

#[test]
fn electros_bolt_hits_and_has_mayhem() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let b = hand(&mut g, 0, "Electro's Bolt");
    cast_with(&mut g, b, pick(vec![obj(angel)]));
    assert_eq!(at(&g, angel), Zone::Graveyard);
    let other = graveyard(&mut g, 0, "Electro's Bolt");
    let angel = put(&mut g, 1, "Serra Angel");
    let b = hand(&mut g, 0, "Electro's Bolt");
    discard_it(&mut g, b);
    assert!(
        !can(&g, Action::CastAlternative(other)),
        "not discarded this turn"
    );
    go(&mut g, Action::CastAlternative(b), pick(vec![obj(angel)]));
    assert_eq!(at(&g, angel), Zone::Graveyard);
}

#[test]
fn living_brain_animates_and_untaps_a_non_equipment() {
    let mut g = game2();
    put(&mut g, 0, "Living Brain, Mechanical Marvel");
    let ring = put(&mut g, 0, "Sol Ring");
    let sword = put(&mut g, 0, "Excalibur II");
    let theirs = put(&mut g, 1, "Sol Ring");
    g.objects[ring.0 as usize].tapped = true;
    let mut seen = vec![];
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 100);
        let a = if matches!(g.pending, Pending::ChooseTarget(_)) {
            seen = object_targets(&g);
            Action::Target(obj(ring))
        } else if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(&g)
        };
        act(&mut g, a);
    }
    assert!(seen.contains(&ring) && !seen.contains(&sword) && !seen.contains(&theirs));
    assert!(g.types_of(ring).creature && g.types_of(ring).artifact && !g.obj(ring).tapped);
    assert_eq!(pt(&g, ring), (3, 3));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(ring).creature);
}

#[test]
fn spectacular_tactics_protects_or_destroys() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let small = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Spectacular Tactics");
    go(&mut g, Action::CastModal(c, 0), pick(vec![obj(bear)]));
    assert!(g.obj(bear).counters == 1 && g.keywords(bear).has(Keywords::HEXPROOF));
    let c = hand(&mut g, 0, "Spectacular Tactics");
    act(&mut g, Action::CastModal(c, 1));
    assert!(!can(&g, Action::Target(obj(small))));
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!(at(&g, angel), Zone::Graveyard);
}

#[test]
fn doc_ocks_henchmen_connives_attacking() {
    let mut g = game2();
    let d = put(&mut g, 0, "Doc Ock's Henchmen");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    attack(&mut g, &[d], yes_then_discard(bear));
    assert_eq!((hand_len(&g, 0), at(&g, bear)), (n, Zone::Graveyard));
    assert_eq!(g.obj(d).counters, 1, "a nonland was discarded");
}

#[test]
fn merciless_enforcers_pings_each_opponent() {
    let mut g = game_n(3);
    let e = put(&mut g, 0, "Merciless Enforcers");
    go(&mut g, Action::Activate(e, 0), first);
    assert_eq!(life(&g), vec![42, 39, 39], "lifelink");
}

#[test]
fn guy_in_the_chair_makes_mana_and_grows_a_spider() {
    let mut g = game2();
    let guy = put(&mut g, 0, "Guy in the Chair");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let spider = put(&mut g, 0, "Spider-Byte, Web Warden");
    g.manual_mana[0] = true;
    for c in 0..5 {
        assert!(can(&g, Action::TapForMana(guy, c)));
    }
    g.manual_mana[0] = false;
    act(&mut g, Action::Activate(guy, 0));
    assert!(!can(&g, Action::Target(obj(bear))));
    run(&mut g, pick(vec![obj(spider)]));
    assert_eq!(g.obj(spider).counters, 1);
}

#[test]
fn gallant_citizen_draws() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Gallant Citizen");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn dawnsire_hits_for_100_from_ten_charges_and_flies_from_twenty() {
    let mut g = game2();
    let ship = put(&mut g, 0, "Dawnsire, Sunstar Dreadnought");
    let angel = put(&mut g, 0, "Serra Angel");
    go(&mut g, Action::ActivateWith(ship, 0, angel), first);
    assert_eq!(g.obj(ship).kind_counters, 4);
    let prey = put(&mut g, 1, "Serra Angel");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bear], pick(vec![obj(prey)]));
    assert_eq!(at(&g, prey), Zone::Battlefield, "only four charge counters");
    turn_of(&mut g, 5, 0);
    g.objects[ship.0 as usize].kind_counters = 10;
    assert!(!g.types_of(ship).creature);
    attack(&mut g, &[bear], pick(vec![obj(prey)]));
    assert_eq!(at(&g, prey), Zone::Graveyard);
    g.objects[ship.0 as usize].kind_counters = 20;
    assert!(g.types_of(ship).creature && g.keywords(ship).has(Keywords::FLYING));
    assert_eq!(pt(&g, ship), (20, 20));
}

#[test]
fn hardlight_containment_jails_and_wards() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Hardlight Containment");
    cast_with(&mut g, c, pick(vec![obj(ring), obj(bear)]));
    assert_eq!(at(&g, bear), Zone::Exile);
    // An opponent with no mana for the ward loses the spell; the bear comes back when the Aura goes.
    turn_of(&mut g, 4, 1);
    let lands: Vec<ObjId> = g.permanents(1).collect();
    let mountain = named(&g, 1, "Mountain");
    for l in lands {
        g.objects[l.0 as usize].tapped = !mountain[..2].contains(&l);
    }
    let abrade = hand(&mut g, 1, "Abrade");
    go(&mut g, Action::CastModal(abrade, 1), pick(vec![obj(ring)]));
    assert_eq!(at(&g, ring), Zone::Battlefield, "countered by ward {{1}}");
    turn_of(&mut g, 5, 0);
    let d = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, d, pick(vec![obj(c)]));
    assert_eq!(at(&g, bear), Zone::Battlefield);
    assert_eq!(g.obj(bear).controller, 1);
}

#[test]
fn sunset_saboteur_wards_for_a_discard_and_grows_an_enemy() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sunset Saboteur");
    let bear = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[s], pick(vec![obj(bear)]));
    assert_eq!(g.obj(bear).counters, 1);
    turn_of(&mut g, 4, 1);
    let m = hand(&mut g, 1, "Murder");
    let f = hand(&mut g, 1, "Forest");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(obj(s)));
    run(&mut g, |g| {
        let l = g.legal_actions();
        for a in [Action::Discard(f), Action::Pick(f)] {
            if l.contains(&a) {
                return a;
            }
        }
        yes_or_first(g)
    });
    assert_eq!((at(&g, f), at(&g, s)), (Zone::Graveyard, Zone::Graveyard));
}

#[test]
fn extinguisher_battleship_destroys_and_sweeps() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Serra Angel");
    let ship = hand(&mut g, 0, "Extinguisher Battleship");
    act(&mut g, Action::Cast(ship));
    run(&mut g, |g| {
        assert!(!can(g, Action::Target(obj(theirs))), "noncreature");
        pick(vec![obj(ring)])(g)
    });
    for x in [ring, mine, theirs] {
        assert_eq!(at(&g, x), Zone::Graveyard);
    }
    assert!(!g.types_of(ship).creature);
    g.objects[ship.0 as usize].kind_counters = 5;
    assert!(g.types_of(ship).creature);
    assert!(g.keywords(ship).has(Keywords::FLYING) && g.keywords(ship).has(Keywords::TRAMPLE));
}

#[test]
fn sunstar_lightsmith_grows_and_draws_on_the_second_spell() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sunstar Lightsmith");
    for want in [0, 1, 1] {
        let n = hand_len(&g, 0);
        let m = hand(&mut g, 0, "Memnite");
        let before = g.obj(s).counters;
        cast_with(&mut g, m, first);
        assert_eq!(g.obj(s).counters, want);
        assert_eq!(hand_len(&g, 0), n + (want - before) as usize);
    }
}

#[test]
fn uthros_psionicist_discounts_the_second_spell() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Uthros Psionicist");
    for _ in 0..3 {
        put(&mut g, 0, "Plains");
    }
    let angel = hand(&mut g, 0, "Serra Angel"); // {3}{W}{W}
    let m = hand(&mut g, 0, "Memnite");
    assert!(!can(&g, Action::Cast(angel)));
    cast_with(&mut g, m, first);
    assert!(can(&g, Action::Cast(angel)));
    cast_with(&mut g, angel, first);
    assert_eq!(at(&g, angel), Zone::Battlefield);
}

#[test]
fn lightless_evangel_grows_when_you_sacrifice() {
    let mut g = game2();
    let e = put(&mut g, 0, "Lightless Evangel");
    let barrel = put(&mut g, 0, "Barrels of Blasting Jelly");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let prey = put(&mut g, 1, "Serra Angel");
    go(&mut g, Action::Activate(barrel, 0), pick(vec![obj(prey)]));
    assert_eq!(g.obj(e).counters, 1);
    let ayli = put(&mut g, 0, "Ayli, Eternal Pilgrim");
    go(&mut g, Action::ActivateWith(ayli, 0, bear), first);
    assert_eq!(g.obj(e).counters, 2);
    let l = put(&mut g, 0, "Omashu City");
    go(&mut g, Action::Activate(l, 0), first);
    assert_eq!(g.obj(e).counters, 2, "a land is neither");
}

#[test]
fn vote_out_destroys_with_convoke() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Swamp");
    for _ in 0..3 {
        put(&mut g, 0, "Grizzly Bears");
    }
    let prey = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Vote Out");
    cast_with(&mut g, c, pick(vec![obj(prey)]));
    assert_eq!(at(&g, prey), Zone::Graveyard);
}

/// Casts `c` for its warp cost, answering with `f`; at the next end step it's exiled.
fn warp(g: &mut Game, c: ObjId, f: impl FnMut(&Game) -> Action) {
    go(g, Action::CastAlternative(c), f);
    assert_eq!(at(g, c), Zone::Battlefield);
}

fn warped_away(g: &mut Game, c: ObjId) {
    advance(g, |g| g.turn > 3);
    assert_eq!(at(g, c), Zone::Exile);
}

#[test]
fn memorial_team_leader_pumps_others_on_your_turn_and_warps() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let l = hand(&mut g, 0, "Memorial Team Leader");
    warp(&mut g, l, first);
    assert_eq!(
        (pt(&g, bear), pt(&g, l), pt(&g, theirs)),
        ((3, 2), (4, 3), (2, 2))
    );
    warped_away(&mut g, l);
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Memorial Team Leader");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, bear), (2, 2), "not your turn");
}

#[test]
fn germinating_wurm_gains_life_and_warps() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Germinating Wurm");
    warp(&mut g, w, first);
    assert_eq!(life(&g), vec![42, 40]);
    warped_away(&mut g, w);
}

#[test]
fn perigee_beckoner_gives_another_creature_a_second_life() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Perigee Beckoner");
    act(&mut g, Action::CastAlternative(b));
    run(&mut g, |g| {
        assert!(!can(g, Action::Target(obj(b))), "another");
        pick(vec![obj(bear)])(g)
    });
    assert_eq!(pt(&g, bear), (4, 2));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(bear)]));
    assert_eq!(at(&g, bear), Zone::Battlefield);
    assert!(g.obj(bear).tapped);
    assert_eq!(pt(&g, bear), (2, 2), "a new object");
    warped_away(&mut g, b);
}

#[test]
fn harmonious_grovestrider_counts_lands_and_wards() {
    let mut g = game2();
    let h = put(&mut g, 0, "Harmonious Grovestrider");
    assert_eq!(pt(&g, h), (25, 25));
    put(&mut g, 0, "Forest");
    assert_eq!(pt(&g, h), (26, 26));
    turn_of(&mut g, 4, 1);
    let lands: Vec<ObjId> = g.permanents(1).collect();
    let islands = named(&g, 1, "Island");
    for l in lands {
        g.objects[l.0 as usize].tapped = !islands[..2].contains(&l);
    }
    let u = hand(&mut g, 1, "Into the Roil");
    cast_with(&mut g, u, pick(vec![obj(h)]));
    assert_eq!(at(&g, h), Zone::Battlefield, "nothing left for ward {{2}}");
}

#[test]
fn rig_for_war_and_pedal_to_the_metal_pump() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rig for War");
    cast_with(&mut g, c, pick(vec![obj(bear)]));
    assert_eq!(pt(&g, bear), (5, 2));
    assert!(g.keywords(bear).has(Keywords::REACH) && g.keywords(bear).has(Keywords::FIRST_STRIKE));
    let other = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Pedal to the Metal");
    act(&mut g, Action::CastX(c, 4));
    run(&mut g, pick(vec![obj(other)]));
    assert_eq!(pt(&g, other), (6, 2));
    assert!(g.keywords(other).has(Keywords::FIRST_STRIKE));
}

#[test]
fn chrome_companion_gains_life_when_tapped_and_bottoms_a_card() {
    let mut g = game2();
    let d = put(&mut g, 0, "Chrome Companion");
    let bear = graveyard(&mut g, 1, "Grizzly Bears");
    go(&mut g, Action::Activate(d, 0), pick(vec![obj(bear)]));
    assert_eq!(at(&g, bear), Zone::Library);
    assert_ne!(g.players[1].library.last(), Some(&bear), "not on top");
    assert_eq!(life(&g), vec![41, 40]);
    turn_of(&mut g, 5, 0);
    attack(&mut g, &[d], first);
    assert_eq!(life(&g)[0], 42);
}

#[test]
fn jecht_comes_back_as_braskas_final_aeon() {
    let mut g = multi(3);
    let j = put(&mut g, 0, "Jecht, Reluctant Guardian // Braska's Final Aeon");
    for p in 1..3 {
        for _ in 0..3 {
            put(&mut g, p, "Grizzly Bears");
        }
        hand(&mut g, p, "Forest");
        hand(&mut g, p, "Forest");
    }
    let sizes = [hand_len(&g, 1), hand_len(&g, 2)];
    attack(&mut g, &[j], first);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
    });
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.def_of(j).name, "Braska's Final Aeon");
    assert_eq!((hand_len(&g, 1), hand_len(&g, 2)), (sizes[0] - 1, sizes[1] - 1));
    assert_eq!(g.obj(j).lore, 1);
    turn_of(&mut g, 6, 0);
    assert_eq!(g.obj(j).lore, 2);
    let bears = |g: &Game, p| named(g, p, "Grizzly Bears").len();
    assert_eq!((bears(&g, 1), bears(&g, 2)), (3, 3));
    turn_of(&mut g, 9, 0);
    assert_eq!((bears(&g, 1), bears(&g, 2)), (1, 1));
    assert_eq!(at(&g, j), Zone::Graveyard, "the last chapter: sacrificed");
}

#[test]
fn sazh_fetches_a_bird_or_basic_and_doubles_counters() {
    for name in ["Birds of Paradise", "Forest"] {
        let mut g = game2();
        let find = top(&mut g, 0, name);
        let not = top(&mut g, 0, "Grizzly Bears");
        let s = hand(&mut g, 0, "Sazh Katzroy");
        act(&mut g, Action::Cast(s));
        run(&mut g, |g| {
            assert!(!can(g, Action::Pick(not)));
            if can(g, Action::Pick(find)) {
                Action::Pick(find)
            } else {
                yes_or_first(g)
            }
        });
        assert_eq!(at(&g, find), Zone::Hand, "{name}");
    }
    let mut g = game2();
    let s = put(&mut g, 0, "Sazh Katzroy");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].counters = 1;
    attack(&mut g, &[s], pick(vec![obj(bear)]));
    assert_eq!(g.obj(bear).counters, 4, "(1 + 1) doubled");
}

#[test]
fn excalibur_ii_charges_on_life_gain() {
    let mut g = game2();
    let x = put(&mut g, 0, "Excalibur II");
    let bear = put(&mut g, 0, "Grizzly Bears");
    go(&mut g, Action::Activate(x, 0), pick(vec![obj(bear)]));
    assert_eq!(pt(&g, bear), (2, 2));
    for n in 1..=2 {
        let w = hand(&mut g, 0, "Germinating Wurm");
        go(&mut g, Action::CastAlternative(w), first);
        assert_eq!(g.obj(x).kind_counters, n);
        assert_eq!(pt(&g, bear), (2 + n, 2 + n));
    }
}

#[test]
fn ultimecia_taps_opponents_creatures_and_draws() {
    let mut g = multi(3);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 2, "Grizzly Bears");
    let u = hand(&mut g, 0, "Ultimecia, Temporal Threat");
    cast_with(&mut g, u, first);
    assert!(g.obj(a).tapped && g.obj(b).tapped && !g.obj(mine).tapped);
    let n = hand_len(&g, 0);
    attack(&mut g, &[mine], first);
    after_combat(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn graha_tia_draws_once_a_turn_for_the_dead() {
    let mut g = game2();
    let gt = put(&mut g, 0, "G'raha Tia");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let n = hand_len(&g, 0);
    kill(&mut g, theirs, first);
    assert_eq!(hand_len(&g, 0), n);
    kill(&mut g, a, first);
    assert_eq!(hand_len(&g, 0), n + 1);
    kill(&mut g, b, first);
    assert_eq!(hand_len(&g, 0), n + 1, "only once each turn");
    turn_of(&mut g, 5, 0);
    let n = hand_len(&g, 0);
    let s = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, s, pick(vec![obj(ring)]));
    assert_eq!(hand_len(&g, 0), n + 1, "an artifact, on a new turn");
    let mut g = game2();
    let gt2 = put(&mut g, 0, "G'raha Tia");
    let n = hand_len(&g, 0);
    kill(&mut g, gt2, first);
    assert_eq!(hand_len(&g, 0), n, "not for itself");
    let _ = gt;
}

#[test]
fn prompto_makes_a_treasure_for_four_mana_noncreature_spells() {
    let mut g = game2();
    put(&mut g, 0, "Prompto Argentum");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let cheap = hand(&mut g, 0, "Murder"); // three mana
    cast_with(&mut g, cheap, pick(vec![obj(bear)]));
    let creature = hand(&mut g, 0, "Serra Angel");
    cast_with(&mut g, creature, first);
    assert!(tokens(&g, 0, "Treasure").is_empty());
    let four = hand(&mut g, 0, "Trip Up");
    cast_with(&mut g, four, pick(vec![obj(creature)]));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn weapons_vendor_pays_to_attach_an_equipment() {
    for (gear, pay) in [(false, true), (true, false), (true, true)] {
        let mut g = game2();
        let n = hand_len(&g, 0);
        let v = hand(&mut g, 0, "Weapons Vendor");
        cast_with(&mut g, v, first);
        assert_eq!(hand_len(&g, 0), n + 1);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let sword = gear.then(|| put(&mut g, 0, "Bard's Bow"));
        let mut asked = false;
        let mut guard = 0;
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            guard += 1;
            assert!(guard < 100);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::Decide(_) => {
                    asked = true;
                    if pay {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                _ => pick(vec![obj(sword.unwrap_or(bear)), obj(bear)])(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(asked, gear, "only with an Equipment");
        assert_eq!(g.power(bear), if gear && pay { 4 } else { 2 });
    }
}

#[test]
fn qiqirn_merchant_loots_and_gets_cheaper_with_towns() {
    let mut g = game2();
    let q = put(&mut g, 0, "Qiqirn Merchant");
    let n = hand_len(&g, 0);
    let grave = g.players[0].graveyard.len();
    go(&mut g, Action::Activate(q, 0), first);
    assert_eq!((hand_len(&g, 0), g.players[0].graveyard.len()), (n, grave + 1));
    let mut g = game_with(2, 0);
    let q = put(&mut g, 0, "Qiqirn Merchant");
    for _ in 0..4 {
        put(&mut g, 0, "Plains");
    }
    put(&mut g, 0, "Insomnia, Crown City");
    assert!(!can(&g, Action::Activate(q, 1)), "{{6}} with five lands");
    put(&mut g, 0, "Insomnia, Crown City");
    assert!(can(&g, Action::Activate(q, 1)), "{{5}} with six lands");
    let n = hand_len(&g, 0);
    go(&mut g, Action::Activate(q, 1), first);
    assert_eq!((hand_len(&g, 0), at(&g, q)), (n + 3, Zone::Graveyard));
}

#[test]
fn fight_on_returns_up_to_two_creature_cards() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Serra Angel");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Fight On!");
    act(&mut g, Action::Cast(c));
    assert!(!can(&g, Action::Target(obj(ring))));
    run(&mut g, pick(vec![obj(a), obj(b)]));
    assert_eq!((at(&g, a), at(&g, b)), (Zone::Hand, Zone::Hand));
}

#[test]
fn mysidian_elder_brings_a_pinging_wizard() {
    let mut g = game_n(3);
    let e = hand(&mut g, 0, "Mysidian Elder");
    cast_with(&mut g, e, first);
    let w = tokens(&g, 0, "Wizard");
    assert_eq!(w.len(), 1);
    assert_eq!(pt(&g, w[0]), (0, 1));
    assert_eq!(g.colors_of(w[0]), [false, false, true, false, false]);
    let s = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, s, first);
    assert_eq!(life(&g), vec![40, 39, 39]);
}

#[test]
fn job_select_makes_a_hero_with_the_equipment() {
    for (name, sub, size, reach) in [
        ("Bard's Bow", "Bard", (3, 3), true),
        ("Monk's Fist", "Monk", (2, 1), false),
    ] {
        let mut g = game2();
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
        let h = tokens(&g, 0, "Hero");
        assert_eq!(h.len(), 1, "{name}");
        assert_eq!(pt(&g, h[0]), size, "{name}");
        assert!(g.has_subtype(h[0], sub) && g.has_subtype(h[0], "Hero"));
        assert_eq!(g.keywords(h[0]).has(Keywords::REACH), reach);
        let bear = put(&mut g, 0, "Grizzly Bears");
        go(&mut g, Action::Activate(c, 0), pick(vec![obj(bear)]));
        assert_eq!(pt(&g, bear), (size.0 + 1, size.1 + 1));
        assert!(g.has_subtype(bear, sub) && !g.has_subtype(h[0], sub));
        assert_eq!(pt(&g, h[0]), (1, 1));
    }
}

#[test]
fn summon_fat_chocobo_makes_a_bird_then_tramples_three_times() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Summon: Fat Chocobo");
    cast_with(&mut g, c, first);
    assert!(g.types_of(c).creature);
    let bird = tokens(&g, 0, "Bird");
    assert_eq!(bird.len(), 1);
    let land = hand(&mut g, 0, "Forest");
    go(&mut g, Action::PlayLand(land), first);
    assert_eq!(pt(&g, bird[0]), (3, 2));
    let theirs = put(&mut g, 1, "Grizzly Bears");
    for turn in [5, 7, 9] {
        turn_of(&mut g, turn, 0);
        assert!(g.keywords(bird[0]).has(Keywords::TRAMPLE), "turn {turn}");
        assert!(!g.keywords(theirs).has(Keywords::TRAMPLE));
    }
    assert_eq!(at(&g, c), Zone::Graveyard, "after chapter IV");
}

#[test]
fn fang_guardian_pumps_another_creature_or_vehicle() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let v = put(&mut g, 0, "Clamorous Ironclad");
    let ring = put(&mut g, 0, "Sol Ring");
    let f = hand(&mut g, 0, "Fang Guardian");
    act(&mut g, Action::Cast(f));
    let mut seen = vec![];
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            seen = object_targets(g);
        }
        pick(vec![obj(bear)])(g)
    });
    assert!(seen.contains(&bear) && seen.contains(&v) && !seen.contains(&f) && !seen.contains(&ring));
    assert_eq!(pt(&g, bear), (4, 4));
}

#[test]
fn apocalypse_runner_sneaks_a_small_creature_and_crews() {
    let mut g = game2();
    let v = put(&mut g, 0, "Apocalypse Runner");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(v, 0));
    assert!(!can(&g, Action::Target(obj(angel))));
    run(&mut g, pick(vec![obj(bear)]));
    assert!(g.keywords(bear).has(Keywords::LIFELINK) && g.keywords(bear).has(Keywords::UNBLOCKABLE));
    go(&mut g, Action::ActivateWith(v, 1, angel), first);
    assert!(g.types_of(v).creature);
}

#[test]
fn country_roads_enters_tapped_without_a_vehicle_and_makes_a_pilot() {
    for vehicle in [false, true] {
        let mut g = game2();
        if vehicle {
            put(&mut g, 0, "Clamorous Ironclad");
        }
        let l = hand(&mut g, 0, "Country Roads");
        go(&mut g, Action::PlayLand(l), first);
        assert_eq!(g.obj(l).tapped, !vehicle);
        g.objects[l.0 as usize].tapped = false;
        g.manual_mana[0] = true;
        assert!(can(&g, Action::TapForMana(l, 0)) && !can(&g, Action::TapForMana(l, 1)));
        g.manual_mana[0] = false;
        go(&mut g, Action::Activate(l, 0), first);
        assert_eq!(at(&g, l), Zone::Graveyard);
        let p = tokens(&g, 0, "Pilot");
        assert_eq!(p.len(), 1);
        if vehicle {
            // Power 1 crews 3.
            let v = named(&g, 0, "Clamorous Ironclad")[0];
            assert!(can(&g, Action::ActivateWith(v, 0, p[0])));
        }
    }
}

#[test]
fn spotcycle_scouter_scries_two_and_crews() {
    let mut g = game2();
    let deep = top(&mut g, 0, "Forest");
    let upper = top(&mut g, 0, "Island");
    let s = hand(&mut g, 0, "Spotcycle Scouter");
    act(&mut g, Action::Cast(s));
    let mut scried = 0;
    run(&mut g, |g| {
        if let Some(Decision::Scry { cards, .. }) = &g.decision {
            scried = scried.max(cards.len());
        }
        yes_or_first(g)
    });
    assert_eq!(scried, 2);
    let lib = &g.players[0].library;
    assert!(
        lib[..2].contains(&deep) && lib[..2].contains(&upper),
        "both on the bottom"
    );
    let m = put(&mut g, 0, "Memnite");
    go(&mut g, Action::ActivateWith(s, 0, m), first);
    assert!(g.types_of(s).creature);
}

#[test]
fn howlers_heavy_cycles_to_shrink_an_enemy() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let v = put(&mut g, 1, "Clamorous Ironclad");
    let angel = put(&mut g, 1, "Serra Angel");
    let h = hand(&mut g, 0, "Howler's Heavy");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(h, 0));
    let mut seen = vec![];
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            seen = object_targets(g);
        }
        pick(vec![obj(angel)])(g)
    });
    assert!(seen.contains(&v) && seen.contains(&angel) && !seen.contains(&mine));
    assert_eq!(pt(&g, angel), (1, 4));
    assert_eq!((at(&g, h), hand_len(&g, 0)), (Zone::Graveyard, n));
}

#[test]
fn trip_up_lets_the_owner_choose_and_cycles() {
    for up in [true, false] {
        let mut g = game2();
        let ring = put(&mut g, 1, "Sol Ring");
        let c = hand(&mut g, 0, "Trip Up");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(obj(ring)));
        run(&mut g, |g| {
            assert_eq!(g.pending, Pending::Decide(1), "its owner decides");
            if up {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!(at(&g, ring), Zone::Library);
        assert_eq!(g.players[1].library.last() == Some(&ring), up);
    }
    let mut g = game2();
    let c = hand(&mut g, 0, "Trip Up");
    let n = hand_len(&g, 0);
    go(&mut g, Action::Activate(c, 0), first);
    assert_eq!((at(&g, c), hand_len(&g, 0)), (Zone::Graveyard, n));
}

#[test]
fn pactdoll_terror_drains_for_itself_and_other_artifacts() {
    let mut g = game_n(3);
    let p = hand(&mut g, 0, "Pactdoll Terror");
    cast_with(&mut g, p, first);
    assert_eq!(life(&g), vec![41, 39, 39]);
    let r = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, r, first);
    assert_eq!(life(&g), vec![42, 38, 38]);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g), vec![42, 38, 38]);
}

#[test]
fn clamorous_ironclad_crews_three_and_cycles() {
    let mut g = game2();
    let v = put(&mut g, 0, "Clamorous Ironclad");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(v, 0, bear)));
    let angel = put(&mut g, 0, "Serra Angel");
    go(&mut g, Action::ActivateWith(v, 0, angel), first);
    assert!(g.types_of(v).creature);
    let c = hand(&mut g, 0, "Clamorous Ironclad");
    let n = hand_len(&g, 0);
    go(&mut g, Action::Activate(c, 1), first);
    assert_eq!((at(&g, c), hand_len(&g, 0)), (Zone::Graveyard, n));
}

#[test]
fn aetherjacket_trades_for_another_artifact() {
    let mut g = game2();
    let a = put(&mut g, 0, "Aetherjacket");
    let ring = put(&mut g, 1, "Sol Ring");
    go(&mut g, Action::Activate(a, 0), pick(vec![obj(a), obj(ring)]));
    assert_eq!((at(&g, a), at(&g, ring)), (Zone::Graveyard, Zone::Graveyard));
    // Alone, it has nothing to target.
    let a = put(&mut g, 0, "Aetherjacket");
    assert!(!can(&g, Action::Activate(a, 0)));
}

#[test]
fn wreck_remover_exiles_on_entering_and_attacking() {
    let mut g = game2();
    let x = graveyard(&mut g, 1, "Grizzly Bears");
    let y = graveyard(&mut g, 0, "Sol Ring");
    let w = hand(&mut g, 0, "Wreck Remover");
    cast_with(&mut g, w, pick(vec![obj(x)]));
    assert_eq!((at(&g, x), life(&g)[0]), (Zone::Exile, 41));
    g.objects[w.0 as usize].since_turn = 0;
    attack(&mut g, &[w], pick(vec![obj(y)]));
    assert_eq!((at(&g, y), life(&g)[0]), (Zone::Exile, 42));
    let c = hand(&mut g, 0, "Wreck Remover");
    let n = hand_len(&g, 0);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    go(&mut g, Action::Activate(c, 0), first);
    assert_eq!((at(&g, c), hand_len(&g, 0)), (Zone::Graveyard, n));
}

#[test]
fn ayli_trades_creatures_for_life_and_exile() {
    let mut g = game2();
    let a = put(&mut g, 0, "Ayli, Eternal Pilgrim");
    let angel = put(&mut g, 0, "Serra Angel");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    go(&mut g, Action::ActivateWith(a, 0, angel), first);
    assert_eq!(life(&g), vec![44, 40]);
    assert!(!can(&g, Action::ActivateWith(a, 1, bear)), "44 is not 50");
    g.players[0].life = 50;
    go(&mut g, Action::ActivateWith(a, 1, bear), pick(vec![obj(ring)]));
    assert_eq!((at(&g, bear), at(&g, ring)), (Zone::Graveyard, Zone::Exile));
}

#[test]
fn kalastria_highborn_drains_for_vampires_when_paid() {
    let mut g = game_n(3);
    let k = put(&mut g, 0, "Kalastria Highborn");
    let v = put(&mut g, 0, "Lightless Evangel");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let w = put(&mut g, 0, "Lightless Evangel");
    let at2 = |g: &Game| {
        if can(g, Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else {
            yes_or_first(g)
        }
    };
    kill(&mut g, bear, at2);
    assert_eq!(life(&g), vec![40, 40, 40], "not a Vampire");
    kill(&mut g, v, at2);
    assert_eq!(life(&g), vec![42, 40, 38]);
    kill(&mut g, w, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            first(g)
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(life(&g), vec![42, 40, 38], "not paid");
    turn_of(&mut g, 6, 0);
    let before = life(&g);
    kill(&mut g, k, at2);
    assert_eq!(
        life(&g),
        vec![before[0] + 2, before[1], before[2] - 2],
        "its own death too"
    );
}

#[test]
fn gatekeeper_of_malakir_makes_a_player_sacrifice_when_kicked() {
    for kicked in [false, true] {
        let mut g = game_n(3);
        let mine = put(&mut g, 1, "Grizzly Bears");
        let theirs = put(&mut g, 2, "Grizzly Bears");
        let k = hand(&mut g, 0, "Gatekeeper of Malakir");
        act(
            &mut g,
            if kicked {
                Action::CastKicked(k)
            } else {
                Action::Cast(k)
            },
        );
        run(&mut g, pick(vec![Target::Player(2)]));
        assert_eq!(at(&g, mine), Zone::Battlefield);
        assert_eq!(at(&g, theirs) == Zone::Graveyard, kicked);
    }
}

#[test]
fn pacifism_stops_attacking_and_blocking() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let free = put(&mut g, 0, "Memnite");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Pacifism");
    cast_with(&mut g, p, pick(vec![obj(bear)]));
    let p = hand(&mut g, 0, "Pacifism");
    cast_with(&mut g, p, pick(vec![obj(theirs)]));
    let blocker = put(&mut g, 1, "Memnite");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    assert!(!can(&g, Action::Attack(bear)) && can(&g, Action::Attack(free)));
    act(&mut g, Action::Attack(free));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert!(!can(
        &g,
        Action::Block {
            blocker: theirs,
            attacker: free
        }
    ));
    assert!(can(
        &g,
        Action::Block {
            blocker,
            attacker: free
        }
    ));
}

#[test]
fn suspicious_shambler_exiles_itself_for_two_zombies() {
    let mut g = game2();
    let s = graveyard(&mut g, 0, "Suspicious Shambler");
    go(&mut g, Action::Activate(s, 0), first);
    assert_eq!(at(&g, s), Zone::Exile);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 2);
    assert_eq!(pt(&g, z[0]), (2, 2));
    let s = put(&mut g, 0, "Suspicious Shambler");
    assert!(!can(&g, Action::Activate(s, 0)), "only from the graveyard");
}

#[test]
fn goblin_firebomb_destroys_any_permanent() {
    let mut g = game2();
    let land = named(&g, 1, "Forest")[0];
    let b = put(&mut g, 0, "Goblin Firebomb");
    go(&mut g, Action::Activate(b, 0), pick(vec![obj(land)]));
    assert_eq!((at(&g, b), at(&g, land)), (Zone::Graveyard, Zone::Graveyard));
}

#[test]
fn hakoda_casts_allies_from_the_top_and_shields_the_team() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hakoda, Selfless Commander");
    let other = top(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::Cast(other)), "not an Ally");
    let ally = top(&mut g, 0, "Kyoshi Warriors");
    cast_with(&mut g, ally, first);
    assert_eq!(at(&g, ally), Zone::Battlefield);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    go(&mut g, Action::Activate(h, 0), first);
    assert_eq!(at(&g, h), Zone::Graveyard);
    assert_eq!(pt(&g, ally), (3, 8));
    assert!(g.keywords(ally).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(pt(&g, theirs), (2, 2));
}

#[test]
fn ether_makes_blue_and_copies_the_next_instant_with_a_new_target() {
    let mut g = game2();
    let e = put(&mut g, 0, "Ether");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(e, 0));
    assert!(g.items.is_empty(), "a mana ability: no stack");
    assert_eq!(at(&g, e), Zone::Exile);
    let creature = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, creature, first);
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(obj(bear)));
    run(&mut g, |g| {
        let to = Action::Target(obj(other));
        if can(g, to) {
            to
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!((at(&g, bear), at(&g, other)), (Zone::Graveyard, Zone::Graveyard));
    // Only the next one.
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(a)]));
    assert_eq!((at(&g, a), at(&g, b)), (Zone::Graveyard, Zone::Battlefield));
}

#[test]
fn fang_draws_once_a_turn_when_cards_leave_your_graveyard() {
    let mut g = game2();
    put(&mut g, 0, "Fang, Fearless l'Cie");
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Suspicious Shambler");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let dog = put(&mut g, 0, "Chrome Companion");
    let n = hand_len(&g, 0);
    go(&mut g, Action::Activate(dog, 0), pick(vec![obj(theirs)]));
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (n, 41), "an opponent's graveyard");
    let dog = put(&mut g, 0, "Chrome Companion");
    go(&mut g, Action::Activate(dog, 0), pick(vec![obj(a)]));
    assert_eq!(
        (hand_len(&g, 0), life(&g)[0]),
        (n + 1, 41),
        "the dog's 1 gained, 1 lost"
    );
    go(&mut g, Action::Activate(b, 0), first);
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (n + 1, 41), "only once each turn");
}

#[test]
fn feldons_cane_shuffles_your_graveyard_away() {
    let mut g = game2();
    let c = put(&mut g, 0, "Feldon's Cane");
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Sol Ring");
    let theirs = graveyard(&mut g, 1, "Sol Ring");
    go(&mut g, Action::Activate(c, 0), first);
    assert_eq!(
        (at(&g, a), at(&g, b), at(&g, c)),
        (Zone::Library, Zone::Library, Zone::Exile)
    );
    assert_eq!(at(&g, theirs), Zone::Graveyard);
}

#[test]
fn honored_knight_captain_brings_a_white_human_soldier_and_fetches_an_equipment() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Honored Knight-Captain");
    cast_with(&mut g, c, first);
    let s: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(s.len(), 1);
    assert_eq!(pt(&g, s[0]), (1, 1));
    assert_eq!(g.colors_of(s[0]), [true, false, false, false, false]);
    assert!(g.has_subtype(s[0], "Human") && g.has_subtype(s[0], "Soldier"));
    let bow = top(&mut g, 0, "Bard's Bow");
    let ring = top(&mut g, 0, "Sol Ring"); // an artifact, not an Equipment
    let bears = top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(at(&g, c), Zone::Graveyard, "sacrificed as a cost");
    let mut offered = vec![];
    run(&mut g, |g: &Game| {
        let picks: Vec<Action> = g
            .legal_actions()
            .into_iter()
            .filter(|a| matches!(a, Action::Pick(_)))
            .collect();
        offered.extend(picks.iter().copied());
        picks.first().copied().unwrap_or(first(g))
    });
    assert_eq!(offered, vec![Action::Pick(bow)], "Equipment cards only");
    assert_eq!(
        [bow, ring, bears].map(|x| at(&g, x)),
        [Zone::Battlefield, Zone::Library, Zone::Library]
    );
    assert!(!g.obj(bow).tapped);
}

#[test]
fn news_helicopter_brings_a_human_citizen() {
    let mut g = game2();
    let c = hand(&mut g, 0, "News Helicopter");
    cast_with(&mut g, c, first);
    assert!(g.keywords(c).has(Keywords::FLYING));
    let t = tokens(&g, 0, "Human Citizen");
    assert_eq!(t.len(), 1);
    assert_eq!(pt(&g, t[0]), (1, 1));
    assert_eq!(g.def_of(t[0]).colors, [true, false, false, false, true]);
    assert!(g.has_subtype(t[0], "Human") && g.has_subtype(t[0], "Citizen"));
}

#[test]
fn auxiliary_boosters_arrive_on_their_robot_and_move_for_three() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Auxiliary Boosters");
    cast_with(&mut g, c, first);
    let r = tokens(&g, 0, "Robot");
    assert_eq!(r.len(), 1);
    let r = r[0];
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(r));
    assert_eq!(pt(&g, r), (3, 4), "a 2/2 with +1/+2");
    assert!(g.keywords(r).has(Keywords::FLYING));
    assert_eq!(g.def_of(r).colors, [false; 5]);
    assert!(g.types_of(r).artifact && g.types_of(r).creature);
    let equip = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == c))
        .expect("equip");
    go(&mut g, equip, pick(vec![Target::Object(bears)]));
    assert_eq!((pt(&g, r), pt(&g, bears)), ((2, 2), (3, 4)));
    assert!(g.keywords(bears).has(Keywords::FLYING) && !g.keywords(r).has(Keywords::FLYING));
}

#[test]
fn sourbread_auntie_blights_two_for_two_goblins_or_not() {
    for yes in [true, false] {
        let mut g = game2();
        let angel = put(&mut g, 0, "Serra Angel");
        let theirs = put(&mut g, 1, "Serra Angel");
        let c = hand(&mut g, 0, "Sourbread Auntie");
        let mut offered = Vec::new();
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            offered.extend(l.iter().copied());
            if yes && l.contains(&Action::Pick(angel)) {
                Action::Pick(angel)
            } else if yes {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert!(offered.contains(&Action::Pick(angel)) && offered.contains(&Action::Pick(c)));
        assert!(!offered.contains(&Action::Pick(theirs)));
        assert_eq!(pt(&g, angel), if yes { (2, 2) } else { (4, 4) });
        assert_eq!(at(&g, c), Zone::Battlefield);
        let t = tokens(&g, 0, "Goblin");
        assert_eq!(t.len(), if yes { 2 } else { 0 });
        for x in t {
            assert_eq!(pt(&g, x), (1, 1));
            assert_eq!(g.def_of(x).colors, [false, false, true, true, false]);
            assert!(g.has_subtype(x, "Goblin"));
        }
    }
}
