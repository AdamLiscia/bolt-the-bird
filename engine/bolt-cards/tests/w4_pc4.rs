//! Cards push 4, lane PC4: Commander precon cards. Scripts in src/scripts/w4_pc4.rs.
//! Helpers copied from handoff/push4/test_helpers.rs.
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

/// Cards of this lane that need no script here: keywords only, or scripted on another lane.
const SUPPORTED: &[&str] = &[
    "Vampire Nighthawk",
    "Wall of Denial",
    // Troll of Khazad-dum: already scripted in week_wb.rs
    "Troll of Khazad-d\u{fb}m",
];

#[test]
fn every_lane_w4_pc4_card_is_supported() {
    let cmd = set("CMD").unwrap();
    for name in bolt_cards::scripts::W4_PC4_SCRIPTED.iter().chain(SUPPORTED) {
        let c = cmd
            .index_of(name)
            .unwrap_or_else(|| panic!("{name} is not in the CMD pool"));
        assert!(cmd.supported[c], "{name}");
    }
    // Ready once an engine lane is merged (claims kept). Read in those branches, not run.
    // Arvad the Cursed: [needs:other] ready once merged: lane p2 (static +2/+2 given to "other legendary creatures you control")
    // Karametra's Favor: [needs:other] ready once merged: lane p2 (a mana ability given to the enchanted creature)
    // Harmonic Sliver: [needs:keyword-trigger] ready once merged: lane p2 (an enters trigger given to all Slivers, each its own source)
    // Taunting Sliver: [needs:keyword-trigger] ready once merged: lane p2 (an enters trigger given to your Slivers); needs a 4-seat test
    // Regal Sliver: [needs:branch][needs:keyword-trigger] ready once merged: lanes p2 and B ("if you're the monarch. Otherwise, ...")
    // Aragorn, King of Gondor: [needs:branch] ready once merged: lanes B ("if you're the monarch") and restrict ("creatures can't block this turn")
    // Glint Raker: [needs:count][needs:choice] ready once merged: lanes A (greatest mana value among your artifacts) and p4 (reveal that many, an artifact card to hand, the rest to the graveyard)
    // Staggering Insight: [needs:keyword-trigger] ready once merged: lane asl (the enchanted creature's own combat damage trigger)
    // Keskit, the Flesh Sculptor: [needs:cost] ready once merged: lanes actcost ("sacrifice three other artifacts and/or creatures") and p4 (two of three to hand)
    // Crippling Fear: [needs:choice] ready once merged: lane mass (choose a creature type, -3/-3 to creatures not of it)
    // Knights' Charge: [needs:other] ready once merged: lane mass (return all Knight creature cards)
    // Thundermaw Hellkite: [needs:other] ready once merged: lane mass (1 damage to each of the opponents' fliers, then tap those)
    //
    // Parked (claims released).
    // Defenders of Humanity: [needs:other] an enters trigger's X as last-known information: CreateTokensSourceX reads the enchantment's own X, which is 0 once it has left (destroyed, or exiled for its own second ability, in response)
    // Aryel, Knight of Windgrace: [needs:cost] "Tap X untapped Knights you control" as an activation cost, the player picking them, X also the target's greatest power
    // Knight of the Last Breath: [needs:cost] "Sacrifice another nontoken creature": lane actcost's W4cActcostWhat has no nontoken test
    // Spark Reaper: [needs:cost] "Sacrifice a creature or planeswalker" to activate: lane actcost's W4cActcostWhat has no planeswalker
    // Ion Storm: [needs:cost][needs:counters] "Remove a +1/+1 counter or a charge counter from a permanent you control" to activate: lane H's cost takes a counter of any kind
    // Scourge of Nel Toth: [needs:cost][needs:zone-cast] cast from the graveyard "by paying {B}{B} and sacrificing two creatures rather than paying its mana cost"
    // Hierophant Bio-Titan: [needs:cost] remove any number of +1/+1 counters from among creatures you control as it's cast, {2} less for each
    // Blood for the Blood God!: [needs:cost] a Reduction: "costs {1} less to cast for each creature that died this turn"
    // Dragonkin Berserker: [needs:cost] boast ("only if this creature attacked this turn and only once each turn"), and boast abilities costing {1} less for each Dragon you control
    // Titan Hunter: [needs:branch] an intervening Condition "if no creatures died this turn" (CreatureDiedThisTurn has no negation as a trigger condition)
    // Tallyman of Nurgle: ready with merged lane A, not claimed here (lane cond has it): "If seven or more creatures died this turn, instead"
    // Lictor: [needs:branch] "if a creature entered the battlefield under an opponent's control this turn", also when it has left since: lane H's CreaturesEnteredUnderYouThisTurn counts only yours
    // Akoum Hellkite: [needs:branch] "If that land is a Mountain": lane B's SlotHasSubtype on a `triggering` slot gives 1 instead of 2 once the land has left (it must read the land as it last existed)
    // Thrilling Encore: [needs:other] all creature cards in all graveyards "put there from the battlefield this turn" onto the battlefield under your control: lane mass's Reanimate has no such test
    // Wreck Hunter: [needs:count] tapped Powerstones for each nonland card in the target player's graveyard "put there from the battlefield this turn": lane A's counts have no such test
    // Dark Apostle: [needs:other] "The next noncreature spell you cast this turn has cascade": lane p2 has it only for the next instant and the next sorcery
    // Sloppity Bilepiper: [needs:other] "The next creature spell you cast this turn has cascade": as Dark Apostle
    // Arcane Lighthouse: [needs:other] opponents' creatures lose hexproof and shroud until end of turn "and can't have hexproof or shroud"
    // Exterminatus: [needs:other] opponents' nonland permanents lose only indestructible until end of turn (Shadowspear's effect also takes hexproof, and from lands), then destroy all nonland permanents
    // Chant of Vitu-Ghazi: [needs:other] prevent all damage by creatures this turn, "You gain life equal to the damage prevented this way"
    // Hindervines: [needs:other] prevent all combat damage this turn "by creatures with no +1/+1 counters on them"
    // Cryptek: [needs:other] "When that creature dies this turn, return it to the battlefield tapped under your control": DelayedWhenSlotDiesThisTurn doesn't pass the creature to its trigger
    // Resurrection Orb: [needs:other] return the equipped creature that died (LpFEquippedDies' `extra`, only if it's still that card) under its owner's control at the beginning of the next end step
    // Lothlorien Blade: [needs:other][needs:multiplayer] EquippedAttacks passes neither the creature nor its defending player (for "target creature defending player controls"), and the damage needs its last known power
    // Path of the Pyromancer: [needs:other] will of the planeswalkers: vote for planeswalk or chaos, planar deck; also {R} for each card discarded
    // Path of the Schemer: [needs:other] will of the planeswalkers: vote for planeswalk or chaos, planar deck; also the reanimated card is an artifact too
    // Ravener: [needs:multiplayer] "target creature attacks target opponent this turn if able": lane restrict's Goal::Player takes a fixed seat, not a target slot
    // Seeker of Slaanesh: [needs:other] "Each opponent must attack with at least one creature each combat if able": a rule on the player, not on each creature
    // Dearly Departed: [needs:other] a replacement effect that works from the graveyard: your Humans enter with an additional +1/+1 counter
    // Canoptek Tomb Sentinel: [needs:keyword-trigger] "When this creature enters from a graveyard": lane enters' test can't be limited to the source
    // Ghost Ark: [needs:other] "Whenever this Vehicle becomes crewed" has no trigger (lane p910 has it); the unearth {3} grant is in lane E now
    // Calix, Destiny's Hand: [needs:other] "Exile target creature or enchantment you don't control until target enchantment you control leaves the battlefield": ExileUntilSourceLeaves tied to a target
    // Jaya's Phoenix: [needs:copy] "copy the next loyalty ability you activate this turn when you activate it"
    // Narset of the Ancient Way: [needs:other] mana only for noncreature spells, and "When you discard a nonland card this way" damage equal to that card's mana value
    // Lost to Legend: [needs:other] put the target into its owner's library fourth from the top
    // Excise the Imperfect: [needs:count] the exiled permanent's last controller incubates X, X its mana value: incubate is only for you, and ControllerOf after Exile gives the owner
    // Venerated Loxodon: [needs:counters] a +1/+1 counter on each creature that convoked it (lane F's remembered convokers only connive)
    // Enduring Scalelord: [needs:counters] "Whenever one or more +1/+1 counters are put on another creature you control": PlusCountersOnYourCreature includes itself, and a `triggering` filter doesn't stop the trigger
    // For the Ancestors: [needs:choice] choose a creature type on resolution, then take any number of cards of it from the top six (lane p4's SourceChosenType reads only the permanent's type)
    // Archivist of Gondor: [needs:keyword-trigger] "your commander deals combat damage to a player, if there is no monarch", and "At the beginning of the monarch's end step"
    // Harmonious Archon: [needs:other] base power and toughness 3/3 for all non-Archon creatures: no such group scope (the Human token exists now)
    // Struggle // Survive: [needs:other][needs:count] "Each player shuffles their graveyard into their library" (graveyards only); lane A has the lands count for Struggle
    // Chaos Mutation: [needs:multiplayer][needs:other] any number of target creatures controlled by different players; each one's controller reveals until a creature card and puts it onto the battlefield
    // Lobelia, Defender of Bag End: ready with merged lane E, not claimed here (lane zonecast2 has it): exile each opponent's top card face down, later play one card exiled with it free
    // Saint Traft and Rem Karolus: [needs:branch][needs:keyword-trigger][needs:token=1/1 R Human] a different token on the first, second and third resolution this turn, and "Whenever you cast a spell that has convoke"
    // The First Tyrannic War: [needs:counters] the creature put from your hand enters with +1/+1 counters equal to your lands "If its mana cost contains {X}"
    // Everquill Phoenix: [needs:other] mutate (engine lane mutate has it)
}

