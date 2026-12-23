//! Cards push 4, lane U8. Scripts in src/scripts/w4_u8.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn token_id(name: &str) -> usize {
    let s = set("CMD").unwrap();
    s.defs
        .iter()
        .position(|d| d.token && d.name == name && !d.keywords.has(Keywords::FLYING))
        .unwrap_or_else(|| panic!("no {name} token"))
}

/// The choices of `Action::ActivateWith` for `source`'s ability `n`.
fn activations(g: &Game, source: ObjId, n: usize) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(s, k, c) if s == source && k == n => Some(c),
            _ => None,
        })
        .collect()
}

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

/// Pays a "tap N untapped ..." cost: the first named by the activation, the rest picked in order.
fn tap_these(g: &mut Game, source: ObjId, n: usize, these: &[ObjId]) {
    act(g, Action::ActivateWith(source, n, these[0]));
    for &c in &these[1..] {
        act(g, Action::Pick(c));
    }
}

#[test]
fn cryptbreaker_makes_zombies_and_draws_off_three() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cryptbreaker");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let junk = hand(&mut g, 0, "Plains");
    assert!(activations(&g, c, 0).contains(&junk), "the discard is named");
    act(&mut g, Action::ActivateWith(c, 0, junk));
    settle(&mut g);
    assert_eq!(g.obj(junk).zone, Zone::Graveyard);
    let zs = tokens(&g, 0, "Zombie");
    assert_eq!(zs.len(), 1);
    let z = zs[0];
    assert_eq!((g.power(z), g.toughness(z)), (2, 2));
    assert_eq!(g.def_of(z).colors, [false, false, true, false, false]);
    assert!(g.obj(c).tapped);

    // Cryptbreaker is tapped, so three other Zombies are needed; summoning sickness doesn't matter.
    let mut other = vec![z, g.add_card(0, token_id("Zombie"), Zone::Battlefield)];
    let theirs = put(&mut g, 1, "Cryptbreaker");
    assert!(activations(&g, c, 1).is_empty(), "only two untapped Zombies");
    other.push(put(&mut g, 0, "Cryptbreaker"));
    let can = activations(&g, c, 1);
    assert_eq!(can.len(), 3);
    assert!(!can.contains(&bear) && !can.contains(&theirs) && !can.contains(&c));
    let (cards, before) = (g.players[0].hand.len(), life(&g));
    tap_these(&mut g, c, 1, &other);
    assert!(other.iter().all(|&x| g.obj(x).tapped), "tapped as the cost");
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    assert_eq!(life(&g), vec![before[0] - 1, before[1]]);
    assert!(!g.obj(bear).tapped && !g.obj(theirs).tapped);
}

#[test]
fn nullmage_shepherd_taps_four_to_destroy() {
    let mut g = game2();
    let n = put(&mut g, 0, "Nullmage Shepherd");
    let bears: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let mine = put(&mut g, 0, "Glorious Anthem");
    assert!(activations(&g, n, 0).is_empty(), "only three creatures");
    // A creature that came in this turn can be tapped too, and so can the Shepherd.
    let fresh = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    let spare = put(&mut g, 0, "Grizzly Bears");
    let can = activations(&g, n, 0);
    assert_eq!(can.len(), 5);
    assert!(can.contains(&n) && !can.contains(&theirs));
    act(&mut g, Action::ActivateWith(n, 0, n));
    for c in [bears[0], bears[1], fresh] {
        assert!(picks(&g).contains(&c) && !picks(&g).contains(&theirs));
        act(&mut g, Action::Pick(c));
    }
    let offered = object_targets(&g);
    assert!(offered.contains(&ring) && offered.contains(&mine));
    assert!(!offered.contains(&theirs));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    assert!([n, bears[0], bears[1], fresh].iter().all(|&x| g.obj(x).tapped));
    assert!(!g.obj(spare).tapped);
}

/// Four seats: each player sacrifices six of their own choice, whatever their seat, and only the
/// caster gets Zombies.
#[test]
fn necrotic_hex_hits_every_player_at_four_seats() {
    let mut g = multi(4);
    let counts = [2, 6, 8, 0];
    let bears: Vec<Vec<ObjId>> = (0..4)
        .map(|p| (0..counts[p]).map(|_| put(&mut g, p, "Grizzly Bears")).collect())
        .collect();
    // Seat 2 keeps the two it wants: its second and fifth.
    let keep = [bears[2][1], bears[2][4]];
    let hex = hand(&mut g, 0, "Necrotic Hex");
    let mut asked = 0;
    act(&mut g, Action::Cast(hex));
    run(&mut g, |g| {
        let options = picks(g);
        if options.iter().any(|x| bears[2].contains(x)) {
            assert_eq!(g.pending, Pending::Decide(2), "seat 2 chooses its own");
            asked += 1;
            let x = options.iter().find(|x| !keep.contains(x)).unwrap();
            return Action::Pick(*x);
        }
        first(g)
    });
    assert!(asked > 0, "seat 2 had a choice");
    assert_eq!(named(&g, 2, "Grizzly Bears"), keep.to_vec());
    for p in [0, 1, 3] {
        assert!(named(&g, p, "Grizzly Bears").is_empty(), "seat {p}");
    }
    let zs = tokens(&g, 0, "Zombie");
    assert_eq!(zs.len(), 6);
    assert!(zs
        .iter()
        .all(|&z| g.obj(z).tapped && (g.power(z), g.toughness(z)) == (2, 2)));
    for p in 1..4 {
        assert!(tokens(&g, p, "Zombie").is_empty());
    }
}

