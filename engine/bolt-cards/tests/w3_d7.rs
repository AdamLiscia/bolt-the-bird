//! Cards push 3, desktop lane D7. Scripts in src/scripts/w3_d7.rs. Helpers copied from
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

/// The start of seat `q`'s turn `turn`, played through so cleanup steps happen.
fn begin_turn(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active) == (turn, q)
    });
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    g.players[p].library.retain(|&x| x != c);
    g.players[p].library.push(c);
    c
}

/// Attacks with `who`, unblocked, and goes to the second main phase; `f` answers the choices.
fn connect(g: &mut Game, who: &[ObjId], mut f: impl FnMut(&Game) -> Action) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &a in who {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

#[test]
fn every_lane_w3_d7_card_is_supported() {
    // Parked, with what each is missing:
    // Tidus, Yuna's Guardian: nothing keeps the second target creature different from the first; no batched "creatures with counters deal combat damage" trigger.
    // Dodgy Jalopy: no power scale on the greatest mana value among your creatures; no scavenge.
    // The Eleventh Doctor: no "exile a card from your hand with time counters equal to its mana value and give it suspend".
    // The Master, Gallifrey's End: no "dying nontoken artifact creature" exile-then-villainous-choice (4 life or a copy token).
    // Branch of Vitu-Ghazi: no two mana of one chosen color that stays through steps and phases.
    // Galazeth Prismari: no grant to your artifacts of an any-color mana ability restricted to instants and sorceries.
    // Geometric Nexus: no "remove all charge counters" cost giving X, and no counters equal to the cast spell's mana value.
    // Eye of Duskmantle: cards surveilled this turn aren't tracked, nor cast from the graveyard for life.
    // Varina, Lich Queen: no "discard that many, gain that much life" after an attack count; no "exile two cards from your graveyard" cost.
    // Lily Bowen, Raging Grandma: no "double its counters, or remove all but one and gain life" by its power.
    // Ravenous Slime: the exile-instead-of-dying replacement puts no counters (that creature's power) on the source.
    // Loyal Retainers: `legendary_only` isn't checked for graveyard targets.
    // Izzet Generatorium: no "that many plus one" energy replacement; energy paid or lost this turn isn't tracked.
    // Gluttonous Troll: no "sacrifice another nonland permanent" cost where the player names it.
    // Martok, Hero of the Empire: no "up to X targets" with X the opponents attacked this turn.
    // Gorma, the Gullet: no enters-with-counters per creature that died under your control this turn.
    // Ancient Stirrings: no colorless-card `Pick` for a look at the top cards.
    // Neyam Shai Murad: no exchange of graveyard cards with the damaged player (they return one, then choose one of yours).
    // Arvinox, the Mind Flail: permanents you control but don't own aren't counted; no bottom-card face-down exile you may cast from.
    // Become the Pilot: no "can't be blocked unless it's attacking its owner".
    // The Guardian of Forever: no nontoken restriction on the sacrifice cost, nor that card's return to its owner at the next end step.
    // Trial of a Time Lord: no innocent-or-guilty vote that bottoms the cards exiled with the source.
    // Foreboding Steamboat: no "each player chooses two nontoken, non-Vehicle creatures" exile until the source leaves.
    // Belt of Giant Strength: no equip cost reduced by the target's power.
    // Helbrute: no graveyard cast by exiling another creature card.
    // Be'lakor, the Dark Master: "another [subtype] you control enters" doesn't carry the entering permanent, and `SubtypeYouControlEnters`, which does, also triggers on Be'lakor itself.
    // Kefnet the Mindful: no "can't attack or block unless you have seven or more cards in hand".
    // Titans' Vanguard: no +1/+1 counter on each colorless creature you control.
    // Rooting Moloch: no "card with a cycling ability" target filter.
    // HELIOS One: no "Pay X {E}" cost with a target of mana value X.
    // Reinterpret: the free cast from hand can't be limited by the countered spell's mana value.
    // Mandate of Peace: no "end the combat phase".
    // Manascape Refractor: no "has all activated abilities of all lands on the battlefield".
    // Sanctum of Eternity: no "commander you own" target filter (`commander_unless_sorcery_timing` lets any creature through in your main phase).
    // Overclocked Electromancer: no "you may pay {E}" on a trigger, and excess damage to the creature isn't given to the trigger.
    // Concord with the Kami: no "if you control an enchanted creature" or "an equipped creature" effect gate, and no target with a counter of any kind.
    // Council of Reeds: `no_legend_rule` covers all your permanents, not only creatures.
    // U.S.S. Stargazer, Here and There: no attacking token exiled at end of combat; token needed: "Spacecraft Illusion", colorless Spacecraft Illusion artifact creature 4/3, flying.
    // Amy Pond: no removal of time counters from a suspended card equal to the damage.
    // Arahbo, Roar of the World: no eminence trigger at the beginning of combat, and no pay-to-pump of an attacking Cat by its power.
    // Dreamtail Heron: no mutate.
    // Game Over: no cost reduction for a player at half their starting life or less.
    // Balan, Wandering Knight: no "two or more Equipment attached" condition, and no "attach all Equipment you control".
    // Slinn Voda, the Rising Deep: no "return all creatures except [subtypes]".
    // Jenny Flint: no training, and nothing keeps the sacrifice trigger to one for a permanent that is both a Clue and a Food.
    // Undead Alchemist: no mill instead of Zombie combat damage, and no trigger on a creature card milled by an opponent.
    // Foot Chopper: token needed: "Ninja", black Ninja creature 1/1; also no "sacrifice equipped creature, draw its power".
    // Expel the Interlopers: no number chosen as the spell resolves.
    // Scrabbling Claws: no "target player exiles a card from their graveyard" of that player's choice.
    // Biogenic Ooze: token needed: "Ooze", green Ooze creature 2/2.
    // Genestealer Patriarch: no infection counters.
    // Eight-and-a-Half-Tails: no "becomes white until end of turn" for a target spell or permanent.
    // Strata Scythe: no library search that imprints a land, nor a scale on lands with that name.
    // Ray of Command: no "when you lose control of the creature, tap it".
    // Uyo, Silent Prophet: no "return two lands you control" cost (only one).
    // Double Vision: no "first instant or sorcery spell each turn" trigger.
    // Shielding Plax: hexproof on the enchanted creature protects from its controller's opponents, not from the Aura controller's opponents.
    // Kaima, the Fractured Calm: no goad of creatures enchanted by your Auras, nor a count of those goaded.
    // Strength of the Tajuru: {X} and multikicker can't both be chosen for one cast.
    // Earth-Cult Elemental: no d20 results table with sacrifices.
    // Mishra, Eminent One: no copy token renamed Mishra's Warform that is also a 4/4 Construct artifact creature.
    // Heart-Shaped Herb: no "prevent 1 of that damage" from opponents' sources, nor the sacrifice-and-return with counters.
    // Vengeful Regrowth: token needed: "Plant Warrior", green Plant Warrior creature 4/2, reach; also no count of the cards returned.
    // Zndrsplt's Judgment: friend or foe exists only for Khorvath's Fury.
    // Szarel, Genesis Shepherd: no +1/+1 counters on a target equal to the source's power.
    // Grave Scrabbler: no "if its madness cost was paid" condition.
    // Ashad, the Lone Cyberman: no casualty grant to the first nonlegendary artifact spell each turn.
    // Janice Rand, Essential Aide: the "commander enters or attacks" trigger doesn't carry that commander.
    // Ring of Valkas: no "if equipped creature is red" gate on an effect, nor a counter on the equipped creature by its upkeep trigger.
    // Gatewatch Beacon: no move of a loyalty counter from the source onto the entering planeswalker.
    // Inferno Project: no enters-with-counters equal to a total mana value in your graveyard.
    // Repeated Reverberation: no "when you next cast or activate" that also covers loyalty abilities and copies twice.
    // Archipelagore: no mutate.
    // Feral Ghoul: rad counters are a fixed number, not the source's power.
    // Aetherwind Basker: no energy for each creature you control.
    // Unstable Molecule Suit: needs a commander target for "Equip commander" — the engine picks which
    // of your two commanders gets it.
    for name in bolt_cards::scripts::W3_D7_SCRIPTED {
        supported(name);
    }
}

#[test]
fn lorescale_coatl_grows_with_each_card_drawn() {
    let mut g = game2();
    let c = put(&mut g, 0, "Lorescale Coatl");
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(g.obj(c).counters, 2);
    let d = hand(&mut g, 1, "Divination");
    turn_of(&mut g, 4, 1);
    let before = g.obj(c).counters;
    cast_with(&mut g, d, first);
    assert_eq!(g.obj(c).counters, before, "an opponent's draws don't count");
}

#[test]
fn underworld_coinsmith_gains_on_enchantments_and_drains() {
    let mut g = game2();
    let u = hand(&mut g, 0, "Underworld Coinsmith");
    cast_with(&mut g, u, first);
    assert_eq!(life(&g), [41, 40], "itself");
    let r = hand(&mut g, 0, "Rancor");
    cast_with(&mut g, r, pick(vec![Target::Object(u)]));
    assert_eq!(life(&g), [42, 40]);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g), [42, 40], "not an enchantment");
    act(&mut g, Action::Activate(u, 0));
    settle(&mut g);
    assert_eq!(life(&g), [41, 39]);
}

