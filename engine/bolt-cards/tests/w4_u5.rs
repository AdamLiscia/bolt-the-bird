//! Cards push 4, lane U5. Scripts in src/scripts/w4_u5.rs. Helpers from handoff/push4/test_helpers.rs.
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

#[test]
fn every_lane_w4_u5_card_is_supported() {
    for name in bolt_cards::scripts::W4_U5_SCRIPTED {
        supported(name);
    }
    // Proteus Staff: [needs:other] "that creature's controller reveals until a creature card, onto the battlefield, the rest on the bottom in any order"
    // Synthetic Destiny: [needs:other] a delayed trigger that reveals until as many creature cards as were exiled
    // Champion's Helm: [needs:branch] a static that holds "as long as equipped creature is legendary"
    // Field of Ruin: [needs:multiplayer] "each player searches for a basic land card" after the destroy
    // Stonecoil Serpent: [needs:other] protection from multicolored
    // Heliod's Intervention: [needs:count] "target player gains twice X life" (the X-target mode exists)
    // High Perfect Morcant: [needs:multiplayer] "each opponent blights 1"
    // Witch's Clinic: [needs:other] a "target commander" filter at any timing (`commander_unless_sorcery_timing` lets any creature through at sorcery timing)
    // Conqueror's Flail: [needs:branch] "opponents can't cast spells during your turn" only while attached
    // Duplicant: [needs:copy] power, toughness and creature types of the last creature card exiled with it
    // Stuffy Doll: [needs:other] the damage dealt to it as damage to the chosen player, and "deals 1 damage to itself"
    // Spirit Link: [needs:keyword-trigger] "whenever enchanted creature deals damage, you gain that much life" (any damage, for the Aura's controller)
    // Angrath's Marauders: [needs:other] damage doubling for all your sources to anything (the flags cover opponents only, your creatures only, or everyone)
    // Grist, the Hunger Tide: [needs:token=insect_1_1_black_green][needs:other] also: a creature off the battlefield, and "repeat this process"
    // Conclave Mentor: [needs:count] "when this dies, you gain life equal to its power" (`GainLifeAndDrawSourcePower` also draws)
    // Great Hall of the Citadel: [needs:other] two mana in any combination restricted to legendary spells
    // Headless Rider: [needs:keyword-trigger] "this or another nontoken Zombie you control dies" (the existing trigger counts tokens)
    // The Warring Triad: [needs:branch] not a creature below eight graveyard cards; a mill cost on a mana ability for a target player
    // Agent of Treachery: [needs:count] "if you control three or more permanents you don't own"
    // Murderous Rider // Swift End: [needs:other] "when this dies, put it on the bottom of its owner's library"
    // Crystalline Crawler: [needs:counters] converge +1/+1 counters as it enters, and removing a +1/+1 counter as a mana ability
    // Mutational Advantage: [needs:counters] all permanents with counters gain keywords and have damage prevented (the existing grant is creatures only)
    // Crawling Sensation: [needs:token=insect_1_1_green] ready once merged, with a "land cards into your graveyard, first time each turn" trigger still to check
    // Nissa's Pilgrimage: [needs:count] spell mastery as a condition on searching for a third Forest
    // Unctus, Grand Metatect: [needs:other] a "becomes tapped" loot granted to your other blue creatures; becoming a blue artifact until end of turn
    // Profane Command: [needs:count] "target player loses X life" (the other three modes exist)
    // Voldaren Estate: [needs:cost] pay 1 life for any-color mana that only casts Vampire spells
    // Fain, the Broker: [needs:token=2/1 W/B Inkling with flying][needs:choice] and removing any counter from a creature as a cost, the player choosing the kind (`remove_any_counter` trap)
    // Conspiracy Theorist: [needs:zone-cast] "exile one of the discarded nonland cards; you may cast it this turn"
    // Aetherworks Marvel: [needs:zone-cast] "whenever a permanent you control is put into a graveyard", and casting free from the top six for six energy
    // Destroy Evil: [needs:other] a "creature with toughness 4 or greater" filter
    // Entrapment Maneuver: [needs:count] sacrificing an attacking creature, then tokens equal to its toughness
    // Windreader Sphinx: [needs:keyword-trigger] "whenever a creature with flying attacks" (anyone's)
    // Aerial Extortionist: [needs:zone-cast] the owner may cast the exiled card; "another player casts from anywhere other than their hand"
    // Fraying Sanity: [needs:count] cards put into a player's graveyard this turn
    // Wash Out: [needs:choice] return all permanents of a color chosen on resolution
    // Magma Opus: [needs:other] damage divided among only some of the targets (`Ability::divide` splits it over every target, so the two tapped permanents would be dealt damage too)
    // Day of Black Sun: [needs:other] each creature with mana value X or less loses all abilities, then those are destroyed
    // Lost Monarch of Ifnir: [needs:keyword-trigger] granting afflict 3 to other Zombies, and "a player was dealt combat damage by a Zombie this turn"
    // Ordeal of Nylea: [needs:keyword-trigger] "when you sacrifice this Aura", and a check for three +1/+1 counters on the enchanted creature
    // Adriana, Captain of the Guard: [needs:keyword-trigger] granting melee to other creatures
    // Lodestone Golem: [needs:cost] a tax on nonartifact spells (only the noncreature tax exists)
    // Pyromancer's Goggles: [needs:copy] "when that mana is spent to cast a red instant or sorcery, copy it"
    // Mobilizer Mech: [needs:keyword-trigger] "whenever this becomes crewed"
    // Deathbringer Regent: [needs:branch] "five or more other creatures on the battlefield" with cast-from-hand
    // Wojek Investigator: [needs:count] investigate once for each opponent with more cards in hand
    // Titania, Proud Pummeler: [needs:keyword-trigger] granting melee to other creatures
    // Liliana's Contract: [needs:branch] "if you control four or more Demons with different names" as an intervening if (`WinIfSubtypeDifferentNames` checks only on resolution)
    // Voracious Fell Beast: [needs:count] a Food for each creature sacrificed this way
    // Oblation: [needs:other] the owner shuffles the permanent into their library, then that owner draws two
    // Katara, Water Tribe's Hope: [needs:cost] a waterbend {X} activation cost
    // Omnath, Locus of the Void: [needs:count] +1/+1 for each unspent mana, and unspent mana becoming colorless
    // Crypt Sliver: [needs:other] all Slivers have an activated regenerate ability
    // Battle Screech: [needs:cost] flashback by tapping three white creatures
    // Gogo, Master of Mimicry: [needs:copy] copy an ability X times
    // Oviya, Automech Artisan: [needs:other] trample only while attacking an opponent; put a creature or Vehicle from hand, counters if an artifact
    // Lim-Dûl's Vault: [needs:choice] the pay-1-life repeat loop with library ordering
    // Perilous Vault: [needs:other] exile all nonland permanents at once (only the nonlegendary and one-type versions exist)
    // Brainstealer Dragon: [needs:zone-cast] play each opponent's exiled top card for as long as it stays exiled; the "opponent owns" entering trigger
    // Thranduil, Sindarin Liege // Silvan Rally: [needs:token=elf_1_1_green] the token is ready once merged; the back half also needs [needs:choice] mill four, then up to two lands
    // Tranquil Frillback: [needs:cost] pay {G} up to three times on resolution, then that many modes
    // Assemble the Entmoot: [needs:token=X/X G Treefolk (tapped, X as it's created)][needs:counters] X the life gained this turn, reach counters on them
    // Katara, Bending Prodigy: [needs:cost] a waterbend {6} activation cost
    // Merchant of Truth: [needs:keyword-trigger] Clues you control have exalted
    // Assault Suit: [needs:other] the opponent gains control of the equipped creature each upkeep; can't be sacrificed or attack you
    // Donatello, the Brains: [needs:token=mutagen][needs:other] a plus-a-token replacement once per effect (`tokens_plus_one` trap), and Partner—Character select
    // Magister of Worth: [needs:multiplayer] the grace or condemnation vote
    // Ruthless Winnower: [needs:choice] that player sacrifices a non-Elf creature of their choice
    // Crown of Gondor: [needs:branch] "if there is no monarch", and an equip cost reduced while you're the monarch
    // Council of Reeds: [needs:other] the legend rule off for creatures only, and a "cast a noncreature spell this turn" condition
    // Armory Automaton: [needs:choice] attach any number of target Equipment, any player's, to it
    // Kaito, Dancing Shadow: [needs:token=2/2 C Drone artifact creature with deathtouch and "When this token leaves the battlefield, each opponent loses 2 life and you gain 2 life."][needs:other] and activating loyalty twice
    // Mandate of Abaddon: [needs:other] destroy all creatures with power less than the target's
    // Verge Rangers: [needs:zone-cast] lands from the top of the library only while an opponent controls more lands
    // Ashling, the Limitless: [needs:zone-cast] granting evoke {4}; a token copy sacrificed unless five colors are paid
    // Pouncing Shoreshark: [needs:zone-cast] mutate
    // Eriette of the Charmed Apple: [needs:other] creatures enchanted by your Auras can't attack you; drain for the Auras you control
    // Magmatic Insight: [needs:cost] discarding a land card as an additional cost of a spell
    // Goblin Spymaster: [needs:token=1/1 R Goblin with "Creatures you control attack each combat if able."]
    // Avenge: [needs:cost] costs {2} less if a player attacked you during their last turn
    // Tide Skimmer: [needs:keyword-trigger] "whenever you attack with two or more creatures with flying"
    // Righteous Authority: [needs:count] +1/+1 per card in the enchanted creature's controller's hand; that player's extra draw
    // Elite Scaleguard: [needs:keyword-trigger] "whenever a creature you control with a +1/+1 counter on it attacks"
    // Emberwilde Captain: [needs:keyword-trigger] "whenever an opponent attacks you while you're the monarch", damage equal to their hand
    // Leonin Shikari: [needs:other] equip at instant speed on any turn (Forge Anew's is your turn only)
    // Espers to Magicite: [needs:copy] a token copy of an exiled card that is only an artifact
    // Praetor's Counsel: [needs:other] return all cards from your graveyard to your hand at once; no maximum hand size for the rest of the game by itself
    // Slicer, Hired Muscle // Slicer, High-Speed Antagonist: [needs:other] More Than Meets the Eye, living metal, and each opponent's upkeep control change
    // Rejoin the Fight: [needs:multiplayer] each opponent in turn order chooses a creature card
    // Edgar, King of Figaro: [needs:random] the first coin flips each turn come up heads
    // Fear of Sleep Paralysis: [needs:counters] opponents' stun counters can't be removed
    // Return the Favor: already scripted on w3_c_p
    // Gonti, Lord of Luxury: already scripted on core-w3-e
    // Endless Ranks of the Dead: already scripted on core-w3-a
    // Moment of Craving: already scripted on lane-w3-s12
    // Thundering Raiju: already scripted on core-w3-a
    // Deceptive Frostkite: already scripted on core-w3-c
    // Glorious Purpose: already scripted on w3_c_f
    // Zada, Hedron Grinder: already scripted on w3_c_c
    // Channeler Initiate: already scripted on w3_c_h
    // Impulsivity: already scripted on w3_c_f
    // Securitron Squadron: already scripted on core-w3-f
    // Krark's Thumb: already scripted on w3_c_g
    // Overcharged Amalgam: already scripted on w3_c_f
    // Sunfrill Imitator: already scripted on core-w3-c
    // Dark Withering: already scripted on lane-w3-d2
    // Ral Zarek: already scripted on w3_c_g
    // Liliana, Untouched by Death: already scripted on core-w3-e
    // Crystalline Giant: already scripted on w3_c_g
    // Recurring Insight: already scripted on core-w3-a
}

