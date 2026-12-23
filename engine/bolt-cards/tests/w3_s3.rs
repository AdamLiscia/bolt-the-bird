//! Cards push 3, Standard lane S3. Scripts in src/scripts/w3_s3.rs. Helpers copied from tests/w2_l8.rs.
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

#[test]
fn every_lane_w3_s3_card_is_supported() {
    // Parked, one line per card:
    // Mugato: already supported (keywords only)
    // Large Bear: already supported (keywords only)
    // Gul Dukat, Colonial Prefect: needs drain of life lost this turn — gain life equal to the life each opponent lost this way
    // Jadzia Dax, Living Legacy: needs mana per counters of any kind — the engine counts only +1/+1 counters on the source
    // Federation Resupply: needs beam me up — graveyard cast that also returns a creature you control
    // Deep Space Scan: needs strange new worlds — count of differently named lands you control, and no maximum hand size until your next turn
    // Salt Vampire: needs exile from hand then that player draws — "you may choose a nonland card, if you do" isn't an effect
    // Pah-Wraith: needs strange new worlds — +X/+0 for differently named lands you control
    // Dr. Leonard "Bones" McCoy: needs delayed return on death — that card back at the next end step with a +1/+1 counter
    // Dathon, His Heart Open: needs conditional rider — "if it's a Saga spell" inside one cast trigger
    // Sarek, Federation Ambassador: needs federation — creature types among non-Borg creatures, draw per five
    // Una Chin-Riley, Number One: needs attack trigger condition — "while creatures you control have total power 8 or greater", checked only as it triggers
    // Vulcan Mind-Meld: needs exile-and-play for each player — face-down exile playable by the player who exiled it
    // Gabriel Lorca, Mirror Menace: needs dilemma — a trigger on choosing modes, from the graveyard
    // Warp Speed: needs strange new worlds — activation cost less per differently named land, and lands entering untapped
    // Gray and Adira, Forever Joined: needs noncreature-spell-this-turn condition — intervening if at the beginning of combat
    // The Traveler: needs strange new worlds — power equal to differently named lands you control
    // Shields Up!: needs conditional rider — the counter only if the target is a creature
    // Starfleet Spanner Jockey: needs noncreature-spell-this-turn condition — a static that lets it attack despite defender
    // Planetary Bombardment: needs conditional rider — 4 damage instead of 2 if a creature died this turn
    // Jace's Machinations: needs loyalty abilities at instant speed for Jaces — until end of turn, on any player's turn
    // Sanctum Lurker: needs 0-loyalty planeswalkers survive — "aren't put into their owners' graveyards for having 0 loyalty"
    // Pyre Rhymer // Molten Tide: needs mana doubling this turn — "until end of turn, whenever you tap a Mountain for mana, add an additional {R}"
    // Codie, Ravenous Codex: needs prepared-spell cast trigger — copy a cast prepared spell, and each creature becomes prepared
    // Gideon the Oathless: needs opponent loyalty-activation trigger — "whenever an opponent activates a loyalty ability"
    // Refute Destiny: needs two-colour filter — target that's green or blue
    // Terminal Criticism: needs two-colour filter — target that's blue or red
    // Paradox Shaper // Omit Variables: needs not-prepared condition — upkeep intervening "if this creature isn't prepared"
    // Ghalta the Immovable: needs cost reduction by greatest toughness — also attacking despite defender for your creatures
    // Traxos, Academy Guardian: needs noncreature-spell-this-turn condition — cost reduction
    // Mabel, Bitter Recluse: needs counter removal — up to three counters of any kinds from a target
    // Arni, Renowned Champion: needs pump by the entering creature's power — +X/+0 on the source
    // Tomik, Izzet Sparkmage: needs noncombat damage plus 1 — replacement for sources you control
    // Loot, the Nexus: needs mana per different powers — one chosen colour, amount by different powers you control
    // Edgar, Ancient Bloodlord: needs sacrifice another creature or planeswalker cost
    // Graft Surgeon: needs its own counters moved on death — a dies trigger for the source alone
    // The Eagles Are Coming!: [needs:other][needs:token=4/4 W Bird Soldier with flying] any number of targets instead of one if kicked, and tokens at the next upkeep for each creature returned
    // Balin, Loremaster: needs storied — an enduring story, and discard your hand to draw that many
    // The Notary Hobbits: needs two nonlegendary token copies of the source if it isn't a token
    // Sting, Bilbo's Sword: needs hone — hone counters that each grant +1/+0
    // Down, Down to Goblin-town: needs amass Army choice (engine picks first Army)
    // Bothersome Noisemaker: needs amass Army choice (engine picks first Army)
    // Great Fierce Bee: needs batched other-creatures-die trigger — every batch, not once each turn
    // Kang the Conqueror: needs power-up — once only, reduced by its mana cost the turn it entered
    // Thor, God of Thunder: needs graveyard filter — one target that's an Equipment, instant or sorcery card
    // Nick Fury, Agent of S.H.I.E.L.D.: needs power-up — also putting a Hero, Equipment or Vehicle from the top seven onto the battlefield
    // World War Hulk: needs next creature spell free — a red or green one, this turn
    // Daredevil, Man Without Fear: needs exile-top-on-attack rider — pump only if the card is a Hero, playable this turn
    // The Super Hero Civil War: needs total mana value target limit — up to two creatures with total mana value 6 or less
    // Super-Adaptoid: needs keyword counters copied from a target — each keyword it has and the source lacks
    // Agent 13, Sharon Carter: needs attacks-alone trigger — "whenever a creature you control attacks alone"
    // Thirst for Knowledge: needs discard two unless an artifact card — only the creature version exists
    // Evil's Thrall: needs conditional rider — control until the end of your next turn if you control a greater Villain
    // Red Hulk: needs damage by +1/+1 counters — a reflexive "when you do" to any other target
    // Titania, Rugged Rumbler: needs discard-or-pay cost — as an additional cost and as ward
    // Raft Security Officer: needs activation cost by target — {1} less if it targets a creature with power 3 or less
    // Atlantis Attacks: [needs:keyword-trigger][needs:token=6/5 U Leviathan with hexproof] teamwork
    // HYDRA Troopers: needs conditional rider — a tapped token if two creature cards are in your graveyard, otherwise mill two
    // Ultron Drone: needs power-up — also token: Robot Villain, colorless artifact creature, 2/2
    // Emeritus of Truce // Swords to Plowshares: needs conditional rider — "then if an opponent controls more creatures than you"
    // Tragedy Feaster: needs gained-life unless clause — sacrifice a permanent unless you gained life this turn
    // Conciliator's Duelist: needs repartee — cast trigger for an instant or sorcery that targets a creature
    // Ennis, Debate Moderator: needs exiled-this-turn condition — if one or more cards were put into exile this turn
    // Fractalize: needs becomes-Fractal effect — colours, types and base X plus 1 until end of turn
    // Kirol, History Buff // Pack a Punch: [needs:other] engine fix — a resolved copy of a prepare spell counts as a card leaving your graveyard, so Kirol prepares itself again
    // Living History: [needs:branch] "if a card left your graveyard this turn" as a trigger condition (the red and white Spirit token now exists)
    // Abstract Paintmage: needs restricted mana — {U}{R} for instant and sorcery spells only
    // Rancorous Archaic: needs converge counters — enters with a +1/+1 counter for each colour of mana spent
    // Hydro-Channeler: needs restricted mana — for instant or sorcery spells only
    // Ulna Alley Shopkeep: needs gained-life static condition — +2/+0 as long as you gained life this turn
    // Tackle Artist: needs opus — two counters instead if five or more mana was spent
    // Raphael, Ninja Destroyer: needs must-be-blocked — also red mana equal to the damage that lasts through the turn
    // Shark Shredder, Killer Clone: needs reanimation from the damaged player's graveyard, tapped and attacking that player
    // Leatherhead, Swamp Stalker: needs removable keyword counter — remove any counter, then a reflexive destroy
    // Don & Raph, Hard Science: needs next noncreature spell has affinity for artifacts
    // Turtle Van: needs crewed-it-this-turn target — also doubling counters if it's a Mutant, Ninja, or Turtle
    // Shredder's Technique: needs conditional rider — lose 2 life only if an enchantment was destroyed
    // Tainted Treats: needs conditional rider — a Food only if its mana value was 4 or less
    // Mind Transfer Protocol: needs becomes-artifact-creature effect — base 4/5 until end of turn on a target
    // Insectoid Exterminator: needs disappear — scry 1 if a permanent left the battlefield under your control this turn
    // Manhole Missile: needs may bottom a card to draw — a card from your hand on the bottom of your library
    // Eirdu, Carrier of Dawn // Isilu, Carrier of Twilight: needs granted convoke — for your creature spells; the back grants persist
    // Sunderflock: needs cost reduction by greatest mana value among Elementals — also return all non-Elemental creatures
    // Collective Inferno: needs doubled damage for a chosen creature type
    // Deepway Navigator: needs attacked-with-three-Merfolk condition — also untapping each other Merfolk
    // Bark of Doran: needs toughness damage while toughness is greater — the engine's version has no such condition
    // Meanders Guide: needs may tap another Merfolk — a reflexive return when you do
    // Rime Chill: needs vivid cost — {1} less for each colour among permanents you control
    // Catharsis: [needs:cost] colours-spent choice — castable only from a single-colour pool, so {W}{W}{R}{R} can't be paid to get both effects
    for name in bolt_cards::scripts::W3_S3_SCRIPTED {
        supported(name);
    }
}

