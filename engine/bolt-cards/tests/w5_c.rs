//! Cards push 5, lane C. Scripts in src/scripts/w5_c.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Passes until attackers are declared, then attacks `q` with `attackers` and resolves the attack
/// triggers with `f`. Still in the declare attackers step.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn cast_x(g: &mut Game, card: ObjId, x: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    run(g, f);
}

/// Activates `id`'s ability `n`, answering with `f`, and resolves it.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn put_n(g: &mut Game, p: usize, name: &str, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, p, name)).collect()
}

fn graveyard_n(g: &mut Game, p: usize, name: &str, n: usize) {
    for _ in 0..n {
        graveyard(g, p, name);
    }
}

fn hn(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

/// Casts `name` from player 0's hand with `f` answering; the card.
fn play(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

/// Every seat's life moved by this much from 40.
fn moved(g: &Game) -> Vec<i32> {
    life(g).into_iter().map(|l| l - 40).collect()
}

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn libs(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|q| g.players[q].library.len()).collect()
}

/// Passes priority until the stack is empty, choosing `targets` (players) at each target decision.
fn resolve_players(g: &mut Game, targets: &[usize]) {
    for _ in 0..200 {
        match g.pending {
            Pending::ChooseTarget(_) => {
                let next = targets
                    .iter()
                    .map(|&q| Action::Target(Target::Player(q)))
                    .find(|a| g.legal_actions().contains(a));
                act(g, next.unwrap_or(Action::No));
            }
            Pending::Priority(_) if g.items.is_empty() && g.triggered.is_empty() => return,
            _ => {
                act(g, Action::PassPriority);
            }
        }
    }
    panic!("didn't resolve: {:?}", g.pending);
}

#[test]
fn every_lane_w5_c_card_is_supported() {
    let missing: Vec<&&str> = bolt_cards::scripts::W5_C_SCRIPTED
        .iter()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    // Supported already, from its keyword line alone (undying):
    supported("Butcher Ghoul");
    // Parked:
    // Apothecary White: [count][cost] a Food per player being attacked; "Tap X untapped Foods" cost
    // Bilbo, Unexpected Adventurer: [other] evasion from power 3+ blockers for itself alone; combat damage "to a player or battle"
    // Molten Duplication: [copy] token copy "except it's an artifact in addition" (CopyToken has no added card type)
    // Worldfire: [other] exile all permanents, hands and graveyards; life totals become 1
    // Larval Scoutlander: [branch] "you may sacrifice a land or Lander. If you do, ..."
    // Mindless Conscription: [keyword-trigger] "whenever you draw your third card each turn"
    // Vraska Joins Up: [counters][keyword-trigger] deathtouch counter on each creature you control; a legendary creature you control deals combat damage
    // Trickster's Elk: [other] bestow Aura that makes the creature lose all abilities and become a 3/3 green Elk
    // Roiling Vortex: [multiplayer] "whenever a player casts a spell" with no mana spent (only opponents' exists); opponents can't gain life this turn
    // Reckoner Bankbuster // Reckoner Bankbuster: [branch][needs:token=Pilot, 1/1 colorless creature with "This token crews Vehicles as though its power were 2 greater."] "then if there are no charge counters"
    // Sorin Markov: [other] life total becomes 10; control target player's next turn
    // Queen Allenal of Ruadach: [other] the extra Soldier only when creature tokens are created (tokens_plus_one is any token)
    // Sunderflock: [cost] costs {X} less, X the greatest mana value among your Elementals
    // Summer Bloom: [other] up to three additional lands this turn (only ExtraLandsThisTurnX exists)
    // Ardyn, the Usurper: [copy] token copy that's a 5/5 black Demon
    // Gleaming Bastion: [other] as Hidden Lair
    // Pick Your Poison: [other] each opponent sacrifices an artifact / an enchantment / a creature with flying
    // Jin Sakai, Ghost of Tsushima: [multiplayer] "attacks a player, if no other creatures are attacking that player"
    // Ethereal Haze: [other] prevent all damage dealt by creatures this turn
    // Dr. Beverly Crusher: [other] life-gain triggers trigger an additional time
    // Goblin Rabblemaster: [other] other Goblins attack each combat if able; +1/+0 per other attacking Goblin
    // Dúnedain Rangers: [branch] "if you don't control a Ring-bearer"
    // Dark Matter Manipulator: [count] +2/+0 for every seven cards in your graveyard
    // Judith, the Scourge Diva: [keyword-trigger] "a nontoken creature you control dies", itself included
    // Thorin, Company's Leader: [other] combat damage "to a player or battle"
    // Thorin Oakenshield: [keyword-trigger] storied / enduring story
    // Thranduil the Strategist: [other] other Elves gain a mana ability
    // Thunderblust: [counters] trample while it has a -1/-1 counter
    // Training Compound: [other] as Hidden Lair
    // Vivi's Persistence: [zone-cast][needs:token=Wizard, 0/1 black creature with "Whenever you cast a noncreature spell, this token deals 1 damage to each opponent."] return from graveyard when your commander enters or attacks
    // Bloodsoaked Insight // Sanguine Morass: [cost][zone-cast] cost per life opponents lost; play exiled cards until your next turn
    // Power Artifact: [cost] enchanted artifact's activated abilities cost {2} less (not below one)
    // Soul Diviner: [counters] remove a counter of any kind from a permanent as a cost
    // Dwalin, Weaponmaster: [counters] hone counters on Equipment
    // Gather the Townsfolk: [branch] fateful hour
    // Loki, Lord of Misrule: [copy] your other creatures become copies until end of turn
    // Virtue of Knowledge // Vantress Visions: [copy] entering-triggers trigger again; adventure copies an activated/triggered ability
    // Blood Sun: [other] all lands lose all abilities except mana abilities
    // Rise of the Deathbringer: [count] "lose life equal to the number of cards drawn this way" needs the cards really drawn this resolution (a short library draws fewer); W3cA has no per-resolution draw count and its Sum clamps negative terms, so "drawn after less drawn before" can't be written
    // Thomil, the Destroyer: [branch][needs:token=Lord of the Pit, 7/7 black Demon creature with flying, trample and "At the beginning of your upkeep, sacrifice another creature. If you can't, this token deals 7 damage to you."] 0 ability's "you may sacrifice a creature. If you do, add {B}{B}{B}"
    // Polymorph: [other] the destroyed creature's controller reveals until a creature card, puts it onto the battlefield, shuffles the rest in
    // Lyra, Tolarian Archangel: [count][needs:token=3/3 blue Angel creature with flying] "if you've drawn three or more cards this turn" end-step condition; activated grant of a combat-damage draw trigger
    // Mastermind's Acquisition: [other] "a card you own from outside the game"
    // Arguel's Blood Fast // Temple of Aclazotz: [branch] "if you have 5 or less life, you may transform"; back sacrifice-for-toughness life
    // Foggy Swamp Visions: [cost][copy] waterbend X; token copies of X exiled cards
    // Sméagol, Helpful Guide: [other] target opponent reveals until a land, you get it tapped, rest to their graveyard
    // Virtue of Strength // Garenbrig Growth: [other] tripling only basic lands' mana (Nyxbloom's flag is every permanent)
    // Skemfar Avenger: [keyword-trigger] "another nontoken Elf or Berserker you control dies"
    // Inside Information: [zone-cast][cost] play exiled cards this turn, paying life equal to mana value instead
    // Edgar, Charmed Groom // Edgar Markov's Coffin: [counters] bloodline counters and the Coffin's transform back
    // Icy Reception: [other] "creature or legendary spell" target filter
    // Minas Morgul, Dark Fortress // Minas Morgul, Dark Fortress: [counters] shadow counters granting shadow and Wraith type
    // Solitary Confinement: [branch][other] "sacrifice unless you discard a card"; you have shroud
    // Swashbuckler's Whip: [other] Equipment granting activated abilities (tap target, discover 10)
    // Lich's Mastery: [other] exile a permanent or card per life lost; draw per life gained
    // Ant-Man, Colony Commander: [keyword-trigger] "whenever you put a +1/+1 counter on a creature" (any creature), once each turn
    // Kaya, Intangible Slayer: [copy] -3 token copy that's a 1/1 white Spirit with flying; opponents' optional scry
    // Grindstone: [other] repeat milling while two milled cards share a colour
    // Gravebreaker Lamia: [cost] spells you cast from your graveyard cost {1} less
    // Primal Amulet // Primal Wellspring: [counters][copy] charge-counter transform; Wellspring's copy of the spell its mana cast
    // Karn, Legacy Reforged: [other] upkeep {C} per artifact, artifact-only and kept between steps
    // Eradicator Valkyrie: [keyword-trigger][other] hexproof from planeswalkers; boast
    // Iymrith, Desert Doom: [other] ward {4} only while untapped
    // Elvish Guidance: [count] enchanted land adds an extra {G} per Elf on the battlefield
    // Hidden Lair: [other] coloured mana ability "only if this land entered this turn or if you control a basic land"
    // Braids, Conjurer Adept: [multiplayer] each player's upkeep, that player may put an artifact, creature or land from hand
    // Berserk: [other] "cast only before the combat damage step"; destroy at end step if it attacked
    // Preacher of the Schism: [multiplayer] "attacks the player with the most life" per defending player; "while you have the most life"
    // Nissa, Vital Force: [other] land becomes a 5/5 Elemental until your next turn
    // Soul Immolation: [cost][counters] blight X, capped by greatest toughness
    // Call to the Grave: [other] each player's upkeep sacrifices a non-Zombie creature; end-step self-sacrifice if no creatures
    // Thryx, the Sudden Storm: [cost] mana value 5+ spells cost {1} less and can't be countered
    // Cut of the Profits: [cost] casualty on an X spell (X spells skip the extra-cost cast modes)
    // Kozilek, the Broken Reality: [other] manifest from hands; draw per manifested card
    // Cerulean Wisps: [other] "becomes blue until end of turn"
    // Broodguard Elite: [counters][zone-cast] move its counters on leaving; warp
    // Omnipresence: [zone-cast] free casts by mana value at most your creature count
    // Ashes of the Abhorrent: [other] no casting from graveyards / activating abilities of cards in graveyards (the existing cage also stops libraries)
}

#[test]
fn carnivorous_cultivator_enroots_and_regrows_a_land() {
    let mut g = game2();
    let c = play(&mut g, "Carnivorous Cultivator // Enroot", first);
    assert!(g.is_prepared(c), "enters prepared");
    let yard = g.players[0].graveyard.len();
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert_eq!(
        g.players[0].graveyard.len(),
        yard + 1,
        "a land searched into the graveyard"
    );
    let land = *g.players[0].graveyard.last().unwrap();
    assert!(g.def_of(land).types.land);

    let mut g = game2();
    let c = put(&mut g, 0, "Carnivorous Cultivator // Enroot");
    let forest = graveyard(&mut g, 0, "Forest");
    graveyard(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[c], 1, first);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(life(&g), vec![40, 38]);
    assert_eq!(zone(&g, forest), Zone::Hand);

    // Four seats, attacking the non-adjacent opponent.
    let mut g = multi(4);
    let c = put(&mut g, 0, "Carnivorous Cultivator // Enroot");
    let forest = graveyard(&mut g, 0, "Forest");
    attack(&mut g, &[c], 2, first);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(moved(&g), vec![0, 0, -2, 0]);
    assert_eq!(zone(&g, forest), Zone::Hand);
}

#[test]
fn krang_costs_less_fills_to_four_and_grows_with_other_artifacts() {
    let mut g = game2();
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Mind Stone");
    g.players[0].hand.clear();
    let k = hand(&mut g, 0, "Krang, Master Mind");
    assert_eq!(
        g.def_of(k).reduction,
        Some(bolt_core::Reduction::PerArtifactYouControl)
    );
    cast_with(&mut g, k, first);
    assert_eq!(hn(&g, 0), 4, "drew four");
    assert_eq!(pt(&g, k), (3, 4), "two other artifacts");
    put(&mut g, 0, "Ornithopter");
    assert_eq!(pt(&g, k), (4, 4));
}

#[test]
fn metallic_rebuke_improvises_and_counters_unless_paid() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Memnite");
    put(&mut g, 0, "Ornithopter");
    let bear = hand(&mut g, 0, "Ornithopter");
    act(&mut g, Action::Cast(bear));
    let r = hand(&mut g, 0, "Metallic Rebuke");
    assert!(
        g.legal_actions().contains(&Action::Cast(r)),
        "one Island and two artifacts pay {{2}}{{U}}"
    );
    act(&mut g, Action::Cast(r));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(bear))) {
            Action::Target(obj(bear))
        } else if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!(
        zone(&g, bear),
        Zone::Graveyard,
        "countered: nothing left to pay with"
    );
}

