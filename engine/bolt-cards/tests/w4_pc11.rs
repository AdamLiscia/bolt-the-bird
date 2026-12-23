//! Cards push 4, lane PC11. Scripts in src/scripts/w4_pc11.rs. Helpers from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, Color, CommanderOptions, Decision, Game, Keywords, ManaSource, ObjId, Pending, Step, Target, Zone,
};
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
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::Discard(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::Discard(_) => f(g),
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

/// Puts `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// `run` with a choice for each question: the first of `want` that's legal, else the first answer.
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// `attackers` attack seat `q` this turn.
fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `attackers` attack seat `q`, unblocked, on to the second main phase; `f` answers the questions.
fn fight(g: &mut Game, q: usize, attackers: &[ObjId], mut f: impl FnMut(&Game) -> Action) {
    declare(g, q, attackers);
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

/// The creatures seat `q` may block `attacker` with, once blockers are declared.
fn blockers_of(g: &mut Game, q: usize, attacker: ObjId) -> Vec<ObjId> {
    advance(g, |g| {
        g.pending == Pending::DeclareBlockers(q) || g.step == Step::CombatDamage || g.step == Step::EndCombat
    });
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker: x } if x == attacker => Some(blocker),
            _ => None,
        })
        .collect()
}

#[test]
fn every_lane_w4_pc11_card_is_supported() {
    for name in bolt_cards::scripts::W4_PC11_SCRIPTED {
        supported(name);
    }
    // Curse of Bounty: already claimed by atktrig
    // Ready once a core branch is merged:
    // Radagast, Wizard of Wilds: [needs:other] ready once merged: lane p5. "Beasts and Birds you control have ward {1}" (the rest exists)
    // Wondrous Crucible: [needs:other] ready once merged: lane p5. "Permanents you control have ward {2}" (the rest exists)
    // Pain Distributor: [needs:keyword-trigger] ready once merged: lane p910. "Whenever an artifact an opponent controls is put into a graveyard from the battlefield"
    // Elenda and Azor: [needs:cost] ready once merged: lane actcost. "you may pay {X}{W}{U}{B}. If you do, draw X cards"
    // Exocrine: [needs:count] ready once merged: lane count2 (or the bugs lane's fix for CR 107.3m). The X it was cast with, in its own enters trigger
    // Acclaimed Contender: [needs:choice] ready once merged: lane p4. "a Knight, Aura, Equipment, or legendary artifact card" among the top five
    // Chrome Courier: [needs:branch] ready once merged: lane p4. "If you put an artifact card into your hand this way, you gain 3 life"
    // Saruman, the White Hand: [needs:other] ready once merged: lane p5. "Goblins and Orcs you control have ward {2}" (its amass: YouCastNoncreatureMv, SetX(Amount), AmassX)
    // Vizier of the Scorpion: [needs:other] ready once merged: lane p5. "Zombie tokens you control have deathtouch" (its amass exists)
    // Parked (the lane building the piece in brackets, where one is):
    // Grishnákh, Brash Instigator: [needs:other] on a reflexive target, "with power less than or equal to the amassed Army's power" (no effect hands on which Army was amassed, or its power)
    // Summons of Saruman: [needs:cost] "Flashback—{3}{U}{R}, Exile X cards from your graveyard"; casting from among the cards just milled
    // The Mouth of Sauron: [needs:count] amass X with X counted on resolution, the instant and sorcery cards in that player's graveyard (AmassX reads only the ability's X)
    // Landroval, Horizon Witness: [needs:multiplayer] "Whenever two or more creatures you control attack a player", counted for each player attacked
    // Mirkwood Trapper: [needs:choice] "Whenever a player attacks, if they aren't attacking you, that player chooses an attacking creature" (lane p910 has the other ability's trigger)
    // Lord of the Nazgûl: [needs:other] "protection from Ring-bearers"
    // Model of Unity: [needs:keyword-trigger] "Whenever players finish voting", with who voted for what
    // Motivated Pony: [needs:branch] "If a Food entered the battlefield under your control this turn", even one that's gone
    // Sail into the West: [needs:choice] "each player votes for return or embark" with these outcomes (lane ctype builds each vote for its card)
    // Shelob, Dread Weaver: [needs:cost][needs:zone-cast] "Put a creature card exiled with Shelob into its owner's graveyard" as a cost; a target among the cards exiled with it, with mana value X
    // Sunset Revelry: [needs:branch] "If an opponent has more cards in hand than you" (lane cond has the life and creature tests, no hand count)
    // Sylvan Offering: [needs:token=X/X green Treefolk creature][needs:choice] "Choose an opponent. You and that player each create", twice
    // Visions of Glory: [needs:cost] flashback that costs {X} less, X the greatest mana value of a commander you own on the battlefield or in the command zone
    // Windswift Slice: [needs:count] "the amount of excess damage dealt this way" by a creature
    // Angel of Salvation: [needs:other] "prevent the next 5 damage ... divided as you choose" among any number of targets
    // Conjurer's Mantle: [needs:choice] "a card that shares a creature type with that creature" among the top six, that creature the one that attacked
    // Constable of the Realm: [needs:keyword-trigger] renown 2
    // Cut Short: [needs:other] "target planeswalker that was activated this turn or tapped creature"
    // Cutthroat Negotiator: [needs:count] parley that makes a tapped Treasure for each nonland card (only Selvala's parley exists)
    // Dance with Calamity: [needs:zone-cast][needs:choice] "As many times as you choose, you may exile the top card", then a test of their total mana value
    // Deluxe Dragster: [needs:other] "can't be blocked except by Vehicles"
    // Dromoka's Command: [needs:other] "Prevent all damage target instant or sorcery spell would deal this turn"
    // Flockchaser Phantom: [needs:cost] "the next spell you cast this turn has convoke"
    // Hamza, Guardian of Arashin: [needs:cost] costs {1} less "for each creature you control with a +1/+1 counter on it"
    // Ichor Elixir: [needs:random] "roll that many planar dice plus one and ignore one"
    // Joyful Stormsculptor: [needs:keyword-trigger] "Whenever you cast a spell that has convoke"; damage to "each battle they protect"
    // Knights of the Black Rose: [needs:keyword-trigger] "Whenever an opponent becomes the monarch, if you were the monarch as the turn began"
    // Rashmi and Ragavan: [needs:zone-cast] "If you don't cast it this way, you may cast it this turn", after a free cast with mana value less than your artifacts
    // Replicating Ring: [needs:token=colorless snow artifact named Replicated Ring, "{T}: Add one mana of any color."] everything else exists
    // Sandsteppe War Riders: [needs:count] "bolster X" (bolster takes a fixed number; the count of differently named artifact tokens exists)
    // Sigiled Sword of Valeron: [needs:other] a token created "that's attacking" but not tapped
    // Vulpine Harvester: [needs:keyword-trigger][needs:count] "Whenever one or more Phyrexians you control attack ... less than or equal to their total power"
    // Wand of the Worldsoul: [needs:cost] "The next spell you cast this turn has convoke"
    // Glissa's Retriever: [needs:count] "up to X target cards", X the opponents with three or more poison counters, on a reflexive trigger
    // Goldwardens' Gambit: [needs:choice] "For each of those tokens, you may attach an Equipment you control to it"
    // Noxious Assault: [needs:keyword-trigger] "Whenever a creature blocks this turn, its controller gets a poison counter"
    // Angler Turtle: [needs:other] static "Creatures your opponents control attack each combat if able"
    // Explosion of Riches: [needs:random] "Whenever a card is drawn this way", 5 damage to an opponent chosen at random for each
    // Kangee, Sky Warden: [needs:count] "blocking creatures with flying get +0/+2" (no group of blocking creatures; the attacking half exists)
    // Laboratory Drudge: [needs:branch] "if you've cast a spell from a graveyard or activated an ability of a card in a graveyard this turn"
    // Reign of the Pit: [needs:token=X/X black Demon creature with flying][needs:count] the total power of the creatures each player sacrificed this way
    // Sarkhan, the Dragonspeaker: [needs:other] a planeswalker that becomes a 4/4 Dragon creature and isn't a planeswalker until end of turn
    // Scythe Specter: [needs:multiplayer] "Each player who discarded a card with the greatest mana value among cards discarded this way"
    // Unbreathing Horde: [needs:other] "prevent that damage and remove a +1/+1 counter from it": one counter for each time it would be dealt damage (its entry counters exist)
    // Audacious Reshapers: [needs:count] damage "equal to the number of cards revealed this way" (lane reveal has the dig)
    // Sanwell, Avenger Ace: [needs:other] "As long as an artifact creature you control is attacking, prevent all damage that would be dealt to Sanwell" (the other ability exists)
    // Smelting Vat: [needs:choice] up to two noncreature artifact cards "with total mana value less than or equal to the sacrificed artifact's"
    // Tawnos, Solemn Survivor: [needs:cost][needs:copy] "Sacrifice two artifact tokens, Exile an artifact or creature card from your graveyard" as a cost, then a token copy of that card
    // Aspiring Champion: [needs:branch] "If that creature is a Demon, it deals damage equal to its power to each opponent", after the dig (lane reveal has the dig)
    // Belisarius Cawl: [needs:cost] "Tap two untapped artifacts you control" and "Tap X untapped creatures you control"
    // Bile Blight: [needs:other] "all other creatures with the same name as that creature get -3/-3"
    // Biophagus: [needs:other] "If this mana is spent to cast a creature spell, that creature enters with an additional +1/+1 counter"
    // Canoptek Spyder: [needs:keyword-trigger] "another nontoken artifact creature or Vehicle you control enters" (two triggers would both fire for a Vehicle that enters as a creature)
    // Canoptek Wraith: [needs:choice] "choose a land you control. Then search ... for up to two basic land cards which have the same name"
    // Deathleaper, Terror Weapon: [needs:other] static for "Creatures you control that entered this turn"
    // Drach'Nyen: [needs:count] "+X/+0, where X is the exiled card's power"
}

