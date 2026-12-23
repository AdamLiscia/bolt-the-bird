//! Cards push 3, Standard lane S1. Scripts in src/scripts/w3_s1.rs. Helpers copied from tests/w2_l8.rs.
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
fn every_lane_w3_s1_card_is_supported() {
    // Parked, one line per card:
    // Captain Jean-Luc Picard: needs search to battlefield with charge counters — a Spacecraft card that enters with seven charge counters, and a "creature or Spacecraft spell" cast trigger
    // Death Is Irrelevant: needs assimilate — a creature card from any graveyard, +1/+1 counter, Borg artifact creature losing its other creature types
    // Captain Benjamin Sisko: needs dilemma — count of dilemmas faced this turn, and free casts capped by the number of Officers you control
    // Kai Winn, Faithless Leader: needs chosen card name — a trigger on opponents casting or activating the chosen name
    // Captain Jonathan Archer: [needs:count][needs:token=legendary 1/1 G Dog named Porthos] X = the number of creature types among non-Borg creatures you control
    // All Good Things...: needs linked exile — exile a card from hand with the Saga, then check a shared card type
    // Mirror Universe Intrusion: needs copy token with menace — and one for each creature an opponent controls
    // Conquest Mission: needs condition on resolution — a trigger that makes two tokens instead of one once it has six quest counters
    // Energize: needs beam me up — an alternative graveyard cost that returns a creature you control
    // Those Old Scientists: needs shuffle target cards into owners' libraries — chapter III's up to two target cards in graveyards
    // Exploratory Mission: needs exile until a nonland card playable this turn — then {R}{R} at five quest counters
    // Sarcophagus, Ship of the Dead: needs condition source isn't a creature — for its "whenever a creature dies" charge trigger
    // Seven of Nine: needs dilemma — a "whenever you face a dilemma" trigger
    // Sickbay: needs counters equal to life gained this turn — X = one plus the life you gained this turn on a target
    // Pure Energy: needs beam me up — an alternative graveyard cost that returns a creature you control
    // Melkotian Adjudicator: needs dilemma — a "whenever you face a dilemma" trigger
    // Eject the Warp Core: needs kicker sacrifice an artifact or creature — core has only "Kicker—Sacrifice a creature"
    // Stray from History: needs target filter creature and/or Spacecraft card — a graveyard filter by card type or subtype
    // I'm a Doctor, Not a . . .: needs target loses its other creature types — becomes a Doctor until end of turn
    // Darklight Phoenix: needs condition two or more creatures died this turn — only "a creature died" exists
    // Ajani Unrelenting: [needs:other] a "whenever you activate a loyalty ability" trigger (the Cadet token now exists)
    // Cruel Calculations: needs cards milled this turn count — draw X, X the cards target player's library put into their graveyard this turn
    // Master of Barbs: needs batch trigger — "one or more opponents are dealt noncombat damage" (the engine's triggers once per opponent and per damage event)
    // Verdant Kraken: [needs:multiplayer][needs:token=3/3 G Forest Tentacle land creature with "{T}: Add {G}."] needs 4-player fix — with 3+ players a creature that came in on an opponent's turn can already use {T} on the next opponent's turn (`can_tap` compares turn numbers, not "since your turn began")
    // Jace, Reality Sculptor: needs empower Jace X — X the Islands you control; also exile all but the bottom card and a loyalty total condition
    // Heartwood Crafter // Soul Tether: needs restricted mana — "can't be spent to cast spells from your hand"
    // Hexhaven Dueling Arena: needs prepare a target creature — core prepares only the source
    // Tomik, Orzhov Lawmage: needs attack limit on planeswalkers — no more than one attacker per planeswalker
    // Pia, Determined Rebuilder: needs target gets +X/+0 per artifact — X the artifacts you control
    // Sphinx's Approach: needs exile this spell and four named cards from your graveyard — then a Sphinx creature to the battlefield (core has the Dragon version only)
    // Living Library: needs owner shuffles target into library — without the Chaos Warp reveal
    // Gandalf, Goblins' Bane // Flameshape: [needs:zone-cast] play exiled cards while you control a subtype — two face-down exiled cards, playable while you control a Wizard
    // The Lord of the Eagles: [needs:cost] cost reduction by total power of your creatures with flying — no such `Reduction`
    // The Sackville-Bagginses: [needs:choice] may sacrifice another creature or artifact — core's "may sacrifice an artifact or creature" offers the source itself
    // Tom, Bert, and William: [needs:other] return as an artifact — dies trigger that returns it as an artifact and no longer a creature
    // Lake-town Toymaker: [needs:branch] condition you've drawn two or more cards this turn — for its beginning of combat trigger
    // Sound the Trumpets: [needs:branch] recruit if the countered spell's mana value was 2 or less — core has that check only with proliferate
    // Nighthowl Pursuer: [needs:branch] attacks-while condition — checked only as it attacks, but core rechecks a trigger's condition on resolution
    // Eagle's Rescue: [needs:other] return an Aura from graveyard attached to a target — core returns Auras only to the enchanted creature
    // Captain Marvel, Earth's Protector: [needs:keyword-trigger] power-up — once only, cheaper by its mana cost the turn it entered; and an indestructible counter
    // Ms. Marvel, Kamala Khan: [needs:count] trigger on a spell targeting your creature that sets base power to cards in hand
    // Heroic Feast: [needs:count] up to that many targets — a target count from the life gained
    // The Serpent Society: [needs:cost] ward by getting poison counters — and a "creature with deathtouch dies" trigger
    // Hidden Lair: [needs:branch] mana condition entered this turn or control a basic land — core has only "entered this turn"
    // Echo, Perceptive Prodigy: [needs:copy] copies may choose new targets
    // Stature, Size Shifter: [needs:keyword-trigger] power-up — with X, and "can't be blocked if her power is 1 or less"
    // Klaw, Sonic Subjugator: [needs:choice] reveal a number of cards from hand — the target player reveals one plus your creature cards in graveyard, you choose one
    // Hercules, Prince of Power: [needs:keyword-trigger] power-up — once only, cheaper by its mana cost the turn it entered
    // Black Widow, Double Agent: [needs:other] attacks alone trigger with keywords — core's lone-attacker effect only gives +1/+1
    // Spider-Woman, Secret Agent: [needs:other] can't become untapped while you control the source — on a target creature
    // Murdock's Crusade: [needs:keyword-trigger] teamwork — tap creatures with total power 4 to choose both modes
    // I Am Iron Man: [needs:other] target becomes an artifact creature — base 4/4 with flying until end of turn, for a noncreature artifact too
    // HYDRA Assault Robot: [needs:other] another Villain and/or artifact enters trigger — one trigger for a permanent that is both
    // Volcanic Villain: [needs:keyword-trigger] power-up — once only, cheaper by its mana cost the turn it entered
    // Emeritus of Conflict // Lightning Bolt: [needs:other] trigger "whenever you cast your third spell each turn"
    // Stirring Hopesinger: [needs:keyword-trigger] repartee — trigger on casting an instant or sorcery that targets a creature
    // Postmortem Professor: [needs:cost] exile an instant or sorcery card from your graveyard — core's cost takes any graveyard card
    // Steal the Show: [needs:choice] target player discards any number of cards, then draws that many — core has it only for you
    // Blech, Loafing Pest: [needs:counters] one +1/+1 counter on each creature with any of five subtypes
    // Transcendent Archaic: [needs:count] converge — may draw a card for each color of mana spent, then discard two if you drew
    // Soaring Stoneglider: [needs:cost] additional cost exile two cards from your graveyard or pay {1}{W}
    // Flow State: [needs:branch] take two instead of one if an instant card and a sorcery card are in your graveyard
    // Arcane Omens: [needs:count] converge — target player discards a card for each color of mana spent
    // Poisoner's Apprentice: [needs:branch] "if you gained life this turn" checked only on resolution — core checks a trigger's condition as it triggers too
    // Zimone's Experiment: [needs:other] look at five, reveal up to two creature and/or land cards, lands to the battlefield tapped and creatures to hand
    // Growth Curve: [needs:counters] double only the +1/+1 counters on a target — core's `DoubleCounters` doubles stun counters too
    // Practiced Scrollsmith: [needs:multiplayer] needs 4-player fix — `ExileGraveyardCardPlayableUntilYourNextTurn` ends two turns ahead, before your next turn with 3+ players
    // Social Snub: [needs:copy] may copy this spell as you cast it, if you control a creature
    // Textbook Tabulator: [needs:choice] needs surveil order choice
    // Rubble Rouser: [needs:cost] mana ability that exiles a card from your graveyard, with a reflexive 1 damage to each opponent
    // Follow the Lumarets: [needs:branch] may take two creature and/or land cards instead of one if you gained life this turn
    // The Cloning of Shredder: [needs:copy] token copy of an exiled card, not legendary and also a Mutant, for each chapter
    // Technodrome: [needs:branch] can't attack or block unless its power is 6 or greater
    // Ninja Teen: [needs:zone-cast] sneak for creature cards in your graveyard
    // Raphael's Technique: [needs:choice] each player may discard their hand and draw seven cards
    // Bebop & Rocksteady: [needs:branch] sacrifice a permanent unless you discard a card
    // The Last Ronin's Technique: [needs:token=1/1 W Ninja Turtle Spirit creature][needs:branch] tapped and attacking if sneak was paid
    // Fugitive Droid: [needs:branch] can't be blocked if an artifact entered under your control this turn; counter a spell that targets an artifact or creature you control
    // Shredder, Unrelenting: [needs:cost] sneak on a permanent — core never puts it onto the battlefield tapped and attacking
    // Old Hob, Alleycat Blues: [needs:other] destroy the created token at the beginning of the next end step
    // The Neutrinos: [needs:other] exile a creature you own and return it tapped and attacking
    // Ragamuffin Raptor: [needs:other] graveyard target "creature or Food card"
    // Ajani, Outland Chaperone: [needs:count] look at the top X cards, X your life total, any number of small nonland permanents onto the battlefield, then shuffle
    // Spinerock Tyrant: [needs:copy] copy a single-target spell, with both gaining wither
    // Slumbering Walker: [needs:counters] may remove a counter of any kind from it, with a reflexive reanimation
    // Taster of Wares: [needs:count][needs:zone-cast] opponent reveals a card for each Goblin; cast the exiled card while you control the source
    // Bre of Clan Stoutarm: [needs:zone-cast] exile until a nonland card, cast it free if its mana value is at most the life you gained this turn
    // Shadow Urchin: [needs:count][needs:zone-cast] exile a card for each counter on the dead creature, playable until your next end step
    // Illusion Spinners: [needs:branch] flash if you control a Faerie — core has only the Human version
    for name in bolt_cards::scripts::W3_S1_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn at(x: ObjId) -> Target {
    Target::Object(x)
}

/// Casts `card` in mode `mode`, taking the targets in `want` when offered (else the first answer).
fn modal(g: &mut Game, card: ObjId, mode: u8, want: Vec<Target>) {
    act(g, Action::CastModal(card, mode));
    run(g, pick(want));
}

/// Answers a mode choice with `mode`, then like `pick`.
fn mode_pick(mode: usize, want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        let l = g.legal_actions();
        if l.iter().all(|a| matches!(a, Action::Mode(_))) {
            return Action::Mode(mode as u8);
        }
        p(g)
    }
}

