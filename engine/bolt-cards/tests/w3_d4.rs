//! Cards push 3, desktop lane D4. Scripts in src/scripts/w3_d4.rs. Helpers copied from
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn grave_len(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Goes to the declare attackers step and attacks with `who`; its attack triggers wait.
fn attack(g: &mut Game, who: &[ObjId]) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "no attack: {:?}", g.pending);
        let a = if g.pending == Pending::Priority(0) || g.pending == Pending::Priority(1) {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
    for &c in who {
        act(g, Action::Attack(c));
    }
    act(g, Action::FinishAttacks);
}

/// Finishes combat without blocks (the first legal answer to anything asked).
fn finish_combat(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

/// Yes when it's offered, else the first target offered of `want`, else the first legal action.
fn yes_pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

#[test]
fn every_lane_w3_d4_card_is_supported() {
    // Parked, in list order:
    // Aetherstorm Roc: needs a trigger effect "you may pay {E}{E}; if you do" (energy payments exist only as an activated ability's cost)
    // Heroes' Bane: needs an effect that puts +1/+1 counters on the source equal to its own power (CountersEqualPower takes a target slot only)
    // Sandsteppe War Riders: needs bolster X, X the differently named artifact tokens you control (Bolster is a fixed number)
    // Benthic Anomaly: needs a cast trigger that chooses a creature per opponent and copies one with the chosen creatures' total power and toughness, as a colorless Eldrazi
    // Abandoned Sarcophagus: needs casting cards with cycling from your graveyard, and exiling cards with cycling that would go there uncycled
    // Slurrk, All-Ingesting: needs an effect that puts a +1/+1 counter on each creature you control that has one
    // T'Pring, Never Parted: needs the "dies this turn, draw" triggers set up only for creatures that really fought (no gate for a fight that didn't happen because one target became illegal)
    // Edgar, Master Machinist: needs a once-each-turn artifact spell cast from your graveyard that enters tapped
    // Idolized: needs an "attacks alone" trigger and a pump of X, X the nonland permanents you control
    // Arcanist's Owl: needs an artifact-or-enchantment Pick for looking at the top cards
    // Cosmic Intervention: needs a this-turn replacement that exiles your permanents instead of the graveyard and returns them at the next end step
    // Cult of Skaro: [needs:random] a mode chosen at random (black Dalek with menace grown).
    // Kor, Cause of Vengeance: needs a +2/+2 until end of turn for creatures you control that are Klingons and/or Warriors (each once)
    // T'Chaka, Venerable King: needs "you may put an artifact or land card from among the milled cards into your hand"
    // Disinformation Campaign: needs a surveil-only trigger (YouScryOrSurveil also fires on scry)
    // Malakir Blood-Priest: needs a drain for the number of creatures in your party
    // Parhelion II: needs tokens created attacking but not tapped (every attacking-token effect taps them)
    // Call for Unity: needs revolt as an end step condition (a permanent left the battlefield under your control this turn) for a counter on the source
    // Sudden Salvation: needs a draw for each opponent who controls one or more of the permanents returned this way
    // Chandra, Fire of Kaladesh: needs damage dealt by the source this turn tracked for "if Chandra has dealt 3 or more damage this turn"
    // Fleetfoot Panther: needs returning a green or white creature you control (ReturnCreatureOfColorYouControl takes one color)
    // Wonderscape Sage: needs "return a land you control to its owner's hand" as an activation cost, and a discard unless that land had a nonbasic land type
    // Firewake Sliver: needs an activated ability given to all Slivers, whoever controls them (subtype_you_control_has covers only yours)
    // The Beacon of Kahless: needs mana of a chosen color equal to the number of opponents you attacked this turn
    // Nova Flame: needs a creature dealing damage equal to its power to each other creature only (Chandra's Ignition's effect hits opponents too)
    // Shuri's Fabricator: needs returning an artifact card from your graveyard to the battlefield with a finality counter
    // Ezuri, Claw of Progress: needs X +1/+1 counters, X your experience counters
    // Heidegger, Shinra Executive: needs the token Soldier, white, creature, 1/1, and a token count of opponents who control more creatures than you
    // Spiked Corridor // Torture Pit: [needs:other] Torture Pit, a right door: noncombat damage from your sources to an opponent is dealt plus 2 (Devil token grown).
    // First Family: needs X counted from colors among your permanents and spells you've cast this turn
    // Falkenrath Exterminator: needs damage to a target creature equal to the +1/+1 counters on the source
    // Otharri, Suns' Glory: needs attacking tokens equal to your experience counters, and tapping an untapped Rebel as a cost from the graveyard
    // SOLDIER Military Program: [needs:choice] "choose both instead" on a modal trigger if you control a commander (white Soldier grown).
    // Thalia's Geistcaller: needs a "you cast a spell from your graveyard" trigger (LpPbYouCastNotFromHand also counts exile and the command zone)
    // War Machine, Avenging Arsenal: needs double strike until end of turn for attacking modified creatures you control
    // Hunting Wilds: needs the kicked half, untapping the Forests found and making them 3/3 green creatures with haste
    // Flood of Tears: needs returning all nonland permanents, counting your nontoken ones returned, and putting a permanent card from hand onto the battlefield
    // Sphinx of the Revelation: needs energy equal to the life gained, and "pay X {E}: draw X cards"
    // Ruthless Radrat: needs squad (paid any number of times, with an exile-four-cards cost)
    // Elusive Otter // Grove's Bounty: needs X +1/+1 counters distributed among any number of targets (DistributeCountersX isn't targeted)
    // Negative Zone Portal: needs a count of creature cards exiled with the source, and a coin flip that returns one of them at random
    // Dirgur Focusmage: needs a trigger for an instant or sorcery spell cast from your hand with mana value 5 or greater
    // Conclave Sledge-Captain: needs backup
    // Hawkeye, Avenging Archer: needs "a creature an opponent controls dies" limited to those the source damaged (LpQCreatureDealtDamageByThisDies counts yours too)
    // Shadow, Mysterious Assassin: needs a may-sacrifice of another nonland permanent, then a life loss equal to its mana value
    // Druid's Deliverance: needs preventing all combat damage to you only this turn (existing shields cover all damage, everyone, planeswalkers, or make tokens)
    // Shaper Parasite: needs +2/-2 or -2/+2 chosen on resolution
    // Prototype Portal: needs imprinting an artifact card from hand, and a {X} ability copying the exiled card with X its mana value
    // Crisis of Conscience: needs an effect that destroys all tokens
    // Old One Eye: needs the token Tyranid, green, creature, 5/5, and a first main phase trigger from the graveyard with "discard two cards"
    // Guinan, Ancient Advisor: needs a counter on each creature you control that entered this turn, then a draw if two or more were put
    // Elderfang Venom: needs deathtouch for attacking Elves you control (no attacking-subtype scope)
    // Jace, Multiverse Architect: needs an opponent's {2} payment at their combat to attack Jaces, and a reveal until a creature or planeswalker card
    // Kamiz, Obscura Oculus: needs a target creature conniving, then a choice of another attacking creature with lesser power
    // Alharu, Solemn Ritualist: needs a nontoken-only version of the "creature with a +1/+1 counter dies" trigger
    // Nyssa of Traken: needs sacrificing any number of artifacts, then a reflexive trigger that taps and draws that many
    // Tenured Inkcaster: needs a "creature you control with a +1/+1 counter attacks" trigger
    // Voice of the Woods: needs the token Elemental, green, creature, 7/7, trample
    // Gallifrey Stands: needs returning all Doctor cards to hand, a Doctor card put from hand onto the battlefield, and a thirteen-Doctors win
    // Phenomenon Investigators: needs the token Horror, black, enchantment creature, 2/2, and returning a nonland permanent you own to hand
    // Syrix, Carrier of the Flame: needs an end step condition for a creature card leaving your graveyard, and a cast from the graveyard when a Phoenix dies
    // Rory Williams: needs target-player choice for Partner with (no hard-wired "you"), and a cast trigger that exiles the spell with time counters and suspend
    // Old Stickfingers: needs a cast trigger that reveals until X creature cards and puts them into the graveyard
    // Reaver Titan: needs protection from mana value 3 or less
    // The War in Heaven: needs up to three targets with total mana value 8 or less, returned with necrodermis counters as artifacts
    // Kate Stewart: [needs:keyword-trigger][needs:count] no trigger for time counters put on your permanents, no count of time counters among them (white Soldier grown).
    // Vivien, Champion of the Wilds: needs flash for your creature spells, and an exiled face-down card castable only if it's a creature spell
    // Lt. Arex, Ever-Adapting: needs power and toughness equal to the differently named lands you control
    // Dimension X Pizzasaur: needs a reflexive destroy limited by the number of counters among permanents you control
    // Plea for Power: needs a time-or-knowledge vote (votes are per card)
    // Trazyn the Infinite: needs the activated abilities of all artifact cards in your graveyard
    // The Sound of Drums: needs only the enchanted creature's combat damage doubled
    // Osgir, the Reconstructor: needs exiling an artifact card with mana value X from your graveyard as a cost, and two token copies of it
    // Swift Demise: needs destroying each creature you don't control that was dealt damage this turn
    // Bell Borca, Spectral Sergeant: needs the greatest mana value put into exile this turn noted, as its power
    // Ox of Agonas: needs the player to choose the eight cards exiled for escape (the engine picks them)
    for name in bolt_cards::scripts::W3_D4_SCRIPTED {
        supported(name);
    }
}

#[test]
fn spearbreaker_behemoth_protects_only_power_five() {
    let mut g = game2();
    let s = put(&mut g, 0, "Spearbreaker Behemoth");
    let small = put(&mut g, 0, "Grizzly Bears");
    let big = put(&mut g, 1, "Void Beckoner");
    act(&mut g, Action::Activate(s, 0));
    let t = object_targets(&g);
    assert!(t.contains(&big) && t.contains(&s) && !t.contains(&small));
    run(&mut g, pick(vec![Target::Object(big)]));
    assert!(g.keywords(big).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn pridemalkin_counters_and_tramples() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let p = hand(&mut g, 0, "Pridemalkin");
    cast_with(&mut g, p, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    assert!(!g.keywords(other).has(Keywords::TRAMPLE), "no counter");
}

#[test]
fn flayed_one_mills_three() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Flayed One");
    cast_with(&mut g, f, first);
    assert_eq!(grave_len(&g, 0), 3);
    assert_eq!(grave_len(&g, 1), 0);
    assert!(g.keywords(f).has(Keywords::LIFELINK));
}

#[test]
fn rolling_temblor_spares_fliers_and_flashes_back() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let bird = put(&mut g, 1, "Birds of Paradise");
    let c = hand(&mut g, 0, "Rolling Temblor");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(zone(&g, bird), Zone::Battlefield);
    let b2 = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastFlashback(c));
    settle(&mut g);
    assert_eq!(zone(&g, b2), Zone::Graveyard);
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn hall_of_oracles_needs_a_spell_cast_this_turn() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hall of Oracles");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.legal_actions().contains(&Action::Activate(h, 0)));
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert!(
        !g.legal_actions().contains(&Action::Activate(h, 0)),
        "a creature spell"
    );
    let r = hand(&mut g, 0, "Goblin Rally");
    cast_with(&mut g, r, first);
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.obj(h).tapped);
}