#[test]
fn evolution_charm_finds_a_basic_returns_a_creature_or_gives_flying() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Evolution Charm");
    let n = hand_len(&g, 0);
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.def_of(*g.players[0].hand.last().unwrap()).name, "Plains");

    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Evolution Charm");
    act(&mut g, Action::CastModal(c, 1));
    assert!(!can(&g, Action::Target(obj(bolt))) && !can(&g, Action::Target(obj(theirs))));
    run(&mut g, pick(vec![obj(dead)]));
    assert_eq!(g.obj(dead).zone, Zone::Hand);

    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Evolution Charm");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, pick(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::FLYING));
    advance(&mut g, |g| g.active == 1);
    assert!(!g.keywords(b).has(Keywords::FLYING));
}

#[test]
fn krosan_warchief_discounts_beasts_and_regenerates_one() {
    let mut g = game_with(2, 1); // five lands: an Affectionate Indrik costs six
    let c = hand(&mut g, 0, "Affectionate Indrik");
    assert!(!can(&g, Action::Cast(c)));
    let w = put(&mut g, 0, "Krosan Warchief");
    assert!(can(&g, Action::Cast(c)));
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&bear), "Beasts only");
        Action::Target(obj(w))
    });
    for _ in 0..4 {
        put(&mut g, 0, "Plains");
    }
    let wrath = hand(&mut g, 0, "Day of Judgment");
    cast_with(&mut g, wrath, first);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(w).zone, Zone::Battlefield, "regenerated");
    assert!(g.obj(w).tapped);
}

