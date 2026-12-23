//! Cards push 4, lane U17. Scripts in src/scripts/w4_u17.rs. Helpers from handoff/push4/test_helpers.rs.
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

/// The blockers offered now.
fn blockers(g: &Game) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, .. } => Some(blocker),
            _ => None,
        })
        .collect();
    v.dedup();
    v
}

/// Seat 0 attacks: each (attacker, player). Attack triggers are left on the stack.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    for &(a, q) in attacks {
        let to = Action::AttackPlayer(a, q);
        let to = if g.n_players() > 2 { to } else { Action::Attack(a) };
        act(g, to);
    }
    act(g, Action::FinishAttacks);
}

/// To the second main phase, with no blocks.
fn no_blocks(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

#[test]
fn every_lane_w4_u17_card_is_supported() {
    for name in bolt_cards::scripts::W4_U17_SCRIPTED {
        supported(name);
    }
    // Ironwill Forger: [needs:keyword-trigger] an effect that grants myriad to the target creature until end of turn ("gains myriad until end of turn"); myriad exists only printed, for the equipped creature, or for artifact creatures
    // Agent's Toolkit: [needs:counters] an artifact that enters with one each of a +1/+1, flying, deathtouch and shield counter, and "you may move a counter from this artifact onto that creature" with the player picking the kind
    // Eumidian Wastewaker: already scripted on core-f
    // Bonecrusher Giant // Stomp: [needs:keyword-trigger][needs:other] "deals 2 damage to that spell's controller": When::BecomesTargetOfSpell doesn't pass on the spell or its controller; and "Damage can't be prevented this turn" as a one-turn effect of a spell (only permanents' static versions exist). The Adventure half itself exists
    // Xolatoyac, the Smiling Flood: [needs:counters] flood counters ("is an Island in addition to its other types for as long as it has a flood counter on it") and "untap each permanent you control with a counter on it"
    // Zanarkand, Ancient Metropolis // Lasting Fayth: already scripted on u16
    // Elenda and Azor: [needs:cost][needs:count] on attack "you may pay {X}{W}{U}{B}. If you do, draw X cards" (only plain {X} capped by a trigger's amount exists), and tokens "equal to the number of cards you've drawn this turn"
    // Gideon, Champion of Justice: [needs:count][needs:other] loyalty counters "for each creature target opponent controls", a planeswalker that becomes a creature until end of turn with P/T equal to its loyalty and is still a planeswalker, and "exile all other permanents"
    // Rowan, Scion of War: already scripted on core-d
    // Shroofus Sproutsire: [needs:token=saproling_1_1_green] ready once merged (LpPYourSubtypeDealsCombatDamageToPlayer("Saproling") with CreateTokensAmount)
    // Biovisionary: [needs:count] an end-step intervening if "you control four or more creatures named Biovisionary" (conditions count subtypes, not names)
    // Ever-Watching Threshold: [needs:keyword-trigger] "Whenever an opponent attacks, if they attacked you and/or a planeswalker you control": one trigger per declaration (existing ones are per attacker, or need two attackers)
    // Watcher of Hours: [needs:keyword-trigger] "Whenever you remove a time counter from this card while it's exiled" (suspend itself exists)
    // Flowerfoot Swordmaster: already scripted on core-f
    // Sigiled Sword of Valeron: [needs:other] a token created attacking but untapped ("a 2/2 white Knight creature token with vigilance that's attacking"); CreateTokensTappedAndAttacking always taps it
    // Spectral Searchlight: [needs:choice] "Choose a player. That player adds one mana of any color they choose": a mana ability that gives another player mana
    // Promise of Power: [needs:token=X/X black Demon with flying (0/0 base)][needs:count] and a token effect with X = "the number of cards in your hand" (entwine exists)
    // Shared Trauma: [needs:count] join forces where "each player mills X cards" (only the draw and basic-land versions exist)
    // Shadow Puppeteers: [needs:keyword-trigger][needs:other] "Whenever a creature you control with flying attacks", and that creature becoming "a red Dragon with base power and toughness 4/4 in addition to its other colors and types until end of turn"
    // Sarkhan, the Dragonspeaker: [needs:other] a planeswalker that becomes a "legendary 4/4 red Dragon creature with flying, indestructible, and haste" and stops being a planeswalker until end of turn
    // Sigardian Zealot: [needs:choice][needs:count] "choose any number of creatures with different powers", each getting +X/+X where X is the source's power
    // Kitt Kanto, Mayhem Diva: [needs:cost][needs:token=1/1 green and white Citizen] and "you may tap two untapped creatures you control. When you do": a may-tap cost picked by the player inside a triggered ability, with a reflexive trigger
    // Death Tyrant: [needs:keyword-trigger] "Whenever an attacking creature you control or a blocking creature an opponent controls dies": a dies trigger that remembers attacking and blocking
    // Essence Pulse: [needs:count] "Each creature gets -X/-X until end of turn, where X is the amount of life you gained this turn"
    // Netherese Puzzle-Ward: already scripted on core-g
    // Commence the Endgame: [needs:choice] amass Zombies X (the engine picks the Army), with X the cards in hand
    // Bygone Marvels: already scripted on core-c
    // Melek, Izzet Paragon: [needs:keyword-trigger][needs:zone-cast] "Whenever you cast an instant or sorcery spell from your library, copy it", and "you may cast instant and sorcery spells from the top of your library"
    // Chancellor of the Spires: [needs:other] "You may reveal this card from your opening hand. If you do, at the beginning of the first upkeep, each opponent mills seven cards" (the free cast exists)
    // Deeproot Historian: [needs:zone-cast] "Merfolk and Druid cards in your graveyard have retrace": retrace granted by creature type (only Six's nonland permanents version exists)
    // Necron Monolith: [needs:count] "mill three cards. For each creature card milled this way, create a ... token": a count of the creature cards just milled (the token exists)
    // Dream Pillager: [needs:count][needs:zone-cast] exile "that many cards" (the combat damage) and "until end of turn, you may cast spells from among those exiled cards" (cast only, no lands)
    // Concerted Effort: [needs:branch] each upkeep, your creatures gain a keyword "if a creature you control has" it, for flying, fear, first strike, double strike, landwalk, protection, trample and vigilance
    // Blightwing Bandit: [needs:keyword-trigger][needs:zone-cast] "Whenever you cast your first spell during each opponent's turn", and looking at then exiling that player's top card face down, playable for as long as it's exiled with mana of any type
    // Niv-Mizzet, Dracogenius: [needs:keyword-trigger] "Whenever Niv-Mizzet deals damage to a player": DealsDamageToOpponent misses its own controller, whom {U}{R} can target
    // Soulless One: already scripted on core-a
    // Curse of the Nightly Hunt: [needs:other] "Creatures enchanted player controls attack each combat if able": must-attack for all of an enchanted player's creatures
    // Curse of Thirst: [needs:count] at enchanted player's upkeep, damage to them "equal to the number of Curses attached to them"
    // Vault 11: Voter's Dilemma: [needs:choice] "Each player secretly votes for up to one creature", then destroying every creature with the most votes, or each player drawing if none got votes
    // Pestilent Spirit: [needs:other] "Instant and sorcery spells you control have deathtouch"
    // Diabolic Servitude: [needs:keyword-trigger][needs:other] an enchantment linked to the creature it returned: "When the creature put onto the battlefield with this enchantment dies, exile it and return this enchantment to its owner's hand", and exiling it when the enchantment leaves
    // Catti-brie of Mithral Hall: [needs:count][needs:cost] a +1/+1 counter "for each Equipment attached to it", and the cost "Remove all +1/+1 counters from Catti-brie" with X the number removed
    // Okiba Reckoner Raid // Nezumi Road Captain: already scripted on u15
    // Narset, Enlightened Exile: [needs:keyword-trigger][needs:zone-cast] "Creatures you control have prowess", and exiling and copying a noncreature, nonland card "with mana value less than Narset's power" from any graveyard to cast free
    // Mirko, Obsessive Theorist: [needs:keyword-trigger][needs:counters] "Whenever you surveil" (only scry-or-surveil exists), and returning a target creature card "with power less than Mirko's" with a finality counter
    // Ambulatory Reactor: [needs:other] a granted restricted mana ability: "Artifact creatures you control have {T}: Add {C}. Spend this mana only to cast an artifact spell or activate an ability of an artifact source"
    // Azlask, the Swelling Scourge: [needs:count][needs:keyword-trigger] "+X/+X ... where X is the number of experience counters you have", and granting annihilator 1 until end of turn to Scions and Spawns
    // Patron of the Nezumi: already scripted on core-f
    // Nahiri, the Harbinger: [needs:other] the target "enchantment, tapped artifact, or tapped creature" (tapped_only applies to every type), and searching an artifact or creature card onto the battlefield with haste, returned to hand at the next end step
    // Knights of the Black Rose: [needs:keyword-trigger] "Whenever an opponent becomes the monarch, if you were the monarch as the turn began"
    // Sidequest: Hunt the Mark // Yiazmat, Ultimate Mark: already scripted on p1
    // Vault 75: Middle School: [needs:other] "Exile all creatures with power 4 or greater" (only the destroy version exists)
    // Banishment: [needs:other] exiling a target and all of your opponents' other nonland permanents "with the same name ... until this enchantment leaves the battlefield" (AndSameName exiles for good and takes every player's)
    // Coin of Fate: [needs:cost][needs:choice] the cost "Exile two creature cards from your graveyard", and "An opponent chooses one of the exiled cards", one to the library's bottom and the other to the battlefield tapped
    // Jace, Vryn's Prodigy: [needs:branch] "If there are five or more cards in your graveyard" checked on resolution before the exile and return transformed; the back's −3, casting a targeted graveyard card this turn, also needs checking
    // Kelsien, the Plague: [needs:count] "+1/+1 for each experience counter you have": a static scale on experience counters (the counters and the delayed dies trigger exist)
    // Bright-Palm, Soul Awakener: already scripted on core-f
    // Curse of Bounty: [needs:other] when enchanted player is attacked, "untap all nonland permanents you control" and "each opponent attacking that player untaps all nonland permanents they control"
    // Arbiter of Knollridge: [needs:count] "each player's life total becomes the highest life total among all players"
    // The Girl in the Fireplace: [needs:keyword-trigger][needs:token=1/1 white Human Noble with vanishing 3 and "Prevent all damage that would be dealt to this token."][needs:token=2/2 white Horse with "Doctors you control have horsemanship."] horsemanship and time travel
    // Jean-Luc Picard, Luminary: [needs:keyword-trigger][needs:counters] "Whenever another historic permanent you control with mana value 3 or greater enters", and two charge counters on a target Spacecraft
    // Leyline Dowser: [needs:other] "Mill a card. You may put an instant or sorcery card milled this way into your hand" (the untap ability exists)
    // Unification: [needs:other] "The owner of up to one target creature draws two cards, then shuffles that creature into their library", and putting a Spacecraft card "from your hand or graveyard onto the battlefield"
    // Twilight Shepherd: [needs:other] "return to your hand all cards in your graveyard that were put there from the battlefield this turn" (only a to-the-battlefield version exists; persist exists)
    // Kaust, Eyes of the Glade: [needs:keyword-trigger][needs:other] "a creature you control that was turned face up this turn deals combat damage to a player", and "Turn target face-down attacking creature you control face up"
    // Sidequest: Card Collection // Magicked Card: [needs:branch] the end-step intervening if "eight or more cards are in your graveyard" (only threshold's seven exists)
    // Purestrain Genestealer: already scripted on core-h
    // Immobilizing Ink: [needs:cost] an ability granted to the enchanted creature with a discard cost ("{1}, Discard a card: Untap this creature"): granted activations are offered without a card to discard
    // Sizzling Soloist: [needs:other] on the second resolution this turn, "that creature attacks during its controller's next combat phase if able"
}

#[test]
fn summon_kujata_burns_two_stops_three_blockers_then_burns_each_opponent() {
    let mut g = multi(4);
    let near = put(&mut g, 1, "Indomitable Ancients"); // 2/10
    let far: Vec<ObjId> = (0..4).map(|_| put(&mut g, 2, "Indomitable Ancients")).collect();
    let k = hand(&mut g, 0, "Summon: Kujata");
    // I: 3 damage to each of up to two targets, never the same creature twice.
    act(&mut g, Action::Cast(k));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    act(&mut g, Action::Target(obj(near)));
    assert!(
        !object_targets(&g).contains(&near),
        "each of two different creatures"
    );
    act(&mut g, Action::Target(obj(far[0])));
    settle(&mut g);
    assert_eq!(
        (g.obj(near).damage, g.obj(far[0]).damage, g.obj(far[1]).damage),
        (3, 3, 0)
    );

    // II, on seat 0's next turn: three of seat 2's four creatures can't block.
    advance(&mut g, |g| {
        g.turn == 7 && matches!(g.pending, Pending::ChooseTarget(0))
    });
    for &c in &far[..3] {
        act(&mut g, Action::Target(obj(c)));
        if matches!(g.pending, Pending::ChooseTarget(0)) {
            assert!(!object_targets(&g).contains(&c));
        }
    }
    settle(&mut g);
    attack(&mut g, &[(k, 2)]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(2)));
    assert_eq!(blockers(&g), vec![far[3]]);

    // III: discard a mana value 4 card, draw two, 4 damage to each opponent.
    advance(&mut g, |g| g.turn == 11 && g.active == 0 && !g.items.is_empty());
    let junk = hand(&mut g, 0, "Highborn Vampire");
    let (l, n) = (life(&g), g.players[0].hand.len());
    run(&mut g, |g| {
        let l = g.legal_actions();
        let discard = Action::Discard(junk);
        if l.contains(&discard) {
            discard
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(junk).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), n + 1);
    assert_eq!(life(&g), vec![l[0], l[1] - 4, l[2] - 4, l[3] - 4]);
    assert_eq!(g.obj(k).zone, Zone::Graveyard, "sacrificed after III");
}

#[test]
fn imperial_recovery_unit_crews_and_returns_a_small_creature_or_vehicle() {
    let mut g = game2();
    let v = put(&mut g, 0, "Imperial Recovery Unit");
    let weak = put(&mut g, 0, "Memnite"); // power 1
    let crew = put(&mut g, 0, "Grizzly Bears"); // power 2
    let bear = graveyard(&mut g, 0, "Runeclaw Bear"); // creature, 2
    let mech = graveyard(&mut g, 0, "Imposter Mech"); // Vehicle, 2
    graveyard(&mut g, 0, "Aethersphere Harvester"); // Vehicle, 3
    graveyard(&mut g, 0, "Alpine Grizzly"); // creature, 3
    graveyard(&mut g, 0, "Sol Ring"); // neither
    graveyard(&mut g, 1, "Bear Cub"); // not yours
    assert!(!g.types_of(v).creature && !g.obj(weak).tapped);
    act(&mut g, Action::ActivateWith(v, 0, crew));
    settle(&mut g);
    assert!(g.types_of(v).creature && g.obj(crew).tapped);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(v));
    act(&mut g, Action::FinishAttacks);
    assert!(matches!(g.pending, Pending::ChooseTarget(0)), "{:?}", g.pending);
    let mut offered = object_targets(&g);
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, vec![bear, mech]);
    act(&mut g, Action::Target(obj(mech)));
    settle(&mut g);
    assert_eq!(
        (g.obj(mech).zone, g.obj(bear).zone),
        (Zone::Hand, Zone::Graveyard)
    );
}