// ---- Two-seat and four-seat behaviour ----

#[test]
fn grima_is_unblockable_and_digs_in_the_damaged_players_library() {
    let mut g = multi(4);
    let grima = put(&mut g, 0, "Gríma, Saruman's Footman");
    put(&mut g, 2, "Serra Angel");
    let deep = top(&mut g, 2, "Lightning Bolt");
    let bolt = top(&mut g, 2, "Lightning Bolt");
    let bears = top(&mut g, 2, "Grizzly Bears");
    let other = top(&mut g, 1, "Lightning Bolt");
    declare(&mut g, 2, &[grima]);
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 100, "no window: {:?}", g.pending);
        let l = g.legal_actions();
        assert!(
            !l.iter().any(|a| matches!(a, Action::Block { .. })),
            "unblockable"
        );
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => l[0],
        };
        act(&mut g, a);
    }
    assert_eq!(
        (g.obj(deep).zone, g.obj(other).zone),
        (Zone::Library, Zone::Library)
    );
    assert!(!g.legal_actions().contains(&Action::Cast(bears)));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 39, 37]);
    assert_eq!(
        g.players[2].library[0], bears,
        "the bottom of its owner's library"
    );
}

#[test]
fn legolas_grows_with_your_legends_and_evades_small_creatures() {
    let mut g = multi(4);
    let legolas = put(&mut g, 0, "Legolas Greenleaf");
    assert!(g.keywords(legolas).has(Keywords::REACH));
    let mine = hand(&mut g, 0, "Yargle, Glutton of Urborg");
    cast_with(&mut g, mine, first);
    assert_eq!(g.obj(legolas).counters, 1);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.obj(legolas).counters, 1, "not legendary");
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, "Yargle, Glutton of Urborg");
    cast_with(&mut g, theirs, first);
    assert_eq!(g.obj(legolas).counters, 1, "not yours");

    turn_of(&mut g, 7, 0);
    put(&mut g, 2, "Grizzly Bears");
    let maw = put(&mut g, 2, "Colossal Dreadmaw");
    let next = top(&mut g, 0, "Lightning Bolt");
    declare(&mut g, 2, &[legolas]);
    assert_eq!(blockers_of(&mut g, 2, legolas), vec![maw], "power 2 can't");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert_eq!(g.obj(next).zone, Zone::Hand);
}