#[test]
fn evernight_shade_pumps_and_comes_back_once() {
    let mut g = game2();
    let s = put(&mut g, 0, "Evernight Shade");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!((g.power(s), g.toughness(s)), (2, 2));
    let w = hand(&mut g, 0, "Damnation");
    cast_with(&mut g, w, first);
    let back = named(&g, 0, "Evernight Shade");
    assert_eq!(back.len(), 1, "undying");
    assert_eq!(
        (g.power(back[0]), g.toughness(back[0])),
        (2, 2),
        "a +1/+1 counter, the pump gone"
    );
    let w = hand(&mut g, 0, "Day of Judgment");
    cast_with(&mut g, w, first);
    assert!(named(&g, 0, "Evernight Shade").is_empty());
}

#[test]
fn super_mutant_scavenger_returns_gear_on_entering_and_on_dying() {
    let mut g = game_with(2, 8);
    let aura = graveyard(&mut g, 0, "Rancor");
    let gear = graveyard(&mut g, 0, "Swiftfoot Boots");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    let s = hand(&mut g, 0, "Super Mutant Scavenger");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&stone));
        pick(vec![obj(aura)])(g)
    });
    assert_eq!(g.obj(aura).zone, Zone::Hand);
    assert_eq!(g.obj(gear).zone, Zone::Graveyard, "one card");
    let w = hand(&mut g, 0, "Day of Judgment");
    cast_with(&mut g, w, pick(vec![obj(gear)]));
    assert_eq!(g.obj(gear).zone, Zone::Hand);
}