/// Answers with the first of `want` that's legal now (else the first legal action).
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        *want.iter().find(|a| l.contains(a)).unwrap_or(&l[0])
    }
}

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn face(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// The action that isn't a target: stops choosing "up to" targets.
fn stop(g: &Game) -> Action {
    *g.legal_actions()
        .iter()
        .find(|a| !matches!(a, Action::Target(_)))
        .expect("may stop choosing targets")
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Casts mode `m` of `card`, answering with `f`, and resolves everything.
fn cast_mode(g: &mut Game, card: ObjId, m: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastModal(card, m));
    run(g, f);
}

/// Player 0 draws a card and gains 3 life (Vigorbloom Charm).
fn gain_three(g: &mut Game) {
    let charm = hand(g, 0, "Vigorbloom Charm");
    cast_mode(g, charm, 1, first);
}

/// Player 0 attacks player `q` with `who` this turn; the attack triggers are answered with `f`.
fn attack(g: &mut Game, who: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in who {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// Goes on until `done`, with no attacks or blocks, answering every choice with `f`.
fn go(g: &mut Game, mut f: impl FnMut(&Game) -> Action, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.step, g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn quiet(g: &Game) -> bool {
    g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
}

fn to_main2(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    go(g, f, |g| g.step == Step::Main2 && quiet(g));
}

/// To the end step of this turn, its triggers resolved with `f`.
fn end_step(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    go(g, &mut f, |g| g.step == Step::End);
    run(g, f);
}

fn to_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
}

fn colors(g: &Game, id: ObjId) -> [bool; 5] {
    g.def_of(id).colors
}

fn is_surveil(g: &Game) -> bool {
    format!("{:?}", g.decision).contains("Surveil")
}

fn is_scry(g: &Game) -> bool {
    format!("{:?}", g.decision).contains("Scry")
}

// ---- trk ----

#[test]
fn enterprise_a_makes_three_officers_and_stations_at_six() {
    let mut g = game2();
    let ship = hand(&mut g, 0, "U.S.S. Enterprise-A, Free Spirit");
    cast_with(&mut g, ship, first);
    let officers = tokens(&g, 0, "Officer");
    assert_eq!(officers.len(), 3);
    for &o in &officers {
        assert_eq!(pt(&g, o), (1, 1));
        assert_eq!(colors(&g, o), [false, false, false, true, false]);
    }
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::ActivateWith(ship, 0, angel));
    settle(&mut g);
    assert!(g.obj(angel).tapped);
    assert_eq!(g.obj(ship).kind_counters, 4);
    assert!(!g.types_of(ship).creature, "four counters");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(ship, 0, bears));
    settle(&mut g);
    assert!(g.types_of(ship).creature && g.keywords(ship).has(Keywords::LIFELINK));
    assert_eq!(pt(&g, ship), (5, 5));
}

#[test]
fn enterprise_a_has_ward_two() {
    let mut g = game2();
    let ship = put(&mut g, 0, "U.S.S. Enterprise-A, Free Spirit");
    g.objects[ship.0 as usize].kind_counters = 6;
    turn_of(&mut g, 4, 1);
    let blade = hand(&mut g, 1, "Doom Blade");
    cast_with(&mut g, blade, want(vec![at(ship), Action::No]));
    assert_eq!(zone(&g, ship), Zone::Battlefield, "countered by ward");
    assert_eq!(zone(&g, blade), Zone::Graveyard);
}

#[test]
fn armus_makes_the_chosen_opponent_discard_two_and_shrinks_from_hand() {
    let mut g = game2();
    let armus = hand(&mut g, 0, "Armus, Skin of Evil");
    let angel = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::Activate(armus, 0));
    run(&mut g, want(vec![at(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert_eq!(zone(&g, armus), Zone::Graveyard);
    let mut g = multi(4);
    put(&mut g, 0, "Armus, Skin of Evil");
    for p in 0..4 {
        for _ in 0..3 {
            hand(&mut g, p, "Shock");
        }
    }
    let n: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    end_step(&mut g, |g| {
        assert!(!can(g, face(0)), "an opponent");
        want(vec![face(2)])(g)
    });
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![n[0], n[1], n[2] - 2, n[3]]);
}

#[test]
fn q_continuum_enters_untapped_with_two_lands_and_pumps() {
    for lands in [5, 0] {
        let mut g = game_with(2, lands);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let q = hand(&mut g, 0, "Q Continuum");
        act(&mut g, Action::PlayLand(q));
        run(&mut g, want(vec![Action::Mode(0), at(bears)]));
        assert_eq!(g.obj(q).tapped, lands == 0);
        assert_eq!(g.power(bears), if lands == 0 { 2 } else { 3 });
        assert_eq!(g.keywords(bears).has(Keywords::VIGILANCE), lands > 0);
    }
}

#[test]
fn q_continuum_can_surveil() {
    let mut g = game2();
    let q = hand(&mut g, 0, "Q Continuum");
    act(&mut g, Action::PlayLand(q));
    let mut seen = false;
    run(&mut g, |g| {
        seen |= is_surveil(g);
        want(vec![Action::Mode(1)])(g)
    });
    assert!(seen);
}

#[test]
fn ghost_of_illyria_flickers_another_nonland_permanent_until_the_end_step() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let ghost = hand(&mut g, 0, "Ghost of Illyria");
    let mut seen = vec![];
    cast_with(&mut g, ghost, |g| {
        seen.extend(object_targets(g));
        want(vec![at(ring)])(g)
    });
    assert!(seen.contains(&ring) && !seen.contains(&ghost) && !seen.contains(&theirs));
    assert!(seen.iter().all(|&x| !g.types_of(x).land));
    assert_eq!(zone(&g, ring), Zone::Exile);
    end_step(&mut g, first);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
}

#[test]
fn enterprise_nx01_taps_and_stuns_and_stations_at_six() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let near = put(&mut g, 1, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let ship = hand(&mut g, 0, "Enterprise NX-01");
    cast_with(&mut g, ship, want(vec![at(mine), at(theirs)]));
    assert!(g.obj(theirs).tapped && !g.obj(mine).tapped && !g.obj(near).tapped);
    assert_eq!(g.obj(theirs).stun, 1);
    g.objects[ship.0 as usize].kind_counters = 5;
    assert!(!g.types_of(ship).creature);
    act(&mut g, Action::ActivateWith(ship, 0, mine));
    settle(&mut g);
    assert!(g.types_of(ship).creature && g.keywords(ship).has(Keywords::FLYING));
}

#[test]
fn test_of_loyalty_exiles_and_draws_or_returns_a_creature_card() {
    let mut g = game2();
    let shock = graveyard(&mut g, 1, "Shock");
    let t = hand(&mut g, 0, "Test of Loyalty");
    let n = hand_len(&g, 0);
    cast_mode(&mut g, t, 0, want(vec![at(shock)]));
    assert_eq!(zone(&g, shock), Zone::Exile);
    assert_eq!(hand_len(&g, 0), n);
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Test of Loyalty");
    act(&mut g, Action::CastModal(t, 1));
    assert_eq!(object_targets(&g), vec![bears]);
    act(&mut g, at(bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn khan_pings_each_opponent_and_their_creatures() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Savannah Lions");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Savannah Lions")).collect();
    let khan = hand(&mut g, 0, "Khan, Despot by Design");
    cast_with(&mut g, khan, first);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    assert!(theirs.iter().all(|&c| zone(&g, c) == Zone::Graveyard));
}

#[test]
fn test_of_identity_pumps_a_klingon_or_rummages() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    let k = put(&mut g, 0, "Cha'DIch Investigator");
    let t = hand(&mut g, 0, "Test of Identity");
    act(&mut g, Action::CastModal(t, 0));
    assert_eq!(object_targets(&g), vec![k]);
    act(&mut g, at(k));
    settle(&mut g);
    assert_eq!(pt(&g, k), (5, 5));
    assert!(g.keywords(k).has(Keywords::DOUBLE_STRIKE));
    let t = hand(&mut g, 0, "Test of Identity");
    let junk = hand(&mut g, 0, "Shock");
    let n = hand_len(&g, 0);
    cast_mode(&mut g, t, 1, want(vec![Action::Discard(junk)]));
    assert_eq!(zone(&g, junk), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n - 1 - 1 + 2);
}

#[test]
fn test_of_identity_draws_nothing_with_an_empty_hand() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Test of Identity");
    g.players[0].hand.retain(|&c| c == t);
    cast_mode(&mut g, t, 1, first);
    assert_eq!(hand_len(&g, 0), 0);
}