#[test]
fn determined_iteration_populates_a_hasty_token_for_the_turn() {
    let mut g = game2();
    put(&mut g, 0, "Determined Iteration");
    let z = g.add_card(0, token_id("Zombie"), Zone::Battlefield);
    let gn = g.add_card(0, token_id("Gnome"), Zone::Battlefield);
    let theirs = g.add_card(1, token_id("Zombie"), Zone::Battlefield);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    let options = picks(&g);
    assert!(options.contains(&z) && options.contains(&gn) && !options.contains(&theirs));
    act(&mut g, Action::Pick(gn));
    let gnomes = tokens(&g, 0, "Gnome");
    assert_eq!(gnomes.len(), 2);
    let new = *gnomes.iter().find(|&&x| x != gn).unwrap();
    assert!(g.keywords(new).has(Keywords::HASTE));
    assert!(!g.keywords(gn).has(Keywords::HASTE) && !g.keywords(z).has(Keywords::HASTE));
    assert_eq!(tokens(&g, 0, "Zombie"), vec![z]);
    // The copy is sacrificed at the end step; the others stay. Nothing on the opponent's turn.
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Gnome"), vec![gn]);
    assert_eq!(tokens(&g, 0, "Zombie"), vec![z]);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::End);
    assert_eq!(tokens(&g, 0, "Gnome"), vec![gn]);
    assert_eq!(tokens(&g, 1, "Zombie"), vec![theirs]);
}

