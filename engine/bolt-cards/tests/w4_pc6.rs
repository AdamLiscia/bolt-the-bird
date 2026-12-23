//! Cards push 4, lane PC6. Scripts in src/scripts/w4_pc6.rs. Helpers copied from handoff/push4/test_helpers.rs.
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


/// Takes each of `want` that is offered, in order, then stops choosing.
fn only(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| if l.contains(&Action::No) { Action::No } else { l[0] })
    }
}

#[test]
fn every_lane_w4_pc6_card_is_supported() {
    for name in bolt_cards::scripts::W4_PC6_SCRIPTED {
        supported(name);
    }
    // Ready once merged (claims kept): the missing piece is on an unmerged push 3 engine lane.
    // Reinterpret: [needs:zone-cast][needs:count] ready once merged, composition to check: lanes B, G and H (MayCastFromHandFree with ManaValueOfSlot, mana value 0 handled apart): "cast a spell with equal or lesser mana value from your hand without paying its mana cost"
    // Sequence Engine: [needs:counters] ready once merged: lane H (W3cHEffect::With { count: X, e: CreateTokenWithCountersAmount }): "Put X +1/+1 counters on it" for a created token, X the ability's X; the fractal token and the mana value X target exist
    // Cultivator of Blades: [needs:count] ready once merged: lane A (Pump each other attacker by Source(Power)): "you may have other attacking creatures get +X/+X until end of turn, where X is this creature's power"
    // Treacherous Terrain: [needs:count] ready once merged: lane A (W3cAEffect::Run with Permanents(Each, land) and Damage(Players(Opponents))): "damage to each opponent equal to the number of lands that player controls"
    // Bonder's Ornament: [needs:count] ready once merged: lane A (Draw(Everyone) with DistinctNames(Each, named), which is 1 or 0): "Each player who controls a permanent named Bonder's Ornament draws a card"
    // Boneyard Mycodrax: [needs:count][needs:keyword-trigger] ready once merged: lanes A (cda over other creature cards in your graveyard) and E (W3cEEffect::Scavenge): "power and toughness are each equal to the number of other creature cards in your graveyard", "Scavenge {4}{B}"
    // Decoy Gambit: [needs:branch] ready once merged: lane B (May with ControllerOfSlot and Choose, per opponent's slot): "return that creature to its owner's hand unless its controller has you draw a card"
    // Kalemne's Captain: [needs:keyword-trigger] ready once merged: lane G (SetX(N(3)) before LpHEffect::MonstrosityX): "Monstrosity 3"; the exile when it becomes monstrous exists
    //
    // Parked (claims released).
    // Ride the Avalanche: [needs:other][needs:count] "The next spell you cast this turn can be cast as though it had flash" (only a whole-turn flash effect exists), and a delayed "When you next cast a spell this turn" trigger with a target and that spell's mana value
    // Shielding Plax: [needs:other] "can't be the target of spells or abilities your opponents control" by the Aura controller's opponents: hexproof goes by the creature's controller, wrong on an opponent's creature
    // Vanish into Memory: [needs:count][needs:other] draw cards equal to the exiled creature's power, return it at your next upkeep, and "If you do, discard cards equal to that creature's toughness"
    // Wulfgar of Icewind Dale: [needs:other] engine lane double: "If a creature you control attacking causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time"
    // Bold Plagiarist: [needs:counters] trigger "Whenever an opponent puts one or more counters on a creature they control", with "the same number and kind of counters" put on the source
    // Crafty Cutpurse: [needs:other] engine lane replace: "each token that would be created under an opponent's control this turn is created under your control instead"
    // Druidic Satchel: [needs:branch][needs:token=saproling_1_1_green] reveal the top card and do one of three things by its type (creature: token; land: onto the battlefield; else gain 2 life)
    // Fiery Encore: [needs:branch] "When you discard a nonland card this way": T8Effect::ReflexiveWithDiscardedManaValue also triggers for a land; it needs a nonland check
    // Jaya Ballard: [needs:other][needs:zone-cast] "Spend this mana only to cast instant or sorcery spells" for {R}{R}{R}, and an emblem "You may cast instant and sorcery spells from your graveyard" that exiles them after
    // Paradise Plume: [needs:keyword-trigger] "Whenever a player casts a spell of the chosen color": no cast trigger reads the source's chosen color, or any player's
    // Reef Worm: [needs:token=3/3 blue Fish with "When this token dies, create a 6/6 blue Whale creature token with 'When this token dies, create a 9/9 blue Kraken creature token.'"] and a grown token's ability can't make another token
    // Sapseep Forest: [needs:branch] "Activate only if you control two or more green permanents": a Condition counting your permanents of a color
    // Scholarship Sponsor: [needs:count][needs:choice] each player with fewer lands than the most searches for up to the difference in basic lands, tapped
    // Sproutback Trudge: [needs:zone-cast] lanes D (life gained discount) and E (cast it now) have the rest; still missing: an end step trigger that works while this card is in your graveyard ("At the beginning of your end step, if you gained life this turn")
    // Ethereal Valkyrie: [needs:zone-cast] "exile a card from your hand face down. It becomes foretold. Its foretell cost is its mana cost reduced by {2}": an effect that foretells a chosen card
    // Lys Alana Scarblade: [needs:cost] engine lane actcost: "Discard an Elf card" in an activation cost (lppb_discard_land_or_subtype also takes lands)
    // Masked Admirers: [needs:keyword-trigger] "Whenever you cast a creature spell" from your graveyard: graveyard_triggers has no cast trigger
    // Poison the Cup: [needs:branch] "If this spell was foretold": a Condition for the resolving spell
    // Roots of Wisdom: [needs:branch][needs:choice] return "a land card or Elf card" (untargeted) from your graveyard after milling, and "If you can't, draw a card"
    // Tales of the Ancestors: [needs:count] "Each player with fewer cards in hand than the player with the most cards in hand draws cards equal to the difference": no count is the greatest hand less this player's
    // Hour of Revelation: [needs:cost] "costs {3} less to cast if there are ten or more nonland permanents on the battlefield": a Reduction (or lane D W3cDCond) counting every player's
    // Living Twister: [needs:choice] "Return a tapped land you control to its owner's hand": ReturnLandYouControl offers untapped lands too
    // Murasa Rootgrazer: [needs:choice] "You may put a basic land card from your hand onto the battlefield" untapped: MayPutLandFromHand takes any land, BasicLandFromHandTapped enters tapped
    // Oona's Blackguard: [needs:multiplayer] engine lane batch: LpQYourCreatureWithPlusCounterDealsCombatDamageToPlayer doesn't record the damaged player, so "that player discards a card" is wrong at 3+ seats
    // Rise from the Grave: [needs:other] engine lane type: "That creature is a black Zombie in addition to its other colors and types" on a reanimated creature
    // Soaring Thought-Thief: [needs:branch] a StaticCondition "As long as an opponent has eight or more cards in their graveyard" (only the Reduction exists)
    // Stinkdrinker Bandit: [needs:keyword-trigger] "Whenever a Rogue you control attacks and isn't blocked": AttacksAndIsntBlocked is the source's own only
    // Whispersteel Dagger: [needs:zone-cast] "you may cast a creature spell from that player's graveyard this turn", with mana of any color: a one-spell permission for the damaged player's graveyard
    // Akim, the Soaring Wind: [needs:count] "Whenever you create one or more tokens for the first time each turn": the once-each-turn trigger also fires when tokens were created before Akim entered
    // Blood Curdle: [needs:counters] "Put a menace counter on a creature you control": an untargeted choice of the creature for a keyword counter (lane H's PutOnChosen puts +1/+1 counters only)
    // Boneyard Lurker: [needs:mutate] taken by engine lane mutate
    // Cairn Wanderer: [needs:branch] keywords from creature cards in all graveyards, with landwalk and protection of the kinds found
    // Chandra, Flamecaller: [needs:token=3/1 red Elemental with haste][needs:other] "Exile them at the beginning of the next end step" for plain created tokens (lane A has discard your hand, then draw that many plus one)
    // Ethereal Forager: [needs:choice] delve exile picks, and "an instant or sorcery card exiled with this creature": cards exiled by delve aren't linked
    // Haldan, Avid Arcanist: [needs:zone-cast][needs:counters] play lands and cast noncreature spells "from among cards you exiled that have fetch counters on them", with mana of any color
    // Insatiable Hemophage: [needs:mutate] taken by engine lane mutate
    // Lunar Mystic: [needs:keyword-trigger] "Whenever you cast an instant spell": cast triggers cover instants and sorceries together
    // Majestic Myriarch: [needs:branch] "gains flying until end of turn if you control a creature with flying", and so on for each keyword: a condition or count of your creatures with a keyword (lane A has the power and toughness)
    // Mindleecher: [needs:mutate] taken by engine lane mutate
    // Nascent Metamorph: [needs:copy] "target opponent reveals cards from the top of their library until they reveal a creature card. This creature becomes a copy of that card until end of turn"
    // New Perspectives: [needs:cost] "you may pay {0} rather than pay cycling costs" with seven or more cards in hand
    // Nikara, Lair Scavenger: [needs:other] trap: "Whenever another creature you control leaves the battlefield, if it had one or more counters on it" misses creatures that leave at the same time as Nikara (leaves_if_had_counter covers the rest)
    // Pako, Arcane Retriever: [needs:zone-cast][needs:counters] exile the top card of each player's library with a fetch counter on each, and a +1/+1 counter "for each noncreature card exiled this way"
    // Ravenous Gigantotherium: [needs:choice] engine lane targets: "X damage divided as you choose among up to X target creatures, where X is its power" on an enters trigger, then each deals damage to it (devour exists)
    // Savai Thundermane: [needs:keyword-trigger] engine lane c2: "Whenever you cycle a card" (only this card's own cycling, or any discard, triggers here), with a paid reflexive target
    // Selective Adaptation: [needs:choice] among the top seven, choose one card per keyword, then one onto the battlefield, the others to hand, the rest into the graveyard
    // Soulflayer: [needs:choice] delve exile picks, and keywords from the creature cards exiled with its delve
    // Spellpyre Phoenix: [needs:branch] "if you cycled two or more cards this turn", checked at each end step from your graveyard (lane E has the filter for cards with cycling)
    // Strength of the Tajuru: [needs:cost][needs:choice] {X} and multikicker chosen for one cast, and one more target for each kick
    // Temur Charm: [needs:other] engine lane restrict: "Creatures with power 3 or less can't block this turn", checked as blockers are declared (creatures that enter or shrink later too), not fixed on resolution
    // Unexpectedly Absent: [needs:other] engine lane tuck: "into its owner's library just beneath the top X cards of that library"
    // Wort, the Raidmother: [needs:copy][needs:token=1/1 red and green Goblin Warrior] "Each red or green instant or sorcery spell you cast has conspire": conspire is only a printed flag
    // Alms Collector: [needs:other] engine lane replace: "If an opponent would draw two or more cards, instead you and that player each draw a card"
    // Azor's Gateway: [needs:branch] "If cards with five or more different mana values are exiled with Azor's Gateway", then 5 life, untap and transform; its back face adds {T}: X mana, X your life total
    // Dennick, Pious Apprentice: [needs:other] "Cards in graveyards can't be the targets of spells or abilities"; the back face triggers on creature cards put into graveyards, once each turn
    // Dowsing Dagger: [needs:token=0/2 green Plant with defender] the token is the only piece I found missing (Lost Vale's three mana and "you may transform" exist)
    // Elbrus, the Binding Blade: [needs:other] unattach this Equipment, then transform it; and the back face's "Whenever a player loses the game" trigger
    // Fatespinner: [needs:choice][needs:multiplayer] "that player chooses draw step, main phase, or combat phase. The player skips each instance of the chosen step or phase this turn"
    // Frontline Heroism: [needs:copy][needs:keyword-trigger][needs:token=1/1 red Soldier with haste] "Whenever you cast a spell that targets only a single creature you control", and a copy that targets the created token
    // Garruk Relentless: [needs:other] state trigger "When Garruk has two or fewer loyalty counters on him, transform him", and a creature dealing damage equal to its power to its planeswalker source
    // Hungry Lynx: [needs:other][needs:token=1/1 black Rat with deathtouch] "Cats you control have protection from Rats": a protection-from-subtype grant to a group (only Auras grant it)
}