#[test]
fn song_of_earendil_gives_flying_counters_to_your_grounded_creatures() {
    let mut g = game2();
    let song = hand(&mut g, 0, "Song of Eärendil");
    let n = g.players[0].hand.len();
    cast_with(&mut g, song, first);
    assert_eq!(g.players[0].hand.len(), n - 1 + 2);
    turn_of(&mut g, 5, 0);
    let birds = tokens(&g, 0, "Bird");
    assert_eq!((birds.len(), tokens(&g, 0, "Treasure").len()), (1, 1));
    let bird = birds[0];
    assert_eq!((g.power(bird), g.toughness(bird)), (2, 2));
    assert!(g.keywords(bird).has(Keywords::FLYING));
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 7, 0);
    assert_eq!(g.obj(song).zone, Zone::Graveyard);
    assert!(g.obj(bears).keyword_counters.has(Keywords::FLYING));
    assert!(g.keywords(bears).has(Keywords::FLYING));
    assert!(
        !g.obj(bird).keyword_counters.has(Keywords::FLYING),
        "it flies already"
    );
    assert!(!g.keywords(theirs).has(Keywords::FLYING));
    turn_of(&mut g, 8, 1);
    assert!(g.keywords(bears).has(Keywords::FLYING), "it stays");
}

#[test]
fn nesting_dovehawk_grows_for_each_creature_token() {
    let mut g = game2();
    let bird = put(&mut g, 0, "Nesting Dovehawk");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.obj(bird).counters, 0, "not a token");
    let goblins = hand(&mut g, 0, "Krenko's Command");
    cast_with(&mut g, goblins, first);
    assert_eq!(g.obj(bird).counters, 2);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 3, "populated");
    assert_eq!(g.obj(bird).counters, 3);
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 3, "only on your turn");
}