/// `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&c));
    c
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Taps seat 0's lands except `n` of each basic named in `keep`.
fn keep_untapped(g: &mut Game, keep: &[(&str, usize)]) {
    let mut left: Vec<(&str, usize)> = keep.to_vec();
    for l in g.permanents(0).collect::<Vec<_>>() {
        let name = g.def_of(l).name.clone();
        if !["Plains", "Island", "Swamp", "Mountain", "Forest"].contains(&name.as_str()) {
            continue;
        }
        let spare = left.iter_mut().find(|k| k.0 == name && k.1 > 0);
        g.objects[l.0 as usize].tapped = match spare {
            Some(k) => {
                k.1 -= 1;
                false
            }
            None => true,
        };
    }
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && g.obj(x).tapped)
        .count()
}

fn free_cast(g: &Game) -> bool {
    matches!(g.pending, Pending::FreeCast(_))
}

#[test]
fn devastation_tide_returns_every_nonland_permanent_and_has_miracle() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let ring = put(&mut g, 1, "Sol Ring");
    let tide = hand(&mut g, 0, "Devastation Tide");
    cast_with(&mut g, tide, first);
    for c in [bears, angel, ring] {
        assert_eq!(g.obj(c).zone, Zone::Hand);
    }
    assert_eq!(g.permanents(0).count(), 25, "lands stay");
    assert_eq!(g.permanents(1).count(), 25);

    // Drawn first on your next turn: cast for {1}{U}.
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let tide = on_top(&mut g, 0, "Devastation Tide");
    let mut guard = 0;
    while !free_cast(&g) {
        guard += 1;
        assert!(guard < 500, "no miracle window");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!((g.turn, g.active, g.step), (5, 0, Step::Draw));
    act(&mut g, Action::CastAlternative(tide));
    advance(&mut g, |g| g.items.is_empty() && !free_cast(g));
    assert_eq!(tapped_lands(&g, 0), 2, "the miracle cost");
    assert_eq!(g.obj(angel).zone, Zone::Hand);
}