#[test]
fn soaring_seacliff_gives_flying() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "Soaring Seacliff");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.obj(l).tapped);
    assert!(g.keywords(b).has(Keywords::FLYING));
}

#[test]
fn withered_wretch_exiles_a_graveyard_card() {
    let mut g = game2();
    let w = put(&mut g, 0, "Withered Wretch");
    let x = graveyard(&mut g, 1, "Goblin Rally");
    let y = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(w, 0));
    assert_eq!(object_targets(&g).len(), 2, "any graveyard");
    run(&mut g, pick(vec![Target::Object(x)]));
    assert_eq!(zone(&g, x), Zone::Exile);
    assert_eq!(zone(&g, y), Zone::Graveyard);
}

#[test]
fn merfolk_windrobber_mills_and_sacrifices_at_eight() {
    let mut g = game2();
    let m = put(&mut g, 0, "Merfolk Windrobber");
    for _ in 0..7 {
        graveyard(&mut g, 1, "Grizzly Bears");
    }
    assert!(
        !g.legal_actions().contains(&Action::Activate(m, 0)),
        "seven cards"
    );
    attack(&mut g, &[m]);
    finish_combat(&mut g);
    assert_eq!(grave_len(&g, 1), 8);
    assert_eq!(grave_len(&g, 0), 0);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(zone(&g, m), Zone::Graveyard);
}