#[test]
fn tri_sentinel_shoots_one_creature_per_opponent_and_unearths() {
    let mut g = multi(3);
    let a = put(&mut g, 1, "Grizzly Bears");
    let a2 = put(&mut g, 1, "Savannah Lions");
    let b = put(&mut g, 2, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let t = graveyard(&mut g, 0, "Tri-Sentinel, Act of Vengeance");
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&mine));
        pick(vec![obj(a), obj(b)])(g)
    });
    assert_eq!(g.obj(t).zone, Zone::Battlefield);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(a2).zone, Zone::Battlefield, "one per opponent");
    connect(&mut g, &[], first);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(t).zone, Zone::Exile, "unearth");
}

#[test]
fn elemental_masterpiece_makes_elementals_or_a_treasure() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Elemental Masterpiece");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Elemental");
    assert_eq!(t.len(), 2);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (4, 4));
    assert_eq!(g.def_of(t[0]).colors, [false, true, false, true, false]);
    let c = hand(&mut g, 0, "Elemental Masterpiece");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!(tokens(&g, 0, "Elemental").len(), 2);
}

#[test]
fn silent_clearing_pays_life_for_mana_and_cycles_itself() {
    let mut g = game2();
    let l = put(&mut g, 0, "Silent Clearing");
    let mut h = g.clone();
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, first);
    assert_eq!(life(&g)[0], 39);
    let c = g.players[0].pool.iter().map(|m| m.colors).collect::<Vec<_>>();
    assert_eq!(c, [[true, false, true, false, false]], "one mana, white or black");
    let n = hand_len(&h, 0);
    act(&mut h, Action::Activate(l, 1));
    settle(&mut h);
    assert_eq!(hand_len(&h, 0), n + 1);
    assert_eq!(h.obj(l).zone, Zone::Graveyard);
}

#[test]
fn raksha_equipped_leads_the_cats() {
    let mut g = game2();
    let r = put(&mut g, 0, "Raksha Golden Cub");
    let lion = put(&mut g, 0, "Savannah Lions");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Savannah Lions");
    let boots = put(&mut g, 0, "Swiftfoot Boots");
    assert_eq!((g.power(r), g.power(lion)), (3, 2));
    act(&mut g, Action::Activate(boots, 0));
    run(&mut g, pick(vec![obj(r)]));
    assert_eq!((g.power(r), g.toughness(r)), (5, 6));
    assert_eq!((g.power(lion), g.toughness(lion)), (4, 3));
    assert!(g.keywords(r).has(Keywords::DOUBLE_STRIKE) && g.keywords(lion).has(Keywords::DOUBLE_STRIKE));
    assert_eq!((g.power(bear), g.power(theirs)), (2, 2));
    assert!(!g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn roil_cartographer_saves_energy_for_three_cards() {
    let mut g = game2();
    let r = put(&mut g, 0, "Roil Cartographer");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 1);
    g.players[0].energy = 5;
    assert!(!can(&g, Action::Activate(r, 0)));
    g.players[0].energy = 7;
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 3);
    assert_eq!(g.players[0].energy, 1);
}

#[test]
fn azure_mage_draws_for_four() {
    let mut g = game2();
    let m = put(&mut g, 0, "Azure Mage");
    let (n, mana) = (hand_len(&g, 0), g.mana_sources(0).len());
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.mana_sources(0).len(), mana - 4);
}