#[test]
fn luminate_primordial_exiles_one_per_opponent_who_gains_its_power() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let one = put(&mut g, 1, "Alpine Grizzly"); // 4/2
    let two = put(&mut g, 2, "Fusion Elemental"); // 8/8
    let other = put(&mut g, 2, "Grizzly Bears");
    let three = put(&mut g, 3, "Gigantosaurus");
    let c = hand(&mut g, 0, "Luminate Primordial");
    let l = life(&g);
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    assert!(!object_targets(&g).contains(&mine) && !object_targets(&g).contains(&c));
    act(&mut g, Action::Target(obj(two)));
    assert!(!object_targets(&g).contains(&other), "one for each opponent");
    act(&mut g, Action::Target(obj(one)));
    assert_eq!(object_targets(&g), vec![three]);
    act(&mut g, Action::No); // up to one: none of seat 3's
    settle(&mut g);
    assert_eq!((g.obj(one).zone, g.obj(two).zone), (Zone::Exile, Zone::Exile));
    for x in [mine, other, three] {
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
    }
    assert_eq!(life(&g), vec![l[0], l[1] + 4, l[2] + 8, l[3]]);
}

#[test]
fn great_whale_untaps_the_seven_lands_you_pick() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Great Whale");
    act(&mut g, Action::Cast(c)); // seven lands tapped
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    let paid: Vec<ObjId> = lands.iter().copied().filter(|&x| g.obj(x).tapped).collect();
    assert_eq!(paid.len(), 7);
    let more: Vec<ObjId> = lands
        .iter()
        .copied()
        .filter(|&x| !g.obj(x).tapped)
        .take(3)
        .collect();
    for &x in &more {
        g.objects[x.0 as usize].tapped = true;
    }
    // Ten are tapped: the three just tapped and four of the seven, by choice.
    let want: Vec<ObjId> = more.iter().chain(&paid[..4]).copied().collect();
    let mut picks = 0;
    run(&mut g, |g| {
        let l = g.legal_actions();
        match want.iter().map(|&x| Action::Pick(x)).find(|a| l.contains(a)) {
            Some(a) => {
                picks += 1;
                a
            }
            None => l[0],
        }
    });
    assert_eq!(picks, 7);
    assert!(want.iter().all(|&x| !g.obj(x).tapped));
    assert!(paid[4..].iter().all(|&x| g.obj(x).tapped), "seven at most");
}