#[test]
fn endless_cockroaches_return_when_they_die() {
    let mut g = game2();
    let e = put(&mut g, 0, "Endless Cockroaches");
    let c = hand(&mut g, 1, "Endless Cockroaches");
    let s = hand(&mut g, 0, "Savage Twister");
    act(&mut g, Action::CastX(s, 1));
    settle(&mut g);
    assert_eq!(zone(&g, e), Zone::Hand);
    assert_eq!(zone(&g, c), Zone::Hand);
}

#[test]
fn dunes_of_the_dead_leaves_a_zombie() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dunes of the Dead");
    let s = hand(&mut g, 0, "Stone Rain");
    cast_with(&mut g, s, pick(vec![Target::Object(d)]));
    assert_eq!(zone(&g, d), Zone::Graveyard);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert_eq!(g.power(z[0]), 2);
}

#[test]
fn venom_sliver_gives_your_slivers_deathtouch() {
    let mut g = game2();
    let v = put(&mut g, 0, "Venom Sliver");
    let mine = put(&mut g, 0, "Sliver Hivelord");
    let theirs = put(&mut g, 1, "Sliver Hivelord");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(v).has(Keywords::DEATHTOUCH));
    assert!(g.keywords(mine).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(theirs).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(b).has(Keywords::DEATHTOUCH));
}