#[test]
fn vodalian_wave_knight_counts_a_merfolk_knight_once() {
    let mut g = game2();
    let a = put(&mut g, 0, "Vodalian Wave-Knight");
    let b = put(&mut g, 0, "Vodalian Wave-Knight");
    let fish = put(&mut g, 0, "Merfolk Looter");
    let knight = put(&mut g, 0, "Knight of the White Orchid");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Merfolk Looter");
    let draw = hand(&mut g, 0, "Divination");
    cast_with(&mut g, draw, first);
    // Two cards, and each Wave-Knight triggers for each of them.
    let got = [a, b, fish, knight, bears, theirs].map(|x| g.obj(x).counters);
    assert_eq!(got, [2, 2, 4, 4, 0, 0]);
}

#[test]
fn vulshok_factory_turns_its_charge_counters_into_a_golem() {
    let mut g = game2();
    let f = put(&mut g, 0, "Vulshok Factory");
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!((g.players[0].pool.len(), g.obj(f).kind_counters), (1, 1));
    g.objects[f.0 as usize].tapped = false;
    g.objects[f.0 as usize].kind_counters = 3;
    let mut late = g.clone();
    advance(&mut late, |g| g.turn == 4 && g.pending == Pending::Priority(0));
    assert!(
        !late.legal_actions().contains(&Action::Activate(f, 1)),
        "sorcery timing"
    );

    act(&mut g, Action::Activate(f, 1));
    settle(&mut g);
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
    let golem = tokens(&g, 0, "Golem");
    assert_eq!(golem.len(), 1);
    assert_eq!((g.power(golem[0]), g.toughness(golem[0])), (3, 3));
    assert!(g.types_of(golem[0]).artifact && g.keywords(golem[0]).has(Keywords::HASTE));
}