#[test]
fn lupinflower_village_casts_creatures_and_finds_a_bird() {
    let mut g = game2();
    let village = put(&mut g, 0, "Lupinflower Village");
    put(&mut g, 1, "Grizzly Bears");
    keep_untapped(&mut g, &[]);
    let lions = hand(&mut g, 0, "Savannah Lions");
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    act(&mut g, Action::Activate(village, 0));
    assert!(can(&g, Action::Cast(lions)), "a creature spell");
    assert!(!can(&g, Action::Cast(swords)), "not for an instant");

    let mut g = game2();
    let village = put(&mut g, 0, "Lupinflower Village");
    let deep = on_top(&mut g, 0, "Healer's Hawk");
    let bird = on_top(&mut g, 0, "Healer's Hawk");
    let bear = on_top(&mut g, 0, "Grizzly Bears");
    for _ in 0..4 {
        on_top(&mut g, 0, "Forest");
    }
    act(&mut g, Action::Activate(village, 1));
    let mut asked = false;
    run(&mut g, |g| {
        asked = true;
        assert!(can(g, Action::Pick(bird)));
        assert!(!can(g, Action::Pick(bear)), "no Bear");
        assert!(!can(g, Action::Pick(deep)), "the seventh card");
        Action::Pick(bird)
    });
    assert!(asked);
    assert_eq!(g.obj(bird).zone, Zone::Hand);
    assert_eq!(g.obj(village).zone, Zone::Graveyard);
    assert!(
        g.players[0].library[..5].contains(&bear),
        "the rest on the bottom"
    );
    assert_eq!(g.players[0].library.last(), Some(&deep));
}