fn hn(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

/// A token of the CMD pool for `p`.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let defs = set("CMD").unwrap().defs.clone();
    let def = (0..defs.len()).find(|&i| defs[i].token && defs[i].name == name);
    let id = g.add_card(
        p,
        def.unwrap_or_else(|| panic!("no {name} token")),
        Zone::Battlefield,
    );
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// `pick`, for one object.
fn at(x: ObjId) -> impl FnMut(&Game) -> Action {
    pick(vec![Target::Object(x)])
}

/// Takes the first card offered.
fn first_card(g: &Game) -> Action {
    let l = g.legal_actions();
    let card = l.iter().copied().find(|a| matches!(a, Action::Pick(_)));
    card.unwrap_or(l[0])
}

#[test]
fn realm_seekers_counts_every_hand_and_fetches_lands() {
    let mut g = game_n(4);
    for (p, n) in [(1, 1), (2, 3), (3, 2)] {
        for _ in 0..n {
            hand(&mut g, p, "Shock");
        }
    }
    let seekers = hand(&mut g, 0, "Realm Seekers");
    let total = (0..4).map(|p| hn(&g, p)).sum::<usize>() as i32 - 1;
    assert!(hn(&g, 2) >= 3 && total >= 6);
    cast_with(&mut g, seekers, first);
    assert_eq!(pt(&g, seekers), (total, total));

    let mine = hn(&g, 0);
    act(&mut g, Action::Activate(seekers, 0));
    assert_eq!(pt(&g, seekers), (total - 1, total - 1), "a counter is the cost");
    run(&mut g, first_card);
    assert_eq!(hn(&g, 0), mine + 1);
    let got = *g.players[0].hand.last().unwrap();
    assert!(g.def_of(got).types.land);
    assert_eq!(
        pt(&g, seekers),
        (total - 1, total - 1),
        "counted once, as it entered"
    );
}

#[test]
fn field_tested_frying_pan_grows_the_equipped_creature_by_the_life_gained() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let pan = hand(&mut g, 0, "Field-Tested Frying Pan");
    cast_with(&mut g, pan, first);
    let (food, halfling) = (tokens(&g, 0, "Food"), tokens(&g, 0, "Halfling"));
    assert_eq!((food.len(), halfling.len()), (1, 1));
    let h = halfling[0];
    assert_eq!(pt(&g, h), (1, 1));
    assert_eq!(g.obj(pan).attached_to.map(|a| a.0), Some(h));

    // The Food's 3 life.
    act(&mut g, Action::Activate(food[0], 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 40]);
    assert_eq!((pt(&g, h), pt(&g, bears)), ((4, 4), (2, 2)));

    // On the Bears, with another Food; the Halfling keeps what it got this turn.
    let more = token(&mut g, 0, "Food");
    act(&mut g, Action::Activate(pan, 0));
    run(&mut g, at(bears));
    act(&mut g, Action::Activate(more, 0));
    settle(&mut g);
    assert_eq!((pt(&g, h), pt(&g, bears)), ((4, 4), (5, 5)));
    turn_of(&mut g, 4, 1);
    assert_eq!((pt(&g, h), pt(&g, bears)), ((1, 1), (2, 2)), "until end of turn");
}