#[test]
fn dream_pillager_exiles_as_many_cards_as_the_damage() {
    let mut g = multi(4);
    let dragon = put(&mut g, 0, "Dream Pillager");
    let deep = top(&mut g, 0, "Grizzly Bears");
    let names = ["Lightning Bolt", "Forest", "Grizzly Bears", "Serra Angel"];
    let cards = names.map(|n| top(&mut g, 0, n));
    let theirs = g.players[2].library.len();
    fight(&mut g, 2, &[dragon], first);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    assert!(cards.iter().all(|&c| g.obj(c).zone == Zone::Exile));
    assert_eq!(
        (g.obj(deep).zone, g.players[2].library.len()),
        (Zone::Library, theirs)
    );
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(cards[0])) && l.contains(&Action::Cast(cards[3])));
    assert!(!l.contains(&Action::PlayLand(cards[1])), "spells only");
    cast_with(&mut g, cards[2], first);
    assert!(alive(&g, cards[2]));
    turn_of(&mut g, 7, 0);
    assert!(
        !g.legal_actions().contains(&Action::Cast(cards[3])),
        "until end of turn"
    );
}

#[test]
fn profane_command_drains_one_player_and_returns_a_small_creature() {
    let mut g = multi(4);
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let maw = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let theirs = graveyard(&mut g, 2, "Grizzly Bears");
    let spell = hand(&mut g, 0, "Profane Command");
    act(&mut g, Action::CastModal(spell, 0));
    act(&mut g, Action::Amount(2));
    act(&mut g, Action::Target(Target::Player(2)));
    let t = object_targets(&g);
    assert!(t.contains(&bears) && !t.contains(&maw) && !t.contains(&theirs));
    act(&mut g, Action::Target(at(bears)));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert!(alive(&g, bears));
}

#[test]
fn profane_command_shrinks_one_creature_and_scares_up_to_x() {
    let mut g = multi(4);
    let maw = put(&mut g, 2, "Colossal Dreadmaw");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let spell = hand(&mut g, 0, "Profane Command");
    act(&mut g, Action::CastModal(spell, 5));
    act(&mut g, Action::Amount(2));
    act(&mut g, Action::Target(at(maw)));
    assert!(
        object_targets(&g).contains(&maw),
        "another mode's target may be the same creature"
    );
    act(&mut g, Action::Target(at(maw)));
    assert!(
        !object_targets(&g).contains(&maw),
        "but one mode's targets differ"
    );
    act(&mut g, Action::Target(at(bears)));
    assert!(!object_targets(&g).contains(&elves), "up to X = 2");
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::No);
    }
    settle(&mut g);
    assert_eq!((g.power(maw), g.toughness(maw)), (4, 4));
    let fear = [maw, bears, elves].map(|x| g.keywords(x).has(Keywords::FEAR));
    assert_eq!(fear, [true, true, false]);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(maw), 6);
    assert!(!g.keywords(bears).has(Keywords::FEAR));
}

#[test]
fn armix_shrinks_a_creature_of_the_player_it_attacks() {
    let mut g = multi(4);
    let armix = put(&mut g, 0, "Armix, Filigree Thrasher");
    put(&mut g, 0, "Mind Stone");
    put(&mut g, 1, "Mind Stone");
    graveyard(&mut g, 0, "Myr Retriever");
    graveyard(&mut g, 0, "Grizzly Bears");
    let maw = put(&mut g, 2, "Colossal Dreadmaw");
    let near = put(&mut g, 1, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    let mut kept = g.clone();
    fight(&mut g, 2, &[armix], |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert_eq!(object_targets(g), vec![maw]);
        }
        want(vec![Action::Discard(ring), Action::Target(at(maw))])(g)
    });
    // Armix and the Stone, the Retriever and the discarded Ring.
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!((g.power(maw), g.toughness(maw), g.toughness(near)), (2, 2, 2));

    fight(&mut kept, 2, &[armix], want(vec![Action::No]));
    assert_eq!(kept.obj(ring).zone, Zone::Hand);
    assert_eq!(kept.power(maw), 6, "nothing discarded");
}