#[test]
fn jace_memory_adept_mills_the_chosen_player_at_four_seats() {
    let mut g = game_n(4);
    let j = play(&mut g, "Jace, Memory Adept", first);
    let (h, before) = (hn(&g, 0), libs(&g));
    act(&mut g, Action::Loyalty(j, 0));
    resolve_players(&mut g, &[2]);
    assert_eq!(hn(&g, 0), h + 1);
    assert_eq!(libs(&g), vec![before[0] - 1, before[1], before[2] - 1, before[3]]);

    let mut g = game_n(4);
    let j = play(&mut g, "Jace, Memory Adept", first);
    let before = libs(&g);
    act(&mut g, Action::Loyalty(j, 1));
    resolve_players(&mut g, &[2]);
    assert_eq!(libs(&g), vec![before[0], before[1], before[2] - 10, before[3]]);

    let mut g = game_n(4);
    let j = play(&mut g, "Jace, Memory Adept", first);
    g.objects[j.0 as usize].loyalty = 7;
    let before = libs(&g);
    act(&mut g, Action::Loyalty(j, 2));
    resolve_players(&mut g, &[0, 2]);
    assert_eq!(
        libs(&g),
        vec![before[0] - 20, before[1], before[2] - 20, before[3]]
    );
}

#[test]
fn hidden_courtyard_enters_tapped_and_discovers_four() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Hidden Courtyard");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    let mut g = game2();
    let l = put(&mut g, 0, "Hidden Courtyard");
    let bears = top(&mut g, 0, "Grizzly Bears");
    activate(&mut g, l, 0, yes_or_first);
    assert_eq!(zone(&g, l), Zone::Graveyard);
    assert_ne!(zone(&g, bears), Zone::Library, "discovered");
}

