//! Cards push 5, lane PB: Commander precon cards. Scripts in src/scripts/w5_pb.rs. Helpers from handoff/push4/test_helpers.rs.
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

fn activate(g: &mut Game, a: Action) {
    assert!(
        g.legal_actions().contains(&a),
        "{a:?} not offered: {:?}",
        g.legal_actions()
    );
    act(g, a);
}

/// Casts Murder on `x` (seat 0's mana) and resolves it, answering later targets with `then`.
fn murder(g: &mut Game, x: ObjId, then: &[Target]) {
    let m = hand(g, 0, "Murder");
    let mut want = vec![Target::Object(x)];
    want.extend_from_slice(then);
    cast_with(g, m, pick(want));
}

#[test]
fn every_lane_w5_pb_card_is_supported() {
    // Parked, one line per card:
    // Curse of the Swine: [needs:token=2/2 green Boar creature] exile X target creatures, a Boar for each one's controller.
    // Oreskos Explorer: [needs:count] search for up to X Plains, X the players who control more lands than you (searches take a fixed number).
    // Wonder: [needs:other] a static ability that works while the card is in your graveyard and you control an Island.
    // Resourceful Defense: [needs:counters] put the leaving permanent's counters (all kinds) on a target; move any number of counters between two targets that may overlap.
    // Starfield Mystic: [needs:keyword-trigger] "whenever an enchantment you control is put into a graveyard from the battlefield".
    // Oblation: [needs:other] the owner shuffles the target nonland permanent into their library, then that player draws two.
    // Centaur Vinecrasher: [needs:count][needs:keyword-trigger] enters with counters per land card in all graveyards; graveyard trigger on a land card put into a graveyard from anywhere, pay {G}{G}, if you do.
    // Entrapment Maneuver: [needs:count] target player sacrifices an attacking creature of their choice; X is that creature's toughness.
    // Flayer of the Hatebound: [needs:keyword-trigger] "this creature or another creature enters from your graveyard", that creature as the source (only a once-each-turn "other creatures" trigger exists).
    // Trail of Mystery: [needs:keyword-trigger] "a face-down creature you control enters" and "a permanent you control is turned face up".
    // The Eldest Reborn: [needs:other] chapter III target: a creature or planeswalker card in any graveyard (no such card filter).
    // Curse of Shallow Graves: [needs:choice][needs:multiplayer] the attacking player, not the Curse's controller, may create the tapped Zombie.
    // Kalemne's Captain: [needs:counters] a fixed Monstrosity N (only Monstrosity X exists).
    // Bloodsworn Steward: [needs:other] no "commander creatures you control" static scope.
    // Bloodline Pretender: [needs:keyword-trigger] "another creature you control of the chosen type enters" (only "a permanent you control of the chosen type", itself included).
    // Cartographer's Hawk: [needs:branch][needs:multiplayer] combat damage to a player who controls more lands than you; return it, if you do may search a Plains.
    // Port of Karfell: [needs:other] mill four, then return a creature card from your graveyard to the battlefield TAPPED (only the untapped return exists).
    // Aetherworks Marvel: [needs:zone-cast][needs:keyword-trigger] cast a spell free from the top six, rest on the bottom at random; "a permanent you control is put into a graveyard".
    // Summon: Magus Sisters: [needs:random] each chapter's mode is chosen at random.
    // Summoner's Sending: [needs:branch] may exile a creature card from a graveyard; if you do, a Spirit, with a counter if the card's mana value is 4 or greater.
    // Wrecking Ball Arm: [needs:other] base P/T 7/7 is there, but no equipment grant of "can't be blocked by creatures with power 2 or less".
    // Avalanche of Sector 7: [needs:keyword-trigger] "an opponent activates an ability of an artifact they control" (mana abilities included).
    // Kefka, Dancing Mad: [needs:zone-cast][needs:random] random exile from each opponent's graveyard, cast any number free, owners lose life by mana value.
    // Dancer's Chakrams: [needs:other] granted "other commanders you control get +2/+2 and have lifelink"; Performer type grant.
    // Weathered Sentinels: [needs:multiplayer] can attack players who attacked you during their last turn despite defender.
    // Divine Visitation: [needs:other] creature tokens you would create are 4/4 white Angels with flying and vigilance instead (the token exists; the replacement doesn't).
    // Formless Genesis: [needs:token=X/X colorless Shapeshifter creature with changeling and deathtouch] retrace.
    // Temur War Shaman: [needs:other][needs:keyword-trigger] manifest the top card of your library; "a permanent you control is turned face up", may fight.
    // Svogthos, the Restless Tomb: [needs:count] becomes a creature until end of turn whose P/T is the creature cards in your graveyard.
    // Skullbriar, the Walking Grave: [needs:counters] counters stay on it as it moves to any zone but hand or library.
    // Lightkeeper of Emeria: [needs:count] 2 life for each time it was kicked, read by its enters trigger.
    // Dragon Whelp: [needs:count] "activated four or more times this turn", sacrifice at the next end step.
    // Hada Spy Patrol: [needs:counters] level-gated keywords (unblockable at 1+, shroud at 3+).
    // Dungeon Geists: [needs:other] the tapped creature doesn't untap for as long as you control this creature.
    // Impact Resonance: [needs:count] X is the greatest damage dealt by a source this turn, divided among any number of creatures.
    // Adarkar Valkyrie: [needs:other] delayed "when target creature dies this turn" (any graveyard), return it under your control.
    // Round 2 parks:
    // Prowess of the Fair: [needs:keyword-trigger] another nontoken Elf put into YOUR graveyard (by owner) from the battlefield.
    // Sylvan Messenger: [needs:other] reveal the top four, all Elf cards to hand, the rest on the bottom in any order.
    // Roots of Wisdom: [needs:branch] mill three, return a land or Elf card; if you can't, draw.
    // Lys Alana Scarblade: [needs:cost] discard an Elf card as a cost.
    // Poison the Cup: [needs:branch] scry 2 if this spell was foretold.
    // Ethereal Valkyrie: [needs:cost] exile a card from hand face down as foretold, cost its mana cost reduced by {2}.
    // Tales of the Ancestors: [needs:count] each player draws up to the most cards in hand.
    // Battlemage's Bracers: [needs:copy] copy an activated ability of the equipped creature.
    // Reconstruct History: [needs:other] up to one target card of each of five types (no instant/planeswalker card filters).
    // Pyromancer's Goggles: [needs:copy] copy the red instant or sorcery its mana paid for.
    // Radiant Performer: [needs:copy] copy a spell for each other legal target.
    // Jaya Ballard: [needs:other] discard up to three then draw that many, and the graveyard-casting emblem.
    // Spawning Kraken: [needs:token=9/9 blue Kraken creature][needs:keyword-trigger] Kraken/Leviathan/Octopus/Serpent you control deals combat damage to a player.
    // Sequence Engine: [needs:count] the Fractal gets X +1/+1 counters (only X/X base tokens); mana value exactly X in a graveyard.
    // Spectral Searchlight: [needs:choice][needs:multiplayer] a player of your choice adds one mana of any color they choose.
    // Guardian Archon: [needs:choice][needs:multiplayer] secretly choose an opponent; protection from that player.
    // Bold Plagiarist: [needs:counters] same number and kind of counters an opponent puts on their creature.
    // Scholarship Sponsor: [needs:count][needs:multiplayer] each player behind on lands searches for up to the difference.
    // Deathbringer Liege: [needs:other] "other white / other black creatures you control" lords; destroy target creature if it's tapped.
    // Gideon, Champion of Justice: [needs:count] loyalty per creature target opponent controls; P/T equal to loyalty.
    // Magister of Worth: [needs:other] will of the council grace/condemnation vote.
    // Victory Chimes: [needs:choice][needs:multiplayer] a player of your choice adds {C}.
    // Author of Shadows: [needs:zone-cast] choose a nonland card exiled this way; cast it with any-color mana.
    // Sproutback Trudge: [needs:cost][needs:zone-cast] {X} less by life gained this turn; cast from graveyard at your end step if you gained life.
    // Catti-brie of Mithral Hall: [needs:counters] counters per attached Equipment; remove all counters, X damage by the number removed.
    // Desert: [needs:other] activate only during the end of combat step.
    // Rod of Absorption: [needs:zone-cast] exile instants and sorceries as they resolve, cast them free by total mana value.
    // Minimus Containment: [needs:other] enchanted permanent becomes a Treasure artifact and loses all other abilities.
    // Immovable Rod: [needs:other] optional untap, venture on untap, loses abilities for as long as it stays tapped.
    // Nihiloor: [needs:choice][needs:multiplayer] tap one of yours per opponent, steal by power while you control Nihiloor.
    // Vanish into Memory: [needs:count] draw by power, return at your next upkeep, discard by toughness.
    // Dead Man's Chest: [needs:zone-cast] exile cards equal to its power, cast them with any mana.
    // Death Tyrant: [needs:keyword-trigger] an attacking creature you control or a blocking creature an opponent controls dies.
    // Fiendlash: [needs:keyword-trigger] whenever equipped creature is dealt damage, it deals damage equal to its power.
    // Hellish Rebuke: [needs:other] grant opponents' permanents a damage-to-you trigger until end of turn.
    // Bag of Devouring: [needs:random] d10; exile your sacrificed nontoken artifacts and creatures.
    // Sigarda's Vanguard: [needs:choice] any number of creatures with different powers gain double strike.
    // Kurbis, Harvest Celebrant: [needs:count] counters equal to the mana spent to cast it.
    // Sigardian Zealot: [needs:choice] any number of creatures with different powers.
    // Gorex, the Tombshell: [needs:cost][needs:random] exile any number of creature cards as a cost; random exiled card to hand.
    // Prowling Geistcatcher: [needs:other] exile the sacrificed creature, return them all when it leaves.
    // Ravenous Rotbelly: [needs:count] sacrifice up to three Zombies; each opponent sacrifices that many.
    // Ghouls' Night Out: [needs:choice] for each player, choose a creature card in their graveyard; Zombies with decayed.
    // Rooftop Storm: [needs:cost] {0} alternative cost for Zombie creature spells from any zone.
    // Shadow Kin: [needs:copy] becomes a copy of a milled creature card, keeping this ability.
    // Curse of the Restless Dead: [needs:keyword-trigger] a land enchanted player controls enters.
    // Empty the Laboratory: [needs:count] sacrifice X Zombies, reveal until that many Zombie creature cards.
    // Dovin, Grand Arbiter: [needs:keyword-trigger] +1 delayed loyalty on your creatures' combat damage; -7 top ten pick three.
    // Rattlechains: [needs:other] Spirit spells as though they had flash (no Spirit-only flash grant).
    // Geist of Saint Traft: [needs:multiplayer][needs:choice] tapped and attacking Angel at 3+ seats (whom it attacks), exiled at end of combat.
    // Breath of the Sleepless: [needs:other] Spirit flash grant; creature cast during an opponent's turn trigger.
    // Shadowgrange Archfiend: [needs:madness] madness with a life payment; greatest-power sacrifice per opponent, gain by the greatest.
    // Midnight Arsonist: [needs:count] up to X targets, artifacts without mana abilities.
    // Katsumasa, the Animator: [needs:other] animate a noncreature artifact (1/1 unless a Vehicle); counters on up to three targets.
    // Raff Capashen, Ship's Mage: [needs:other] historic spells as though they had flash.
    for &name in bolt_cards::scripts::W5_PB_SCRIPTED {
        supported(name);
    }
}