#[test]
fn maverick_thopterist_improvises_two_thopters() {
    let mut g = game_with(2, 1);
    let m = hand(&mut g, 0, "Maverick Thopterist");
    let rock = put(&mut g, 0, "Tormod's Crypt");
    let lands: Vec<_> = named(&g, 0, "Plains");
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
    // Four lands and one artifact for {3}{U}{R}.
    cast_with(&mut g, m, first);
    assert!(g.obj(rock).tapped, "tapped for improvise");
    let t = tokens(&g, 0, "Thopter");
    assert_eq!(t.len(), 2);
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
}

#[test]
fn sliver_hivelord_makes_your_slivers_indestructible() {
    let mut g = game2();
    let h = put(&mut g, 0, "Sliver Hivelord");
    let v = put(&mut g, 0, "Venom Sliver");
    let theirs = put(&mut g, 1, "Venom Sliver");
    let c = hand(&mut g, 0, "Savage Twister");
    act(&mut g, Action::CastX(c, 5));
    settle(&mut g);
    assert_eq!(zone(&g, h), Zone::Battlefield);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    // Damage doesn't destroy it (CR 702.12b); its toughness stays above 0.
    assert_eq!(zone(&g, v), Zone::Battlefield);
}

#[test]
fn skorpekh_lord_leads_artifact_creatures_and_unearths() {
    let mut g = game2();
    let a = put(&mut g, 0, "Flayed One");
    let b = put(&mut g, 0, "Grizzly Bears");
    let s = graveyard(&mut g, 0, "Skorpekh Lord");
    assert_eq!(g.power(a), 4);
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(zone(&g, s), Zone::Battlefield);
    assert!(g.keywords(s).has(Keywords::HASTE));
    assert_eq!(g.power(s), 3, "others only");
    assert_eq!(g.power(a), 5);
    assert!(g.keywords(a).has(Keywords::MENACE));
    assert_eq!(g.power(b), 2, "not an artifact");
    advance(&mut g, |g| g.turn > 3);
    assert_eq!(zone(&g, s), Zone::Exile);
}