#[test]
fn cerritos_makes_two_officers_and_stations_at_six() {
    let mut g = game2();
    let ship = hand(&mut g, 0, "U.S.S. Cerritos, Following Up");
    cast_with(&mut g, ship, first);
    let officers = tokens(&g, 0, "Officer");
    assert_eq!(officers.len(), 2);
    act(&mut g, Action::ActivateWith(ship, 0, officers[0]));
    settle(&mut g);
    assert_eq!(g.obj(ship).kind_counters, 1, "a new creature can station");
    assert!(!g.types_of(ship).creature);
    g.objects[ship.0 as usize].kind_counters = 6;
    assert!(g.types_of(ship).creature && g.keywords(ship).has(Keywords::FLYING));
}

#[test]
fn dot7_untaps_a_creature_once_each_turn_as_a_sorcery() {
    let mut g = game2();
    let dot = put(&mut g, 0, "DOT-7 Repair Squad");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    act(&mut g, Action::Activate(dot, 0));
    run(&mut g, want(vec![at(bears)]));
    assert!(!g.obj(bears).tapped);
    assert!(!can(&g, Action::Activate(dot, 0)), "once each turn");
    let mut g = game2();
    let dot = put(&mut g, 0, "DOT-7 Repair Squad");
    assert!(can(&g, Action::Activate(dot, 0)));
    to_combat(&mut g);
    assert!(!can(&g, Action::Activate(dot, 0)), "only as a sorcery");
}

#[test]
fn federation_probe_pumps_or_surveils() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let probe = hand(&mut g, 0, "Federation Probe");
    cast_with(&mut g, probe, want(vec![Action::Mode(0), at(bears)]));
    assert_eq!(pt(&g, bears), (3, 3));
    let probe = hand(&mut g, 0, "Federation Probe");
    let mut seen = false;
    cast_with(&mut g, probe, |g| {
        seen |= is_surveil(g);
        want(vec![Action::Mode(1)])(g)
    });
    assert!(seen);
    assert_eq!(pt(&g, bears), (3, 3));
}

#[test]
fn a_good_day_to_die_draws_only_when_that_creature_dies() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let day = hand(&mut g, 0, "A Good Day to Die");
    cast_with(&mut g, day, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (4, 2));
    let n = hand_len(&g, 0);
    for (c, drew) in [(other, 0), (bears, 1)] {
        let shock = hand(&mut g, 0, "Shock");
        cast_with(&mut g, shock, want(vec![at(c)]));
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), n + drew);
    }
}

#[test]
fn tenacious_drone_leaves_a_borg() {
    let mut g = game2();
    let drone = put(&mut g, 0, "Tenacious Drone");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![at(drone)]));
    let borg = tokens(&g, 0, "Borg");
    assert_eq!(borg.len(), 1);
    assert!(g.types_of(borg[0]).artifact && g.types_of(borg[0]).creature);
    assert_eq!(colors(&g, borg[0]), [false; 5]);
    assert_eq!(pt(&g, borg[0]), (1, 1));
}

#[test]
fn common_goal_bites_with_one_or_two_creatures() {
    for two in [false, true] {
        let mut g = multi(4);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let lions = put(&mut g, 0, "Savannah Lions");
        let angel = put(&mut g, 2, "Serra Angel");
        let goal = hand(&mut g, 0, "Common Goal");
        act(&mut g, Action::Cast(goal));
        assert_eq!(object_targets(&g), vec![angel]);
        act(&mut g, at(angel));
        assert!(
            g.legal_actions().iter().all(|a| matches!(a, Action::Target(_))),
            "at least one of yours"
        );
        act(&mut g, at(bears));
        assert!(!can(&g, at(bears)), "two different creatures");
        let last = if two { at(lions) } else { stop(&g) };
        act(&mut g, last);
        settle(&mut g);
        assert_eq!(zone(&g, angel) == Zone::Graveyard, two, "2 or 4 damage");
        assert_eq!(zone(&g, bears), Zone::Battlefield, "no damage back");
    }
}

#[test]
fn photosynthetic_physician_makes_an_officer_from_the_graveyard() {
    let mut g = game2();
    let p = graveyard(&mut g, 0, "Photosynthetic Physician");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(zone(&g, p), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Officer").len(), 1);
    let p = graveyard(&mut g, 0, "Photosynthetic Physician");
    to_combat(&mut g);
    assert!(!can(&g, Action::Activate(p, 0)), "only as a sorcery");
}

#[test]
fn tricorder_pumps_and_surveils_when_the_equipped_creature_attacks() {
    for equipped_attacks in [true, false] {
        let mut g = game2();
        let tri = put(&mut g, 0, "Tricorder");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let lions = put(&mut g, 0, "Savannah Lions");
        act(&mut g, Action::Activate(tri, 0));
        run(&mut g, want(vec![at(bears)]));
        assert_eq!(pt(&g, bears), (3, 3));
        let mut seen = false;
        let who = if equipped_attacks { bears } else { lions };
        attack(&mut g, &[who], 1, |g| {
            seen |= is_surveil(g);
            first(g)
        });
        assert_eq!(seen, equipped_attacks);
    }
}

#[test]
fn romulus_enters_tapped_and_gains_a_life() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Romulus");
    act(&mut g, Action::PlayLand(r));
    settle(&mut g);
    assert!(g.obj(r).tapped);
    assert_eq!(life(&g), vec![41, 40]);
    g.objects[r.0 as usize].tapped = false;
    g.manual_mana[0] = true;
    let made = |c: u8| can(&g, Action::TapForMana(r, c));
    assert_eq!([0, 1, 2, 3, 4].map(made), [false, true, true, false, false]);
}

// ---- fra ----

#[test]
fn stingcaster_mage_gives_an_instant_or_sorcery_flashback() {
    let mut g = game2();
    let shock = graveyard(&mut g, 0, "Shock");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::CastFlashback(shock)));
    let mage = hand(&mut g, 0, "Stingcaster Mage");
    cast_with(&mut g, mage, |g| {
        assert!(!object_targets(g).contains(&bears));
        want(vec![at(shock)])(g)
    });
    act(&mut g, Action::CastFlashback(shock));
    run(&mut g, want(vec![face(1)]));
    assert_eq!(life(&g), vec![40, 38]);
    assert_eq!(zone(&g, shock), Zone::Exile);
}

#[test]
fn flickering_hound_blinks_another_creature_on_a_creature_spell() {
    let mut g = game2();
    let hound = put(&mut g, 0, "Flickering Hound");
    let other = put(&mut g, 0, "Savannah Lions");
    g.objects[other.0 as usize].tapped = true;
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![face(1)]));
    assert!(g.obj(other).tapped, "not a creature spell");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, |g| {
        assert!(!object_targets(g).contains(&hound));
        want(vec![at(other)])(g)
    });
    assert_eq!(zone(&g, other), Zone::Battlefield);
    assert!(!g.obj(other).tapped, "a new object");
}

#[test]
fn frostbite_pyromental_draws_two_and_burns_out() {
    let mut g = multi(4);
    let f = put(&mut g, 0, "Frostbite Pyromental");
    let n: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    attack(&mut g, &[f], 2, first);
    to_main2(&mut g, first);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![n[0] + 2, n[1], n[2], n[3]]);
    end_step(&mut g, first);
    assert_eq!(zone(&g, f), Zone::Graveyard);
}

#[test]
fn restore_with_empathy_returns_a_permanent_card_and_gains_four() {
    let mut g = game2();
    let forest = graveyard(&mut g, 0, "Forest");
    graveyard(&mut g, 0, "Shock");
    let r = hand(&mut g, 0, "Restore with Empathy");
    act(&mut g, Action::Cast(r));
    assert_eq!(object_targets(&g), vec![forest]);
    act(&mut g, at(forest));
    settle(&mut g);
    assert_eq!(zone(&g, forest), Zone::Hand);
    assert_eq!(life(&g), vec![44, 40]);
}