#[test]
fn lavalanche_hits_the_target_player_and_only_their_creatures() {
    supported("Lavalanche");
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let lava = hand(&mut g, 0, "Lavalanche");
    act(&mut g, Action::CastX(lava, 2));
    run(&mut g, pick(vec![Target::Player(2)])); // seat 2: not next to seat 0
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    for (p, &b) in bears.iter().enumerate() {
        let want = if p == 2 {
            Zone::Graveyard
        } else {
            Zone::Battlefield
        };
        assert_eq!(g.obj(b).zone, want, "seat {p}'s Bears");
    }
}

#[test]
fn lavalanche_on_a_planeswalker_hits_its_controllers_creatures() {
    let mut g = multi(4);
    let walker = put(&mut g, 2, "Tevesh Szat, Doom of Fools");
    g.objects[walker.0 as usize].loyalty = 5;
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    let lava = hand(&mut g, 0, "Lavalanche");
    act(&mut g, Action::CastX(lava, 2));
    run(&mut g, pick(vec![Target::Object(walker)]));
    assert_eq!(g.objects[walker.0 as usize].loyalty, 3);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(other).zone, Zone::Battlefield);
    assert_eq!(life(&g), vec![40; 4], "no player is hit");
}

#[test]
fn stalking_vengeance_flings_the_dead_creature_at_a_chosen_player() {
    supported("Stalking Vengeance");
    let mut g = multi(4);
    put(&mut g, 0, "Stalking Vengeance");
    let cactuar = put(&mut g, 0, "Jumbo Cactuar"); // 1/7, +9/+0 when attacking: base power 1
    let bears = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, bears, &[Target::Player(2)]);
    assert_eq!(life(&g), vec![40, 40, 38, 40], "the Bears' 2 power, at seat 2");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt"); // five Swamps: two Murders' worth of {B}{B}
    cast_with(&mut g, bolt, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 38, 40], "not an opponent's creature");
    murder(&mut g, cactuar, &[Target::Player(3)]);
    assert_eq!(life(&g), vec![40, 40, 38, 39]);
}