#[test]
fn sphinx_of_magosi_draws_and_grows() {
    let mut g = game2();
    let m = put(&mut g, 0, "Sphinx of Magosi");
    let (n, mana) = (hand_len(&g, 0), g.mana_sources(0).len());
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(m).counters, 1);
    assert_eq!(g.mana_sources(0).len(), mana - 3);
}

#[test]
fn turbulent_steppe_enters_by_the_opponents_lands() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Turbulent Steppe");
    act(&mut g, Action::PlayLand(l));
    assert!(!g.obj(l).tapped, "the opponent controls 25 lands");
    g.manual_mana[0] = true;
    let mut h = g.clone();
    act(&mut g, Action::TapForMana(l, 0));
    act(&mut h, Action::TapForMana(l, 3));
    let mut g = game_with(2, 1);
    let l = hand(&mut g, 0, "Turbulent Steppe");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped, "five lands");
}

#[test]
fn viseling_hurts_a_full_hand_on_its_owners_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Viseling");
    while hand_len(&g, 1) < 6 {
        hand(&mut g, 1, "Plains");
    }
    let n = hand_len(&g, 1) as i32;
    turn_of(&mut g, 4, 1);
    assert_eq!(life(&g), [40, 40 - (n - 4)]);
    let before = life(&g);
    while hand_len(&g, 0) < 6 {
        hand(&mut g, 0, "Plains");
    }
    turn_of(&mut g, 5, 0);
    assert_eq!(life(&g), before, "not on your upkeep");
}

#[test]
fn medusa_grows_on_every_noncreature_spell() {
    let mut g = game2();
    let m = put(&mut g, 0, "Medusa, Inhuman Queen");
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(m).counters, 1);
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(m).counters, 1, "a creature spell");
    turn_of(&mut g, 4, 1);
    let c = hand(&mut g, 1, "Divination");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(m).counters, 2);
}

#[test]
fn kill_maim_burn_does_any_of_the_three() {
    // Mode k is the set of bits k + 1.
    for k in 0..7u8 {
        let mut g = game2();
        let stone = put(&mut g, 1, "Mind Stone");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Kill! Maim! Burn!");
        act(&mut g, Action::CastModal(c, k));
        run(&mut g, pick(vec![obj(stone), obj(bear), Target::Player(1)]));
        let m = k + 1;
        assert_eq!(g.obj(stone).zone == Zone::Graveyard, m & 1 != 0, "{m}");
        assert_eq!(g.obj(bear).zone == Zone::Graveyard, m & 2 != 0, "{m}");
        assert_eq!(life(&g)[1] == 37, m & 4 != 0, "{m}");
    }
}

#[test]
fn almost_perfect_sets_nine_ten_and_keeps_abilities() {
    let mut g = game_with(2, 8);
    let d = put(&mut g, 0, "Desecration Demon");
    g.objects[d.0 as usize].counters = 1;
    let c = hand(&mut g, 0, "Almost Perfect");
    cast_with(&mut g, c, pick(vec![obj(d)]));
    assert_eq!((g.power(d), g.toughness(d)), (10, 11), "9/10 and a counter");
    assert!(g.keywords(d).has(Keywords::INDESTRUCTIBLE) && g.keywords(d).has(Keywords::FLYING));
    let w = hand(&mut g, 0, "Day of Judgment");
    cast_with(&mut g, w, first);
    assert_eq!(g.obj(d).zone, Zone::Battlefield);
}

#[test]
fn enigma_thief_prowls_and_bounces_one_per_opponent() {
    let mut g = multi(3);
    let r = put(&mut g, 0, "Triton Shorestalker");
    let a = put(&mut g, 1, "Grizzly Bears");
    let a2 = put(&mut g, 1, "Mind Stone");
    let b = put(&mut g, 2, "Mind Stone");
    let t = hand(&mut g, 0, "Enigma Thief");
    assert!(!can(&g, Action::CastAlternative(t)), "no Rogue has connected");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(r, 1));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    let mana = g.mana_sources(0).len();
    act(&mut g, Action::CastAlternative(t));
    run(&mut g, pick(vec![obj(a), obj(b)]));
    assert_eq!(g.mana_sources(0).len(), mana - 4);
    assert_eq!(g.obj(a).zone, Zone::Hand);
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(g.obj(a2).zone, Zone::Battlefield);
}