/// Attacks player 1 with `attackers`; the attack trigger is on the stack.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        act(g, Action::Attack(x));
    }
    act(g, Action::FinishAttacks);
}

/// Passes until the free cast is offered.
fn to_free_cast(g: &mut Game) {
    while !g.items.is_empty() && !matches!(g.pending, Pending::FreeCast(_)) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::FreeCast(0));
}

#[test]
fn epistolary_librarian_casts_up_to_the_number_of_attackers_free() {
    let mut g = game2();
    let librarian = put(&mut g, 0, "Epistolary Librarian");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves"); // stays home
    let two = hand(&mut g, 0, "Night's Whisper");
    let three = hand(&mut g, 0, "Divination");
    declare(&mut g, &[librarian, bears]);
    to_free_cast(&mut g);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(two)) && !l.contains(&Action::Cast(three)));
    assert!(l.contains(&Action::PassPriority), "you may");
    let n = hn(&g, 0);
    act(&mut g, Action::Cast(two));
    settle(&mut g);
    assert_eq!((hn(&g, 0), g.obj(two).zone), (n - 1 + 2, Zone::Graveyard));
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.def_of(x).types.land).collect();
    assert!(lands.iter().all(|&x| !g.obj(x).tapped), "free");
}

#[test]
fn epistolary_librarian_with_no_attacker_left_casts_only_mana_value_zero() {
    let mut g = game2();
    let librarian = put(&mut g, 0, "Epistolary Librarian");
    let zero = hand(&mut g, 0, "Memnite");
    let one = hand(&mut g, 0, "Shock");
    let unsummon = hand(&mut g, 0, "Unsummon");
    declare(&mut g, &[librarian]);
    act(&mut g, Action::Cast(unsummon));
    act(&mut g, Action::Target(Target::Object(librarian)));
    to_free_cast(&mut g);
    assert_eq!(g.obj(librarian).zone, Zone::Hand);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(zero)) && !l.contains(&Action::Cast(one)));
    act(&mut g, Action::Cast(zero));
    settle(&mut g);
    assert_eq!(g.obj(zero).zone, Zone::Battlefield);
}