#[test]
fn germinate_recruits_makes_a_cadet_per_life_gained() {
    let mut g = game2();
    g.life_gained_this_turn[0] = 3;
    play(&mut g, "Germinate Recruits", first);
    let cadets = tokens(&g, 0, "Cadet");
    assert_eq!(cadets.len(), 3);
    assert_eq!(pt(&g, cadets[0]), (2, 2));
    assert!(g.def_of(cadets[0]).subtypes.iter().any(|s| s == "Wizard"));
}

#[test]
fn mona_lisa_makes_a_mutagen_whenever_any_player_casts_a_creature_spell() {
    let mut g = game_n(4);
    put(&mut g, 0, "Mona Lisa, Ever Adaptable");
    play(&mut g, "Grizzly Bears", first);
    assert_eq!(tokens(&g, 0, "Mutagen").len(), 1);
    play(&mut g, "Divination", first);
    assert_eq!(tokens(&g, 0, "Mutagen").len(), 1, "not a creature spell");
    turn_of(&mut g, 5, 2);
    let b = hand(&mut g, 2, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(
        tokens(&g, 0, "Mutagen").len(),
        2,
        "a non-adjacent opponent's creature spell"
    );
    assert!(tokens(&g, 2, "Mutagen").is_empty());
    let m = tokens(&g, 0, "Mutagen")[0];
    assert!(g.types_of(m).artifact && !g.types_of(m).creature);
}

#[test]
fn peggy_carter_makes_a_lone_attacker_indestructible() {
    let mut g = game2();
    let p = put(&mut g, 0, "Peggy Carter, Secret Agent");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[b], 1, first);
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(p).has(Keywords::INDESTRUCTIBLE));

    let mut g = game2();
    put(&mut g, 0, "Peggy Carter, Secret Agent");
    let b = put(&mut g, 0, "Grizzly Bears");
    let l = put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[b, l], 1, first);
    assert!(!g.keywords(b).has(Keywords::INDESTRUCTIBLE) && !g.keywords(l).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn flame_rift_hits_every_player_at_four_seats() {
    let mut g = game_n(4);
    play(&mut g, "Flame Rift", first);
    assert_eq!(moved(&g), vec![-4, -4, -4, -4]);
}

#[test]
fn ancestral_reminiscence_draws_three_then_discards_one() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Ancestral Reminiscence");
    let (h, y) = (hn(&g, 0), g.players[0].graveyard.len());
    cast_with(&mut g, c, first);
    assert_eq!(hn(&g, 0), h - 1 + 3 - 1);
    assert_eq!(g.players[0].graveyard.len(), y + 2, "the spell and the discard");
}