#[test]
fn vigorbloom_charm_protects_draws_or_fights() {
    let mut g = multi(4);
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Vigorbloom Charm");
    act(&mut g, Action::CastModal(c, 0));
    assert!(!object_targets(&g).contains(&theirs));
    act(&mut g, at(ring));
    settle(&mut g);
    let k = g.keywords(ring);
    assert!(k.has(Keywords::HEXPROOF) && k.has(Keywords::INDESTRUCTIBLE));
    let n = hand_len(&g, 0);
    gain_three(&mut g);
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (n + 1, 43));
    let bears = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Vigorbloom Charm");
    cast_mode(&mut g, c, 2, want(vec![at(bears), at(foe)]));
    assert_eq!(zone(&g, foe), Zone::Graveyard);
    assert_eq!(zone(&g, bears), Zone::Battlefield, "3/3 after the counter");
    assert_eq!(g.obj(bears).counters, 1);
}

#[test]
fn way_of_the_mentor_makes_jace_and_grows_him_on_life_gain() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Way of the Mentor");
    cast_with(&mut g, w, first);
    let jace = tokens(&g, 0, "Jace");
    assert_eq!(jace.len(), 1);
    assert_eq!(g.obj(jace[0]).loyalty, 5);
    gain_three(&mut g);
    assert_eq!(g.obj(jace[0]).loyalty, 6, "once for one life gain");
}

#[test]
fn divining_duelist_taps_untaps_or_loots() {
    for m in 0..3u8 {
        let mut g = game2();
        let bears = put(&mut g, 1, "Grizzly Bears");
        g.objects[bears.0 as usize].tapped = m == 1;
        let d = hand(&mut g, 0, "Divining Duelist");
        let junk = hand(&mut g, 0, "Shock");
        let n = hand_len(&g, 0);
        cast_with(
            &mut g,
            d,
            want(vec![Action::Mode(m), at(bears), Action::Discard(junk)]),
        );
        assert_eq!(g.obj(bears).tapped, m == 0);
        assert_eq!(zone(&g, junk) == Zone::Graveyard, m == 2);
        assert_eq!(hand_len(&g, 0), n - 1);
    }
}

/// Cycles `card` (its hand ability `n`) for a land card named `land`.
fn landcycle(g: &mut Game, card: ObjId, n: usize, land: &str) {
    let home = g.add_card(0, cid(land), Zone::Library);
    let lands = untapped_lands(g, 0);
    act(g, Action::Activate(card, n));
    run(g, want(vec![Action::Pick(home)]));
    assert_eq!(zone(g, home), Zone::Hand, "{land}");
    assert_eq!(zone(g, card), Zone::Graveyard);
    assert_eq!(untapped_lands(g, 0), lands - 2);
}

#[test]
fn undulating_witness_shifts_and_landcycles() {
    let mut g = game2();
    let w = put(&mut g, 0, "Undulating Witness");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(pt(&g, w), (4, 4));
    let h = hand(&mut g, 0, "Undulating Witness");
    landcycle(&mut g, h, 1, "Island");
}

#[test]
fn screeching_soulbreaker_pings_each_opponent_on_attack() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Screeching Soulbreaker");
    attack(&mut g, &[s], 2, first);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
}

#[test]
fn chandras_emberling_grows_on_noncreature_spells() {
    let mut g = game2();
    let e = put(&mut g, 0, "Chandra's Emberling");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.obj(e).counters, 0);
    let s = hand(&mut g, 0, "Shock");
    cast_with(&mut g, s, want(vec![face(1)]));
    assert_eq!(g.obj(e).counters, 1);
}

#[test]
fn arcane_amphisbaena_empowers_the_same_jace_twice() {
    let mut g = game2();
    for loyalty in [2, 4] {
        let a = hand(&mut g, 0, "Arcane Amphisbaena");
        cast_with(&mut g, a, first);
        let jace = tokens(&g, 0, "Jace");
        assert_eq!(jace.len(), 1);
        assert_eq!(g.obj(jace[0]).loyalty, loyalty);
        assert_eq!(colors(&g, jace[0]), [false, true, false, false, false]);
    }
}

#[test]
fn vinelasher_adept_puts_three_counters_and_landcycles() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let v = hand(&mut g, 0, "Vinelasher Adept");
    cast_with(&mut g, v, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (5, 5), "any creature");
    let h = hand(&mut g, 0, "Vinelasher Adept");
    landcycle(&mut g, h, 0, "Forest");
}

#[test]
fn tams_resistance_works_with_and_without_a_target() {
    for target in [true, false] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        let r = hand(&mut g, 0, "Tam's Resistance");
        act(&mut g, Action::Cast(r));
        let choice = if target { at(bears) } else { stop(&g) };
        act(&mut g, choice);
        settle(&mut g);
        assert_eq!(g.obj(bears).counters, target as i32);
        assert_eq!(g.keywords(bears).has(Keywords::VIGILANCE), target);
        assert_eq!(g.obj(tokens(&g, 0, "Jace")[0]).loyalty, 4);
    }
}

#[test]
fn murmuring_volume_rummages_the_chosen_card() {
    let mut g = game2();
    let v = put(&mut g, 0, "Murmuring Volume");
    let shock = hand(&mut g, 0, "Shock");
    let opt = hand(&mut g, 0, "Opt");
    let n = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(v, 0, shock));
    settle(&mut g);
    assert_eq!((zone(&g, shock), zone(&g, opt)), (Zone::Graveyard, Zone::Hand));
    assert_eq!(hand_len(&g, 0), n);
    assert!(g.obj(v).tapped);
    let v = put(&mut g, 0, "Murmuring Volume");
    g.manual_mana[0] = true;
    assert!((0..5).all(|c| can(&g, Action::TapForMana(v, c))));
}

// ---- hob ----

#[test]
fn roll_roll_roll_roll_flickers_a_creature_or_land_each_chapter() {
    let mut g = game2();
    let island = named(&g, 0, "Island")[0];
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let r = hand(&mut g, 0, "Roll-Roll-Roll-Roll");
    let mut seen = vec![];
    cast_with(&mut g, r, |g| {
        seen.extend(object_targets(g));
        want(vec![at(island)])(g)
    });
    assert!(seen.contains(&island) && !seen.contains(&ring) && !seen.contains(&theirs));
    assert_eq!(zone(&g, island), Zone::Exile);
    end_step(&mut g, first);
    assert_eq!(zone(&g, island), Zone::Battlefield);
    // Chapter II on the next turn, a creature.
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.start_turn(5, 0);
    go(&mut g, want(vec![at(bears)]), |g| zone(g, bears) == Zone::Exile);
    end_step(&mut g, first);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    // Chapters III and IV, then it's sacrificed.
    for (turn, left) in [(7, Zone::Battlefield), (9, Zone::Graveyard)] {
        g.start_turn(turn, 0);
        go(&mut g, want(vec![at(bears)]), |g| zone(g, bears) == Zone::Exile);
        end_step(&mut g, first);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        assert_eq!(zone(&g, r), left);
    }
}