#[test]
fn deaths_presence_grows_a_creature_by_the_dead_ones_power() {
    supported("Death's Presence");
    let mut g = game2();
    put(&mut g, 0, "Death's Presence");
    let keep = put(&mut g, 0, "Memnite");
    let bears = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, bears, &[Target::Object(keep)]);
    assert_eq!(g.obj(keep).counters, 2, "the Bears' power");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, theirs, &[]);
    assert_eq!(g.obj(keep).counters, 2, "not an opponent's creature");
}

#[test]
fn lord_of_the_accursed_pumps_your_zombies_and_gives_all_zombies_menace() {
    supported("Lord of the Accursed");
    let mut g = game2();
    let lord = put(&mut g, 0, "Lord of the Accursed");
    let mine = put(&mut g, 0, "Diregraf Ghoul");
    let theirs = put(&mut g, 1, "Diregraf Ghoul");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(mine), g.toughness(mine)), (3, 3));
    assert_eq!((g.power(theirs), g.toughness(theirs)), (2, 2), "yours only");
    assert_eq!((g.power(lord), g.toughness(lord)), (2, 3), "other Zombies");
    activate(&mut g, Action::Activate(lord, 0));
    settle(&mut g);
    for x in [lord, mine, theirs] {
        assert!(g.keywords(x).has(Keywords::MENACE), "every Zombie");
    }
    assert!(!g.keywords(bears).has(Keywords::MENACE));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(theirs).has(Keywords::MENACE), "until end of turn");
}