/// Puts `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Plays on to the next turn's first main phase.
fn next_turn(g: &mut Game) {
    let t = g.turn;
    advance(g, |g| g.turn > t && g.step == Step::Main1 && g.items.is_empty());
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

#[test]
fn janeway_and_other_creatures_explore() {
    let mut g = game2();
    on_top(&mut g, 0, "Plains");
    let j = hand(&mut g, 0, "Captain Kathryn Janeway");
    let h = hand_len(&g, 0);
    cast_with(&mut g, j, first);
    assert_eq!(hand_len(&g, 0), h, "Janeway explored a land into hand");
    assert_eq!(counters(&g, j), 0);
    on_top(&mut g, 0, "Divination");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(
        (counters(&g, b), counters(&g, j)),
        (1, 0),
        "the Bears explored, not Janeway"
    );
    for _ in 0..2 {
        let l = hand(&mut g, 0, "Plains");
        act(&mut g, Action::PlayLand(l));
    }
    let l = hand(&mut g, 0, "Plains");
    assert!(
        !g.legal_actions().contains(&Action::PlayLand(l)),
        "one additional land only"
    );
}

#[test]
fn troubling_tribbles_copies_itself_each_upkeep() {
    let mut g = game2();
    let t = put(&mut g, 0, "Troubling Tribbles");
    turn_of(&mut g, 4, 1);
    assert_eq!(
        named(&g, 0, "Troubling Tribbles").len(),
        1,
        "not on the opponent's upkeep"
    );
    turn_of(&mut g, 5, 0);
    assert_eq!(named(&g, 0, "Troubling Tribbles").len(), 2);
    assert!(!g.is_token(t));
    assert!(g.def_of(t).cant_block);
}

#[test]
fn tpol_stuns_up_to_one_or_counters_an_ability() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let t = hand(&mut g, 0, "Subcommander T'Pol");
    cast_with(&mut g, t, mode_pick(1, vec![at(b)]));
    assert!(g.obj(b).tapped);
    assert_eq!(g.obj(b).stun, 1);
    let mut g = game2();
    let s = put(&mut g, 0, "Tal Shiar Analyst");
    let t = hand(&mut g, 0, "Subcommander T'Pol");
    let before = life(&g)[1];
    act(&mut g, Action::Activate(s, 0));
    act(&mut g, Action::Cast(t));
    run(&mut g, mode_pick(0, vec![at(s)]));
    assert_eq!(life(&g)[1], before, "the ping was countered");
}

#[test]
fn encounter_the_unknown_exiles_two_or_shoots() {
    let mut g = game2();
    let a = on_top(&mut g, 0, "Plains");
    let b = on_top(&mut g, 0, "Divination");
    let c = hand(&mut g, 0, "Encounter the Unknown");
    modal(&mut g, c, 0, vec![]);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Exile, Zone::Exile));
    assert!(g.legal_actions().contains(&Action::PlayLand(a)));
    turn_of(&mut g, 5, 0);
    assert!(
        g.legal_actions().contains(&Action::PlayLand(a)),
        "until the end of your next turn"
    );
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Encounter the Unknown");
    modal(&mut g, c, 1, vec![]);
    assert_eq!(life(&g), vec![38, 38]);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
}

#[test]
fn federation_outpost_triggers_only_untapped() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Federation Outpost");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, mode_pick(0, vec![]));
    assert!(!g.obj(l).tapped);
    assert_eq!(life(&g)[0], 42);
    let mut g = game_with(2, 0);
    let l = hand(&mut g, 0, "Federation Outpost");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(life(&g)[0], 40, "no trigger when it enters tapped");
}

#[test]
fn test_of_conviction_grows_the_team_or_draws() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Test of Conviction");
    modal(&mut g, c, 0, vec![]);
    assert_eq!((g.power(a), g.power(b)), (3, 2));
    let c = hand(&mut g, 0, "Test of Conviction");
    let (h0, h1) = (hand_len(&g, 0), hand_len(&g, 1));
    modal(&mut g, c, 1, vec![Target::Player(1)]);
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (h0 + 1, h1 + 1));
}

