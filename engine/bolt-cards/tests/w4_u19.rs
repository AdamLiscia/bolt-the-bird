//! Cards push 4, lane U19. Scripts in src/scripts/w4_u19.rs. Helpers from handoff/push4/test_helpers.rs.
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
fn every_lane_w4_u19_card_is_supported() {
    for name in bolt_cards::scripts::W4_U19_SCRIPTED {
        supported(name);
    }
    // Glistening Oil: [needs:counters] "put a -1/-1 counter on enchanted creature" — an effect putting a -1/-1 counter on the attached permanent with no target (CountersOnAttached does only +1/+1; MinusCounters needs a slot)
    // Hellish Rebuke: [needs:other] permanents your opponents control gain, until end of turn, a triggered ability: "When this permanent deals damage to the player who cast Hellish Rebuke, sacrifice this permanent. You lose 2 life."
    // Verdant Embrace: [needs:token=saproling_1_1_green][needs:other] enchanted creature has "At the beginning of each upkeep, create ..." — an upkeep trigger granted by an Aura that belongs to the creature's controller, not the Aura's
    // Wibbly-wobbly, Timey-wimey: [needs:counters][needs:choice] time travel — for each suspended card you own and each permanent you control with a time counter, you may add or remove one
    // Gaea's Blessing: [needs:other] trigger "when this card is put into your graveyard from your library" (only PutIntoGraveyardFromAnywhere exists); also up to three target cards in the target player's graveyard as real targets (ShuffleUpToFromGraveyard picks on resolution)
    // Kothophed, Soul Hoarder: [needs:keyword-trigger] "whenever a permanent owned by another player is put into a graveyard from the battlefield" — no dies trigger that checks the owner
    // Hakbal of the Surging Soul: [needs:other] "each Merfolk creature you control explores" (Explore takes one target slot); also "you may put a land card from your hand onto the battlefield. If you don't, draw a card"
    // Dark Salvation: already scripted on core-a
    // Groundskeeper: [needs:other] "target basic land card from your graveyard" — Filter::basic_only is checked only on the battlefield, never for graveyard cards
    // Extract Brain: [needs:choice][needs:zone-cast] target opponent chooses X cards from their hand; you look at them and may cast one spell from among them free
    // Hadana's Climb: [needs:branch] "then if that creature has three or more +1/+1 counters on it, transform" — a stop-unless on the +1/+1 counters of the creature in a slot
    // Umaro, Raging Yeti: already scripted on core-g
    // Lord Skitter's Blessing: [needs:branch] "if you control an enchanted creature" — a trigger condition for controlling an enchanted creature (the Wicked Role and the draw-step trigger exist)
    // Rampaging Aetherhood: already scripted on core-h
    // Planar Outburst: [needs:other] "destroy all nonland creatures" — every creature wipe also takes land creatures (awaken itself has the Scatter to the Winds recipe)
    // Astral Drift: [needs:keyword-trigger] "whenever you cycle this card or cycle another card" — only YouCycleThis and the wider YouDiscard exist, no "you cycle a card" trigger
    // Plunge into Darkness: [needs:choice] sacrifice any number of creatures, 3 life for each; and pay any amount of life, look at that many cards, one to hand, the rest exiled
    // Cliffside Rescuer: [needs:other] "target permanent you control gains protection from each of your opponents until end of turn" — protection from players exists only for a player
    // Needle Drop: [needs:other] "any target that was dealt damage this turn" — Filter::was_dealt_damage checks creatures only, so undamaged players and planeswalkers would be legal
    // March of Wretched Sorrow: [needs:cost] exile any number of black cards from your hand as it's cast, {2} less for each — ManaExt::exile_blue_cards_for_two_less is blue only
    // Thopter Shop: [needs:keyword-trigger] "whenever one or more artifact creatures you control die" — no dies trigger filtered to artifact creatures (the once-each-turn limit exists)
    // Vulpine Harvester: [needs:count] "one or more Phyrexians you control attack": target artifact card with mana value at most the attacking Phyrexians' total power
    // Denry Klin, Editor in Chief: [needs:counters][needs:choice] enters with your choice of a +1/+1, first strike or vigilance counter; copies the number of each kind of its counters onto an entering nontoken creature
    // Charnel Serenade: [needs:choice] surveil 3 (order is the engine's); also returns a creature card with a finality counter and exiles itself with three time counters as it resolves
    // Tuvasa the Sunlit: [needs:keyword-trigger] "whenever you cast your first enchantment spell each turn" — a first-of-type cast trigger that counts enchantment spells cast before Tuvasa arrived
    // Marvo, Deep Operative: already scripted on core-g
    // Nettling Nuisance: [needs:token=4/2 red Pirate with "This token can't block."][needs:multiplayer] the damaged player creates it, and it's goaded for the rest of the game by you
    // Temur War Shaman: [needs:other] manifest the top card of your library; and "whenever a permanent you control is turned face up, if it's a creature, you may have it fight" — TurnedFaceUp is the source's own only
    // Rune of Mortality: [needs:other] an Aura on any permanent that gives a creature deathtouch, or gives an Equipment "Equipped creature has deathtouch"
    // Exclusion Ritual: [needs:other] "players can't cast spells with the same name as the exiled card" — a cast ban read from the card imprinted on the source
    // Kudo, King Among Bears: [needs:other] "other creatures have base power and toughness 2/2 and are Bears" — a base P/T static reaching other permanents, every player's creatures except the source
    // Black Bolt, Inhuman King: [needs:multiplayer] "destroy target nonland permanent that player controls" — LpWBecomesTargetOfOpponent (this creature becomes the target) doesn't pass whose spell or ability it was; LpUSubtypeYouControlTargetedByOpponent does
    // Warbriar Blessing: [needs:other] "enchanted creature fights up to one target creature you don't control" — a fight between the attached creature and a slot (FightBetween needs two slots)
    // Oskar, Rubbish Reclaimer: [needs:cost][needs:zone-cast] {1} less for each different mana value among cards in your graveyard; whenever you discard a nonland card, you may cast it from your graveyard
    // Interceptor, Shadow's Hound: [needs:keyword-trigger] from the graveyard, "whenever you attack with one or more legendary creatures", pay {2}{B} to return it attacking — the graveyard attack hook is Rats-only (G13Hook::RatsAttackFromGraveyard)
    // Batroc the Leaper: [needs:count] enters trigger with up to X targets, X the times he was kicked — a trigger's X is 0, so Filter::up_to_x allows none (the counters work with enters_with_x_counters)
    // Sidequest: Catch a Fish // Cooking Campsite: already scripted on p4
    // Conjurer's Mantle: [needs:other] look at the top six, may take a card that shares a creature type with the attacking equipped creature — no such Pick
    // Battle for Bretagard: [needs:token=1/1 green Elf Warrior][needs:copy] III: choose any number of artifact and/or creature tokens with different names and copy each
    // Skyboon Evangelist: [needs:keyword-trigger] "whenever a creature with a counter on it attacks one of your opponents" — any creature, any kind of counter, players only (support 6 is fine)
    // Kathril, Aspect Warper: [needs:counters][needs:choice] for each of eleven keywords among creature cards in your graveyard, a keyword counter on a creature of your choice, then +1/+1 counters for each
    // Optimization Annex: [needs:counters] charge counters that would be put on an artifact you control are that many plus one
    // Spawning Grounds: [needs:token=5/5 green Beast with trample] enchanted land has "{T}: Create ..." (the granted ability is Footfall Crater's recipe)
    // Hildibrand Manderville // Gentleman's Rise: [needs:zone-cast] when it dies, you may cast it from your graveyard as an Adventure until the end of your next turn
    // Queen's Diamond: [needs:cost] one chosen color of mana for each charge counter, spendable only to cast your commander
    // Commander's Insignia: already scripted on core-a
    // Cheeky House-Mouse // Squeak By: [needs:other] Squeak By's "it can't be blocked by creatures with power 3 or greater this turn" — an effect giving the creature in a slot, until end of turn, "can't be blocked by creatures with power N or greater" (not_blocked_by_power_at_most is a printed N-or-less ability; Delney's small_creatures_evade_big is a static on your power-2-or-less creatures; the +1/+1 is fine)
    // Vein Drinker: [needs:other] "that creature deals damage equal to its power to this creature" — damage from the creature in a slot to the source; Fight deals none at all if Vein Drinker has left, and this must still hit with last known power
    // Rukarumel, Biologist: [needs:other] Slivers and nontoken creatures you control, your creature spells and your creature cards everywhere are the chosen type as well
    // Happily Ever After: [needs:branch] upkeep win if five colors among your permanents, six card types among permanents and graveyard cards, and life at least the starting total
    // Constable of the Realm: [needs:keyword-trigger] renown 2
    // Skyship Plunderer: [needs:counters] another counter of each kind on target permanent or player
    // Belbe, Corrupted Observer: [needs:count] at each player's postcombat main phase, the active player adds {C}{C} for each of your opponents who lost life this turn
    // Ranar the Ever-Watchful: [needs:cost][needs:keyword-trigger] first foretell each turn costs {0}; trigger on cards exiled from your hand, or permanents exiled by your spells and abilities
    // Timber Paladin: [needs:branch] base power and toughness (and keywords) set by enchanted by exactly one, exactly two, or three or more Auras — no StaticCondition counting Auras attached to the source
    // Angler Turtle: [needs:other] static "creatures your opponents control attack each combat if able" (only the one-turn effect exists)
    // Wing Shards: [needs:choice] target player sacrifices an attacking creature of their choice
    // Smoldering Stagecoach: [needs:zone-cast] the next instant spell and the next sorcery spell you cast this turn each have cascade
    // Grozoth: [needs:other] "this creature loses defender until end of turn" — LoseKeywordsEot needs a target slot, not the source
    // Deliver from Chaos: [needs:count] exile target artifact or creature, then X tokens, X its mana value (DestroySlotTokensPerManaValue destroys; borg_1_1_artifact exists)
    // Indulge // Excess: [needs:token=1/1 green and white Citizen][needs:count] tapped and attacking tokens for each creature that attacks this turn; Excess counts your creatures that dealt combat damage to a player this turn
    // Shields of Velis Vel: [needs:other] creatures target player controls get +0/+1 and gain all creature types until end of turn
    // Bribe Taker: [needs:counters][needs:choice] for each kind of counter on permanents you control, a +1/+1 counter or a counter of that kind
    // Summon: Esper Ramuh: [needs:count] damage equal to the number of noncreature, nonland cards in your graveyard
    // Leori, Sparktouched Hunter: [needs:copy] choose a planeswalker type; copy each loyalty ability of that type activated this turn
    // Arashi, the Sky Asunder: [needs:other] X damage to each creature with flying — Recipient has only FliersAndEachPlayer
    // Starfleet Communicator: [needs:copy][needs:count] copy this permanent spell as it's cast (the copy becomes a token); a granted attack trigger counting other creatures with a Communicator attached
    // Deadwood Treefolk: [needs:other] "enters or leaves the battlefield" — known trap: When::LeavesBattlefield goes to the owner, not the last controller
    // Perrie, the Pulverizer: [needs:count][needs:counters] +X/+X, X the different kinds of counters among permanents you control; and a shield counter on target creature with no control change
}