#[test]
fn eater_of_hope_regenerates_and_destroys_for_sacrifices_you_pick() {
    supported("Eater of Hope");
    let mut g = game2();
    let eater = put(&mut g, 0, "Eater of Hope");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Memnite");
    let c = put(&mut g, 0, "Ornithopter");
    let keep = put(&mut g, 0, "Llanowar Elves");
    activate(&mut g, Action::ActivateWith(eater, 0, a));
    settle(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    murder(&mut g, eater, &[]);
    assert_eq!(g.obj(eater).zone, Zone::Battlefield, "regenerated");
    assert!(g.obj(eater).tapped);
    let target = put(&mut g, 1, "Serra Angel");
    activate(&mut g, Action::Activate(eater, 1));
    for x in [b, c] {
        assert!(
            matches!(g.decision, Some(Decision::SacrificeCreaturesForCost { .. })),
            "{:?}",
            g.decision
        );
        assert!(
            !g.legal_actions().contains(&Action::Pick(eater)),
            "other creatures"
        );
        act(&mut g, Action::Pick(x));
    }
    run(&mut g, pick(vec![Target::Object(target)]));
    assert_eq!(g.obj(target).zone, Zone::Graveyard);
    assert_eq!((g.obj(b).zone, g.obj(c).zone), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(g.obj(keep).zone, Zone::Battlefield, "not the engine's pick");
}

#[test]
fn joraga_warcaller_kicked_twice_pumps_other_elves_by_two() {
    supported("Joraga Warcaller");
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let w = hand(&mut g, 0, "Joraga Warcaller");
    act(&mut g, Action::CastX(w, 2));
    settle(&mut g);
    assert_eq!(g.obj(w).counters, 2, "a counter per kick");
    assert_eq!((g.power(w), g.toughness(w)), (3, 3), "not itself");
    assert_eq!((g.power(elf), g.toughness(elf)), (3, 3));
    assert_eq!((g.power(theirs), g.toughness(theirs)), (1, 1), "yours only");
    g.objects[w.0 as usize].counters = 3;
    assert_eq!(g.power(elf), 4, "counted continuously");
    let unkicked = hand(&mut g, 0, "Joraga Warcaller");
    act(&mut g, Action::CastX(unkicked, 0));
    settle(&mut g);
    assert_eq!(g.obj(unkicked).counters, 0);
}

#[test]
fn dread_summons_makes_a_tapped_zombie_per_milled_creature_card() {
    supported("Dread Summons");
    let mut g = multi(4);
    // Each library's top card (the last one): a creature card on seats 0 and 2, a land on 1 and
    // 3, with a creature card under it that X = 1 doesn't reach.
    for (p, top) in ["Grizzly Bears", "Plains", "Memnite", "Plains"]
        .into_iter()
        .enumerate()
    {
        g.add_card(p, cid("Serra Angel"), Zone::Library);
        g.add_card(p, cid(top), Zone::Library);
    }
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    let ds = hand(&mut g, 0, "Dread Summons");
    act(&mut g, Action::CastX(ds, 1));
    settle(&mut g);
    for p in 0..4 {
        assert_eq!(g.players[p].library.len(), libs[p] - 1, "seat {p} milled one");
    }
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 2, "the Bears and the Memnite");
    assert!(z
        .iter()
        .all(|&x| g.obj(x).tapped && g.colors_of(x) == [false, false, true, false, false]));
    assert!(
        (1..4).all(|p| tokens(&g, p, "Zombie").is_empty()),
        "you create them"
    );
}

#[test]
fn llanowar_reborn_enters_tapped_and_grafts_its_counter_if_you_say_so() {
    supported("Llanowar Reborn");
    let mut g = game2();
    let land = hand(&mut g, 0, "Llanowar Reborn");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert!(g.obj(land).tapped);
    assert_eq!(g.obj(land).counters, 1);
    // put() adds no enters event: cast the creatures.
    let a = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, a, no_or_first);
    assert_eq!((g.obj(land).counters, g.obj(a).counters), (1, 0), "declined");
    let b = hand(&mut g, 0, "Ornithopter");
    cast_with(&mut g, b, yes_or_first);
    assert_eq!((g.obj(land).counters, g.obj(b).counters), (0, 1), "moved");
    let c = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.obj(c).counters, 0, "no counter left to move");
}