#[test]
fn dghor_shrinks_the_others_or_makes_each_player_sacrifice() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let d = hand(&mut g, 0, "D'Ghor Bloodletter");
    cast_with(&mut g, d, mode_pick(0, vec![]));
    assert_eq!((g.power(a), g.power(b), g.power(d)), (1, 1, 2));
    let mut g = game2();
    let (_, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let d = hand(&mut g, 0, "D'Ghor Bloodletter");
    cast_with(&mut g, d, mode_pick(1, vec![]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(g.creatures(0).count(), 1, "one of my two");
}

#[test]
fn storied_veteran_comes_back_once() {
    let mut g = game2();
    let v = graveyard(&mut g, 0, "Storied Veteran");
    assert!(g.def_of(v).cant_block);
    act(&mut g, Action::CastFromGraveyard(v));
    settle(&mut g);
    assert_eq!(zone(&g, v), Zone::Battlefield);
    let c = hand(&mut g, 0, "Theorix Charm");
    modal(&mut g, c, 1, vec![at(v)]);
    assert_eq!(zone(&g, v), Zone::Exile, "the finality counter");
}

#[test]
fn test_of_courage_exiles_a_card_or_destroys_a_small_permanent() {
    let mut g = game2();
    let x = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Test of Courage");
    modal(&mut g, c, 0, vec![at(x)]);
    assert_eq!(zone(&g, x), Zone::Exile);
    assert_eq!(life(&g)[0], 42);
    let (small, small2) = (put(&mut g, 1, "Manalith"), put(&mut g, 1, "Manalith"));
    let big = put(&mut g, 1, "Gilded Lotus");
    let c = hand(&mut g, 0, "Test of Courage");
    act(&mut g, Action::CastModal(c, 1));
    let t = object_targets(&g);
    assert!(
        t.contains(&small) && t.contains(&small2) && !t.contains(&big),
        "mana value 3 or less"
    );
    run(&mut g, pick(vec![at(small)]));
    assert_eq!(
        (zone(&g, small), zone(&g, big)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn duras_sisters_leave_a_hasty_klingon() {
    let mut g = game2();
    let d = put(&mut g, 0, "The Duras Sisters");
    let c = hand(&mut g, 0, "Theorix Charm");
    modal(&mut g, c, 1, vec![at(d)]);
    let t = tokens(&g, 0, "Klingon Warrior");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (2, 1));
    assert!(g.keywords(t[0]).has(Keywords::HASTE));
}

#[test]
fn andromedan_automatons_find_every_copy_or_none() {
    for take in [true, false] {
        let mut g = game2();
        for _ in 0..3 {
            on_top(&mut g, 0, "Andromedan Automatons");
        }
        let a = hand(&mut g, 0, "Andromedan Automatons");
        let h = hand_len(&g, 0);
        cast_with(&mut g, a, |g: &Game| {
            let l = g.legal_actions();
            if let Some(&p) = l.iter().find(|a| matches!(a, Action::Pick(_))) {
                return p;
            }
            if take {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(hand_len(&g, 0), h - 1 + if take { 3 } else { 0 });
    }
}

#[test]
fn prime_directive_counters_or_stuns() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Consider the Prime Directive");
    let h = hand_len(&g, 0);
    modal(&mut g, c, 1, vec![at(b)]);
    assert_eq!((g.obj(b).tapped, g.obj(b).stun, hand_len(&g, 0)), (true, 1, h));
    // The opponent has two of five lands left: they can't pay {3}.
    let mut g = game_with(2, 1);
    turn_of(&mut g, 4, 1);
    let x = hand(&mut g, 1, "Divination");
    let c = hand(&mut g, 0, "Consider the Prime Directive");
    act(&mut g, Action::Cast(x));
    act(&mut g, Action::PassPriority);
    let h = hand_len(&g, 1);
    modal(&mut g, c, 0, vec![at(x)]);
    assert_eq!(hand_len(&g, 1), h, "countered");
}

fn landcycles(name: &str) {
    let mut g = game2();
    on_top(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, name);
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        *l.iter().find(|a| matches!(a, Action::Pick(_))).unwrap_or(&l[0])
    });
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h, "itself out, a basic in");
}

#[test]
fn horta_landcycles() {
    landcycles("Horta");
    let mut g = game2();
    let h = put(&mut g, 0, "Horta");
    assert!(g.keywords(h).has(Keywords::TRAMPLE));
}

#[test]
fn tal_shiar_analyst_pings_and_untaps() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tal Shiar Analyst");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 39]);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert!(g.obj(t).tapped, "a creature spell doesn't untap it");
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    assert!(!g.obj(t).tapped);
}

#[test]
fn cybernetic_specialist_surveils_and_tucks_a_card() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cybernetic Specialist");
    act(&mut g, Action::Cast(c));
    let mut surveiled = false;
    run(&mut g, |g: &Game| {
        surveiled |= matches!(g.decision, Some(Decision::Surveil { .. }));
        g.legal_actions()[0]
    });
    assert!(surveiled);
    g.objects[c.0 as usize].since_turn = 0;
    let (x, y) = (
        graveyard(&mut g, 0, "Divination"),
        graveyard(&mut g, 0, "Divination"),
    );
    let theirs = graveyard(&mut g, 1, "Divination");
    act(&mut g, Action::Activate(c, 0));
    let t = object_targets(&g);
    assert!(t.contains(&y) && !t.contains(&theirs));
    run(&mut g, pick(vec![at(x)]));
    assert_eq!(g.players[0].library[0], x, "on the bottom");
}

#[test]
fn orion_enters_tapped_and_gains_a_life() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Orion");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn denzilore_grows_the_team_on_surveil() {
    let mut g = game2();
    let d = put(&mut g, 0, "Denzilore Fatehold");
    let (b, x) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Cybernetic Specialist");
    cast_with(&mut g, c, first);
    assert_eq!((counters(&g, d), counters(&g, b), counters(&g, x)), (1, 1, 0));
    assert!(g.keywords(d).has(Keywords::FLASH) && g.keywords(d).has(Keywords::FLYING));
}

#[test]
fn lichs_relic_destroys_only_if_paid() {
    for pay in [true, false] {
        let mut g = game2();
        let b = put(&mut g, 1, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let r = hand(&mut g, 0, "Lich's Relic");
        act(&mut g, Action::Cast(r));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            let t = Action::Target(at(b));
            if l.contains(&t) {
                assert!(!l.contains(&Action::Target(at(mine))));
                t
            } else if pay {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(zone(&g, b) == Zone::Graveyard, pay);
        act(&mut g, Action::Activate(r, 0));
        run(&mut g, pick(vec![at(mine)]));
        assert_eq!((g.power(mine), g.toughness(mine)), (4, 3));
    }
}

#[test]
fn generous_revival_returns_a_small_creature_bigger() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let big = graveyard(&mut g, 0, "Horta");
    let c = hand(&mut g, 0, "Generous Revival");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&big));
        g.legal_actions()[0]
    });
    assert_eq!((zone(&g, b), g.power(b)), (Zone::Battlefield, 3));
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, pick(vec![at(b)]));
    assert_eq!((g.power(b), zone(&g, c)), (3, Zone::Exile));
}

#[test]
fn multiply_by_zero_keeps_counters() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    g.objects[b.0 as usize].counters = 1;
    for x in [a, b] {
        let c = hand(&mut g, 0, "Multiply by Zero");
        cast_with(&mut g, c, pick(vec![at(x)]));
    }
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!((g.power(b), g.toughness(b)), (1, 1));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(b), 3);
}

#[test]
fn konstrari_charm_modes() {
    let mut g = game2();
    let bird = put(&mut g, 1, "Birds of Paradise");
    let c = hand(&mut g, 0, "Konstrari Charm");
    modal(&mut g, c, 0, vec![at(bird)]);
    assert_eq!(zone(&g, bird), Zone::Graveyard);
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Konstrari Charm");
    modal(&mut g, c, 1, vec![at(b)]);
    assert_eq!(g.power(b), 4);
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    let c = hand(&mut g, 0, "Konstrari Charm");
    act(&mut g, Action::CastModal(c, 2));
    let pool = g.players[0].pool.len();
    while !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.players[0].pool.len(), pool + 3, "three colorless mana");
}

#[test]
fn theorix_charm_modes() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Theorix Charm");
    modal(&mut g, c, 1, vec![at(b)]);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    let c = hand(&mut g, 0, "Theorix Charm");
    let (h, gy) = (hand_len(&g, 0), g.players[0].graveyard.len());
    modal(&mut g, c, 2, vec![]);
    assert_eq!((hand_len(&g, 0), g.players[0].graveyard.len()), (h, gy + 4));
    let x = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Theorix Charm");
    act(&mut g, Action::Cast(x));
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 0)),
        "a creature spell is no target"
    );
}

#[test]
fn proft_draws_only_if_paid() {
    for pay in [true, false] {
        let mut g = game2();
        let p = put(&mut g, 0, "Proft, Consulting Detective");
        let c = hand(&mut g, 0, "Cybernetic Specialist");
        let h = hand_len(&g, 0);
        cast_with(&mut g, c, if pay { yes_or_first } else { no_or_first });
        assert_eq!(
            (counters(&g, p), hand_len(&g, 0)),
            if pay { (1, h) } else { (0, h - 1) }
        );
    }
}

#[test]
fn gallia_returns_by_exiling_another_creature_card() {
    let mut g = game2();
    let x = graveyard(&mut g, 0, "Gallia, Tragic Host");
    let offered = |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .any(|a| matches!(a, Action::Activate(y, _) | Action::ActivateWith(y, _, _) if *y == x))
    };
    assert!(!offered(&g), "not by exiling herself");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(x, 0, b));
    settle(&mut g);
    assert_eq!((zone(&g, b), zone(&g, x)), (Zone::Exile, Zone::Battlefield));
    assert_eq!((g.obj(x).tapped, g.power(x)), (true, 3));
}

#[test]
fn way_of_the_necromancer_adds_loyalty_on_deaths() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Way of the Necromancer");
    cast_with(&mut g, w, first);
    let j = tokens(&g, 0, "Jace")[0];
    assert_eq!(g.obj(j).loyalty, 2);
    for (x, n) in [(theirs, 2), (b, 3)] {
        let c = hand(&mut g, 0, "Theorix Charm");
        modal(&mut g, c, 1, vec![at(x)]);
        assert_eq!(g.obj(j).loyalty, n);
    }
}