#[test]
fn reckless_barbarian_sacrifices_for_two_red() {
    let mut g = game_with(2, 0);
    let r = put(&mut g, 0, "Reckless Barbarian");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    assert!(g.legal_actions().contains(&Action::Cast(bolt)));
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(zone(&g, r), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 37]);
}

#[test]
fn patron_of_the_arts_makes_treasure_on_entering_and_dying() {
    let mut g = game2();
    let p = play(&mut g, "Patron of the Arts", first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(p)]));
    assert_eq!(zone(&g, p), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn man_o_war_bounces_a_creature() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Serra Angel");
    play(&mut g, "Man-o'-War", pick(vec![obj(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Hand);
}

#[test]
fn tunneling_geopede_pings_each_opponent_on_landfall() {
    let mut g = game_n(4);
    put(&mut g, 0, "Tunneling Geopede");
    let l = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(moved(&g), vec![0, -1, -1, -1]);
}

#[test]
fn auriok_salvagers_returns_only_cheap_artifact_cards() {
    let mut g = game2();
    let a = put(&mut g, 0, "Auriok Salvagers");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Activate(a, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&ring) && !offered.contains(&stone));
    run(&mut g, pick(vec![obj(ring)]));
    assert_eq!(zone(&g, ring), Zone::Hand);
}

#[test]
fn summon_titan_mills_returns_lands_and_pumps_another_creature() {
    let mut g = game2();
    let t = play(&mut g, "Summon: Titan", first);
    assert_eq!(g.players[0].graveyard.len(), 5, "chapter I milled five");
    assert!(g.keywords(t).has(Keywords::REACH) && g.keywords(t).has(Keywords::TRAMPLE));
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let before = lands(&g);
    turn_of(&mut g, 5, 0);
    assert!(
        g.players[0].graveyard.is_empty(),
        "chapter II returned the milled Plains"
    );
    assert!(
        lands(&g) >= before + 5,
        "the five milled (and any cleanup discard)"
    );
    let b = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 7, 0);
    let x = lands(&g) as i32;
    assert_eq!(pt(&g, b), (2 + x, 2 + x));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    assert_eq!(zone(&g, t), Zone::Graveyard, "sacrificed after III");
}

#[test]
fn keen_sense_draws_when_the_creature_hits_an_opponent() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    play(&mut g, "Keen Sense", pick(vec![obj(b)]));
    let h = hn(&g, 0);
    attack(&mut g, &[b], 1, first);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
    assert_eq!(life(&g), vec![40, 38]);
    assert_eq!(hn(&g, 0), h + 1);
}