#[test]
fn chromeshell_crab_swaps_creatures_with_a_far_opponent_as_it_turns_up() {
    supported("Chromeshell Crab");
    let mut g = multi(4);
    let crab = hand(&mut g, 0, "Chromeshell Crab");
    act(&mut g, Action::CastAlternative(crab));
    settle(&mut g);
    assert!(g.obj(crab).face_down);
    let mine = put(&mut g, 0, "Memnite");
    let theirs = put(&mut g, 2, "Serra Angel"); // seat 2: not next to seat 0
    put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(crab, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        [
            Action::Yes,
            Action::Target(Target::Object(mine)),
            Action::Target(Target::Object(theirs)),
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0])
    });
    assert!(!g.obj(crab).face_down);
    assert_eq!(g.obj(theirs).controller, 0);
    assert_eq!(g.obj(mine).controller, 2);
}

#[test]
fn essence_pulse_shrinks_every_creature_by_the_life_you_gained() {
    supported("Essence Pulse");
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let ep = hand(&mut g, 0, "Essence Pulse");
    cast_with(&mut g, ep, first);
    assert_eq!(life(&g), vec![42, 40]);
    assert_eq!(
        (g.obj(mine).zone, g.obj(theirs).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(
        (g.power(angel), g.toughness(angel)),
        (2, 2),
        "-2/-2: this spell's 2 life"
    );
    turn_of(&mut g, 4, 1);
    assert_eq!(g.toughness(angel), 4, "until end of turn");
}

#[test]
fn herons_grace_champion_pumps_your_other_humans_only() {
    supported("Heron's Grace Champion");
    let mut g = game2();
    let human = put(&mut g, 0, "Thraben Inspector"); // a Human Soldier, 1/2
    let cat = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Thraben Inspector");
    let h = hand(&mut g, 0, "Heron's Grace Champion");
    cast_with(&mut g, h, first);
    assert_eq!((g.power(human), g.toughness(human)), (2, 3));
    assert!(g.keywords(human).has(Keywords::LIFELINK));
    assert_eq!(g.power(cat), 2, "not a Human");
    assert!(
        !g.keywords(theirs).has(Keywords::LIFELINK) && g.power(theirs) == 1,
        "yours"
    );
    assert_eq!(g.power(h), 3, "other Humans");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(human), 1, "until end of turn");
    assert!(!g.keywords(human).has(Keywords::LIFELINK));
}

#[test]
fn arashi_shoots_one_flier_or_channels_at_every_flier() {
    supported("Arashi, the Sky Asunder");
    let mut g = game2();
    let arashi = put(&mut g, 0, "Arashi, the Sky Asunder");
    let angel = put(&mut g, 1, "Serra Angel");
    let birds = put(&mut g, 1, "Birds of Paradise");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let a = Action::ActivateX {
        id: arashi,
        n: 0,
        victim: None,
        x: 2,
    };
    activate(&mut g, a);
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&bears), "flying only");
        pick(vec![Target::Object(angel)])(g)
    });
    assert_eq!(g.obj(angel).damage, 2);
    let card = hand(&mut g, 0, "Arashi, the Sky Asunder");
    let a = Action::ActivateX {
        id: card,
        n: 1,
        victim: None,
        x: 1,
    };
    activate(&mut g, a);
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard, "discarded");
    assert_eq!(g.obj(birds).zone, Zone::Graveyard);
    assert_eq!(g.obj(angel).damage, 3);
    assert_eq!(g.obj(bears).damage, 0);
}