/// With no creature token to copy, nothing made earlier in the turn is sacrificed.
#[test]
fn determined_iteration_without_creature_tokens_does_nothing() {
    let mut g = game2();
    put(&mut g, 0, "Determined Iteration");
    let rich = hand(&mut g, 0, "Strike It Rich");
    cast_with(&mut g, rich, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    turn_of(&mut g, 4, 1);
    assert_eq!(
        tokens(&g, 0, "Treasure").len(),
        1,
        "the Treasure isn't sacrificed"
    );
}

#[test]
fn every_lane_w4_u8_card_is_supported() {
    // Scripted elsewhere, so not here:
    // Lethal Scheme: already scripted on core-f
    // Tibalt's Trickery: already scripted on core-g
    // Threefold Thunderhulk: already scripted on core-a
    // Blowfly Infestation: already scripted on core-h
    // Phyrexian Triniform: already scripted on core-f
    // Soul's Majesty: already scripted on core-a
    // Salvation Engine: already scripted on s12
    // Zuko's Exile: already scripted on s15
    // Waterbending Scroll: already scripted on s15
    // Dancing from Dark to Dawn: already scripted on core-a
    // Bramble Sovereign: already scripted on core-c
    // Plunder the Trollshaws: already scripted on core-e
    // Jubilation: already scripted on core-f
    // Haste Magic: already scripted on s10
    // Subterfuge: already scripted on core-f
    // Replication Technique: already scripted on core-f
    // Keep Watch: already scripted on core-a
    // Etali, Primal Conqueror // Etali, Primal Sick: already scripted on live (a cut-short duplicate row of "Etali, Primal Conqueror // Etali, Primal Sickness")
    // Congregate: already scripted on core-a
    // Dazzling Sphinx: already scripted on core-e
    // Relentless Dead: already scripted on core-b
    // Lena, Selfless Champion: already scripted on core-a
    // Barbarian Class: already scripted on core-g
    // Commander's Insight: already scripted on core-a
    // Goblin Piledriver: already scripted on core-a
    // Cloudpost: already scripted on core-a
    // Hard-Won Jitte: already scripted on s15
    // Moldgraf Monstrosity: already scripted on core-g
    // Charging Strifeknight: already scripted on s15
    // Become the Avalanche: already scripted on core-a
    // Stoic Farmer: already scripted on core-b
    // Parked, one line per card:
    // Cloud Key: [needs:choice][needs:cost] "As this enters, choose a card type" and a discount for spells of the chosen type
    // Padeem, Consul of Innovation: [needs:count] the "control the artifact with the greatest mana value or tied" condition (the hexproof half exists)
    // Chandra, Torch of Defiance: [needs:zone-cast][needs:branch] +1: "You may cast that card. If you don't, 2 damage to each opponent"
    // Starfield Mystic: [needs:keyword-trigger] "whenever an enchantment you control is put into a graveyard from the battlefield" (the discount exists)
    // Elven Passage: [needs:branch] "untap that land" for the land just searched for, if a creature type was beheld
    // Uthros, Titanic Godcore: [needs:count] mana for each artifact you control
    // Secret Tunnel: [needs:other] two targets that must share a creature type
    // Lion Sash: [needs:branch][needs:count] counter only if the exiled card was a permanent card; equipped creature +1/+1 per +1/+1 counter on this
    // Icon of Ancestry: [needs:choice] look at the top three and take a creature card of the chosen type
    // Seize the Spotlight: [needs:choice] each opponent chooses one of two effects, for one creature of their choice each
    // Garna, Bloodfist of Keld: [needs:branch] the dies trigger asks whether that creature was attacking
    // Risen Reef: [needs:choice] look at the top card: a land may enter tapped, anything else goes to hand
    // Druid of Purification: [needs:choice] starting with you, each player may choose an artifact or enchantment you don't control
    // Collective Effort: [needs:cost] escalate paid by tapping an untapped creature for each extra mode
    // Summon: Fenrir: [needs:counters] "the next creature spell you cast this turn enters with an additional +1/+1 counter" (exists for Birds' mana only)
    // Mana Reflection: [needs:other] tapping a permanent produces twice as much mana (only triples_mana_tapped exists)
    // Heroes' Podium: [needs:count] +1/+1 for each OTHER legendary creature you control, counted from each affected creature; dig X for a legendary card
    // Aminatou's Augury: [needs:zone-cast] cast one spell of each nonland card type from among the exiled cards
    // Aura of Silence: [needs:cost] artifact and enchantment spells opponents cast cost {2} more
    // Shredder, Shadow Master: [needs:copy] a nonlegendary token copy of itself attacking each other opponent
    // Halo Fountain: [needs:cost][needs:token=1/1 GW Citizen] "Untap a tapped creature you control" (and fifteen of them) as a cost
    // Kalitas, Traitor of Ghet: [needs:other] exile instead of dying, making a 2/2 black Zombie as part of the replacement
    // Coin of Mastery: [needs:count][needs:counters] each creature enters with a +1/+1 counter for each mana from an artifact source spent to cast it
    // Changing Loyalty: [needs:copy] replicate copies of an Aura spell can't choose new targets
    // Master of Dark Rites: [needs:other] mana spendable only on Vampire, Cleric or Demon spells
    // Vengeful Dead: [needs:other] known trap: "or another Zombie dies" misses Zombies leaving at the same time as the source
    // Emeritus of Woe // Demonic Tutor: [needs:count] "if two or more creatures died this turn"
    // Lux Artillery: [needs:count] sunburst granted to a spell, and thirty counters among artifacts and creatures
    // Amphin Mutineer: [needs:keyword-trigger][needs:token=4/3 U Salamander Warrior] encore; also the exiled creature's controller is a known trap
    // Silklash Spider: [needs:count] X damage to each creature with flying only (FliersAndEachPlayer also damages players)
    // Gavel of the Righteous: [needs:cost][needs:counters] pay {X} or remove a counter to equip; +1/+1 per counter of any kind
    // Iron Man, Armored Avenger: [needs:other] flying for other attacking modified creatures
    // Goblin Ringleader: [needs:other] reveal four, put every Goblin card into hand, the rest on the bottom in any order
    // Zurgo Stormrender: [needs:branch] the token-leaves trigger asks whether that token was attacking
    // Coercive Recruiter: [needs:other] the stolen creature becomes a Pirate in addition to its types until end of turn
    // Astarion's Thirst: [needs:choice] choose (no target) a commander creature you control; X is the exiled creature's power
    // Mirrodin Besieged: [needs:count] "if there are fifteen or more artifact cards in your graveyard, target opponent loses the game" (the token exists: myr)
    // Raff Capashen, Ship's Mage: [needs:other] flash for historic spells only
    // Cait Sith, Fortune Teller: [needs:count] target creature gets +X/+0, X the mana value of the card just exiled
    // Grimoire of the Dead: [needs:other] study counters, then every creature card from all graveyards under your control as black Zombies
    // Necrotic Sliver: [needs:other] grants an activated "sacrifice this" ability to all Slivers, whoever controls them
    // Goblin Lackey: [needs:choice] on damage to a player, put a Goblin permanent card from hand onto the battlefield
    // Killian, Ink Duelist: [needs:cost] spells you cast that target a creature cost {2} less
    // Ancient Cellarspawn: [needs:count] life lost equal to a spell's mana value minus the mana spent on it
    // Caesar, Legion's Emperor: [needs:branch][needs:choice] "you may sacrifice another creature; when you do, choose two" of three modes, one making tapped and attacking tokens (the token exists: soldier_rw_haste)
    // Tromokratis: [needs:other] can't be blocked unless all of the defending player's creatures block it
    // Tenza, Godo's Maul: [needs:branch] a bonus only while the equipped creature is legendary
    // Diffusion Sliver: [needs:keyword-trigger] counter that spell or ability unless its controller pays {2}, from a becomes-the-target trigger
    // Enchanted River's Grasp: [needs:counters] remove all counters from the ENCHANTED creature (RemoveEveryKindOfCounter takes a target slot only)
    // Fortunate Few: [needs:choice][needs:multiplayer] each player chooses permanents, the rest are destroyed
    // MacCready, Lamplight Mayor: [needs:other] grants skulk
    // Ruins of Oran-Rief: [needs:other] a target filter for colorless creatures (Filter has colored, but no colorless)
    // Arcbound Ravager: [needs:counters] modular
    // Bronzebeak Foragers: [needs:other] one target per opponent exiled until this leaves, and the ability that returns those cards
    // Uncivil Unrest: [needs:other] double damage only from creatures with a +1/+1 counter (riot exists)
    // Summon: Magus Sisters: [needs:random] a chapter whose mode is chosen at random
    // Athreos, Shroud-Veiled: [needs:counters] coin counters, and returning a creature that had one
    // Stonehoof Chieftain: [needs:keyword-trigger] "whenever ANOTHER creature you control attacks" (the existing trigger includes the source)
    // Primeval Protector: [needs:cost] costs {1} less for each creature your opponents control
    // Oversimplify: [needs:count] a token with counters equal to the total power each player had exiled
    // Planetary Annihilation: [needs:choice] each player keeps six lands of their choice
    // Song of Freyalise: [needs:other] creatures gain a mana ability until your next turn
    // Always Watching: [needs:other] a static scope for nontoken creatures (Filter::nontoken exists, but no Scope)
    // Thrull Parasite: [needs:counters][needs:choice] remove a counter of the player's chosen kind (remove_any_counter picks for the player)
    // Trail of Mystery: [needs:keyword-trigger] face-down creature enters, and permanent turned face up
    // Diviner of Mist: [needs:zone-cast] cast an instant or sorcery with bounded mana value from the graveyard on attack
    // Melancholic Poet: [needs:keyword-trigger] repartee: an instant or sorcery spell that targets a creature
    // Dawn's Reflection: [needs:count] enchanted land adds TWO additional mana in any combination of colors
    // Towering Titan: [needs:count][needs:cost] counters equal to total toughness of your other creatures; sacrifice a creature with defender
    // Dora Milaje Elite: [needs:other] indestructible for legendary permanents only (the token exists)
    // Joraga Warcaller: [needs:count] a lord bonus scaled by the counters on the source
    // Elrond of the White Council: [needs:choice][needs:multiplayer] secret council vote with a choice for each vote
    // Edgar, Charmed Groom // Edgar Markov's Coffin: [needs:other][needs:counters][needs:token=1/1 WB Vampire with lifelink] returns transformed and UNTAPPED (only the tapped form exists); bloodline counters
    // Calamity of the Titans: [needs:count] exile each creature with mana value less than the revealed card's
    // Bounty Board: [needs:counters] bounty counters and the dies trigger that reads them
    // Spelltwine: [needs:copy][needs:zone-cast] exile two cards, copy them and cast the copies
    // Ironsoul Enforcer: [needs:keyword-trigger] this or a commander you control attacks alone
    // The Elder Dragon War: [needs:other] read ahead
    // Braids, Conjurer Adept: [needs:choice] each player's upkeep: THAT player may put an artifact, creature or land card onto the battlefield
    // Master Warcraft: [needs:other] you choose which creatures attack this turn
    // Vexilus Praetor: [needs:other] commanders you control have protection from everything
    // Dwarven Recruiter: [needs:other] search for any number of Dwarves and put them on top in any order
    // Contractual Safeguard: [needs:counters][needs:choice] choose a kind of counter among your creatures and add one to each other creature with it
    // Disorder in the Court: [needs:count] investigate X times (Investigate has a fixed number)
    // Suspended Sentence: [needs:other] a resolving spell exiles itself with three time counters (suspending works only from hand)
    for name in bolt_cards::scripts::W4_U8_SCRIPTED {
        supported(name);
    }
}