#[test]
fn arjun_trades_the_hand_for_as_many_cards() {
    let mut g = game2();
    put(&mut g, 0, "Arjun, the Shifting Flame");
    let old: Vec<ObjId> = g.players[0].hand.clone();
    let x = hand(&mut g, 0, "Grizzly Bears");
    let y = hand(&mut g, 0, "Mind Stone");
    let c = hand(&mut g, 0, "Lightning Bolt");
    let n = hand_len(&g, 0) - 1;
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(hand_len(&g, 0), n);
    for c in old.into_iter().chain([x, y]) {
        assert_eq!(g.obj(c).zone, Zone::Library);
        assert!(g.players[0].library[..n].contains(&c), "on the bottom");
    }
    assert_eq!(life(&g)[1], 37);
}

#[test]
fn lita_chooses_each_mode_once_a_turn() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lita, Little Orphan Amphibian");
    let mut offered = Vec::new();
    for _ in 0..4 {
        let b = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(b));
        let mut modes = 0;
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            modes = modes.max(l.iter().filter(|a| matches!(a, Action::Mode(_))).count());
            l[0]
        });
        offered.push(modes);
    }
    assert_eq!(offered[0], 3);
    assert!(offered[1] == 2 && offered[3] == 0, "{offered:?}");
    assert_eq!(g.obj(l).counters, 1);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn nyami_puts_a_permanent_in_play_or_the_card_in_hand() {
    for (name, yes) in [
        ("Grizzly Bears", true),
        ("Grizzly Bears", false),
        ("Lightning Bolt", true),
    ] {
        let mut g = game2();
        let v = put(&mut g, 0, "N'Yami-Class Mother Ship");
        let small = put(&mut g, 0, "Grizzly Bears");
        assert!(
            !can(&g, Action::ActivateWith(v, 0, small)),
            "power 2 can't crew 3"
        );
        let big = put(&mut g, 0, "Desecration Demon");
        act(&mut g, Action::ActivateWith(v, 0, big));
        settle(&mut g);
        let c = top(&mut g, 0, name);
        connect(&mut g, &[v], |g: &Game| {
            let l = g.legal_actions();
            if yes && l.contains(&Action::Pick(c)) {
                Action::Pick(c)
            } else {
                *l.last().unwrap()
            }
        });
        assert_eq!(life(&g)[1], 35);
        let to = if yes && name == "Grizzly Bears" {
            Zone::Battlefield
        } else {
            Zone::Hand
        };
        assert_eq!(g.obj(c).zone, to, "{name} {yes}");
    }
}

#[test]
fn diabolic_vision_takes_one_of_five_and_orders_the_rest() {
    let mut g = game2();
    let names = ["Grizzly Bears", "Mind Stone", "Opt", "Rancor", "Lightning Bolt"];
    let c: Vec<ObjId> = names.iter().map(|n| top(&mut g, 0, n)).collect();
    let n = g.players[0].library.len();
    let v = hand(&mut g, 0, "Diabolic Vision");
    let mut order = vec![c[2], c[0], c[4], c[1], c[3]];
    let want = order.clone();
    cast_with(&mut g, v, |g: &Game| {
        let l = g.legal_actions();
        let i = order
            .iter()
            .position(|&x| l.contains(&Action::Pick(x)))
            .expect("a card to pick");
        Action::Pick(order.remove(i))
    });
    let lib = &g.players[0].library;
    assert_eq!(lib.len(), n - 1);
    let taken: Vec<ObjId> = c
        .iter()
        .copied()
        .filter(|&x| g.obj(x).zone == Zone::Hand)
        .collect();
    assert_eq!(taken.len(), 1);
    let on_top: Vec<ObjId> = lib.iter().rev().take(4).copied().collect();
    let forward: Vec<ObjId> = want.iter().copied().filter(|x| !taken.contains(x)).collect();
    let back: Vec<ObjId> = forward.iter().rev().copied().collect();
    assert!(taken[0] == want[0] && on_top == forward || taken[0] == want[4] && on_top == back);
}