#[test]
fn gisa_and_geralf_mill_four_and_cast_one_zombie_a_turn_from_the_graveyard() {
    supported("Gisa and Geralf");
    let mut g = game2();
    let lib = g.players[0].library.len();
    let gg = hand(&mut g, 0, "Gisa and Geralf");
    cast_with(&mut g, gg, first);
    assert_eq!(g.players[0].library.len(), lib - 4);
    let z1 = graveyard(&mut g, 0, "Diregraf Ghoul");
    let z2 = graveyard(&mut g, 0, "Diregraf Ghoul");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    // The lane E way's cast action for a graveyard card.
    let way = |g: &Game, c: ObjId| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::CastFromGraveyardAs(x, _) if *x == c))
    };
    assert!(way(&g, bears).is_none(), "a Zombie creature spell");
    let a = way(&g, z1).expect("a Zombie from the graveyard");
    act(&mut g, a); // picks the way, then the cast itself (as tests/w3_c_e.rs's)
    act(&mut g, Action::Cast(z1));
    settle(&mut g);
    assert_eq!(g.obj(z1).zone, Zone::Battlefield);
    assert!(way(&g, z2).is_none(), "once each turn");
    turn_of(&mut g, 4, 1);
    assert!(way(&g, z2).is_none(), "your turns only");
    turn_of(&mut g, 5, 0);
    assert!(way(&g, z2).is_some());
}