#[test]
fn ghalta_costs_less_and_shares_trample() {
    let mut g = game_with(2, 1);
    let c = hand(&mut g, 0, "Ghalta the Unstoppable");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "five lands for nine mana"
    );
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 2;
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert!(g.keywords(b).has(Keywords::TRAMPLE) && g.keywords(c).has(Keywords::TRAMPLE));
}

#[test]
fn campus_crier_empowers_from_the_graveyard() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Campus Crier");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Exile);
    assert_eq!(g.obj(tokens(&g, 0, "Jace")[0]).loyalty, 2);
    let c = put(&mut g, 0, "Campus Crier");
    assert!(!g.legal_actions().contains(&Action::Activate(c, 0)));
}

#[test]
fn hortimancer_grows_on_life_and_has_ward() {
    let mut g = game2();
    let h = put(&mut g, 0, "Unflinching Hortimancer");
    assert!(g.def_of(h).ward.is_some());
    let l = hand(&mut g, 0, "Orion");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(counters(&g, h), 1);
}

#[test]
fn rampart_hunter_pumps_a_target() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let r = hand(&mut g, 0, "Rampart Hunter");
    cast_with(&mut g, r, pick(vec![at(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
    next_turn(&mut g);
    assert_eq!(g.power(b), 2);
    assert!(!g.keywords(b).has(Keywords::DEATHTOUCH));
}

#[test]
fn awaken_the_inferno_burns_and_grows() {
    landcycles("Awaken the Inferno");
    let mut g = game2();
    let (mine, x) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Horta"));
    let c = hand(&mut g, 0, "Awaken the Inferno");
    cast_with(&mut g, c, pick(vec![at(x), at(mine)]));
    assert_eq!((zone(&g, x), g.power(mine)), (Zone::Graveyard, 3));
    let mut g = game2();
    let x = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Awaken the Inferno");
    cast_with(&mut g, c, pick(vec![at(x)]));
    assert_eq!(zone(&g, x), Zone::Graveyard, "the second target is optional");
}

#[test]
fn tether_technician_discards_to_ping() {
    for take in [true, false] {
        let mut g = game2();
        hand(&mut g, 0, "Grizzly Bears");
        let t = hand(&mut g, 0, "Tether Technician");
        let h = hand_len(&g, 0);
        act(&mut g, Action::Cast(t));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            let p = Action::Target(Target::Player(1));
            if l.contains(&p) {
                p
            } else if take {
                *l.iter().find(|a| !matches!(a, Action::No)).unwrap()
            } else {
                no_or_first(g)
            }
        });
        let (n, damage) = if take { (2, 2) } else { (1, 0) };
        assert_eq!((hand_len(&g, 0), life(&g)[1]), (h - n, 40 - damage));
    }
}

#[test]
fn sureshot_sower_shoots_a_flier_from_hand() {
    let mut g = game2();
    let (bird, bird2) = (
        put(&mut g, 1, "Birds of Paradise"),
        put(&mut g, 1, "Birds of Paradise"),
    );
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sureshot Sower");
    act(&mut g, Action::Activate(c, 0));
    let t = object_targets(&g);
    assert!(t.contains(&bird2) && !t.contains(&b));
    run(&mut g, pick(vec![at(bird)]));
    assert_eq!((zone(&g, bird), zone(&g, c)), (Zone::Graveyard, Zone::Graveyard));
}

#[test]
fn ferocity_of_the_hunt_returns_the_dead_creature_tapped() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let f = hand(&mut g, 0, "Ferocity of the Hunt");
    cast_with(&mut g, f, pick(vec![at(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 2));
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
    let c = hand(&mut g, 0, "Theorix Charm");
    modal(&mut g, c, 1, vec![at(b)]);
    assert_eq!(
        (zone(&g, b), g.obj(b).controller, g.obj(b).tapped),
        (Zone::Battlefield, 1, true)
    );
    assert_eq!(zone(&g, f), Zone::Graveyard);
}

// ---- 4 players ----

#[test]
fn encounter_the_unknown_four_players() {
    let mut g = game_n(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Encounter the Unknown");
    modal(&mut g, c, 1, vec![]);
    assert_eq!(life(&g), vec![38; 4]);
    assert!(bears.iter().all(|&b| zone(&g, b) == Zone::Graveyard));
    // The exiled cards last through the others' turns, to the end of my next one.
    let mut g = game_n(4);
    let a = on_top(&mut g, 0, "Plains");
    let c = hand(&mut g, 0, "Encounter the Unknown");
    modal(&mut g, c, 0, vec![]);
    for turn in 4..=7 {
        next_turn(&mut g);
        assert_eq!(g.turn, turn);
        assert_eq!(
            g.legal_actions().contains(&Action::PlayLand(a)),
            turn == 7,
            "turn {turn}"
        );
    }
    for _ in 0..4 {
        next_turn(&mut g);
    }
    assert!(
        !g.legal_actions().contains(&Action::PlayLand(a)),
        "the turn after next is too late"
    );
}

#[test]
fn test_of_conviction_four_players() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Test of Conviction");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    modal(&mut g, c, 1, vec![Target::Player(2)]);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![before[0] + 1, before[1], before[2] + 1, before[3]]);
}

#[test]
fn dghor_four_players_each_sacrifice() {
    let mut g = game_n(4);
    for p in 0..4 {
        put(&mut g, p, "Grizzly Bears");
        put(&mut g, p, "Horta");
    }
    let d = hand(&mut g, 0, "D'Ghor Bloodletter");
    let mut askers = vec![];
    act(&mut g, Action::Cast(d));
    let mut choose = mode_pick(1, vec![]);
    run(&mut g, |g: &Game| {
        if let (Pending::Decide(p), false) = (&g.pending, g.legal_actions().contains(&Action::Mode(1))) {
            askers.push(*p);
        }
        choose(g)
    });
    assert_eq!(askers, vec![0, 1, 2, 3], "each player chooses their own");
    let left: Vec<usize> = (0..4).map(|p| g.creatures(p).count()).collect();
    assert_eq!(left, vec![2, 1, 1, 1]);
}

#[test]
fn tal_shiar_analyst_four_players() {
    let mut g = game_n(4);
    let t = put(&mut g, 0, "Tal Shiar Analyst");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn lichs_relic_four_players_one_target_each() {
    let mut g = game_n(4);
    let all: Vec<(ObjId, ObjId)> = (0..4)
        .map(|p| (put(&mut g, p, "Grizzly Bears"), put(&mut g, p, "Horta")))
        .collect();
    let r = hand(&mut g, 0, "Lich's Relic");
    act(&mut g, Action::Cast(r));
    // Seats 2 and 1 lose their Horta; seat 3 is left alone ("up to one").
    let mut want = vec![all[2].1, all[1].1];
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            let t = object_targets(g);
            assert!(!t.contains(&all[0].0) && !t.contains(&all[0].1));
            if want.is_empty() {
                assert!(
                    t.iter().all(|x| *x == all[3].0 || *x == all[3].1),
                    "one for each player"
                );
                return Action::No;
            }
            return Action::Target(at(want.remove(0)));
        }
        if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    let left: Vec<usize> = (0..4).map(|p| g.creatures(p).count()).collect();
    assert_eq!(left, vec![2, 1, 1, 2]);
    assert_eq!(
        (zone(&g, all[2].1), zone(&g, all[2].0)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

// ---- hob ----

#[test]
fn snowslope_hunter_sacrifices_another_once_on_your_turn() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let s = put(&mut g, 0, "Snowslope Hunter");
        let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Manalith"));
        let top = on_top(&mut g, 0, "Plains");
        let l = g.legal_actions();
        assert!(!l.contains(&Action::ActivateWith(s, 0, s)), "another");
        assert!(l.contains(&Action::ActivateWith(s, 0, b)));
        act(&mut g, Action::ActivateWith(s, 0, a));
        settle(&mut g);
        assert_eq!((zone(&g, a), zone(&g, top)), (Zone::Graveyard, Zone::Exile));
        assert!(
            !g.legal_actions().contains(&Action::ActivateWith(s, 0, b)),
            "once each turn"
        );
        for k in 1..=n {
            next_turn(&mut g);
            assert_eq!(g.legal_actions().contains(&Action::PlayLand(top)), k == n);
        }
    }
}

#[test]
fn dwarven_provisioner_pumps_your_creatures() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dwarven Provisioner");
    let x = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert_eq!((g.power(d), g.toughness(d), g.power(x)), (3, 3, 2));
    next_turn(&mut g);
    assert_eq!(g.power(d), 2);
}

#[test]
fn velvetwing_taps_one_or_two_then_can_be_cast() {
    for two in [true, false] {
        let mut g = game2();
        let xs = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Horta")];
        let c = hand(&mut g, 0, "Velvetwing Butterflies // Gaze in Wonder");
        act(&mut g, Action::CastOmen(c));
        assert!(!g.legal_actions().contains(&Action::No), "at least one");
        act(&mut g, Action::Target(at(xs[0])));
        assert!(!object_targets(&g).contains(&xs[0]), "two different creatures");
        act(
            &mut g,
            if two {
                Action::Target(at(xs[1]))
            } else {
                Action::No
            },
        );
        settle(&mut g);
        assert_eq!((g.obj(xs[0]).tapped, g.obj(xs[1]).tapped), (true, two));
        assert_eq!(zone(&g, c), Zone::Exile);
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Battlefield);
        assert!(g.keywords(c).has(Keywords::FLYING));
    }
}

#[test]
fn front_porch_sentries_shrink_an_opposing_creature() {
    let mut g = game2();
    let f = put(&mut g, 0, "Front Porch Sentries");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let x = put(&mut g, 1, "Horta");
    let c = hand(&mut g, 0, "Hour of Defeat");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(at(f))) {
            return Action::Target(at(f));
        }
        assert!(!l.contains(&Action::Target(at(mine))) || l.contains(&Action::Target(at(f))));
        l[0]
    });
    assert_eq!((zone(&g, f), g.power(x), g.toughness(x)), (Zone::Graveyard, 6, 5));
}