fn no_action(g: &Game, a: Action) -> bool {
    !g.legal_actions().contains(&a)
}

#[test]
fn spectral_steel_returns_another_aura_or_equipment() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Spectral Steel");
    cast_with(&mut g, s, pick(vec![Target::Object(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 4));
    let in_yard = graveyard(&mut g, 0, "Spectral Steel");
    assert!(
        no_action(&g, Action::Activate(in_yard, 0)),
        "\"another\": it can't return itself"
    );
    let aura = graveyard(&mut g, 0, "Rancor");
    let gear = graveyard(&mut g, 0, "Lightning Greaves");
    let creature = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Rancor");
    act(&mut g, Action::Activate(in_yard, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&aura) && offered.contains(&gear), "{offered:?}");
    for no in [in_yard, creature, theirs] {
        assert!(!offered.contains(&no));
    }
    run(&mut g, pick(vec![Target::Object(gear)]));
    assert_eq!(g.obj(gear).zone, Zone::Hand);
    assert_eq!(g.obj(aura).zone, Zone::Graveyard);
    assert_eq!(g.obj(in_yard).zone, Zone::Exile);
}

#[test]
fn wolfbriar_elemental_makes_a_wolf_for_each_kick() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Wolfbriar Elemental");
    act(&mut g, Action::CastX(w, 0));
    settle(&mut g);
    assert_eq!(g.obj(w).zone, Zone::Battlefield);
    assert!(tokens(&g, 0, "Wolf").is_empty(), "not kicked");

    // {2}{G}{G} and {G} three times: seven mana, five of it green.
    let mut g = game2();
    let w = hand(&mut g, 0, "Wolfbriar Elemental");
    assert!(no_action(&g, Action::CastX(w, 4)), "only five green sources");
    act(&mut g, Action::CastX(w, 3));
    settle(&mut g);
    let wolves = tokens(&g, 0, "Wolf");
    assert_eq!(wolves.len(), 3);
    for x in wolves {
        assert_eq!((g.power(x), g.toughness(x)), (2, 2));
        assert_eq!(g.colors_of(x), [false, false, false, false, true]);
    }
    assert_eq!((g.power(w), g.toughness(w)), (4, 4));
}