#[test]
fn orb_of_dragonkind_pays_for_dragons_and_finds_one() {
    let mut g = game2();
    let orb = put(&mut g, 0, "Orb of Dragonkind");
    keep_untapped(&mut g, &[("Mountain", 5)]);
    let dragon = hand(&mut g, 0, "Shivan Dragon"); // {4}{R}{R}
    let titan = hand(&mut g, 0, "Inferno Titan"); // {4}{R}{R}
    assert!(!can(&g, Action::Cast(dragon)));
    act(&mut g, Action::Activate(orb, 0));
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 21, "{{1}}");
    assert!(!can(&g, Action::Cast(titan)), "Dragons only");
    act(&mut g, Action::Cast(dragon));
    settle(&mut g);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);

    // Its mana activates a Dragon's ability ({R}: +1/+0).
    let mut g = game2();
    let orb = put(&mut g, 0, "Orb of Dragonkind");
    let dragon = put(&mut g, 0, "Shivan Dragon");
    keep_untapped(&mut g, &[("Mountain", 1)]);
    act(&mut g, Action::Activate(orb, 0));
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 25);
    act(&mut g, Action::Activate(dragon, 0));
    settle(&mut g);
    assert_eq!(g.power(dragon), 6);

    let mut g = game2();
    let orb = put(&mut g, 0, "Orb of Dragonkind");
    let dragon = on_top(&mut g, 0, "Shivan Dragon");
    let bear = on_top(&mut g, 0, "Grizzly Bears");
    for _ in 0..5 {
        on_top(&mut g, 0, "Forest");
    }
    act(&mut g, Action::Activate(orb, 1));
    run(&mut g, |g| {
        assert!(!can(g, Action::Pick(bear)));
        Action::Pick(dragon)
    });
    assert_eq!(g.obj(dragon).zone, Zone::Hand);
    assert_eq!(g.obj(orb).zone, Zone::Graveyard);
    assert!(g.players[0].library[..6].contains(&bear));
}