#[test]
fn farid_turns_nontoken_artifacts_into_scrap() {
    let mut g = multi(4);
    let farid = put(&mut g, 0, "Farid, Enterprising Salvager");
    let stone = put(&mut g, 0, "Mind Stone");
    let theirs = put(&mut g, 2, "Mind Stone");
    let bears = put(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(farid, 0, stone));
    settle(&mut g);
    assert_eq!(g.obj(farid).counters, 1);
    assert!(g.keywords(farid).has(Keywords::MENACE));
    let scrap = tokens(&g, 0, "Scrap");
    assert_eq!(scrap.len(), 1);
    assert!(g.types_of(scrap[0]).artifact && !g.types_of(scrap[0]).creature);

    act(&mut g, Action::ActivateWith(farid, 1, scrap[0]));
    run(&mut g, pick(vec![at(bears)]));
    assert!(g.goaded.iter().any(|e| e.0 == bears && e.3 == 0));
    assert!(tokens(&g, 0, "Scrap").is_empty(), "a token makes no Scrap");

    let ring = put(&mut g, 0, "Sol Ring");
    let gone = hand(&mut g, 0, "Lightning Bolt");
    let next = top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(farid, 2, ring));
    run(&mut g, want(vec![Action::Discard(gone), Action::Pick(gone)]));
    assert_eq!(
        (g.obj(gone).zone, g.obj(next).zone),
        (Zone::Graveyard, Zone::Hand)
    );

    let smash = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, smash, pick(vec![at(theirs)]));
    assert!(!alive(&g, theirs));
    assert_eq!(
        tokens(&g, 0, "Scrap").len(),
        1,
        "only the Ring's: theirs doesn't count"
    );
}

#[test]
fn machine_gods_effigy_is_an_artifact_that_isnt_a_creature() {
    let mut g = game2();
    let rager = put(&mut g, 1, "Phyrexian Rager");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let arbor = put(&mut g, 1, "Dryad Arbor");
    let blue = ManaSource::of(&[Color::Blue]);

    let mut a = g.clone();
    let c = hand(&mut a, 0, "Machine God's Effigy");
    let n = a.players[0].hand.len();
    cast_with(&mut a, c, want(vec![Action::Pick(rager)]));
    assert_eq!(a.def_of(c).name, "Phyrexian Rager");
    let t = a.types_of(c);
    assert!(t.artifact && !t.creature && a.def_of(c).subtypes.is_empty());
    assert_eq!(
        (a.players[0].hand.len(), life(&a)[0]),
        (n, 39),
        "its enters trigger"
    );
    assert_eq!(a.def_of(c).mana, Some(blue));

    // Beside a mana ability it copied, and with no summoning sickness.
    let mut b = g.clone();
    let c = hand(&mut b, 0, "Machine God's Effigy");
    cast_with(&mut b, c, want(vec![Action::Pick(elves)]));
    assert_eq!(b.def_of(c).mana, Some(ManaSource::of(&[Color::Green])));
    let pool = b.players[0].pool.len();
    act(&mut b, Action::Activate(c, 0));
    settle(&mut b);
    assert_eq!(b.players[0].pool.len(), pool + 1);
    assert_eq!(b.players[0].pool.last(), Some(&blue));

    let mut d = g.clone();
    let c = hand(&mut d, 0, "Machine God's Effigy");
    cast_with(&mut d, c, want(vec![Action::Pick(arbor)]));
    let t = d.types_of(c);
    assert!(t.artifact && !t.creature && !t.land);
    assert_eq!(
        d.def_of(c).mana,
        Some(blue),
        "Dryad Arbor's {{G}} was its land type's"
    );

    let c = hand(&mut g, 0, "Machine God's Effigy");
    cast_with(&mut g, c, want(vec![Action::No]));
    assert_eq!(g.def_of(c).name, "Machine God's Effigy");
    assert!(alive(&g, c));
}