#[test]
fn workshop_elders_animates_a_noncreature_artifact_for_good() {
    let mut g = game2();
    put(&mut g, 0, "Workshop Elders");
    let ring = put(&mut g, 0, "Sol Ring");
    let golem = put(&mut g, 0, "Solemn Simulacrum");
    let theirs = put(&mut g, 1, "Sol Ring");
    let their_myr = put(&mut g, 1, "Solemn Simulacrum");
    assert!(g.keywords(golem).has(Keywords::FLYING));
    assert!(!g.keywords(their_myr).has(Keywords::FLYING));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::BeginCombat);
    let offered = object_targets(&g);
    assert!(offered.contains(&ring));
    assert!(!offered.contains(&golem) && !offered.contains(&theirs));
    run(&mut g, |g| {
        let want = Action::Target(Target::Object(ring));
        if g.legal_actions().contains(&want) {
            want
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!((g.power(ring), g.toughness(ring)), (4, 4));
    assert!(g.types_of(ring).artifact && g.types_of(ring).creature);
    assert!(g.keywords(ring).has(Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert!(
        g.types_of(ring).creature && g.power(ring) == 4,
        "not only until end of turn"
    );
}

#[test]
fn workshop_elders_may_be_declined() {
    let mut g = game2();
    put(&mut g, 0, "Workshop Elders");
    let ring = put(&mut g, 0, "Sol Ring");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    run(&mut g, no_or_first);
    assert!(!g.types_of(ring).creature);
    assert_eq!(g.obj(ring).counters, 0);
}

// Modes are the multisets of (return, -3/-3, goad) in printed order: 4 is one of each, 6 is -3/-3 three
// times.
#[test]
fn maestros_confluence_one_of_each_at_four_seats() {
    let mut g = multi(4);
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let gold = graveyard(&mut g, 0, "Terminate");
    let creature = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 2, "Lightning Bolt");
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let angel = put(&mut g, 2, "Serra Angel");
    let c = hand(&mut g, 0, "Maestros Confluence");
    act(&mut g, Action::CastModal(c, 4));
    let offered = object_targets(&g);
    assert!(offered.contains(&bolt));
    for no in [gold, creature, theirs] {
        assert!(
            !offered.contains(&no),
            "a monocolored instant or sorcery card of yours"
        );
    }
    act(&mut g, Action::Target(Target::Object(bolt)));
    act(&mut g, Action::Target(Target::Object(angel)));
    for p in 0..4 {
        assert!(
            g.legal_actions().contains(&Action::Target(Target::Player(p))),
            "any player"
        );
    }
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    assert_eq!((g.power(angel), g.toughness(angel)), (1, 1));
    assert!(g.is_goaded(bears[2]) && g.is_goaded(angel));
    for p in [0, 1, 3] {
        assert!(!g.is_goaded(bears[p]), "only seat 2's creatures");
    }
    // Goad lasts until seat 0's next turn (turn 7 at four seats); -3/-3 ends with this one.
    turn_of(&mut g, 4, 1);
    assert_eq!((g.power(angel), g.toughness(angel)), (4, 4));
    assert!(g.is_goaded(bears[2]));
    // Seat 2's turn 5: both goaded creatures must attack, and someone other than seat 0.
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(2));
    for x in [bears[2], angel] {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::FinishAttacks), "goaded: attacks if able");
        assert!(l.contains(&Action::AttackPlayer(x, 1)) && l.contains(&Action::AttackPlayer(x, 3)));
        assert!(
            !l.contains(&Action::AttackPlayer(x, 0)),
            "not the player who goaded it"
        );
        act(&mut g, Action::AttackPlayer(x, 3));
    }
    act(&mut g, Action::FinishAttacks);
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g), vec![40, 40, 40, 34], "2 and 4 damage to seat 3");
    assert!(!g.is_goaded(bears[2]) && !g.is_goaded(angel));
}

#[test]
fn maestros_confluence_may_shrink_one_creature_three_times() {
    let mut g = game2();
    let big = put(&mut g, 1, "Colossal Dreadmaw"); // 6/6
    let other = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Maestros Confluence");
    act(&mut g, Action::CastModal(c, 6));
    for _ in 0..2 {
        assert!(
            object_targets(&g).contains(&big),
            "each \"target creature\" is its own"
        );
        act(&mut g, Action::Target(Target::Object(big)));
    }
    assert!(object_targets(&g).contains(&big));
    act(&mut g, Action::Target(Target::Object(other)));
    settle(&mut g);
    assert_eq!(g.obj(big).zone, Zone::Graveyard);
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
}