// ---- Token sweep Y1 ----

#[test]
fn junktown_makes_three_junk_that_each_play_a_card() {
    let mut g = game2();
    let l = put(&mut g, 0, "Junktown");
    assert_eq!(g.def_of(l).mana.as_ref().map(|m| m.colorless), Some(true));
    act(&mut g, Action::Activate(l, 0));
    assert_eq!(g.obj(l).zone, Zone::Graveyard, "sacrificed as a cost");
    settle(&mut g);
    let j = tokens(&g, 0, "Junk");
    assert_eq!(j.len(), 3);
    let next = top(&mut g, 0, "Mountain");
    act(&mut g, Action::Activate(j[0], 0));
    assert!(!can(&g, Action::Activate(j[1], 0)), "only as a sorcery");
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Junk").len(), 2);
    assert_eq!(g.obj(next).zone, Zone::Exile);
    act(&mut g, Action::PlayLand(next));
    assert_eq!(g.obj(next).zone, Zone::Battlefield);
    let spell = top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(j[1], 0));
    settle(&mut g);
    assert!(can(&g, Action::Cast(spell)), "castable this turn");
    advance(&mut g, |g| g.active == 1);
    assert!(!can(&g, Action::Activate(j[2], 0)), "not on another turn");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(spell).zone, Zone::Exile);
    assert!(!can(&g, Action::Cast(spell)), "only that turn");
}

/// In the Darkness Bind Them with its first three chapters done, at chapter IV with `n` seats, one
/// tapped Serra Angel (and an untapped bear) per opponent; the angels of `steal` are chosen.
fn darkness_iv(n: usize, steal: &[usize]) -> (Game, ObjId, Vec<ObjId>) {
    let mut g = multi(n);
    let saga = hand(&mut g, 0, "In the Darkness Bind Them");
    cast_with(&mut g, saga, first);
    for (turn, lore) in [(3, 1), (3 + n as u32, 2), (3 + 2 * n as u32, 3)] {
        if lore > 1 {
            turn_of(&mut g, turn, 0);
        }
        assert_eq!(g.obj(saga).lore, lore);
        assert_eq!(tokens(&g, 0, "Wraith").len(), lore as usize);
        assert_eq!(g.ring_level(0), lore);
    }
    let w = tokens(&g, 0, "Wraith")[0];
    assert_eq!((g.power(w), g.toughness(w)), (3, 3));
    assert_eq!(g.def_of(w).colors, [false, false, true, false, false]);
    assert!(g.keywords(w).has(Keywords::MENACE));
    let angels: Vec<ObjId> = (1..n).map(|p| put(&mut g, p, "Serra Angel")).collect();
    for p in 1..n {
        put(&mut g, p, "Grizzly Bears");
    }
    begin_turn(&mut g, 3 + 3 * n as u32, 0);
    for &a in &angels {
        g.objects[a.0 as usize].tapped = true;
    }
    let mut guard = 0;
    while !(g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::ChooseTarget(p) => {
                assert_eq!(p, 0);
                let offered = object_targets(&g);
                assert!(
                    offered.iter().all(|&x| g.obj(x).controller != 0),
                    "opponents' creatures"
                );
                assert!(can(&g, Action::No), "up to one each");
                steal
                    .iter()
                    .map(|&q| angels[q - 1])
                    .find(|x| offered.contains(x))
                    .map_or(Action::No, |x| Action::Target(obj(x)))
            }
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.obj(saga).zone, Zone::Graveyard, "sacrificed after IV");
    assert_eq!(g.ring_tempted[0], 4);
    (g, saga, angels)
}