/// Declares `attacks` in this turn's combat, then resolves the triggers.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    for &(c, q) in attacks {
        act(g, Action::AttackPlayer(c, q));
    }
    act(g, Action::FinishAttacks);
    settle(g);
}

#[test]
fn long_range_sensor_charges_for_each_player_attacked_and_discovers() {
    let mut g = multi(4);
    let sensor = put(&mut g, 0, "Long-Range Sensor");
    let lions: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Savannah Lions")).collect();
    attack(&mut g, &[(lions[0], 2)]);
    assert_eq!(g.obj(sensor).kind_counters, 1, "seat 2 attacked");
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert!(!can(&g, Action::Activate(sensor, 0)), "two counters needed");
    turn_of(&mut g, 7, 0);
    attack(&mut g, &[(lions[0], 2), (lions[1], 3), (lions[2], 3)]);
    assert_eq!(g.obj(sensor).kind_counters, 3, "seats 2 and 3 attacked");
    assert!(!can(&g, Action::Activate(sensor, 0)), "only as a sorcery");
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    let dragon = on_top(&mut g, 0, "Shivan Dragon");
    act(&mut g, Action::Activate(sensor, 0));
    let mut guard = 0;
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = if can(&g, Action::Cast(bears)) {
            Action::Cast(bears)
        } else if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            yes_or_first(&g)
        };
        act(&mut g, a);
    }
    assert_eq!(g.obj(sensor).kind_counters, 1);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "discovered and cast free");
    assert_eq!(g.obj(dragon).zone, Zone::Library, "mana value above 4");
    assert_eq!(tapped_lands(&g, 0), 1, "only the ability's {{1}}");
}