#[test]
fn locthwain_lancer_drains_each_opponent_for_your_nontoken_knights() {
    let mut g = game_with(4, 20); // five Murders
    let lancer = put(&mut g, 0, "Locthwain Lancer");
    let knight = put(&mut g, 0, "Knight of the White Orchid");
    let theirs = put(&mut g, 2, "Knight of the White Orchid");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let made = token(&mut g, 0, "Knight");
    // (what dies, whether it triggers)
    let mut lost = 0;
    for (x, triggers) in [
        (theirs, false),
        (bears, false),
        (made, false),
        (knight, true),
        (lancer, true),
    ] {
        let kill = hand(&mut g, 0, "Murder");
        let n = hn(&g, 0);
        cast_with(&mut g, kill, at(x));
        assert_ne!(g.obj(x).zone, Zone::Battlefield);
        lost += i32::from(triggers);
        assert_eq!(life(&g), vec![40, 40 - lost, 40 - lost, 40 - lost]);
        assert_eq!(hn(&g, 0), n - 1 + usize::from(triggers));
    }
}

#[test]
fn temporal_cleansing_lets_the_owner_place_the_permanent() {
    for second in [true, false] {
        let mut g = game_n(4);
        let ring = put(&mut g, 2, "Sol Ring");
        let island = named(&g, 2, "Island")[0];
        let c = hand(&mut g, 0, "Temporal Cleansing");
        act(&mut g, Action::Cast(c));
        let offered = object_targets(&g);
        assert!(offered.contains(&ring) && !offered.contains(&island));
        let mut asked = Vec::new();
        run(&mut g, |g| {
            let l = g.legal_actions();
            if let (Pending::Decide(p), true) = (g.pending, l.contains(&Action::Yes)) {
                asked.push(p);
                return if second { Action::Yes } else { Action::No };
            }
            let ring = Action::Target(Target::Object(ring));
            if l.contains(&ring) {
                ring
            } else {
                l[0]
            }
        });
        assert_eq!(asked, vec![2], "its owner chooses");
        let lib = &g.players[2].library;
        assert_eq!(lib[if second { lib.len() - 2 } else { 0 }], ring);
    }
}