#[test]
fn soul_of_innistrad_returns_up_to_three_creature_cards() {
    let mut g = game2();
    let soul = put(&mut g, 0, "Soul of Innistrad");
    assert!(g.keywords(soul).has(Keywords::DEATHTOUCH));
    let mine = ["Grizzly Bears", "Grizzly Bears", "Serra Angel", "Llanowar Elves"].map(|n| graveyard(&mut g, 0, n));
    let murder = graveyard(&mut g, 0, "Murder");
    let theirs = graveyard(&mut g, 1, "Serra Angel");
    assert!(
        !g.legal_actions().contains(&Action::Activate(soul, 1)),
        "the second ability works only from the graveyard"
    );
    act(&mut g, Action::Activate(soul, 0));
    for i in 0..3 {
        let offered = object_targets(&g);
        assert!(!offered.contains(&murder) && !offered.contains(&theirs), "your creature cards only");
        for (j, c) in mine.iter().enumerate() {
            assert_eq!(offered.contains(c), j >= i, "slot {i}, card {j}: a chosen card isn't offered again");
        }
        act(&mut g, Action::Target(Target::Object(mine[i])));
    }
    settle(&mut g);
    let zones = mine.map(|c| g.obj(c).zone);
    assert_eq!(zones, [Zone::Hand, Zone::Hand, Zone::Hand, Zone::Graveyard]);
    assert_eq!(g.obj(soul).zone, Zone::Battlefield);
}

#[test]
fn soul_of_innistrad_exiles_itself_from_the_graveyard_at_instant_speed() {
    let mut g = game2();
    let soul = graveyard(&mut g, 0, "Soul of Innistrad");
    let [a, b] = ["Grizzly Bears", "Serra Angel"].map(|n| graveyard(&mut g, 0, n));
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Activate(soul, 1)), "on an opponent's turn too");
    assert!(!legal.contains(&Action::Activate(soul, 0)), "the first ability works only on the battlefield");
    act(&mut g, Action::Activate(soul, 1));
    run(&mut g, only(vec![a]));
    let zones = [soul, a, b].map(|c| g.obj(c).zone);
    assert_eq!(zones, [Zone::Exile, Zone::Hand, Zone::Graveyard], "fewer than three is fine");
}