#[test]
fn stone_by_sunlight_destroys_the_big_or_turns_one_to_stone() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let s = hand(&mut g, 0, "Stone by Sunlight");
    act(&mut g, Action::CastModal(s, 0));
    assert_eq!(object_targets(&g), vec![angel]);
    act(&mut g, at(angel));
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    let s = hand(&mut g, 0, "Stone by Sunlight");
    cast_mode(&mut g, s, 1, want(vec![at(bears)]));
    assert!(g.types_of(bears).artifact && g.types_of(bears).creature);
    let m = hand(&mut g, 0, "Doom Blade");
    cast_with(&mut g, m, want(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}

#[test]
fn old_fat_spider_evades_small_blockers_and_draws_when_an_opponent_targets_it() {
    let mut g = game2();
    let spider = put(&mut g, 0, "Old Fat Spider");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let n = hand_len(&g, 0);
    let mine = hand(&mut g, 0, "Shock");
    cast_with(&mut g, mine, want(vec![at(spider)]));
    assert_eq!(hand_len(&g, 0), n, "your own spell doesn't count");
    attack(&mut g, &[spider], 1, first);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let block = |blocker| Action::Block {
        blocker,
        attacker: spider,
    };
    assert!(!can(&g, block(bears)) && can(&g, block(angel)));
    let mut g = multi(4);
    let spider = put(&mut g, 0, "Old Fat Spider");
    turn_of(&mut g, 5, 2);
    let n = hand_len(&g, 0);
    let s = hand(&mut g, 2, "Shock");
    cast_with(&mut g, s, want(vec![at(spider)]));
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn bilbo_scries_from_the_adventure_then_draws() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Bilbo Baggins, Burglar // Take a Glance");
    let mut scry = false;
    act(&mut g, Action::CastOmen(b));
    run(&mut g, |g| {
        scry |= is_scry(g);
        first(g)
    });
    assert!(scry);
    assert_eq!(zone(&g, b), Zone::Exile, "on an adventure");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn gundabad_opportunist_lets_you_play_the_top_card_until_your_next_turn_ends() {
    let mut g = multi(4);
    let top = g.add_card(0, cid("Shock"), Zone::Library);
    let o = hand(&mut g, 0, "Gundabad Opportunist");
    cast_with(&mut g, o, first);
    assert_eq!(zone(&g, top), Zone::Exile);
    assert!(can(&g, Action::Cast(top)));
    // Through all three opponents' turns and your next one, played on without skipping any.
    let mine = |g: &Game, seat: usize| {
        g.active == seat && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    };
    for seat in [1, 2, 3, 0] {
        go(&mut g, first, |g| mine(g, seat));
        assert!(can(&g, Action::Cast(top)), "seat {seat}'s turn");
    }
    go(&mut g, first, |g| mine(g, 1));
    assert!(!can(&g, Action::Cast(top)));
}

#[test]
fn attercop_grows_on_landfall() {
    let mut g = game2();
    let a = put(&mut g, 0, "Attercop");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(pt(&g, a), (3, 2));
}

#[test]
fn goblin_town_enters_tapped_and_feeds_a_goblin_or_orc() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Goblin-town");
    act(&mut g, Action::PlayLand(t));
    settle(&mut g);
    assert!(g.obj(t).tapped);
    let town = put(&mut g, 0, "Goblin-town");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Rummaging Goblin");
    let gob = put(&mut g, 0, "Rummaging Goblin");
    let orc = put(&mut g, 0, "Strongbox Raider");
    act(&mut g, Action::Activate(town, 0));
    let mut offered = object_targets(&g);
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, vec![gob, orc]);
    act(&mut g, at(gob));
    settle(&mut g);
    assert_eq!(g.obj(gob).counters, 2);
    assert_eq!(zone(&g, town), Zone::Graveyard);
    let town = put(&mut g, 0, "Goblin-town");
    to_combat(&mut g);
    assert!(!can(&g, Action::Activate(town, 0)), "only as a sorcery");
}

// ---- msh ----

#[test]
fn shield_flying_car_flickers_and_crews() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let car = hand(&mut g, 0, "S.H.I.E.L.D. Flying Car");
    cast_with(&mut g, car, want(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Exile);
    assert!(!g.types_of(car).creature);
    act(&mut g, Action::ActivateWith(car, 0, lions));
    settle(&mut g);
    assert!(g.types_of(car).creature && g.obj(lions).tapped);
    end_step(&mut g, first);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}

#[test]
fn avengers_disassembled_sweeps_razes_or_both() {
    for m in 0..3u8 {
        let mut g = multi(4);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 1, "Serra Angel");
        let land = named(&g, 2, "Island")[0];
        let lands = |g: &Game| [0, 1, 2, 3].map(|p| g.permanents(p).filter(|&x| g.types_of(x).land).count());
        let n = lands(&g);
        let a = hand(&mut g, 0, "Avengers Disassembled");
        let fetch = *g.players[2].library.last().unwrap();
        cast_mode(
            &mut g,
            a,
            m,
            want(vec![at(land), Action::Yes, Action::Pick(fetch)]),
        );
        assert_eq!(zone(&g, bears) == Zone::Graveyard, m != 1);
        assert_eq!(zone(&g, angel), Zone::Battlefield);
        assert_eq!(zone(&g, land) == Zone::Graveyard, m != 0);
        assert_eq!(lands(&g), n, "its controller replaced it");
        assert_eq!(untapped_lands(&g, 2), n[2] - (m != 0) as usize, "tapped");
    }
}

#[test]
fn political_triumph_pays_off_at_the_fourth_creature() {
    let mut g = game2();
    let p = put(&mut g, 0, "Political Triumph");
    let mut cats = vec![];
    for k in 1..=4 {
        assert_eq!(g.obj(p).kind_counters, k - 1);
        let b = hand(&mut g, 0, "Savannah Lions");
        let n = hand_len(&g, 0);
        cast_with(&mut g, b, first);
        cats.push(b);
        assert_eq!(hand_len(&g, 0), n - 1 + (k == 4) as usize);
        assert_eq!(zone(&g, p) == Zone::Graveyard, k == 4);
    }
    assert!(cats.iter().all(|&b| g.obj(b).counters == 1));
}

#[test]
fn falcons_wing_harness_attaches_and_wards() {
    for (pay, after) in [(Action::No, Zone::Battlefield), (Action::Yes, Zone::Graveyard)] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        let h = hand(&mut g, 0, "Falcon's Wing Harness");
        cast_with(&mut g, h, want(vec![at(bears)]));
        assert_eq!(pt(&g, bears), (3, 3));
        assert!(g.keywords(bears).has(Keywords::FLYING));
        turn_of(&mut g, 4, 1);
        let m = hand(&mut g, 1, "Doom Blade");
        cast_with(&mut g, m, want(vec![at(bears), pay]));
        assert_eq!(zone(&g, bears), after);
    }
}

#[test]
fn masters_of_evil_lead_villains_and_fetch_a_plan() {
    let mut g = game2();
    let m = put(&mut g, 0, "The Masters of Evil");
    let moon = put(&mut g, 0, "Moonstone, Harsh Mistress");
    let theirs = put(&mut g, 1, "Moonstone, Harsh Mistress");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, moon), (4, 5));
    assert_eq!((g.power(theirs), g.power(bears), g.power(m)), (2, 2, 5));
    let plan = g.add_card(0, cid("Political Triumph"), Zone::Library);
    let h = hand(&mut g, 0, "The Masters of Evil");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(l.iter().all(|a| !matches!(a, Action::Pick(x) if *x != plan)));
        want(vec![Action::Pick(plan)])(g)
    });
    assert_eq!(zone(&g, plan), Zone::Hand);
}

#[test]
fn training_regimen_puts_a_counter_and_gives_trample() {
    let mut g = game2();
    put(&mut g, 0, "Training Regimen");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE));
    to_main2(&mut g, want(vec![at(bears)]));
    assert_eq!((g.obj(bears).counters, g.obj(other).counters), (1, 0));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    assert!(!g.keywords(other).has(Keywords::TRAMPLE));
}

#[test]
fn ghost_spectral_saboteur_cant_be_blocked() {
    let mut g = game2();
    let ghost = put(&mut g, 0, "Ghost, Spectral Saboteur");
    let blocker = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[ghost], 1, first);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
    });
    let block = Action::Block {
        blocker,
        attacker: ghost,
    };
    assert!(!can(&g, block));
    to_main2(&mut g, first);
    assert_eq!(life(&g)[1], 38);
}

#[test]
fn super_suit_attaches_and_untaps() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    g.objects[bears.0 as usize].tapped = true;
    let suit = hand(&mut g, 0, "Super Suit");
    cast_with(&mut g, suit, want(vec![at(bears)]));
    assert!(!g.obj(bears).tapped);
    assert_eq!(pt(&g, bears), (3, 4));
    act(&mut g, Action::Activate(suit, 0));
    run(&mut g, want(vec![at(lions)]));
    assert_eq!((pt(&g, bears), pt(&g, lions)), ((2, 2), (3, 3)));
}

#[test]
fn visions_of_villainy_costs_less_with_a_villain_of_yours() {
    for seat in [0, 1] {
        let mut g = game2();
        put(&mut g, seat, "Moonstone, Harsh Mistress");
        let v = hand(&mut g, 0, "Visions of Villainy");
        let (n, lands) = (hand_len(&g, 0), untapped_lands(&g, 0));
        cast_with(&mut g, v, first);
        assert_eq!(untapped_lands(&g, 0), lands - 2 - seat);
        assert_eq!((hand_len(&g, 0), life(&g)[0]), (n + 1, 38));
    }
}

#[test]
fn kree_sentinel_landcycles() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Kree Sentinel");
    landcycle(&mut g, k, 0, "Mountain");
}

#[test]
fn savage_land_dinosaur_landcycles() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Savage Land Dinosaur");
    landcycle(&mut g, k, 0, "Forest");
}