/// Seats in `steal` lose their angel until end of turn, and nobody loses anything else.
fn darkness_steals(n: usize, steal: &[usize]) {
    let (mut g, _, angels) = darkness_iv(n, steal);
    for (k, &a) in angels.iter().enumerate() {
        let q = k + 1;
        let taken = steal.contains(&q);
        assert_eq!(g.obj(a).controller, if taken { 0 } else { q });
        assert_eq!(g.obj(a).tapped, !taken, "untapped if taken");
        assert_eq!(g.keywords(a).has(Keywords::HASTE), taken);
        assert_eq!(named(&g, q, "Grizzly Bears").len(), 1, "one per opponent");
    }
    if let Some(&q) = steal.first() {
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(&mut g, Action::PassPriority);
        }
        let a = angels[q - 1];
        assert!(
            g.legal_actions()
                .iter()
                .any(|x| matches!(x, Action::Attack(y) | Action::AttackPlayer(y, _) if *y == a)),
            "it can attack at once"
        );
    }
    advance(&mut g, |g| g.active == 1);
    for (k, &a) in angels.iter().enumerate() {
        assert_eq!(g.obj(a).controller, k + 1, "until end of turn");
    }
}

#[test]
fn in_the_darkness_bind_them_takes_a_creature_until_end_of_turn() {
    darkness_steals(2, &[1]);
    darkness_steals(2, &[]);
}

#[test]
fn in_the_darkness_bind_them_takes_up_to_one_from_each_of_three_opponents() {
    darkness_steals(4, &[2]);
    darkness_steals(4, &[1, 3]);
    darkness_steals(4, &[3, 2, 1]);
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
fn jedit_makes_a_cat_warrior_attacking_and_blocking() {
    let mut g = game2();
    let j = put(&mut g, 0, "Jedit Ojanen of Efrava");
    connect(&mut g, &[j], first);
    let c = tokens(&g, 0, "Cat Warrior");
    assert_eq!(c.len(), 1, "attacks");
    let c = c[0];
    assert!(g.has_subtype(c, "Cat") && g.has_subtype(c, "Warrior"));
    assert_eq!(
        (g.power(c), g.toughness(c), g.colors_of(c)),
        (2, 2, [false, false, false, false, true])
    );
    assert!(g.keywords(c).has(Keywords::FORESTWALK));
    // Seat 1's turn: Jedit (untapped here) blocks.
    let b = put(&mut g, 1, "Grizzly Bears");
    play_to_turn(&mut g, 4, 1);
    g.objects[j.0 as usize].tapped = false;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(
        &mut g,
        Action::Block {
            blocker: j,
            attacker: b,
        },
    );
    act(&mut g, Action::FinishBlocks);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Cat Warrior").len(), 2, "blocks");
    assert!(tokens(&g, 1, "Cat Warrior").is_empty());
}

#[test]
fn jedit_forestwalks_past_the_defending_player_only() {
    // Four seats, no other lands: Jedit attacks seat 2. A Forest matters only if seat 2 controls it.
    for forest_at in [2, 1] {
        let mut g = game_with(4, 0);
        g.multi_combat = true;
        let j = put(&mut g, 0, "Jedit Ojanen of Efrava");
        put(&mut g, forest_at, "Forest");
        let b = put(&mut g, 2, "Grizzly Bears");
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::AttackPlayer(j, 2));
        act(&mut g, Action::FinishAttacks);
        let (mut blockable, mut guard) = (false, 0);
        while g.step != Step::Main2 {
            guard += 1;
            assert!(guard < 500, "stuck at {:?}", g.pending);
            let a = match g.pending {
                Pending::DeclareBlockers(_) => {
                    blockable |= can(
                        &g,
                        Action::Block {
                            blocker: b,
                            attacker: j,
                        },
                    );
                    Action::FinishBlocks
                }
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(blockable, forest_at != 2, "Forest at seat {forest_at}");
        assert_eq!(life(&g), vec![40, 40, 35, 40]);
    }
}