#[test]
fn thopter_shop_draws_once_each_turn_for_dead_artifact_creatures() {
    let mut g = game2();
    let shop = put(&mut g, 0, "Thopter Shop");
    put(&mut g, 0, "Memnite");
    put(&mut g, 0, "Memnite");
    put(&mut g, 1, "Memnite");
    let wrath = hand(&mut g, 0, "Day of Judgment");
    let n = g.players[0].hand.len();
    cast_with(&mut g, wrath, first);
    assert_eq!(g.players[0].hand.len(), n - 1 + 1, "one card for both");
    act(&mut g, Action::Activate(shop, 0));
    settle(&mut g);
    let thopter = tokens(&g, 0, "Thopter")[0];
    assert!(g.types_of(thopter).artifact && g.keywords(thopter).has(Keywords::FLYING));

    turn_of(&mut g, 5, 0);
    let bears = put(&mut g, 0, "Grizzly Bears");
    for (x, drawn) in [(bears, 0), (thopter, 1)] {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let n = g.players[0].hand.len();
        cast_with(&mut g, bolt, pick(vec![at(x)]));
        assert!(!alive(&g, x));
        assert_eq!(g.players[0].hand.len(), n - 1 + drawn);
    }
}

#[test]
fn birth_of_the_imperium_counts_opponents() {
    let mut g = multi(4);
    let saga = hand(&mut g, 0, "Birth of the Imperium");
    cast_with(&mut g, saga, first);
    let warriors = tokens(&g, 0, "Astartes Warrior");
    assert_eq!(warriors.len(), 3, "one for each opponent");
    assert!(g.keywords(warriors[0]).has(Keywords::VIGILANCE));
    let kept = put(&mut g, 1, "Grizzly Bears");
    let gone = put(&mut g, 1, "Llanowar Elves");
    let only = put(&mut g, 2, "Grizzly Bears");
    advance(&mut g, |g| g.turn == 7 && g.step == Step::Draw);
    let mut f = want(vec![Action::Pick(gone)]);
    let mut guard = 0;
    while g.step != Step::Main1 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(&g),
        };
        act(&mut g, a);
    }
    assert_eq!([kept, gone, only].map(|x| alive(&g, x)), [true, false, false]);
    assert_eq!(tokens(&g, 0, "Astartes Warrior").len(), 3, "not yours");

    // Seat 1 has one creature, seat 2 four, seat 3 as many as you.
    for _ in 0..4 {
        put(&mut g, 2, "Grizzly Bears");
    }
    for _ in 0..3 {
        put(&mut g, 3, "Grizzly Bears");
    }
    advance(&mut g, |g| g.turn == 11 && g.step == Step::Upkeep);
    let n = g.players[0].hand.len();
    turn_of(&mut g, 11, 0);
    assert_eq!(
        g.players[0].hand.len(),
        n + 1 + 2,
        "the turn's card, and two for seat 1"
    );
    assert_eq!(g.obj(saga).zone, Zone::Graveyard);
}

#[test]
fn deny_the_witch_counters_a_spell_or_an_ability_and_drains_its_controller() {
    let mut g = multi(4);
    for _ in 0..3 {
        put(&mut g, 0, "Grizzly Bears");
    }
    let looter = put(&mut g, 2, "Merfolk Looter");
    turn_of(&mut g, 5, 2);
    let n = g.players[2].hand.len();
    let draw = hand(&mut g, 2, "Divination");
    act(&mut g, Action::Cast(draw));
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    let deny = hand(&mut g, 0, "Deny the Witch");
    cast_with(&mut g, deny, pick(vec![at(draw)]));
    assert_eq!(life(&g), vec![40, 40, 37, 40], "your creatures, not theirs");
    assert_eq!((g.obj(draw).zone, g.players[2].hand.len()), (Zone::Graveyard, n));

    advance(&mut g, |g| g.pending == Pending::Priority(2));
    act(&mut g, Action::Activate(looter, 0));
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    let deny = hand(&mut g, 0, "Deny the Witch");
    cast_with(&mut g, deny, pick(vec![at(looter)]));
    assert_eq!(life(&g), vec![40, 40, 34, 40]);
    assert!(alive(&g, looter));
    assert_eq!(g.players[2].hand.len(), n, "no card drawn");
}