#[test]
fn keen_sense_draws_for_a_far_opponent_but_not_for_damage_to_you_at_four_seats() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Grizzly Bears");
    play(&mut g, "Keen Sense", pick(vec![obj(b)]));
    let h = hn(&g, 0);
    attack(&mut g, &[b], 2, yes_or_first);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(hn(&g, 0), h + 1, "seat 2 is an opponent");

    // Your Keen Sense on seat 2's creature: it hitting you is not damage to an opponent.
    let theirs = put(&mut g, 2, "Grizzly Bears");
    play(&mut g, "Keen Sense", pick(vec![obj(theirs)]));
    turn_of(&mut g, 5, 2);
    let h = hn(&g, 0);
    attack(&mut g, &[theirs], 0, yes_or_first);
    let mut guard = 0;
    while !(g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g), vec![38, 40, 38, 40]);
    assert_eq!(hn(&g, 0), h, "you aren't your own opponent");
}

#[test]
fn insidious_fungus_picks_a_mode_as_it_sacrifices() {
    let mut g = game2();
    let f = put(&mut g, 0, "Insidious Fungus");
    let ring = put(&mut g, 1, "Sol Ring");
    activate(&mut g, f, 0, pick(vec![obj(ring)]));
    assert_eq!((zone(&g, f), zone(&g, ring)), (Zone::Graveyard, Zone::Graveyard));

    let mut g = game2();
    let f = put(&mut g, 0, "Insidious Fungus");
    let forest = hand(&mut g, 0, "Forest");
    let h = hn(&g, 0);
    activate(&mut g, f, 2, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(forest)) {
            Action::Pick(forest)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(zone(&g, forest), Zone::Battlefield);
    assert!(g.obj(forest).tapped);
    assert_eq!(hn(&g, 0), h, "drew one, put one");
}

#[test]
fn phylath_makes_plants_per_basic_and_grows_one_on_landfall() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Command Tower");
    play(&mut g, "Phylath, World Sculptor", first);
    let plants = tokens(&g, 0, "Plant");
    assert_eq!(plants.len(), 5, "five basics, not the Command Tower");
    assert_eq!(pt(&g, plants[0]), (0, 1));
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, pick(vec![obj(plants[2])]));
    assert_eq!(pt(&g, plants[2]), (4, 5));
}