#[test]
fn helix_pinnacle_gains_x_counters_and_wins_at_a_hundred() {
    let mut g = game2();
    let helix = put(&mut g, 0, "Helix Pinnacle");
    assert!(g.keywords(helix).has(Keywords::SHROUD));
    act(
        &mut g,
        Action::ActivateX {
            id: helix,
            n: 0,
            victim: None,
            x: 7,
        },
    );
    settle(&mut g);
    assert_eq!(g.obj(helix).kind_counters, 7);
    assert_eq!(tapped_lands(&g, 0), 7);
    // 99: no win at your upkeep; 100: you win.
    g.objects[helix.0 as usize].kind_counters = 99;
    turn_of(&mut g, 5, 0);
    assert_eq!(g.result, None);
    act(
        &mut g,
        Action::ActivateX {
            id: helix,
            n: 0,
            victim: None,
            x: 1,
        },
    );
    settle(&mut g);
    assert_eq!(g.obj(helix).kind_counters, 100);
    let mut guard = 0;
    while g.result.is_none() {
        guard += 1;
        assert!(guard < 500 && g.turn <= 7, "no win");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.result, Some(bolt_core::Outcome::Winner(0)));
    assert_eq!((g.turn, g.step), (7, Step::Upkeep));
}

#[test]
fn dewdrop_cure_returns_two_or_three_with_a_gift_to_the_chosen_opponent() {
    for gift in [false, true] {
        let mut g = multi(4);
        let small: Vec<ObjId> = (0..4).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
        let big = graveyard(&mut g, 0, "Serra Angel");
        let theirs = graveyard(&mut g, 2, "Grizzly Bears");
        let cure = hand(&mut g, 0, "Dewdrop Cure");
        let hands: Vec<usize> = (0..4).map(|q| g.players[q].hand.len()).collect();
        act(
            &mut g,
            if gift {
                Action::CastKicked(cure)
            } else {
                Action::Cast(cure)
            },
        );
        run(&mut g, |g| {
            if matches!(g.decision, Some(Decision::ChooseOpponent { .. })) {
                return Action::ChoosePlayer(2);
            }
            let l = object_targets(g);
            assert!(!l.contains(&big) && !l.contains(&theirs));
            match small.iter().find(|&&c| l.contains(&c)) {
                Some(&c) => Action::Target(obj_id(c)),
                None => first(g),
            }
        });
        let back = small
            .iter()
            .filter(|&&c| g.obj(c).zone == Zone::Battlefield)
            .count();
        assert_eq!(back, if gift { 3 } else { 2 });
        for q in 1..4 {
            assert_eq!(
                g.players[q].hand.len() - hands[q],
                usize::from(gift && q == 2),
                "gift {gift}: seat {q}"
            );
        }
    }
}

fn obj_id(id: ObjId) -> Target {
    Target::Object(id)
}

#[test]
fn hydroelectric_specimen_takes_a_single_target_spell() {
    for yes in [true, false] {
        let mut g = game2();
        let lions = put(&mut g, 0, "Savannah Lions");
        let specimen = hand(&mut g, 0, "Hydroelectric Specimen // Hydroelectric Laboratory");
        let shock = hand(&mut g, 1, "Shock");
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(1));
        act(&mut g, Action::Cast(shock));
        act(&mut g, Action::Target(Target::Object(lions)));
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(0));
        act(&mut g, Action::Cast(specimen)); // flash
        run(&mut g, |g| if yes { yes_or_first(g) } else { no_or_first(g) });
        assert_eq!(g.obj(specimen).zone, Zone::Battlefield);
        assert_eq!(g.obj(specimen).damage, if yes { 2 } else { 0 });
        let zone = if yes { Zone::Battlefield } else { Zone::Graveyard };
        assert_eq!(g.obj(lions).zone, zone);
    }
    // The back: a land for 3 life or tapped.
    for pay in [true, false] {
        let mut g = game2();
        let land = hand(&mut g, 0, "Hydroelectric Specimen // Hydroelectric Laboratory");
        act(&mut g, Action::PlayLand(land));
        run(&mut g, |g| if pay { yes_or_first(g) } else { no_or_first(g) });
        assert_eq!(g.obj(land).zone, Zone::Battlefield);
        assert_eq!(g.obj(land).tapped, !pay);
        assert_eq!(g.players[0].life, if pay { 37 } else { 40 });
    }
}