#[test]
fn dori_makes_a_treasure() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Dori, Bearer of Friends");
    cast_with(&mut g, d, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert!(g.keywords(d).has(Keywords::TRAMPLE));
}

#[test]
fn smaugs_fury_pumps_until_end_of_turn() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Smaug's Fury");
    cast_with(&mut g, c, pick(vec![at(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (5, 2));
    assert!(g.keywords(b).has(Keywords::REACH) && g.keywords(b).has(Keywords::FIRST_STRIKE));
    next_turn(&mut g);
    assert_eq!(g.power(b), 2);
    assert!(!g.keywords(b).has(Keywords::REACH));
}

#[test]
fn giants_boulder_scries_filters_and_destroys_a_land() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Giant's Boulder");
    act(&mut g, Action::Cast(c));
    let mut scried = false;
    run(&mut g, |g: &Game| {
        scried |= matches!(g.decision, Some(Decision::Scry { .. }));
        g.legal_actions()[0]
    });
    assert!(scried);
    let theirs = named(&g, 1, "Forest")[0];
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![at(theirs)]));
    assert_eq!(
        (zone(&g, theirs), zone(&g, c)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    any_color_for_one_land_and("Giant's Boulder");
}

/// With one Plains and `name` (untapped), a {U}{U} spell isn't castable but a {U} one is.
fn any_color_for_one_land_and(name: &str) {
    let mut g = game_with(2, 0);
    let c = hand(&mut g, 0, "Stifle");
    put(&mut g, 0, "Plains");
    put(&mut g, 1, "Tal Shiar Analyst");
    put(&mut g, 0, name);
    let s = put(&mut g, 0, "Tal Shiar Analyst");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "no ability to counter"
    );
    act(&mut g, Action::Activate(s, 0));
    assert!(
        g.legal_actions().contains(&Action::Cast(c)),
        "blue from {{1}} and {name}"
    );
}

// ---- msh ----

#[test]
fn modok_shrinks_every_opponent_and_connives_for_life() {
    let mut g = game_n(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Horta")).collect();
    let m = put(&mut g, 0, "M.O.D.O.K.");
    let p: Vec<i32> = bears.iter().map(|&b| g.power(b)).collect();
    assert_eq!(p, vec![7, 6, 6, 6]);
    let card = hand(&mut g, 0, "Divination");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        *l.iter()
            .find(|a| matches!(a, Action::Discard(c) | Action::Pick(c) if *c == card))
            .unwrap_or(&l[0])
    });
    assert_eq!((life(&g)[0], hand_len(&g, 0), counters(&g, m)), (37, h, 1));
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert!(
        !g.legal_actions().contains(&Action::Activate(m, 0)),
        "only during your turn"
    );
}

#[test]
fn coulson_grows_the_other_heroes() {
    let mut g = game2();
    let c = put(&mut g, 0, "Agent Phil Coulson");
    let (h, b) = (put(&mut g, 0, "Agent of Atlas"), put(&mut g, 0, "Grizzly Bears"));
    let x = put(&mut g, 1, "Agent of Atlas");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!([c, h, b, x].map(|o| counters(&g, o)), [0, 1, 0, 0]);
}

#[test]
fn avengers_under_siege_runs_its_chapters() {
    let mut g = game_n(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let s = hand(&mut g, 0, "Avengers: Under Siege");
    cast_with(&mut g, s, first);
    let v = tokens(&g, 0, "Villain");
    assert_eq!(v.len(), 2);
    assert_eq!((g.power(v[0]), g.toughness(v[0])), (2, 1));
    assert!(g.keywords(v[0]).has(Keywords::MENACE));
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    assert!(bears.iter().all(|&b| zone(&g, b) == Zone::Graveyard));
    assert_eq!(tokens(&g, 0, "Villain").len(), 2, "Villains are spared");
    turn_of(&mut g, 11, 0);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    assert_eq!(zone(&g, s), Zone::Graveyard);
}

#[test]
fn arc_reactor_improvises_and_makes_three() {
    let mut g = game_with(2, 0);
    let c = hand(&mut g, 0, "Arc Reactor");
    for _ in 0..4 {
        put(&mut g, 0, "Plains");
    }
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
    let m = put(&mut g, 0, "Stolen Stark Tech");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert!(g.obj(m).tapped, "improvised");
    assert!(g.obj(c).tapped, "enters tapped");
    g.objects[c.0 as usize].tapped = false;
    let c2 = hand(&mut g, 0, "Manalith");
    act(&mut g, Action::Cast(c2));
    settle(&mut g);
    assert!(g.obj(c).tapped, "{{3}} from it alone");
}

#[test]
fn night_nurse_returns_only_a_permanent_from_this_turn() {
    let mut g = game2();
    let old = graveyard(&mut g, 0, "Grizzly Bears");
    next_turn(&mut g);
    next_turn(&mut g);
    let b = put(&mut g, 0, "Horta");
    let c = hand(&mut g, 0, "Hour of Defeat");
    cast_with(&mut g, c, pick(vec![at(b)]));
    let n = hand(&mut g, 0, "Night Nurse, Healer of Heroes");
    act(&mut g, Action::Cast(n));
    run(&mut g, |g: &Game| {
        let t = object_targets(g);
        assert!(
            !t.contains(&old) && !t.contains(&c),
            "not the old card, not the instant"
        );
        g.legal_actions()[0]
    });
    assert_eq!((zone(&g, b), zone(&g, old)), (Zone::Hand, Zone::Graveyard));
}

#[test]
fn yellowjacket_grows_with_another_villain() {
    let mut g = game2();
    let y = hand(&mut g, 0, "Yellowjacket, Heartless Marauder");
    cast_with(&mut g, y, first);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.power(y), 1, "not for herself or a Bear");
    let v = hand(&mut g, 0, "A.I.M. Scientists");
    cast_with(&mut g, v, first);
    assert_eq!(g.power(y), 2);
    assert!(g.keywords(y).has(Keywords::LIFELINK));
}

#[test]
fn misty_knight_counts_every_discard_this_turn() {
    let mut g = game2();
    let m = put(&mut g, 0, "Misty Knight, Hero for Hire");
    let (a, b) = (hand(&mut g, 0, "Grizzly Bears"), hand(&mut g, 0, "Horta"));
    act(&mut g, Action::Activate(b, 0)); // landcycling: one discard
    settle(&mut g);
    let h = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(m, 0, a));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h - 1 + 2);
    assert_eq!(zone(&g, a), Zone::Graveyard);
}

#[test]
fn the_thing_grows_once_when_heroes_hit_a_player() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "The Thing, Ben Grimm");
    let (a, b) = (put(&mut g, 0, "Agent of Atlas"), put(&mut g, 0, "Agent of Atlas"));
    let bear = put(&mut g, 0, "Grizzly Bears");
    let swing = |g: &mut Game, who: &[ObjId]| {
        advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        for &x in who {
            act(g, Action::AttackPlayer(x, 2));
        }
        act(g, Action::FinishAttacks);
        advance(g, |g| g.step == Step::Main2);
    };
    swing(&mut g, &[a, b]);
    assert_eq!(counters(&g, t), 2, "one trigger for both Heroes");
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    turn_of(&mut g, 7, 0);
    swing(&mut g, &[bear]);
    assert_eq!(counters(&g, t), 2, "a Bear is no Hero");
}

#[test]
fn agent_of_atlas_has_prowess() {
    let mut g = game2();
    let a = put(&mut g, 0, "Agent of Atlas");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.power(a), 2);
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(a), g.toughness(a)), (3, 3));
}