#[test]
fn call_damage_control_returns_up_to_two_kinds() {
    let sets: [&[usize]; 11] = [
        &[0],
        &[1],
        &[2],
        &[3],
        &[0, 1],
        &[0, 2],
        &[0, 3],
        &[1, 2],
        &[1, 3],
        &[2, 3],
        &[],
    ];
    for (m, set) in sets.iter().enumerate() {
        let mut g = game2();
        let ids = ["Sol Ring", "Grizzly Bears", "Glorious Anthem", "Forest"].map(|n| graveyard(&mut g, 0, n));
        graveyard(&mut g, 1, "Sol Ring");
        let c = hand(&mut g, 0, "Call Damage Control");
        act(&mut g, Action::CastModal(c, m as u8));
        for &k in set.iter() {
            assert_eq!(object_targets(&g), vec![ids[k]], "mode {m}");
            act(&mut g, at(ids[k]));
        }
        settle(&mut g);
        for (k, &id) in ids.iter().enumerate() {
            assert_eq!(zone(&g, id) == Zone::Hand, set.contains(&k), "mode {m} card {k}");
        }
    }
}

// ---- sos ----

/// Casts `card`, casting `free` when a cascade offers it; whether it was offered.
fn cascade_into(g: &mut Game, card: ObjId, free: ObjId) -> bool {
    act(g, Action::Cast(card));
    let mut offered = false;
    for _ in 0..60 {
        if zone(g, free) == Zone::Exile && can(g, Action::Cast(free)) {
            offered = true;
            act(g, Action::Cast(free));
        } else if g.items.is_empty() && g.triggered.is_empty() {
            break;
        } else {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => first(g),
            };
            act(g, a);
        }
    }
    settle(g);
    offered
}

#[test]
fn quandrix_cascades_and_gives_your_instants_and_sorceries_cascade() {
    let mut g = game2();
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let q = hand(&mut g, 0, "Quandrix, the Proof");
    assert!(cascade_into(&mut g, q, bears));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(zone(&g, q), Zone::Battlefield);
    let lions = g.add_card(0, cid("Savannah Lions"), Zone::Library);
    let d = hand(&mut g, 0, "Divination");
    assert!(cascade_into(&mut g, d, lions));
    assert_eq!(zone(&g, lions), Zone::Battlefield);
    // A creature spell doesn't get it.
    let lions = g.add_card(0, cid("Savannah Lions"), Zone::Library);
    let b = hand(&mut g, 0, "Grizzly Bears");
    assert!(!cascade_into(&mut g, b, lions));
    assert_eq!(zone(&g, lions), Zone::Library);
}

#[test]
fn harmonized_trio_taps_two_others_and_brainstorms() {
    let mut g = game2();
    let t = put(&mut g, 0, "Harmonized Trio // Brainstorm");
    let a = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(t, 0, a)), "two creatures");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 0, "Savannah Lions");
    assert!(!can(&g, Action::ActivateWith(t, 0, t)), "it taps itself anyway");
    act(&mut g, Action::ActivateWith(t, 0, a));
    run(&mut g, want(vec![Action::Pick(c)]));
    let tapped = [t, a, b, c].map(|x| g.obj(x).tapped);
    assert_eq!(tapped, [true, true, false, true]);
    assert!(g.is_prepared(t));
    let (n, lib) = (hand_len(&g, 0), g.players[0].library.len());
    act(&mut g, Action::CastOmen(t));
    settle(&mut g);
    assert!(!g.is_prepared(t));
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.players[0].library.len(), lib - 1);
}

#[test]
fn comforting_counsel_pumps_at_five_growth_counters() {
    let mut g = game2();
    let c = put(&mut g, 0, "Comforting Counsel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    gain_three(&mut g);
    assert_eq!(g.obj(c).kind_counters, 1);
    g.objects[c.0 as usize].kind_counters = 4;
    assert_eq!(g.power(bears), 2);
    gain_three(&mut g);
    assert_eq!(pt(&g, bears), (5, 5));
    assert_eq!(g.power(theirs), 2);
}

#[test]
fn traumatic_critique_burns_for_x_then_loots() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Traumatic Critique");
    let junk = hand(&mut g, 0, "Shock");
    let n = hand_len(&g, 0);
    act(&mut g, Action::CastX(c, 4));
    run(&mut g, want(vec![face(1), Action::Discard(junk)]));
    assert_eq!(life(&g), vec![40, 36]);
    assert_eq!(zone(&g, junk), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n - 1 + 2 - 1);
}

#[test]
fn stand_up_for_yourself_needs_power_three() {
    let mut g = game2();
    put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Stand Up for Yourself");
    assert!(!can(&g, Action::Cast(s)));
    let angel = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::Cast(s));
    assert_eq!(object_targets(&g), vec![angel]);
    act(&mut g, at(angel));
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn dissection_practice_uses_either_half_both_or_neither() {
    for m in 0..4u8 {
        let mut g = multi(4);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let foe = put(&mut g, 1, "Grizzly Bears");
        let d = hand(&mut g, 0, "Dissection Practice");
        act(&mut g, Action::CastModal(d, m));
        assert!(!can(&g, face(0)), "an opponent");
        act(&mut g, face(2));
        if m & 1 != 0 {
            act(&mut g, at(bears));
        }
        if m & 2 != 0 {
            act(&mut g, at(foe));
        }
        settle(&mut g);
        assert_eq!(life(&g), vec![41, 40, 39, 40]);
        assert_eq!(g.power(bears), 2 + (m & 1) as i32);
        assert_eq!(g.power(foe), 2 - (m >> 1) as i32);
    }
    // The same creature for both.
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let d = hand(&mut g, 0, "Dissection Practice");
    act(&mut g, Action::CastModal(d, 3));
    act(&mut g, face(1));
    act(&mut g, at(bears));
    act(&mut g, at(bears));
    settle(&mut g);
    assert_eq!(pt(&g, bears), (2, 2));
}

#[test]
fn scathing_shadelock_is_prepared_each_first_main_phase() {
    let mut g = game2();
    let s = put(&mut g, 0, "Scathing Shadelock // Venomous Words");
    assert!(!g.is_prepared(s));
    turn_of(&mut g, 5, 0);
    settle(&mut g);
    assert!(g.is_prepared(s));
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::CastOmen(s));
    assert!(!object_targets(&g).contains(&theirs));
    act(&mut g, at(s));
    settle(&mut g);
    assert!(!g.is_prepared(s));
    let base = g.def_of(s).power;
    assert_eq!(g.power(s), base + 2);
    assert!(g.keywords(s).has(Keywords::DEATHTOUCH));
}

#[test]
fn environmental_scientist_may_fetch_a_basic() {
    for yes in [true, false] {
        let mut g = game2();
        let forest = g.add_card(0, cid("Forest"), Zone::Library);
        let e = hand(&mut g, 0, "Environmental Scientist");
        let n = hand_len(&g, 0);
        let a = if yes { Action::Yes } else { Action::No };
        cast_with(&mut g, e, want(vec![a, Action::Pick(forest)]));
        assert_eq!(hand_len(&g, 0), n - 1 + yes as usize);
        assert_eq!(zone(&g, forest) == Zone::Hand, yes);
    }
}

#[test]
fn rapturous_moment_draws_discards_and_adds_five_mana() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Rapturous Moment");
    let n = hand_len(&g, 0);
    cast_with(&mut g, r, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 3 - 2);
    let made = |c: usize| {
        let pool = &g.players[0].pool;
        pool.iter().filter(|m| m.colors[c]).count()
    };
    assert_eq!([0, 1, 2, 3, 4].map(made), [0, 2, 0, 3, 0]);
}

#[test]
fn startled_relic_sloth_exiles_a_graveyard_card_at_combat() {
    let mut g = multi(4);
    let near = graveyard(&mut g, 1, "Shock");
    let shock = graveyard(&mut g, 2, "Shock");
    put(&mut g, 0, "Startled Relic Sloth");
    to_combat(&mut g);
    assert_eq!(zone(&g, shock), Zone::Graveyard);
    let mut g2 = multi(4);
    let near2 = graveyard(&mut g2, 1, "Shock");
    let shock2 = graveyard(&mut g2, 2, "Shock");
    put(&mut g2, 0, "Startled Relic Sloth");
    to_main2(&mut g2, want(vec![at(shock2)]));
    assert_eq!(
        (zone(&g2, near2), zone(&g2, shock2)),
        (Zone::Graveyard, Zone::Exile)
    );
    assert_eq!(zone(&g, near), Zone::Graveyard);
}