#[test]
fn fight_rigging_hides_a_card_and_plays_it_with_power_seven() {
    for (creature, plays) in [("Colossal Dreadmaw", true), ("Serra Angel", false)] {
        let mut g = game2();
        let c = put(&mut g, 0, creature);
        let dragon = on_top(&mut g, 0, "Shivan Dragon");
        for _ in 0..4 {
            on_top(&mut g, 0, "Forest");
        }
        let rigging = hand(&mut g, 0, "Fight Rigging");
        cast_with(&mut g, rigging, |g| {
            assert_eq!(g.legal_actions().len(), 5, "hideaway 5");
            Action::Pick(dragon)
        });
        assert_eq!(g.obj(dragon).zone, Zone::Exile);
        let tapped = tapped_lands(&g, 0);
        while g.pending != Pending::DeclareAttackers(0) {
            let a = if free_cast(&g) {
                Action::Cast(dragon)
            } else if matches!(g.pending, Pending::Priority(_)) {
                Action::PassPriority
            } else {
                first(&g)
            };
            act(&mut g, a);
        }
        assert_eq!(g.obj(c).counters, 1, "{creature}");
        let zone = if plays { Zone::Battlefield } else { Zone::Exile };
        assert_eq!(g.obj(dragon).zone, zone, "{creature}");
        assert_eq!(tapped_lands(&g, 0), tapped, "free");
    }
}

#[test]
fn beorn_makes_a_bear_and_draws_with_three() {
    for (bears, drawn) in [(1, 2), (0, 0)] {
        let mut g = game2();
        let beorn = put(&mut g, 0, "Beorn the Fierce");
        for _ in 0..bears {
            let b = put(&mut g, 0, "Grizzly Bears");
            assert_eq!((g.power(b), g.toughness(b)), (4, 4), "other Bears get +2/+2");
        }
        let theirs = put(&mut g, 1, "Grizzly Bears");
        assert_eq!(g.power(theirs), 2, "yours only");
        let angel = put(&mut g, 0, "Serra Angel");
        let hand_before = g.players[0].hand.len();
        while g.pending != Pending::DeclareAttackers(0) {
            let a = if can(&g, Action::Target(Target::Object(angel))) {
                assert!(!can(&g, Action::Target(Target::Object(theirs))));
                Action::Target(Target::Object(angel))
            } else if matches!(g.pending, Pending::Priority(_)) {
                Action::PassPriority
            } else {
                first(&g)
            };
            act(&mut g, a);
        }
        assert!(g.keywords(angel).has(Keywords::TRAMPLE));
        assert_eq!((g.power(angel), g.toughness(angel)), (6, 6), "now a Bear");
        assert_eq!(g.power(beorn), 6, "not itself");
        assert_eq!(g.players[0].hand.len() - hand_before, drawn);
        turn_of(&mut g, 4, 1);
        assert_eq!(g.power(angel), 6, "for good");
    }
}

#[test]
fn tempest_technique_storms_onto_new_targets() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    let technique = hand(&mut g, 0, "Tempest Technique");
    act(&mut g, Action::Cast(technique));
    assert!(!object_targets(&g).contains(&theirs), "a creature you control");
    act(&mut g, Action::Target(Target::Object(bears)));
    run(&mut g, pick(vec![Target::Object(lions)]));
    let auras = named(&g, 0, "Tempest Technique");
    assert_eq!(auras.len(), 2, "one spell cast before it: one copy");
    assert_eq!(tokens(&g, 0, "Tempest Technique").len(), 1, "the copy is a token");
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4), "two enchantments");
    assert_eq!(
        (g.power(lions), g.toughness(lions)),
        (4, 3),
        "the copy's new target"
    );
}