#[test]
fn imperial_recovery_unit_returns_a_small_creature_or_vehicle_card_as_it_attacks() {
    supported("Imperial Recovery Unit");
    let mut g = game2();
    let iru = put(&mut g, 0, "Imperial Recovery Unit");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let copter = graveyard(&mut g, 0, "Smuggler's Copter"); // a Vehicle, mana value 2
    let angel = graveyard(&mut g, 0, "Serra Angel"); // mana value 5
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    activate(&mut g, Action::ActivateWith(iru, 0, bears));
    settle(&mut g);
    assert!(g.types_of(iru).creature, "crewed");
    while g.pending != Pending::DeclareAttackers(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(iru));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, |g: &Game| {
        let t = object_targets(g);
        assert!(!t.contains(&angel) && !t.contains(&bolt), "{t:?}");
        pick(vec![Target::Object(copter)])(g)
    });
    assert_eq!(g.obj(copter).zone, Zone::Hand);
}

#[test]
fn crawling_sensation_mills_if_asked_and_makes_one_insect_a_turn_for_lands() {
    supported("Crawling Sensation");
    let mut g = game2();
    put(&mut g, 0, "Crawling Sensation");
    // Seat 0's library tops for its next upkeep: two lands (the last card is the top).
    g.add_card(0, cid("Forest"), Zone::Library);
    g.add_card(0, cid("Forest"), Zone::Library);
    let lib = g.players[0].library.len();
    // Seat 1's land to its own graveyard: not yours, no Insect.
    let theirs = put(&mut g, 1, "Forest");
    g.move_card(theirs, Zone::Graveyard);
    settle(&mut g);
    assert!(tokens(&g, 0, "Insect").is_empty(), "their graveyard");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Decide(0)) || (g.turn, g.step) == (5, Step::Main1)
    });
    assert!(
        g.legal_actions().contains(&Action::Yes),
        "a may: {:?}",
        g.decision
    );
    // Seat 0 may have discarded a land (a Plains) in an earlier cleanup: count from here.
    let before = tokens(&g, 0, "Insect").len();
    act(&mut g, Action::Yes);
    run(&mut g, first);
    assert_eq!(
        g.players[0].library.len(),
        lib - 2,
        "milled two (still the upkeep: no draw yet)"
    );
    let insects = tokens(&g, 0, "Insect");
    assert_eq!(insects.len(), before + 1, "two lands at once: one trigger");
    assert_eq!(g.colors_of(insects[before]), [false, false, false, false, true]);
    // A second land this turn: not the first time.
    let mine = put(&mut g, 0, "Forest");
    g.move_card(mine, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Insect").len(), before + 1, "once each turn");
}