#[test]
fn owlin_historian_surveils_and_grows_when_cards_leave_your_graveyard() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Owlin Historian");
    let mut seen = false;
    cast_with(&mut g, o, |g| {
        seen |= is_surveil(g);
        first(g)
    });
    assert!(seen);
    let theirs = graveyard(&mut g, 1, "Shock");
    let mine = graveyard(&mut g, 0, "Shock");
    let p = g.power(o);
    for (card, up) in [(theirs, 0), (mine, 1)] {
        let t = hand(&mut g, 0, "Test of Loyalty");
        cast_mode(&mut g, t, 0, want(vec![at(card)]));
        assert_eq!(g.power(o), p + up);
    }
}

#[test]
fn burrog_banemaker_pumps() {
    let mut g = game2();
    let b = put(&mut g, 0, "Burrog Banemaker");
    let (p, t) = pt(&g, b);
    for k in 1..3 {
        act(&mut g, Action::Activate(b, 0));
        settle(&mut g);
        assert_eq!(pt(&g, b), (p + k, t + k));
    }
}

#[test]
fn hungry_graffalon_increments_on_big_spells() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hungry Graffalon");
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(g.obj(h).counters, 0, "three mana isn't enough");
    let c = hand(&mut g, 0, "Fortress Crab");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(h).counters, 1, "four is greater than its power");
}

#[test]
fn embrace_the_paradox_may_put_a_land_tapped() {
    for yes in [true, false] {
        let mut g = game2();
        let forest = hand(&mut g, 0, "Forest");
        let e = hand(&mut g, 0, "Embrace the Paradox");
        let n = hand_len(&g, 0);
        cast_with(&mut g, e, |g| {
            let l = g.legal_actions();
            if yes {
                return want(vec![Action::Pick(forest), Action::Yes])(g);
            }
            *l.iter()
                .find(|a| !matches!(a, Action::Pick(_) | Action::Yes))
                .expect("may decline")
        });
        assert_eq!(hand_len(&g, 0), n - 1 + 3 - yes as usize);
        assert_eq!(zone(&g, forest) == Zone::Battlefield, yes);
        assert_eq!(g.obj(forest).tapped, yes);
    }
}

#[test]
fn render_speechless_strips_the_chosen_opponents_nonland_card_and_grows() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let near = hand(&mut g, 1, "Opt");
    let forest = hand(&mut g, 2, "Forest");
    let (shock, opt) = (hand(&mut g, 2, "Shock"), hand(&mut g, 2, "Opt"));
    let r = hand(&mut g, 0, "Render Speechless");
    act(&mut g, Action::Cast(r));
    run(&mut g, |g| {
        assert!(!can(g, face(0)), "an opponent");
        assert!(!can(g, Action::Discard(forest)) && !can(g, Action::Pick(forest)));
        want(vec![face(2), at(bears), Action::Pick(opt), Action::Discard(opt)])(g)
    });
    assert_eq!((zone(&g, opt), zone(&g, shock)), (Zone::Graveyard, Zone::Hand));
    assert_eq!((zone(&g, near), zone(&g, forest)), (Zone::Hand, Zone::Hand));
    assert_eq!(g.obj(bears).counters, 2);
    // No creature is fine.
    let mut g = game2();
    let shock = hand(&mut g, 1, "Shock");
    let r = hand(&mut g, 0, "Render Speechless");
    cast_with(
        &mut g,
        r,
        want(vec![face(1), Action::Pick(shock), Action::Discard(shock)]),
    );
    assert_eq!(zone(&g, shock), Zone::Graveyard);
}

#[test]
fn potioners_trove_gains_life_only_after_an_instant_or_sorcery() {
    let mut g = game2();
    let t = put(&mut g, 0, "Potioner's Trove");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    g.objects[t.0 as usize].tapped = false;
    assert!(!can(&g, Action::Activate(t, 0)));
    let s = hand(&mut g, 0, "Shock");
    cast_with(&mut g, s, want(vec![face(1)]));
    g.objects[t.0 as usize].tapped = false;
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![42, 38]);
    assert!(g.obj(t).tapped);
}

// ---- tmt ----

#[test]
fn leonardos_technique_returns_one_or_two_small_creatures() {
    for two in [true, false] {
        let mut g = game2();
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let lions = graveyard(&mut g, 0, "Savannah Lions");
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let t = hand(&mut g, 0, "Leonardo's Technique");
        act(&mut g, Action::Cast(t));
        assert!(!can(&g, at(angel)));
        act(&mut g, at(bears));
        assert!(!can(&g, at(bears)), "two different cards");
        let last = if two { at(lions) } else { stop(&g) };
        act(&mut g, last);
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        assert_eq!(zone(&g, lions) == Zone::Battlefield, two);
    }
}

#[test]
fn leonardos_technique_sneaks_in() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Leonardo's Technique");
    assert!(!can(&g, Action::CastWith(t, elf)));
    attack(&mut g, &[elf], 1, first);
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
    act(&mut g, Action::CastWith(t, elf));
    run(&mut g, want(vec![at(bears)]));
    assert_eq!(zone(&g, elf), Zone::Hand);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}

#[test]
fn kitsune_may_swap_two_creatures_of_different_players() {
    for yes in [true, false] {
        let mut g = multi(4);
        let lions = put(&mut g, 1, "Savannah Lions");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let angel = put(&mut g, 2, "Serra Angel");
        let k = hand(&mut g, 0, "Kitsune, Dragon's Daughter");
        let a = if yes { Action::Yes } else { Action::No };
        let mut chosen = 0;
        cast_with(&mut g, k, |g| {
            assert!(!can(g, at(k)), "two other creatures");
            if !object_targets(g).is_empty() {
                chosen += 1;
                if chosen == 2 {
                    assert!(!can(g, at(bears)), "controlled by different players");
                    return at(angel);
                }
                return at(lions);
            }
            want(vec![a])(g)
        });
        let who = (g.obj(lions).controller, g.obj(angel).controller);
        assert_eq!(who, if yes { (2, 1) } else { (1, 2) });
    }
}

#[test]
fn kitsune_swaps_on_combat_damage_to_a_player() {
    let mut g = multi(4);
    let k = put(&mut g, 0, "Kitsune, Dragon's Daughter");
    let mine = put(&mut g, 0, "Savannah Lions");
    let angel = put(&mut g, 3, "Serra Angel");
    attack(&mut g, &[k], 2, first);
    assert_eq!(g.obj(angel).controller, 3, "not on attacking");
    to_main2(&mut g, want(vec![at(mine), at(angel), Action::Yes]));
    assert_eq!((g.obj(mine).controller, g.obj(angel).controller), (3, 0));
    let l = life(&g);
    assert!(l[2] < 40 && l[1] == 40 && l[3] == 40);
}

#[test]
fn mighty_mutanimals_brings_a_mutant_and_trains_on_each_entry() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mighty Mutanimals");
    cast_with(&mut g, m, want(vec![at(bears)]));
    let t = tokens(&g, 0, "Mutant");
    assert_eq!(t.len(), 1);
    assert_eq!(colors(&g, t[0]), [false, false, false, true, false]);
    assert_eq!(pt(&g, t[0]), (2, 2));
    assert_eq!(g.obj(bears).counters, 1, "for the token, not itself");
}

#[test]
fn spicy_oatmeal_pizza_burns_both_ways_and_is_food() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Spicy Oatmeal Pizza");
    cast_with(&mut g, p, want(vec![face(1)]));
    assert_eq!(life(&g), vec![37, 36]);
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 36]);
    assert_eq!(zone(&g, p), Zone::Graveyard);
}

#[test]
fn hamato_guardian_stance_pumps_flies_and_scries() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let h = hand(&mut g, 0, "Hamato Guardian Stance");
    let mut scry = false;
    cast_with(&mut g, h, |g| {
        scry |= is_scry(g);
        want(vec![at(bears)])(g)
    });
    assert!(scry);
    assert_eq!(pt(&g, bears), (3, 5));
    assert!(g.keywords(bears).has(Keywords::FLYING));
}

#[test]
fn zog_stops_a_blocker_and_mountaincycles() {
    let mut g = game2();
    let blocker = put(&mut g, 1, "Grizzly Bears");
    let free = put(&mut g, 1, "Grizzly Bears");
    let attacker = put(&mut g, 0, "Savannah Lions");
    let z = hand(&mut g, 0, "Zog, Triceraton Castaway");
    cast_with(&mut g, z, want(vec![at(blocker)]));
    attack(&mut g, &[attacker], 1, first);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert!(!can(&g, Action::Block { blocker, attacker }));
    assert!(can(
        &g,
        Action::Block {
            blocker: free,
            attacker
        }
    ));
    let mut g = game2();
    let z = hand(&mut g, 0, "Zog, Triceraton Castaway");
    landcycle(&mut g, z, 0, "Mountain");
}