#[test]
fn aim_scientists_connive() {
    landcycles("A.I.M. Scientists");
    for (name, n) in [("Divination", 1), ("Plains", 0)] {
        let mut g = game2();
        let c = hand(&mut g, 0, name);
        let a = hand(&mut g, 0, "A.I.M. Scientists");
        cast_with(&mut g, a, |g: &Game| {
            let l = g.legal_actions();
            *l.iter()
                .find(|a| matches!(a, Action::Discard(x) | Action::Pick(x) if *x == c))
                .unwrap_or(&l[0])
        });
        assert_eq!((zone(&g, c), counters(&g, a)), (Zone::Graveyard, n));
    }
}

#[test]
fn hour_of_defeat_destroys_and_surveils() {
    let mut g = game2();
    let b = put(&mut g, 1, "Horta");
    let c = hand(&mut g, 0, "Hour of Defeat");
    act(&mut g, Action::Cast(c));
    let mut surveiled = false;
    run(&mut g, |g: &Game| {
        surveiled |= matches!(g.decision, Some(Decision::Surveil { .. }));
        g.legal_actions()[0]
    });
    assert!(surveiled);
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn stolen_stark_tech_attaches_and_protects() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Stolen Stark Tech");
    cast_with(&mut g, e, pick(vec![at(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 2));
    let c = hand(&mut g, 0, "Hour of Defeat");
    cast_with(&mut g, c, pick(vec![at(b)]));
    assert_eq!(zone(&g, b), Zone::Battlefield, "indestructible");
    next_turn(&mut g);
    assert!(!g.keywords(b).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(g.power(b), 3);
}

#[test]
fn rapid_rescue_takes_a_permanent_or_not() {
    for take in [true, false] {
        let mut g = game2();
        let b = on_top(&mut g, 0, "Grizzly Bears");
        let d = on_top(&mut g, 0, "Divination");
        let c = hand(&mut g, 0, "Rapid Rescue");
        cast_with(&mut g, c, |g: &Game| {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Pick(d)), "permanent cards only");
            if take && l.contains(&Action::Pick(b)) {
                Action::Pick(b)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(zone(&g, b), if take { Zone::Hand } else { Zone::Graveyard });
        assert_eq!((zone(&g, d), life(&g)[0]), (Zone::Graveyard, 42));
    }
}

#[test]
fn dependable_quinjet_taps_for_mana_and_crews() {
    let mut g = game2();
    let q = put(&mut g, 0, "Dependable Quinjet");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(q, 0, b)),
        "power 2 is too little"
    );
    let h = put(&mut g, 0, "Horta");
    act(&mut g, Action::ActivateWith(q, 0, h));
    run(&mut g, first);
    assert!(g.obj(h).tapped);
    assert!(g.creatures(0).any(|c| c == q));
    let mut g = game2();
    let q = put(&mut g, 0, "Dependable Quinjet");
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(q, 2));
    assert!(g.players[0].pool[0].colors[2]);
}

#[test]
fn surveillance_room_surveils_and_filters() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Surveillance Room");
    act(&mut g, Action::PlayLand(l));
    let mut surveiled = false;
    run(&mut g, |g: &Game| {
        surveiled |= matches!(g.decision, Some(Decision::Surveil { .. }));
        g.legal_actions()[0]
    });
    assert!(surveiled);
    any_color_for_one_land_and("Surveillance Room");
}

// ---- sos ----

#[test]
fn splatter_technique_draws_or_burns_all() {
    let mut g = game2();
    let (a, b, h) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Horta"),
    );
    let c = hand(&mut g, 0, "Splatter Technique");
    let n = hand_len(&g, 0);
    modal(&mut g, c, 0, vec![]);
    assert_eq!(hand_len(&g, 0), n + 3);
    assert_eq!(zone(&g, b), Zone::Battlefield);
    let c = hand(&mut g, 0, "Splatter Technique");
    modal(&mut g, c, 1, vec![]);
    assert_eq!(
        [a, b, h].map(|x| zone(&g, x)),
        [Zone::Graveyard, Zone::Graveyard, Zone::Battlefield]
    );
    assert_eq!((g.obj(h).damage, life(&g)), (4, vec![40, 40]));
}

#[test]
fn chelonian_tackle_fights_up_to_one() {
    for fight in [true, false] {
        let mut g = game2();
        let (b, h) = (put(&mut g, 0, "Horta"), put(&mut g, 1, "Horta"));
        let c = hand(&mut g, 0, "Chelonian Tackle");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(at(b)));
        act(&mut g, if fight { Action::Target(at(h)) } else { Action::No });
        settle(&mut g);
        assert_eq!((g.power(b), g.toughness(b)), (7, 16));
        assert_eq!(
            zone(&g, h),
            if fight { Zone::Graveyard } else { Zone::Battlefield }
        );
        assert_eq!(g.obj(b).damage, if fight { 7 } else { 0 });
    }
}

#[test]
fn strixhaven_skycoach_may_fetch_a_basic_and_crews() {
    for take in [true, false] {
        let mut g = game2();
        let land = on_top(&mut g, 0, "Forest");
        let v = hand(&mut g, 0, "Strixhaven Skycoach");
        let h = hand_len(&g, 0);
        cast_with(&mut g, v, |g: &Game| {
            let l = g.legal_actions();
            let p = l.iter().find(|a| matches!(a, Action::Pick(_)));
            if take {
                *p.unwrap_or(&l[0])
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(hand_len(&g, 0), if take { h } else { h - 1 });
        assert!(take || zone(&g, land) == Zone::Library);
        let b = put(&mut g, 0, "Grizzly Bears");
        assert!(!g.creatures(0).any(|c| c == v));
        act(&mut g, Action::ActivateWith(v, 0, b));
        run(&mut g, first);
        assert!(g.obj(b).tapped && g.creatures(0).any(|c| c == v));
        assert!(g.keywords(v).has(Keywords::FLYING));
    }
}

#[test]
fn honorbound_page_enters_prepared_and_casts_its_copy_once() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Honorbound Page // Forum's Favor");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.legal_actions().contains(&Action::CastOmen(p)), "not from hand");
    cast_with(&mut g, p, first);
    assert!(g.is_prepared(p));
    act(&mut g, Action::CastOmen(p));
    run(&mut g, pick(vec![at(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 2));
    assert!(g.keywords(b).has(Keywords::FLYING));
    assert!(!g.is_prepared(p) && !g.legal_actions().contains(&Action::CastOmen(p)));
    assert_eq!(zone(&g, p), Zone::Battlefield);
    next_turn(&mut g);
    assert!(!g.keywords(b).has(Keywords::FLYING));
}

#[test]
fn chase_inspiration_protects_your_creature() {
    let mut g = game2();
    let (b, x) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Chase Inspiration");
    cast_with(&mut g, c, |g: &Game| {
        assert!(!object_targets(g).contains(&x), "yours only");
        g.legal_actions()[0]
    });
    assert_eq!((g.power(b), g.toughness(b)), (2, 5));
    assert!(g.keywords(b).has(Keywords::HEXPROOF));
    next_turn(&mut g);
    assert!(!g.keywords(b).has(Keywords::HEXPROOF));
}

#[test]
fn send_in_the_pest_hits_each_opponents_hand() {
    let mut g = game_n(4);
    for p in 0..4 {
        hand(&mut g, p, "Grizzly Bears");
        hand(&mut g, p, "Horta");
    }
    let c = hand(&mut g, 0, "Send in the Pest");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    cast_with(&mut g, c, first);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(
        after,
        before.iter().map(|n| n - 1).collect::<Vec<_>>(),
        "you: only the spell itself"
    );
    assert_eq!(g.players[0].graveyard, vec![c]);
    assert!((1..4).all(|p| g.players[p].graveyard.len() == 1));
    let pest = tokens(&g, 0, "Pest");
    assert_eq!(pest.len(), 1);
    assert_eq!((g.power(pest[0]), g.toughness(pest[0])), (1, 1));
}

#[test]
fn send_in_the_pests_token_gains_life_attacking() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Send in the Pest");
    put(&mut g, 0, "Horta");
    turn_of(&mut g, 3, 2);
    assert!(!g.legal_actions().contains(&Action::Cast(c)), "a sorcery");
    turn_of(&mut g, 5, 0);
    cast_with(&mut g, c, first);
    turn_of(&mut g, 9, 0);
    let pest = tokens(&g, 0, "Pest")[0];
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(pest, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![41, 40, 39, 40]);
}

#[test]
fn bogwater_lumaret_gains_for_itself_and_others() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Bogwater Lumaret");
    cast_with(&mut g, l, first);
    assert_eq!(life(&g), vec![41, 40]);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g), vec![42, 40]);
    let m = hand(&mut g, 0, "Manalith");
    cast_with(&mut g, m, first);
    assert_eq!(life(&g), vec![42, 40]);
}