#[test]
fn gargoyle_flock_makes_a_gargoyle_if_a_creature_entered() {
    for entered in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Gargoyle Flock");
        if entered {
            let bears = hand(&mut g, 0, "Grizzly Bears");
            cast_with(&mut g, bears, first);
        }
        advance(&mut g, |g| g.step == Step::End);
        settle(&mut g);
        let made = tokens(&g, 0, "Tyranid Gargoyle");
        assert_eq!(made.len(), usize::from(entered));
        for x in made {
            assert_eq!(pt(&g, x), (1, 1));
            assert!(g.keywords(x).has(Keywords::FLYING));
        }
        // Not at the opponent's end step.
        turn_of(&mut g, 5, 0);
        assert_eq!(tokens(&g, 0, "Tyranid Gargoyle").len(), usize::from(entered));
    }
}

#[test]
fn the_binding_of_the_titans_mills_exiles_and_returns() {
    // Chapter II's two cards, and the life they give.
    let cases = [
        (["Grizzly Bears", "Serra Angel"], 2),
        (["Grizzly Bears", "Shock"], 1),
        (["Shock", "Serra Angel"], 1),
        (["Shock", "Divination"], 0),
    ];
    for (names, gained) in cases {
        let mut g = game_n(4);
        let before: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
        let saga = hand(&mut g, 0, "The Binding of the Titans");
        cast_with(&mut g, saga, first);
        for p in 0..4 {
            assert_eq!(g.players[p].graveyard.len(), before[p] + 3, "chapter I, seat {p}");
        }

        let cards = [graveyard(&mut g, 2, names[0]), graveyard(&mut g, 0, names[1])];
        let asked = |g: &Game| matches!(g.pending, Pending::ChooseTarget(0));
        advance(&mut g, |g| g.turn == 7 && asked(g));
        run(&mut g, pick(cards.iter().map(|&c| Target::Object(c)).collect()));
        assert!(cards.iter().all(|&c| g.obj(c).zone == Zone::Exile));
        assert_eq!(life(&g), vec![40 + gained, 40, 40, 40], "{names:?}");

        let mine = graveyard(&mut g, 0, "Llanowar Elves");
        let spell = graveyard(&mut g, 0, "Shock");
        let theirs = graveyard(&mut g, 2, "Llanowar Elves");
        advance(&mut g, |g| g.turn == 11 && asked(g));
        let offered = object_targets(&g);
        assert!(offered.contains(&mine) && !offered.contains(&spell) && !offered.contains(&theirs));
        assert!(offered.iter().any(|&x| g.def_of(x).types.land), "or a land card");
        run(&mut g, at(mine));
        assert_eq!(
            (g.obj(mine).zone, g.obj(saga).zone),
            (Zone::Hand, Zone::Graveyard)
        );
    }
}

#[test]
fn enter_the_god_eternals_does_all_four_things() {
    let mut g = game_n(4);
    let small = put(&mut g, 1, "Memnite");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let yard = |g: &Game| (0..4).map(|p| g.players[p].graveyard.len()).collect::<Vec<_>>();
    let before = yard(&g);
    for (n, x) in [(1, small), (2, big)] {
        let c = hand(&mut g, 0, "Enter the God-Eternals");
        cast_with(&mut g, c, pick(vec![Target::Object(x), Target::Player(2)]));
        // The damage dealt, not the toughness.
        assert_eq!(life(&g), vec![40 + 4 * n as i32, 40, 40, 40]);
        let want = [before[0] + n, before[1] + 1, before[2] + 4 * n, before[3]];
        assert_eq!(yard(&g), want);
        let army = tokens(&g, 0, "Zombie Army");
        assert_eq!(army.len(), 1);
        assert_eq!(pt(&g, army[0]), (4 * n as i32, 4 * n as i32));
        assert!(g.has_subtype(army[0], "Zombie") && g.has_subtype(army[0], "Army"));
    }
    assert_eq!((g.obj(small).zone, g.obj(big).damage), (Zone::Graveyard, 4));
}