#[test]
fn stingerfling_spider_may_kill_a_flier() {
    for yes in [true, false] {
        let mut g = game2();
        let bird = put(&mut g, 1, "Birds of Paradise");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let s = hand(&mut g, 0, "Stingerfling Spider");
        act(&mut g, Action::Cast(s));
        run(&mut g, |g: &Game| {
            assert!(!object_targets(g).contains(&bear));
            if yes {
                yes_pick(vec![Target::Object(bird)])(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(zone(&g, bird) == Zone::Graveyard, yes);
    }
}

/// Passes priority until a target is asked for.
fn to_targets(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        guard += 1;
        assert!(guard < 50, "no targets asked: {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

#[test]
fn bretagard_stronghold_counters_up_to_two() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let l = put(&mut g, 0, "Bretagard Stronghold");
    act(&mut g, Action::Activate(l, 0));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!((g.power(a), g.power(b), g.power(c)), (3, 3, 2));
    for x in [a, b] {
        assert!(g.keywords(x).has(Keywords::VIGILANCE) && g.keywords(x).has(Keywords::LIFELINK));
    }
    assert!(!g.keywords(c).has(Keywords::VIGILANCE));
    assert_eq!(zone(&g, l), Zone::Graveyard);
    let h = hand(&mut g, 0, "Bretagard Stronghold");
    act(&mut g, Action::PlayLand(h));
    assert!(g.obj(h).tapped);
    g.objects[h.0 as usize].tapped = false;
    act(&mut g, Action::PassPriority);
    assert!(
        !g.legal_actions().contains(&Action::Activate(h, 0)),
        "only as a sorcery"
    );
}

#[test]
fn sister_of_silence_counters_instants_sorceries_and_abilities() {
    let mut g = game2();
    let o = put(&mut g, 0, "Steel Overseer");
    let d = hand(&mut g, 0, "Divination");
    let other = hand(&mut g, 0, "Sister of Silence");
    let s = hand(&mut g, 0, "Sister of Silence");
    let n = hand_len(&g, 0) - 3;
    act(&mut g, Action::Cast(d));
    act(&mut g, Action::Activate(o, 0));
    act(&mut g, Action::Cast(other));
    act(&mut g, Action::Cast(s));
    to_targets(&mut g);
    let t = object_targets(&g);
    assert!(t.contains(&d) && t.contains(&o));
    assert!(!t.contains(&other), "a creature spell");
    act(&mut g, Action::Target(Target::Object(o)));
    // The second Sister counters Divination.
    run(&mut g, pick(vec![Target::Object(d)]));
    assert_eq!(g.obj(o).counters, 0, "the ability was countered");
    assert_eq!(zone(&g, o), Zone::Battlefield);
    assert_eq!(zone(&g, d), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n, "no cards drawn");
}

#[test]
fn combine_chrysalis_lifts_creature_tokens_and_makes_a_beast() {
    let mut g = game2();
    let c = put(&mut g, 0, "Combine Chrysalis");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(x, ..) if *x == c)),
        "no token"
    );
    let r = hand(&mut g, 0, "Goblin Rally");
    cast_with(&mut g, r, first);
    let gob = tokens(&g, 0, "Goblin");
    assert_eq!(gob.len(), 4);
    assert!(g.keywords(gob[0]).has(Keywords::FLYING));
    assert!(!g.keywords(bear).has(Keywords::FLYING));
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::ActivateWith(c, 0, bear)), "not a token");
    act(&mut g, Action::ActivateWith(c, 0, gob[0]));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 3);
    let b = tokens(&g, 0, "Beast");
    assert_eq!(b.len(), 1);
    assert_eq!((g.power(b[0]), g.toughness(b[0])), (4, 4));
    assert!(g.keywords(b[0]).has(Keywords::FLYING));
}

#[test]
fn tzaangor_shaman_copies_the_next_instant_once() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tzaangor Shaman");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Shock");
    let bolt2 = hand(&mut g, 0, "Shock");
    attack(&mut g, &[t]);
    finish_combat(&mut g);
    assert_eq!(life(&g)[1], 37);
    // The copy (asked for second) may take a new target.
    let mut asked = 0;
    cast_with(&mut g, bolt, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        asked += 1;
        let want = if asked == 1 {
            Action::Target(Target::Object(bear))
        } else {
            Action::Target(Target::Player(1))
        };
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(life(&g)[1], 35);
    cast_with(&mut g, bolt2, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 33, "only the next one");
}