#[test]
fn steel_seraph_prototypes_and_grants_the_chosen_keyword() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Steel Seraph");
    assert!(
        g.legal_actions().contains(&Action::CastAlternative(s))
            || g.legal_actions().contains(&Action::Cast(s))
    );
    let b = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Steel Seraph");
    begin_combat(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(2)) {
            Action::Mode(2)
        } else if l.contains(&Action::Target(obj(b))) {
            Action::Target(obj(b))
        } else {
            l[0]
        }
    });
    assert!(g.keywords(b).has(Keywords::LIFELINK));
    assert!(!g.keywords(b).has(Keywords::FLYING));
}

fn begin_combat(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    while g.step != Step::BeginCombat {
        act(g, Action::PassPriority);
    }
    run(g, f);
}

#[test]
fn monica_rambeau_transforms_and_photon_grows_the_others_on_noncreature_spells() {
    let mut g = game2();
    let m = put(&mut g, 0, "Monica Rambeau // Photon, Living Light");
    let b = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, m, 0, first);
    assert_eq!(g.def_of(m).name, "Photon, Living Light");
    assert!(g.keywords(m).has(Keywords::HEXPROOF));
    assert!(g.keywords(m).has(Keywords::FLYING));
    play(&mut g, "Divination", first);
    assert_eq!(counters(&g, b), 1);
    assert_eq!(pt(&g, m), (5, 5), "prowess");
    assert_eq!(counters(&g, m), 0, "each other creature");
}