#[test]
fn pterafractyl_enters_with_x_counters() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Pterafractyl");
    act(&mut g, Action::CastX(p, 3));
    settle(&mut g);
    assert_eq!((g.power(p), g.toughness(p), life(&g)[0]), (4, 3, 42));
    let p = hand(&mut g, 0, "Pterafractyl");
    act(&mut g, Action::CastX(p, 0));
    settle(&mut g);
    assert_eq!((zone(&g, p), life(&g)[0]), (Zone::Graveyard, 44));
}

#[test]
fn mage_tower_referee_likes_multicolored_spells() {
    let mut g = game2();
    let r = put(&mut g, 0, "Mage Tower Referee");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(counters(&g, r), 0);
    let l = hand(&mut g, 0, "Bogwater Lumaret");
    cast_with(&mut g, l, first);
    assert_eq!(counters(&g, r), 1);
}

// ---- tmt ----

#[test]
fn does_machines_levels_up() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Does Machines");
    let h = hand_len(&g, 0);
    cast_with(&mut g, d, first);
    assert_eq!((hand_len(&g, 0), g.players[0].graveyard.len()), (h - 1, 4));
    let m = put(&mut g, 0, "Manalith");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(counters(&g, m), 0, "level 1: no counters");
    let g2 = &mut game2();
    let d = put(g2, 0, "Does Machines");
    let (a, b, c) = (
        graveyard(g2, 0, "Manalith"),
        graveyard(g2, 0, "Arc Reactor"),
        graveyard(g2, 0, "Grizzly Bears"),
    );
    let foe = put(g2, 1, "Manalith");
    let m = put(g2, 0, "Manalith");
    assert!(
        !g2.legal_actions().contains(&Action::Activate(d, 1)),
        "level 2 first"
    );
    act(g2, Action::Activate(d, 0));
    run(g2, |g: &Game| {
        assert!(!object_targets(g).contains(&c), "artifact cards only");
        *g.legal_actions()
            .iter()
            .find(|x| matches!(x, Action::Target(_)))
            .unwrap_or(&g.legal_actions()[0])
    });
    assert_eq!(
        [a, b, c].map(|x| zone(g2, x)),
        [Zone::Hand, Zone::Hand, Zone::Graveyard]
    );
    next_turn(g2);
    next_turn(g2);
    act(g2, Action::Activate(d, 1));
    settle(g2);
    advance(g2, |g| g.step == Step::Main2);
    assert_eq!((counters(g2, m), counters(g2, foe)), (3, 0));
    let t = g2.types_of(m);
    assert!(t.creature && t.artifact && g2.has_subtype(m, "Robot"));
    assert_eq!((g2.power(m), g2.toughness(m)), (3, 3));
    next_turn(g2);
    assert!(g2.types_of(m).creature, "it stays a creature");
    assert_eq!(g2.power(m), 3);
}

#[test]
fn chrome_dome_leads_and_copies_until_end_of_turn() {
    let mut g = game2();
    let c = put(&mut g, 0, "Chrome Dome");
    let (r, b) = (
        put(&mut g, 0, "Mage Tower Referee"),
        put(&mut g, 0, "Grizzly Bears"),
    );
    let x = put(&mut g, 1, "Mage Tower Referee");
    assert_eq!([c, r, b, x].map(|o| g.power(o)), [1, 3, 2, 2]);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let t = object_targets(g);
        assert!(
            !t.contains(&c) && !t.contains(&b) && !t.contains(&x),
            "another artifact you control"
        );
        g.legal_actions()[0]
    });
    let two = named(&g, 0, "Mage Tower Referee");
    assert_eq!(two.len(), 2);
    let t = *two.iter().find(|&&o| o != r).unwrap();
    assert!(g.keywords(t).has(Keywords::HASTE));
    assert_eq!(g.power(t), 3);
    next_turn(&mut g);
    assert_eq!(named(&g, 0, "Mage Tower Referee"), vec![r]);
}

#[test]
fn venus_grows_from_damage_and_sells_cards() {
    for pay in [true, false] {
        let mut g = multi(4);
        let v = put(&mut g, 0, "Venus, Torn Between Worlds");
        let (b, plain) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
        let x = put(&mut g, 2, "Grizzly Bears");
        let c = hand(&mut g, 0, "Chelonian Tackle");
        cast_with(&mut g, c, pick(vec![at(v), at(x)]));
        assert_eq!((counters(&g, v), zone(&g, x)), (2, Zone::Graveyard));
        g.objects[b.0 as usize].counters = 1;
        let h = hand_len(&g, 0);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        for a in [b, plain] {
            act(&mut g, Action::AttackPlayer(a, 2));
        }
        act(&mut g, Action::FinishAttacks);
        let mut asked = 0;
        for _ in 0..200 {
            if g.step == Step::Main2 {
                break;
            }
            let l = g.legal_actions();
            let a = if l.contains(&Action::Yes) {
                asked += 1;
                if pay {
                    Action::Yes
                } else {
                    Action::No
                }
            } else if l.contains(&Action::PassPriority) {
                Action::PassPriority
            } else {
                *l.last().unwrap()
            };
            act(&mut g, a);
        }
        assert_eq!(asked, 1, "only for the creature with a counter");
        assert_eq!(hand_len(&g, 0), h + usize::from(pay));
        assert_eq!(life(&g), vec![40, 40, 35, 40]);
    }
}

#[test]
fn east_wind_avatar_has_alliance() {
    let mut g = game2();
    let e = hand(&mut g, 0, "East Wind Avatar");
    cast_with(&mut g, e, first);
    assert_eq!(g.power(e), 2, "not itself");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!((g.power(e), g.toughness(e)), (3, 4));
    next_turn(&mut g);
    assert_eq!(g.power(e), 2);
}

#[test]
fn bebop_leads_rhinos_and_swampcycles() {
    let mut g = game2();
    let swamp = on_top(&mut g, 0, "Swamp");
    let b = hand(&mut g, 0, "Bebop, Warthog Warrior");
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(
            l.iter()
                .all(|a| !matches!(a, Action::Pick(c) if g.obj(*c).def != g.obj(swamp).def)),
            "Swamps only"
        );
        *l.iter().find(|a| matches!(a, Action::Pick(_))).unwrap_or(&l[0])
    });
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert!(g.players[0]
        .hand
        .iter()
        .any(|&c| g.obj(c).def == g.obj(swamp).def));
    let (r, bear) = (
        put(&mut g, 0, "Dauntless Escort"),
        put(&mut g, 0, "Grizzly Bears"),
    );
    let x = put(&mut g, 1, "Dauntless Escort");
    assert!(!g.keywords(r).has(Keywords::MENACE));
    put(&mut g, 0, "Bebop, Warthog Warrior");
    assert_eq!(
        [r, bear, x].map(|o| g.keywords(o).has(Keywords::MENACE)),
        [true, false, false]
    );
}

#[test]
fn tunnel_rats_return_tapped() {
    let mut g = game2();
    let r = graveyard(&mut g, 0, "Tunnel Rats");
    let on_field = put(&mut g, 0, "Tunnel Rats");
    assert!(!g.legal_actions().contains(&Action::Activate(on_field, 0)));
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(zone(&g, r), Zone::Battlefield);
    assert!(g.obj(r).tapped);
}

#[test]
fn raphael_burns_the_chosen_opponent() {
    let mut g = game_n(4);
    let r = hand(&mut g, 0, "Raphael, Tough Turtle");
    cast_with(&mut g, r, first);
    assert_eq!(life(&g), vec![40; 4], "not for himself");
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(Target::Player(0))), "an opponent");
        if l.contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else {
            l[0]
        }
    });
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

// ---- ecl ----

#[test]
fn kinsbaile_aspirant_beholds_or_pays() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Kinsbaile Aspirant");
    let untapped = |g: &Game| {
        g.permanents(0)
            .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
            .count()
    };
    assert!(
        !g.legal_actions().contains(&Action::CastKicked(c)),
        "no other Kithkin"
    );
    let n = untapped(&g);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(n - untapped(&g), 3);
    assert_eq!(g.power(c), 2, "not for itself");
    let c2 = hand(&mut g, 0, "Kinsbaile Aspirant");
    let n = untapped(&g);
    act(&mut g, Action::CastKicked(c2));
    run(&mut g, first);
    assert_eq!((zone(&g, c2), n - untapped(&g)), (Zone::Battlefield, 1));
    assert_eq!((g.power(c), g.toughness(c), g.power(c2)), (3, 2, 2));
    next_turn(&mut g);
    assert_eq!(g.power(c), 2);
}