#[test]
fn consign_to_dust_strives() {
    let mut g = game2();
    let a = put(&mut g, 1, "Sol Ring");
    let b = put(&mut g, 1, "Glorious Anthem");
    let keep = put(&mut g, 1, "Mind Stone");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Consign to Dust");
    let untapped = |g: &Game| g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
    let before = untapped(&g);
    act(&mut g, Action::CastModal(c, 1));
    assert!(!object_targets(&g).contains(&bear));
    run(&mut g, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(zone(&g, keep), Zone::Battlefield);
    assert_eq!(before - untapped(&g), 6, "{{2}}{{G}} plus {{2}}{{G}}");
}

#[test]
fn bandits_haul_counts_one_crime_a_turn() {
    let mut g = game2();
    let h = put(&mut g, 0, "Bandit's Haul");
    let mine = put(&mut g, 0, "Grizzly Bears");
    for (target, want) in [
        (Target::Object(mine), 0),
        (Target::Player(1), 1),
        (Target::Player(1), 1),
    ] {
        let s = hand(&mut g, 0, "Shock");
        cast_with(&mut g, s, pick(vec![target]));
        assert_eq!(g.obj(h).kind_counters, want);
    }
    assert!(
        !g.legal_actions().contains(&Action::Activate(h, 0)),
        "one counter"
    );
    turn_of(&mut g, 5, 0);
    let s = hand(&mut g, 0, "Shock");
    cast_with(&mut g, s, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(h).kind_counters, 2);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(h).kind_counters, 0);
}

#[test]
fn thraximundar_makes_them_sacrifice_and_grows() {
    let mut g = game2();
    let t = put(&mut g, 0, "Thraximundar");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Sliver Hivelord");
    attack(&mut g, &[t]);
    let mut chooser = None;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        if let Pending::Decide(p) = g.pending {
            chooser = Some(p);
        }
        l.iter().copied().find(|x| *x == Action::Pick(a)).unwrap_or(l[0])
    });
    assert_eq!(chooser, Some(1), "the defending player chooses");
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!(zone(&g, b), Zone::Battlefield);
    assert_eq!(g.power(t), 7);
    finish_combat(&mut g);
    // Any player's sacrifice counts, and the counter is a "may".
    let seer = put(&mut g, 0, "Viscera Seer");
    act(&mut g, Action::ActivateWith(seer, 0, mine));
    run(&mut g, yes_or_first);
    assert_eq!(g.power(t), 8);
    act(&mut g, Action::ActivateWith(seer, 0, seer));
    run(&mut g, no_or_first);
    assert_eq!(g.power(t), 8);
}

#[test]
fn schema_thief_copies_their_artifact() {
    let mut g = game2();
    let t = put(&mut g, 0, "Schema Thief");
    let mine = put(&mut g, 0, "Mind Stone");
    let theirs = put(&mut g, 1, "Sol Ring");
    let bear = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[t]);
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = if matches!(g.pending, Pending::DeclareBlockers(_)) {
            Action::FinishBlocks
        } else {
            Action::PassPriority
        };
        act(&mut g, a);
    }
    let t = object_targets(&g);
    assert!(t.contains(&theirs) && !t.contains(&mine) && !t.contains(&bear));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!(tokens(&g, 0, "Sol Ring").len(), 1);
    assert_eq!(zone(&g, theirs), Zone::Battlefield);
}

#[test]
fn plan_for_all_outcomes_tucks_and_empowers_jace() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let land = named(&g, 1, "Island")[0];
    let p = hand(&mut g, 0, "Plan for All Outcomes");
    act(&mut g, Action::Cast(p));
    to_targets(&mut g);
    let t = object_targets(&g);
    assert!(t.contains(&bear) && !t.contains(&p) && !t.contains(&land));
    let mut owner = None;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Tuck { .. })) {
            if let Pending::Decide(q) = g.pending {
                owner = Some(q);
            }
            return Action::No; // the bottom
        }
        pick(vec![Target::Object(bear)])(g)
    });
    assert_eq!(owner, Some(1), "its owner chooses");
    assert_eq!(zone(&g, bear), Zone::Library);
    assert_eq!(g.players[1].library[0], bear);
    assert!(
        tokens(&g, 0, "Jace").is_empty(),
        "it was cast before it could trigger"
    );
    turn_of(&mut g, 5, 0);
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert!(tokens(&g, 0, "Jace").is_empty(), "a creature spell");
    for _ in 0..2 {
        let s = hand(&mut g, 0, "Shock");
        cast_with(&mut g, s, pick(vec![Target::Player(1)]));
        let j = tokens(&g, 0, "Jace");
        assert_eq!(j.len(), 1);
        assert_eq!(g.obj(j[0]).loyalty, 1, "only the first each turn");
    }
    turn_of(&mut g, 7, 0);
    let s = hand(&mut g, 0, "Shock");
    cast_with(&mut g, s, pick(vec![Target::Player(1)]));
    let j = tokens(&g, 0, "Jace");
    assert_eq!((j.len(), g.obj(j[0]).loyalty), (1, 2));
}