#[test]
fn tenderize_bites_one_way() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 2, "Grizzly Bears");
    let t = hand(&mut g, 0, "Tenderize");
    act(&mut g, Action::Cast(t));
    assert_eq!(object_targets(&g), vec![bears]);
    act(&mut g, at(bears));
    assert_eq!(object_targets(&g), vec![foe]);
    act(&mut g, at(foe));
    settle(&mut g);
    assert_eq!(zone(&g, foe), Zone::Graveyard);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}

#[test]
fn nobody_bounces_another_artifact_of_yours_and_scries() {
    for bounce in [true, false] {
        let mut g = game2();
        let theirs = put(&mut g, 1, "Sol Ring");
        let ring = put(&mut g, 0, "Sol Ring");
        let n = hand(&mut g, 0, "Nobody");
        let mut scry = false;
        cast_with(&mut g, n, |g| {
            scry |= is_scry(g);
            let t = object_targets(g);
            assert!(!t.contains(&n) && !t.contains(&theirs));
            if t.is_empty() {
                first(g)
            } else if bounce {
                at(ring)
            } else {
                stop(g)
            }
        });
        assert!(scry);
        assert_eq!(zone(&g, ring) == Zone::Hand, bounce);
    }
}

// ---- ecl ----

/// Taps `n` untapped lands named `land` for `color`.
fn tap(g: &mut Game, land: &str, n: usize, color: u8) {
    for _ in 0..n {
        let l = named(g, 0, land)
            .into_iter()
            .find(|&l| !g.obj(l).tapped)
            .expect("an untapped land");
        act(g, Action::TapForMana(l, color));
    }
}

#[test]
fn keyword_only_cards_were_already_supported() {
    let mut g = game2();
    supported("Mugato");
    supported("Large Bear");
    let m = put(&mut g, 0, "Mugato");
    let b = put(&mut g, 0, "Large Bear");
    let (m, b) = (g.keywords(m), g.keywords(b));
    assert!(m.has(Keywords::REACH) && m.has(Keywords::VIGILANCE) && m.has(Keywords::DEATHTOUCH));
    assert!(b.has(Keywords::REACH) && b.has(Keywords::TRAMPLE) && b.has(Keywords::HASTE));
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
fn esgaroth_garrison_counts_creatures_and_recruits() {
    for (card, soldiers) in [("Llanowar Elves", 1), ("Island", 0)] {
        let mut g = game2();
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 1, "Grizzly Bears");
        let x = hand(&mut g, 0, card);
        let c = hand(&mut g, 0, "Esgaroth Garrison");
        let h = hand_len(&g, 0);
        cast_with(&mut g, c, want(vec![Action::Pick(x)]));
        assert_eq!(zone(&g, x), Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), h - 1, "cast one, drew one, discarded one");
        assert_eq!(tokens(&g, 0, "Human Soldier").len(), soldiers);
        assert_eq!(pt(&g, c), (2 + soldiers as i32, 5));
        if soldiers == 1 {
            let t = token_of(&g, 0, "Human Soldier");
            assert_eq!(looks(&g, t), (1, 1, [true, false, false, false, false]));
        }
    }
}

#[test]
fn ooze_spill_counters_and_leaves_a_mutagen() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Ooze Spill");
    turn_of(&mut g, 4, 1);
    let x = hand(&mut g, 1, "Serra Angel");
    act(&mut g, Action::Cast(x));
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    cast_with(&mut g, c, pick(vec![Target::Object(x)]));
    assert_eq!(zone(&g, x), Zone::Graveyard);
    let m = token_of(&g, 0, "Mutagen");
    assert!(g.types_of(m).artifact && !g.types_of(m).creature);
}

#[test]
fn baxter_stockman_arms_an_artifact_creature() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Baxter Stockman");
    cast_with(&mut g, c, first);
    let r = token_of(&g, 0, "Robot");
    assert_eq!(looks(&g, r), (1, 1, [false; 5]));
    let o = put(&mut g, 0, "Ornithopter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Ornithopter");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::BeginCombat);
    let l = object_targets(&g);
    assert!(l.contains(&r) && l.contains(&o));
    assert!(!l.contains(&bears) && !l.contains(&ring) && !l.contains(&theirs));
    run(&mut g, pick(vec![Target::Object(r)]));
    let both = Keywords::FIRST_STRIKE.with(Keywords::VIGILANCE);
    assert_eq!(pt(&g, r), (4, 1));
    assert!(g.keywords(r).has(both));
    play_to(&mut g, 4, 1);
    assert_eq!(pt(&g, r), (1, 1));
    assert!(!g.keywords(r).has(Keywords::FIRST_STRIKE) && !g.keywords(r).has(Keywords::VIGILANCE));
}

// ---- Token lane T4 ----

#[test]
fn kwia_vigorbloom_makes_one_lotus_each_turn() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kwia Vigorbloom");
    let kw = Keywords::FLYING
        .with(Keywords::VIGILANCE)
        .with(Keywords::LIFELINK);
    assert!(g.keywords(k).has(kw) && g.def_of(k).ward.is_some());
    gain_three(&mut g);
    let l = token_of(&g, 0, "Lotus");
    let t = g.types_of(l);
    assert!(t.artifact && !t.creature && g.def_of(l).subtypes.is_empty());
    gain_three(&mut g);
    assert_eq!(tokens(&g, 0, "Lotus").len(), 1, "once each turn");
    play_to(&mut g, 4, 1);
    play_to(&mut g, 5, 0);
    assert_eq!(tokens(&g, 0, "Lotus").len(), 1);
    gain_three(&mut g);
    assert_eq!(tokens(&g, 0, "Lotus").len(), 2);
    // Its own lifelink gains life as well.
    let mut g = game2();
    let k = put(&mut g, 0, "Kwia Vigorbloom");
    attack(&mut g, &[k], 1, first);
    to_main2(&mut g, first);
    assert_eq!(life(&g), vec![46, 34]);
    token_of(&g, 0, "Lotus");
}

#[test]
fn ka_zar_plays_lands_from_the_top_and_zabu_grows() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Ka-Zar of the Savage Land");
    cast_with(&mut g, c, first);
    let z = token_of(&g, 0, "Zabu");
    assert_eq!(looks(&g, z), (2, 2, [false, false, false, false, true]));
    assert!(g.types_of(z).legendary && g.has_subtype(z, "Cat"));
    let land = g.add_card(0, cid("Forest"), Zone::Library);
    let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    assert!(!can(&g, Action::PlayLand(land)), "it isn't on top");
    assert!(!can(&g, Action::Cast(elf)), "lands only");
    g.players[0].library.pop();
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(zone(&g, land), Zone::Battlefield);
    assert_eq!(pt(&g, z), (3, 3));
}

#[test]
fn borough_backup_makes_two_heroes_or_landcycles() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Borough Backup");
    cast_with(&mut g, c, first);
    let h = tokens(&g, 0, "Hero");
    assert_eq!(h.len(), 2);
    for x in h {
        assert_eq!(looks(&g, x), (3, 2, [true, false, false, false, false]));
        assert!(g.keywords(x).has(Keywords::VIGILANCE));
    }
    let mut g = game2();
    let c = hand(&mut g, 0, "Borough Backup");
    landcycle(&mut g, c, 0, "Island");
}

#[test]
fn kwia_vigorbloom_wards_for_two_mana() {
    for pay in [true, false] {
        let mut g = game2();
        let k = put(&mut g, 0, "Kwia Vigorbloom");
        turn_of(&mut g, 4, 1);
        let m = hand(&mut g, 1, "Murder");
        let lands = untapped_lands(&g, 1);
        let mut asked = 0;
        cast_with(&mut g, m, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                return at(k);
            }
            assert_eq!(g.pending, Pending::Decide(1), "Murder's controller");
            asked += 1;
            if pay {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!(asked, 1);
        let spent = lands - untapped_lands(&g, 1);
        assert_eq!(
            spent,
            if pay { 5 } else { 3 },
            "Murder's {{1}}{{B}}{{B}}, and ward {{2}}"
        );
        let left = if pay { Zone::Graveyard } else { Zone::Battlefield };
        assert_eq!(zone(&g, k), left);
        assert_eq!(zone(&g, m), Zone::Graveyard);
        assert_eq!(life(&g), vec![40, 40]);
    }
}