// ---- Token sweep Y3 ----

/// Plays on, with no attacks or blocks, to seat `q`'s turn `turn`, at its first main phase. Unlike
/// `turn_of` it plays the turns in between, so "until end of turn" really ends.
fn play_to(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// The only `name` token `p` controls.
fn token_of(g: &Game, p: usize, name: &str) -> ObjId {
    let t = tokens(g, p, name);
    assert_eq!(t.len(), 1, "one {name}");
    t[0]
}

/// Its power, toughness and colours.
fn looks(g: &Game, x: ObjId) -> (i32, i32, [bool; 5]) {
    (g.power(x), g.toughness(x), g.colors_of(x))
}

#[test]
fn tenured_tethermage_trades_a_land_and_taps_two_artifacts_to_grow() {
    for sacrifice in [true, false] {
        let mut g = game2();
        let land = named(&g, 0, "Forest")[0];
        let before = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        let c = hand(&mut g, 0, "Tenured Tethermage");
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            match (l.contains(&Action::Pick(land)), sacrifice) {
                (true, true) => Action::Pick(land),
                (true, false) => Action::No,
                _ => l[0],
            }
        });
        let woods = tokens(&g, 0, "Heartwood");
        let after = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        if !sacrifice {
            assert_eq!((woods.len(), after), (0, before));
            continue;
        }
        assert_eq!((woods.len(), after), (2, before - 1));
        assert_eq!(zone(&g, land), Zone::Graveyard);
        for &w in &woods {
            assert!(g.obj(w).tapped && g.types_of(w).artifact && !g.types_of(w).creature);
            assert_eq!(g.colors_of(w), [false, false, false, true, true]);
        }
        let a = put(&mut g, 0, "Sol Ring");
        put(&mut g, 1, "Sol Ring");
        assert!(
            !g.legal_actions().contains(&Action::ActivateWith(c, 0, a)),
            "one untapped artifact"
        );
        let b = put(&mut g, 0, "Ornithopter");
        act(&mut g, Action::ActivateWith(c, 0, a));
        run(&mut g, first);
        assert!(g.obj(a).tapped && g.obj(b).tapped);
        assert_eq!(counters(&g, c), 2);
    }
}

#[test]
fn way_of_the_wildspeaker_arms_jace_with_beasts() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Way of the Wildspeaker");
    cast_with(&mut g, c, first);
    let j = token_of(&g, 0, "Jace");
    assert_eq!(g.obj(j).loyalty, 7);
    act(&mut g, Action::Loyalty(j, 2));
    run(&mut g, first);
    assert_eq!(g.obj(j).loyalty, 3);
    let b = token_of(&g, 0, "Beast");
    assert_eq!(looks(&g, b), (4, 4, [false, false, false, false, true]));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn crustacean_commando_brings_a_mutagen() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Crustacean Commando");
    cast_with(&mut g, c, first);
    let m = token_of(&g, 0, "Mutagen");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![at(b)]));
    assert_eq!((counters(&g, b), counters(&g, c)), (1, 0));
    assert!(tokens(&g, 0, "Mutagen").is_empty(), "sacrificed");
}

#[test]
fn mechanized_ninja_cavalry_brings_a_robot() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Mechanized Ninja Cavalry");
    cast_with(&mut g, c, first);
    let r = token_of(&g, 0, "Robot");
    assert_eq!(looks(&g, r), (1, 1, [false; 5]));
    assert!(g.types_of(r).artifact && g.types_of(r).creature);
}

// ---- Token lane T4 ----

/// Seat `by` (whose main phase it is) plays Bojuka Bog, exiling seat `whose`'s graveyard at once.
fn bog(g: &mut Game, by: usize, whose: usize) {
    let b = hand(g, by, "Bojuka Bog");
    act(g, Action::PlayLand(b));
    run(g, pick(vec![Target::Player(whose)]));
    assert!(g.players[whose].graveyard.is_empty());
}

#[test]
fn hologram_stalker_regrows_and_makes_one_illusion_each_turn() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let land = graveyard(&mut g, 0, "Forest");
    let instant = graveyard(&mut g, 0, "Murder");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Hologram Stalker");
    let mut offers = Vec::new();
    cast_with(&mut g, c, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offers = object_targets(g);
            return Action::Target(at(land));
        }
        first(g)
    });
    assert!(offers.contains(&bears) && offers.contains(&land));
    assert!(!offers.contains(&instant) && !offers.contains(&theirs));
    assert_eq!((zone(&g, land), zone(&g, bears)), (Zone::Hand, Zone::Graveyard));
    let t = token_of(&g, 0, "Illusion");
    assert_eq!(looks(&g, t), (3, 3, [false; 5]));
    assert!(g.types_of(t).artifact && g.types_of(t).creature);
    bog(&mut g, 0, 0);
    assert_eq!(tokens(&g, 0, "Illusion").len(), 1, "once each turn");
    // On an opponent's turn too, but only for your graveyard.
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Forest");
    play_to(&mut g, 4, 1);
    bog(&mut g, 1, 0);
    assert_eq!(tokens(&g, 0, "Illusion").len(), 2);
    play_to(&mut g, 5, 0);
    bog(&mut g, 0, 1);
    assert_eq!(tokens(&g, 0, "Illusion").len(), 2, "not an opponent's graveyard");
}

#[test]
fn stone_giant_of_high_pass_throws_its_boulders() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Stone-Giant of High Pass");
    cast_with(&mut g, c, first);
    let b = token_of(&g, 0, "Stone Boulder");
    assert_eq!(looks(&g, b), (3, 1, [false; 5]));
    assert!(g.types_of(b).artifact && g.has_subtype(b, "Wall"));
    assert!(g.keywords(b).has(Keywords::DEFENDER));
    let bears = put(&mut g, 0, "Grizzly Bears");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::ActivateWith(c, 0, bears)), "an artifact");
    act(&mut g, Action::ActivateWith(c, 0, b));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 36]);
    assert!(tokens(&g, 0, "Stone Boulder").is_empty());
    let mut g = game2();
    let c = put(&mut g, 0, "Stone-Giant of High Pass");
    let angel = put(&mut g, 1, "Serra Angel");
    let ring = put(&mut g, 0, "Sol Ring");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    token_of(&g, 0, "Stone Boulder");
    act(&mut g, Action::ActivateWith(c, 0, ring));
    run(&mut g, pick(vec![at(angel)]));
    assert_eq!(
        (zone(&g, ring), zone(&g, angel)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    token_of(&g, 0, "Stone Boulder");
}

#[test]
fn super_skrull_uses_all_four_powers_of_4() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Super-Skrull");
    assert!(g.keywords(s).has(Keywords::FLYING));
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    let w = token_of(&g, 0, "Wall");
    assert_eq!(looks(&g, w), (0, 4, [false; 5]));
    assert!(g.keywords(w).has(Keywords::DEFENDER) && !g.types_of(w).artifact);
    act(&mut g, Action::Activate(s, 1));
    settle(&mut g);
    assert_eq!((g.power(s), g.toughness(s)), (8, 9));
    play_to(&mut g, 4, 1);
    assert_eq!((g.power(s), g.toughness(s)), (4, 5));

    let mut g = multi(4);
    let s = put(&mut g, 0, "Super-Skrull");
    let angel = put(&mut g, 2, "Serra Angel");
    act(&mut g, Action::Activate(s, 2));
    assert!(!g.legal_actions().contains(&Action::Target(Target::Player(2))));
    run(&mut g, pick(vec![at(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    act(&mut g, Action::Activate(s, 3));
    run(&mut g, pick(vec![Target::Player(2)]));
    for p in 0..4 {
        assert_eq!(hand_len(&g, p), hands[p] + if p == 2 { 4 } else { 0 });
    }
}

#[test]
fn garrison_excavator_makes_one_spirit_for_cards_leaving_together() {
    let mut g = game2();
    let c = put(&mut g, 0, "Garrison Excavator");
    assert!(g.keywords(c).has(Keywords::MENACE));
    for name in ["Grizzly Bears", "Forest", "Murder"] {
        graveyard(&mut g, 0, name);
    }
    graveyard(&mut g, 1, "Forest");
    bog(&mut g, 0, 0);
    let t = token_of(&g, 0, "Spirit");
    assert_eq!(looks(&g, t), (2, 2, [true, false, false, true, false]));
    play_to(&mut g, 4, 1);
    bog(&mut g, 1, 1);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 1, "not theirs");
    graveyard(&mut g, 0, "Forest");
    play_to(&mut g, 5, 0);
    bog(&mut g, 0, 0);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 2);
}