#[test]
fn kotori_gives_your_vehicles_crew_two() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let v = put(&mut g, 0, "Cultivator's Caravan"); // Crew 3
    let theirs = put(&mut g, 1, "Cultivator's Caravan");
    put(&mut g, 1, "Grizzly Bears");
    let crews = |g: &Game, v: ObjId| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::ActivateWith(x, ..) if *x == v))
    };
    assert_eq!(crews(&g, v), None, "power 2 can't crew 3");
    let k = put(&mut g, 0, "Kotori, Pilot Prodigy");
    g.objects[k.0 as usize].tapped = true; // the Bears crew alone
    let c = crews(&g, v).expect("crew 2");
    act(&mut g, c);
    settle(&mut g);
    assert!(g.types_of(v).creature && g.obj(bear).tapped);
    act(&mut g, Action::PassPriority);
    if g.pending == Pending::Priority(1) {
        assert_eq!(crews(&g, theirs), None, "only your Vehicles");
    }
    to_targets(&mut g);
    assert_eq!(object_targets(&g), vec![v], "an artifact creature you control");
    run(&mut g, pick(vec![Target::Object(v)]));
    assert!(g.keywords(v).has(Keywords::LIFELINK) && g.keywords(v).has(Keywords::VIGILANCE));
}

/// Seat `q`'s turn `turn`, at its first main phase with priority, every step before it played.
fn play_to_turn(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

#[test]
fn cybernetica_datasmith_draws_for_one_player_and_builds_for_another() {
    // Four seats: seat 2 draws, seat 3 gets the Robot.
    let mut g = multi(4);
    let c = put(&mut g, 0, "Cybernetica Datasmith");
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Target(Target::Player(2)));
    let l = g.legal_actions();
    assert!(
        !l.contains(&Action::Target(Target::Player(2))),
        "another target player"
    );
    for p in [0, 1, 3] {
        assert!(l.contains(&Action::Target(Target::Player(p))), "seat {p}");
    }
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    assert!(g.obj(c).tapped);
    for p in 0..4 {
        assert_eq!(hand_len(&g, p), hands[p] + usize::from(p == 2), "seat {p}");
        assert_eq!(tokens(&g, p, "Robot").len(), usize::from(p == 3), "seat {p}");
    }
    let r = tokens(&g, 3, "Robot")[0];
    let t = g.types_of(r);
    assert!(t.artifact && t.creature);
    assert_eq!((g.power(r), g.toughness(r), g.colors_of(r)), (4, 4, [false; 5]));
}

#[test]
fn cybernetica_datasmith_blocks_robots_unharmed_and_robots_never_block() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cybernetica Datasmith");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Target(Target::Player(0)));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    let r = tokens(&g, 1, "Robot")[0];
    let own = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[bear]);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let block = |blocker| Action::Block {
        blocker,
        attacker: bear,
    };
    assert!(g.legal_actions().contains(&block(own)));
    assert!(!g.legal_actions().contains(&block(r)), "This token can't block.");
    act(&mut g, Action::FinishBlocks);
    // Seat 1's turn: the Robot attacks into the 0/1 Datasmith (untapped here to block).
    play_to_turn(&mut g, 4, 1);
    g.objects[c.0 as usize].tapped = false;
    attack(&mut g, &[r]);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(
        &mut g,
        Action::Block {
            blocker: c,
            attacker: r,
        },
    );
    act(&mut g, Action::FinishBlocks);
    finish_combat(&mut g);
    assert_eq!(zone(&g, c), Zone::Battlefield, "protection from Robots");
    assert_eq!(g.players[0].life, 40, "blocked");
}
