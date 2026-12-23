//! Cards push 3, Standard lane S11. Scripts in src/scripts/w3_s11.rs. Helpers copied from
//! tests/trc_tb.rs.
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
    g.multi_combat = n > 2;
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

/// From the main phase: `attackers` attack seat `q`, and their attack triggers resolve with `f`.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "no attack: {:?} {:?}", g.step, g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
    for &a in attackers {
        if g.multi_combat {
            act(g, Action::AttackPlayer(a, q));
        } else {
            act(g, Action::Attack(a));
        }
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// The rest of combat, unblocked, answering with `f`, to the second main phase.
fn unblocked(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 400, "stuck at {:?} {:?}", g.step, g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn has(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn yard(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

/// `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != id);
    lib.push(id);
    id
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// Passes to `p`'s next end step (its triggers resolved with the first legal answer).
fn to_end(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

/// `p` casts Murder on `x` at the next chance (now, with priority) and it resolves with `f` answering.
fn kill(g: &mut Game, x: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    let mut done = false;
    run(g, |g| {
        let t = Action::Target(Target::Object(x));
        if !done && g.legal_actions().contains(&t) {
            done = true;
            return t;
        }
        f(g)
    });
    assert_ne!(zone(g, x), Zone::Battlefield);
}

/// Prefers a pick or target of these objects, then yes, then the first legal action.
fn prefer(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        for &x in &want {
            for a in [
                Action::Target(Target::Object(x)),
                Action::Pick(x),
                Action::Discard(x),
            ] {
                if l.contains(&a) {
                    return a;
                }
            }
        }
        yes_or_first(g)
    }
}

#[test]
fn every_lane_w3_s11_card_is_supported() {
    // Parked, one line each.
    // Tokens the pool doesn't have:
    // Desculpting Blast: [needs:token=1/1 colorless Drone artifact with flying and "This token can block only creatures with flying.] needs token — 1/1 colorless Drone artifact creature token with flying and "This token can block only creatures with flying."; also "if it was attacking"
    // Robotics Mastery: [needs:token=1/1 colorless Robot artifact with flying] needs token — 1/1 colorless Robot artifact creature token with flying
    // Draconautics Engineer: [needs:token=4/4 red Dinosaur Dragon with flying] needs token — 4/4 red Dinosaur Dragon creature token with flying
    // Crescent Island Temple: [needs:token=1/1 red Monk with prowess (the pool's Monk is colorless)] needs token — 1/1 red Monk creature token with prowess (the pool's Monk is colorless)
    // Speed:
    // Gastal Raider: [needs:keyword-trigger] needs speed — start your engines and max speed
    // Racers' Scoreboard: [needs:keyword-trigger] needs speed — start your engines and max speed
    // Lightwheel Enhancements: [needs:keyword-trigger] needs speed — start your engines and max speed
    // Starting Column: [needs:keyword-trigger] needs speed — start your engines and max speed
    // Void:
    // Interceptor Mechan: [needs:keyword-trigger] needs void — a nonland permanent left the battlefield or a spell was warped this turn
    // Chorale of the Void: [needs:keyword-trigger] needs void — a nonland permanent left the battlefield or a spell was warped this turn
    // Mounts and Vehicles:
    // Lagorin, Soul of Alacria: [needs:keyword-trigger] needs "attacks while saddled" — no trigger or condition reads saddled
    // Brightfield Glider: [needs:keyword-trigger] needs "attacks while saddled" — no trigger or condition reads saddled
    // Gilded Ghoda: [needs:keyword-trigger] needs "attacks while saddled" — no trigger or condition reads saddled
    // Cloudspire Coordinator: [needs:count] needs a count of Mounts and Vehicles that entered this turn — for X tokens
    // Cloudspire Captain: [needs:other] needs a "Mounts and Vehicles you control" scope — two statics would count one that is both twice
    // Thunderous Velocipede: [needs:counters] needs enters-with counters by mana value — on other creatures and Vehicles
    // Caradora, Heart of Alacria: [needs:counters] needs "one more +1/+1 counter" for Vehicles — the flag covers creatures only
    // Spectacular Pileup: [needs:other] needs "creatures and Vehicles lose indestructible, then destroy them" — no effect for either half
    // Dynamic look at the top X:
    // Seismic Sense: [needs:count] needs look at the top X — X the lands you control
    // Consult the Star Charts: [needs:count] needs look at the top X — X the lands you control
    // Station, Spacecraft and Planets:
    // Fell Gravship: [needs:other] needs an untargeted return of a creature or Spacecraft card — no such pick
    // Systems Override: [needs:branch] needs "if it's a Spacecraft, ten charge counters, removed at end step" — no such effect
    // Invasive Maneuvers: [needs:count] needs "5 damage instead if you control a Spacecraft" — no conditional amount
    // Focus Fire: [needs:count] needs damage of 2 plus your creatures and Spacecraft — no such count
    // Auras and Equipment:
    // Pain for All: [needs:other] needs "enchanted creature deals damage equal to its power" and "is dealt damage" — neither exists for an Aura
    // Meltstrider's Resolve: [needs:other] needs "enchanted creature fights" — the fight effects take the source or two slots
    // New Horizons: [needs:other] needs "enchanted land has {T}: Add two mana of any one color" — the flag gives one mana
    // Aettir and Priwen: [needs:count] needs equipped base power and toughness equal to your life total — no such scale
    // Magitek Scythe: [needs:other] needs "must be blocked this turn" on a target — only on the source or an enchanted creature
    // Cursecloth Wrappings: [needs:cost] needs embalm granted to a graveyard card — no embalm for a target
    // Gilgamesh, Master-at-Arms: [needs:count] needs look at six, any number of Equipment onto the battlefield, then attach one — no such look
    // Costume Closet: [needs:other] needs "a modified creature you control leaves the battlefield" — no such trigger
    // Avatar cards:
    // Toph, Hardheaded Teacher: [needs:other] needs "if that spell is a Lesson" on a cast trigger — no check of the spell's subtype
    // Dai Li Agents: [needs:counters] needs drain by the creatures you control with +1/+1 counters — no such count
    // Long Feng, Grand Secretariat: [needs:other] needs one trigger for a creature or land you control dying — a land creature would trigger both halves
    // Fire Nation Cadets: [needs:branch] needs "as long as a Lesson card is in your graveyard" — no such condition
    // Earth Kingdom General: [needs:counters] needs "you put +1/+1 counters on a creature" with the number — the trigger there counts any counters on anything
    // Earthen Ally: [needs:count] needs the number of colors among Allies you control — no such count
    // Fire Lord Zuko: [needs:other] needs "a permanent you control enters from exile" — no such trigger
    // Crashing Wave: [needs:cost] needs waterbend {X} as an additional cost — no such cost
    // Serpent of the Pass: [needs:cost] needs a reduction by noncreature, nonland cards in your graveyard and flash with Lessons — neither exists
    // Planetarium of Wan Shi Tong: [needs:zone-cast] needs a free cast from the top of your library once each turn — no such permission
    // Ty Lee, Chi Blocker: [needs:other] needs "doesn't untap for as long as you control this" — no such lock
    // Raven Eagle: [needs:branch] needs exile from a graveyard with a Clue if it was a creature card — no such check
    // Turtle-Duck: [needs:count] needs base power alone until end of turn — the effect sets toughness too
    // Costs and casting:
    // Kindle the Inner Flame: [needs:cost] needs flashback with behold three as a cost — no such cost
    // Scarlet Spider, Ben Reilly: [needs:cost] needs web-slinging as a cost with the returned creature's mana value — only granted web-slinging exists
    // Wickerfolk Indomitable: [needs:cost] needs a graveyard cast paying 2 life and a sacrifice — no such cost
    // Steelswarm Operator: [needs:cost] needs mana for artifact spells only and for artifact abilities only — the one flag allows both
    // The Emperor of Palamecia: [needs:branch] needs "then if it has three or more +1/+1 counters, transform it" — no such check
    // Sphinx of the Final Word: [needs:other] needs "instant and sorcery spells you control can't be countered" — flags cover creatures, a color or all spells
    // Triggers and conditions:
    // Squall, SeeD Mercenary: [needs:keyword-trigger] needs a grant to the creature that attacks alone — only exalted reads it
    // Sabotage Strategist: [needs:other] needs one trigger for the creatures attacking you — the trigger there is one per attacker
    // Dredger's Insight: [needs:other] needs "artifact and/or creature cards leave your graveyard" on any turn — the trigger is your turn only
    // Sidequest: Card Collection: [needs:other] needs "eight or more cards in your graveyard" — only threshold's seven
    // Sidequest: Play Blitzball: [needs:other] needs "a player was dealt 6 or more combat damage this turn" at end of combat — neither exists
    // Zidane, Tantalus Thief: [needs:other] needs "an opponent gains control of a permanent from you" — no such trigger
    // Phoenix Fleet Airship: [needs:other] needs "you sacrificed a permanent this turn" and eight permanents of one name — neither exists
    // Maximum Carnage: [needs:other] needs "attack each combat if able, other than you" — no such requirement
    // Tiger-Dillo: [needs:other] needs "can't attack or block unless you control another creature with power 4 or greater" — no such flag
    // Effects:
    // Adaptive Automaton: [needs:other] needs "this creature is the chosen type" on its own — only Roaming Throne's and Metallic Mimic's flags give it
    // Impostor Syndrome: [needs:copy] needs a copy of a creature that has left — the copy effect does nothing if it died before the trigger resolves
    // Oreplate Pangolin: [needs:other] needs "another artifact you control enters" — the trigger there counts the source, and a filter on the artifact fizzles if it leaves
    // Zack Fair: [needs:other] needs all kinds of its counters and an Equipment moved to the target as it is sacrificed — no such effect
    // Damage Control Crew: [needs:other] needs a graveyard target with mana value 4 or greater — graveyard filters have only a maximum
    // Valorous Stance: [needs:other] needs a target with toughness 4 or greater — the check there also takes power
    // Eerie Gravestone: [needs:choice] needs "mill four, you may take a creature card" — the return there is not optional
    // Beetle-Headed Merchants: [needs:choice] needs "you may sacrifice another creature or artifact" — the effect there allows the source
    // Chaos Spewer: [needs:branch] needs "if you don't pay, blight 2" — a declined payment can only stop
    // Strength of Will: [needs:other] needs a granted "whenever this creature is dealt damage" until end of turn — no such grant
    // Stegron the Dinosaur Man: [needs:other] needs a target that gains a creature type until end of turn — only the source can
    // Vulture, Scheming Scavenger: [needs:other] needs "other Villains you control gain flying" — the grant there includes the source
    // Kraven, Proud Predator: [needs:count] needs power equal to the greatest mana value among your permanents — no such scale
    // Dual-Sun Technique: [needs:counters] needs "if it has a +1/+1 counter on it" for a target — no such check
    // Scout for Survivors: [needs:counters] needs up to three targets with a total mana value cap, then counters on them — no such target group
    // Poison the Waters: [needs:choice] needs a chosen discard of an artifact or creature card — the choices there are nonland or other types
    // Gran Pulse Ochu: [needs:count] needs +1/+1 for each permanent card in your graveyard — no such pump
    // Riptide Gearhulk: [needs:other] needs a target put into its library third from the top — only the source or a searched card can
    // Sita Varma, Masked Racer: [needs:count] needs base power and toughness of your others equal to its power — no such effect
    // Bartz and Boko: [needs:other] needs each other Bird to deal damage equal to its power — no such effect
    // Golbez, Crystal Collector: [needs:count] needs "each opponent loses life equal to that card's power" — no such effect
    // Summon: Knights of Round: [needs:counters] needs an indestructible counter on each other creature — only on a target or the source
    // Venat, Heart of Hydaelyn: [needs:branch] needs indestructible until your next turn on a target, and a card if it's legendary — neither exists
    // Zanarkand, Ancient Metropolis: [needs:count] needs a token with a counter for each land you control — the count there is fixed
    // Dryad Militant: [needs:other] needs exile instead of a graveyard for instants and sorceries — only for all cards
    // Perfect Intimidation: [needs:other] needs a target player exiling two cards from their hand — no such effect
    // Sothera, the Supervoid: [needs:other] needs the death trigger where each opponent chooses a creature to exile, and the return when it's sacrificed — neither exists
    // Ardyn, the Usurper: [needs:copy] needs the exiled creature card copied as a 5/5 black Demon — no such copy
    // Surveil:
    // Valkyrie Aerial Unit: [needs:choice] needs surveil order choice — kept cards stay in their original order
    for name in bolt_cards::scripts::W3_S11_SCRIPTED {
        supported(name);
    }
}

#[test]
fn dundoolin_weaver_needs_three_creatures() {
    let mut g = game2();
    let land = graveyard(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Dundoolin Weaver");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, land), Zone::Graveyard, "one creature");
    put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dundoolin Weaver");
    let spell = graveyard(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&spell), "permanent cards only");
        Action::Target(Target::Object(land))
    });
    assert_eq!(zone(&g, land), Zone::Hand);
}

#[test]
fn eclipsed_boggart_takes_a_mountain_or_nothing() {
    let mut g = game2();
    let m = top(&mut g, 0, "Mountain");
    let bear = top(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Eclipsed Boggart");
    cast_with(&mut g, c, |g| {
        assert!(!g.legal_actions().contains(&Action::Pick(bear)));
        assert!(g.legal_actions().contains(&Action::No));
        Action::Pick(m)
    });
    assert_eq!(zone(&g, m), Zone::Hand);
    assert!(
        g.players[0].library[..4].contains(&bear),
        "the rest go to the bottom"
    );
}

#[test]
fn voracious_tome_skimmer_pays_life_to_draw_on_other_turns() {
    let mut g = game2();
    put(&mut g, 0, "Voracious Tome-Skimmer");
    let s = hand(&mut g, 0, "Shock");
    cast_with(&mut g, s, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[0], 40, "not on your own turn");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let (s, h) = (hand(&mut g, 0, "Shock"), hand_len(&g, 0));
    act(&mut g, Action::Cast(s));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            Action::Target(Target::Player(1))
        }
    });
    assert_eq!(
        (life(&g)[0], hand_len(&g, 0)),
        (39, h),
        "Shock out, one card drawn"
    );
}

#[test]
fn shore_lurker_surveils_one() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Shore Lurker");
    let t = top(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, |g| {
        assert!(matches!(g.decision, Some(Decision::Surveil { ref cards }) if cards == &[t]));
        yes_or_first(g)
    });
    assert!(has(&g, c, Keywords::FLYING));
}

#[test]
fn kulrath_mystic_grows_for_spells_of_four_or_more() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kulrath Mystic");
    let c = hand(&mut g, 0, "Colossal Dreadmaw");
    cast_with(&mut g, c, first);
    assert_eq!(g.power(k), 4);
    assert!(has(&g, k, Keywords::VIGILANCE));
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert_eq!(g.power(k), 4, "mana value 2 doesn't count");
}

#[test]
fn blighted_blackthorn_blights_two_to_draw_on_entering_and_attacking() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Blighted Blackthorn");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, prefer(vec![c]));
    assert_eq!((g.power(c), g.toughness(c)), (1, 5));
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (h, 39));
    g.objects[c.0 as usize].since_turn = 0;
    attack(&mut g, &[c], 1, no_or_first);
    assert_eq!(
        (g.toughness(c), hand_len(&g, 0), life(&g)[0]),
        (5, h, 39),
        "declined"
    );
}

#[test]
fn tweeze_deals_three_and_may_rummage() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Tweeze");
    let x = hand(&mut g, 0, "Plains");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Discard(x)) {
            assert!(l.contains(&Action::No), "optional");
            Action::Discard(x)
        } else {
            Action::Target(Target::Player(1))
        }
    });
    assert_eq!(life(&g)[1], 37);
    assert_eq!((zone(&g, x), hand_len(&g, 0)), (Zone::Graveyard, h - 1));
}

#[test]
fn stoic_grove_guide_exiles_itself_from_the_graveyard_for_an_elf() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Stoic Grove-Guide");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(zone(&g, c), Zone::Exile, "a cost");
    settle(&mut g);
    let e = named(&g, 0, "Elf");
    assert_eq!(e.len(), 1);
    assert_eq!((g.power(e[0]), g.toughness(e[0])), (2, 2));
    let col = g.def_of(e[0]).colors;
    assert_eq!(col, [false, false, true, false, true]);
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let c = graveyard(&mut g, 0, "Stoic Grove-Guide");
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "sorcery speed"
    );
}

#[test]
fn appa_airbends_your_permanent_or_gives_flying() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let a = hand(&mut g, 0, "Appa, Loyal Sky Bison");
    act(&mut g, Action::Cast(a));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(1)) {
            return Action::Mode(1);
        }
        assert!(!object_targets(g).contains(&a) && !object_targets(g).contains(&theirs));
        Action::Target(Target::Object(bear))
    });
    assert_eq!(zone(&g, bear), Zone::Exile);
    act(&mut g, Action::Cast(bear));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Battlefield, "cast from exile for {{2}}");
    g.objects[a.0 as usize].since_turn = 0;
    attack(&mut g, &[a], 1, |g| {
        if g.legal_actions().contains(&Action::Mode(0)) {
            Action::Mode(0)
        } else {
            Action::Target(Target::Object(bear))
        }
    });
    assert!(has(&g, bear, Keywords::FLYING));
}

#[test]
fn master_piandao_finds_a_lesson_when_attacking() {
    let mut g = game2();
    let p = put(&mut g, 0, "Master Piandao");
    let l = top(&mut g, 0, "It'll Quench Ya!");
    let bear = top(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[p], 1, |g| {
        assert!(!g.legal_actions().contains(&Action::Pick(bear)));
        Action::Pick(l)
    });
    assert_eq!(zone(&g, l), Zone::Hand);
}

#[test]
fn fatal_fissure_earthbends_when_the_creature_dies() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fatal Fissure");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    let forest = named(&g, 0, "Forest")[0];
    assert_eq!(counters(&g, forest), 0);
    kill(&mut g, bear, |g| {
        assert!(object_targets(g).iter().all(|&x| g.obj(x).controller == 0));
        Action::Target(Target::Object(forest))
    });
    assert_eq!((g.power(forest), g.toughness(forest)), (4, 4));
    assert!(has(&g, forest, Keywords::HASTE));
}

#[test]
fn ozais_cruelty_burns_a_player_who_discards_two() {
    let mut g = game_n(4);
    for p in 0..4 {
        for _ in 0..3 {
            hand(&mut g, p, "Plains");
        }
    }
    let c = hand(&mut g, 0, "Ozai's Cruelty");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if let Pending::Decide(p) = g.pending {
            assert_eq!(p, 2, "that player chooses");
        }
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![before[0] - 1, before[1], before[2] - 2, before[3]]);
}

#[test]
fn zhao_firebends_and_pumps_on_sacrifices() {
    let mut g = game2();
    let z = put(&mut g, 0, "Zhao, Ruthless Admiral");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let f = put(&mut g, 0, "Curious Farm Animals");
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, no_or_first);
    assert_eq!((g.power(z), g.power(bear)), (4, 3));
    g.manual_mana[0] = true;
    act_attack_mana(&mut g, z);
}

/// Zhao attacks: his firebending leaves two red mana in the pool.
fn act_attack_mana(g: &mut Game, z: ObjId) {
    attack(g, &[z], 1, first);
    assert_eq!(g.players[0].pool.iter().filter(|m| m.colors[3]).count(), 2);
}

#[test]
fn curious_farm_animals_destroys_up_to_one_and_gains_life() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let f = put(&mut g, 0, "Curious Farm Animals");
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!((zone(&g, ring), zone(&g, f)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(life(&g)[0], 43);
    let f = put(&mut g, 0, "Curious Farm Animals");
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, no_or_first);
    assert_eq!(life(&g)[0], 46, "no target needed");
}

#[test]
fn water_tribe_captain_pumps_your_team() {
    let mut g = game2();
    let w = put(&mut g, 0, "Water Tribe Captain");
    let t = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!((g.power(w), g.toughness(w), g.power(t)), (4, 4, 2));
}

#[test]
fn itll_quench_ya_counters_unless_two_is_paid() {
    for pays in [true, false] {
        let mut g = game2();
        let bear = hand(&mut g, 0, "Grizzly Bears");
        let q = hand(&mut g, 1, "It'll Quench Ya!");
        act(&mut g, Action::Cast(bear));
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::Cast(q));
        run(&mut g, |g| if pays { yes_or_first(g) } else { no_or_first(g) });
        assert_eq!(
            zone(&g, bear),
            if pays { Zone::Battlefield } else { Zone::Graveyard }
        );
    }
}

#[test]
fn merchant_of_many_hats_returns_to_hand() {
    let mut g = game2();
    let m = graveyard(&mut g, 0, "Merchant of Many Hats");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(zone(&g, m), Zone::Hand);
}

#[test]
fn badgermole_earthbends_and_gives_countered_creatures_trample() {
    let mut g = game2();
    let forest = named(&g, 0, "Forest")[0];
    let b = hand(&mut g, 0, "Badgermole");
    cast_with(&mut g, b, pick(vec![Target::Object(forest)]));
    assert_eq!(g.power(forest), 2);
    assert!(has(&g, forest, Keywords::TRAMPLE) && has(&g, forest, Keywords::HASTE));
    assert!(!has(&g, b, Keywords::TRAMPLE));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(forest)]));
    assert_eq!(zone(&g, forest), Zone::Battlefield, "returned");
    assert!(g.obj(forest).tapped && counters(&g, forest) == 0);
}

#[test]
fn pretending_poxbearers_leaves_an_ally() {
    let mut g = game2();
    let p = put(&mut g, 0, "Pretending Poxbearers");
    kill(&mut g, p, first);
    let a = named(&g, 0, "Ally");
    assert_eq!(a.len(), 1);
    assert_eq!((g.power(a[0]), g.def_of(a[0]).colors[0]), (1, true));
}

#[test]
fn kyoshi_village_enters_tapped_and_cashes_in() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Kyoshi Village");
    act(&mut g, Action::PlayLand(k));
    assert!(g.obj(k).tapped);
    let m = g.def_of(k).mana.unwrap();
    assert_eq!(m.colors, [true, false, false, false, true]);
    let k = put(&mut g, 0, "Kyoshi Village");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(k, 0));
    settle(&mut g);
    assert_eq!((zone(&g, k), hand_len(&g, 0)), (Zone::Graveyard, h + 1));
}

#[test]
fn web_of_life_and_destiny_puts_a_creature_in_each_combat() {
    let mut g = game_with(2, 1);
    for _ in 0..3 {
        put(&mut g, 0, "Grizzly Bears");
    }
    let w = hand(&mut g, 0, "Web of Life and Destiny");
    act(&mut g, Action::Cast(w)); // five lands and three creatures
    settle(&mut g);
    assert_eq!(zone(&g, w), Zone::Battlefield, "convoked");
    let giant = top(&mut g, 0, "Colossal Dreadmaw");
    advance_with(&mut g, |g| g.step == Step::BeginCombat, first);
    run(&mut g, |g| {
        assert!(g.legal_actions().contains(&Action::No));
        Action::Pick(giant)
    });
    assert_eq!(zone(&g, giant), Zone::Battlefield);
}

/// `advance`, with the first legal answer replaced by `f`.
fn advance_with(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn spectacular_spider_man_flies_and_shields_the_team() {
    let mut g = game2();
    let s = put(&mut g, 0, "Spectacular Spider-Man");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert!(has(&g, s, Keywords::FLYING) && !has(&g, bear, Keywords::FLYING));
    act(&mut g, Action::Activate(s, 1));
    settle(&mut g);
    assert_eq!(zone(&g, s), Zone::Graveyard);
    assert!(has(&g, bear, Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE)));
}

#[test]
fn agent_venom_draws_for_nontoken_deaths_only() {
    let mut g = game2();
    put(&mut g, 0, "Agent Venom");
    let p = put(&mut g, 0, "Pretending Poxbearers");
    let h = hand_len(&g, 0);
    kill(&mut g, p, first);
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (h + 1, 39));
    let ally = named(&g, 0, "Ally")[0];
    let s = hand(&mut g, 0, "Shock");
    cast_with(&mut g, s, pick(vec![Target::Object(ally)]));
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (h + 1, 39), "a token");
}

#[test]
fn city_pigeon_leaves_food_when_it_leaves() {
    let mut g = game2();
    let p = put(&mut g, 0, "City Pigeon");
    let w = hand(&mut g, 0, "Whoosh!");
    cast_with(&mut g, w, pick(vec![Target::Object(p)]));
    assert_eq!(zone(&g, p), Zone::Hand);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn whoosh_draws_when_kicked() {
    for kicked in [false, true] {
        let mut g = game2();
        let ring = put(&mut g, 1, "Sol Ring");
        let w = hand(&mut g, 0, "Whoosh!");
        let h = hand_len(&g, 0);
        act(
            &mut g,
            if kicked {
                Action::CastKicked(w)
            } else {
                Action::Cast(w)
            },
        );
        run(&mut g, pick(vec![Target::Object(ring)]));
        assert_eq!(zone(&g, ring), Zone::Hand);
        assert_eq!(hand_len(&g, 0), h - 1 + usize::from(kicked));
    }
}

#[test]
fn venomized_cat_mills_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Venomized Cat");
    let y = yard(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(yard(&g, 0), y + 2);
    assert!(has(&g, c, Keywords::DEATHTOUCH));
}

#[test]
fn ominous_asylum_enters_tapped_and_surveils() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Ominous Asylum");
    act(&mut g, Action::PlayLand(k));
    assert!(g.obj(k).tapped);
    assert_eq!(
        g.def_of(k).mana.unwrap().colors,
        [false, false, true, true, false]
    );
    let k = put(&mut g, 0, "Ominous Asylum");
    act(&mut g, Action::Activate(k, 0));
    let mut seen = false;
    run(&mut g, |g| {
        seen |= matches!(g.decision, Some(Decision::Surveil { ref cards }) if cards.len() == 1);
        first(g)
    });
    assert!(seen && zone(&g, k) == Zone::Battlefield);
}

#[test]
fn the_spots_portal_costs_two_life_without_a_villain() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "The Spot's Portal");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert_eq!(g.players[1].library[0], bear, "on the bottom");
    assert_eq!(life(&g)[0], 38);
    put(&mut g, 0, "Venomized Cat");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "The Spot's Portal");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert_eq!((g.players[1].library[0], life(&g)[0]), (bear, 38));
}

#[test]
fn amazing_acrobatics_counters_taps_or_both() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    let s = hand(&mut g, 0, "Shock");
    let c = hand(&mut g, 1, "Amazing Acrobatics");
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::CastModal(c, 2));
    let picks = [s, a, b];
    let mut k = 0;
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(Target::Object(picks[k])));
        k += 1;
    }
    assert_eq!(k, 3);
    settle(&mut g);
    assert_eq!((zone(&g, s), life(&g)[1]), (Zone::Graveyard, 40));
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    // One creature alone, with the second mode.
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Amazing Acrobatics");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 0)),
        "no spell to counter"
    );
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert!(g.obj(a).tapped);
}

#[test]
fn biotech_specialist_makes_a_lander_and_burns_on_artifact_sacrifices() {
    let mut g = game_n(4);
    let b = hand(&mut g, 0, "Biotech Specialist");
    cast_with(&mut g, b, first);
    let l = tokens(&g, 0, "Lander")[0];
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, |g| {
        assert!(
            !g.legal_actions().contains(&Action::Target(Target::Player(0))),
            "an opponent"
        );
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands + 1);
}

#[test]
fn dauntless_scrapbot_exiles_each_opponents_graveyard() {
    let mut g = game_n(4);
    let cards: Vec<ObjId> = (0..4).map(|p| graveyard(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Dauntless Scrapbot");
    cast_with(&mut g, c, first);
    let z: Vec<Zone> = cards.iter().map(|&x| zone(&g, x)).collect();
    assert_eq!(z, vec![Zone::Graveyard, Zone::Exile, Zone::Exile, Zone::Exile]);
    assert_eq!(tokens(&g, 0, "Lander").len(), 1);
}

#[test]
fn zealous_display_untaps_only_on_other_turns() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let z = hand(&mut g, 0, "Zealous Display");
    cast_with(&mut g, z, first);
    assert_eq!((g.power(b), g.obj(b).tapped), (4, true));
    advance(&mut g, |g| {
        g.active == 1 && g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    act(&mut g, Action::PassPriority);
    g.objects[b.0 as usize].tapped = true;
    let z = hand(&mut g, 0, "Zealous Display");
    cast_with(&mut g, z, first);
    assert_eq!((g.power(b), g.obj(b).tapped), (4, false));
}

#[test]
fn lost_in_space_lets_the_owner_choose() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Lost in Space");
    act(&mut g, Action::Cast(c));
    let (mut owner, mut surveil) = (false, false);
    run(&mut g, |g| {
        if let Pending::Decide(p) = g.pending {
            if matches!(g.decision, Some(Decision::Surveil { ref cards }) if cards.len() == 1) {
                assert_eq!(p, 0);
                surveil = true;
            } else {
                assert_eq!(p, 1, "its owner");
                owner = true;
            }
        }
        first(g)
    });
    assert!(owner && surveil);
    assert_eq!(zone(&g, ring), Zone::Library);
}

#[test]
fn beamsaw_prospector_leaves_a_lander() {
    let mut g = game2();
    let p = put(&mut g, 0, "Beamsaw Prospector");
    kill(&mut g, p, first);
    assert_eq!(tokens(&g, 0, "Lander").len(), 1);
}

#[test]
fn drix_fatemaker_counters_and_warps() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let d = hand(&mut g, 0, "Drix Fatemaker");
    act(&mut g, Action::CastAlternative(d));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(counters(&g, bear), 1);
    assert!(has(&g, bear, Keywords::TRAMPLE) && !has(&g, d, Keywords::TRAMPLE));
    advance(&mut g, |g| g.active == 1);
    assert_eq!(zone(&g, d), Zone::Exile, "warped");
    assert!(!has(&g, bear, Keywords::TRAMPLE));
}

#[test]
fn shattered_wings_needs_flying_on_a_creature() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let bird = put(&mut g, 1, "Serra Angel");
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Shattered Wings");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&bird) && t.contains(&ring) && !t.contains(&bear));
    let mut seen = false;
    run(&mut g, |g| {
        seen |= matches!(g.decision, Some(Decision::Surveil { .. }));
        pick(vec![Target::Object(bird)])(g)
    });
    assert!(seen && zone(&g, bird) == Zone::Graveyard);
}

#[test]
fn susurian_voidborn_drains_a_target_opponent() {
    let mut g = game_n(4);
    let v = put(&mut g, 0, "Susurian Voidborn");
    let ring = put(&mut g, 0, "Sol Ring");
    let n = hand(&mut g, 0, "Naturalize");
    cast_with(&mut g, n, pick(vec![Target::Object(ring), Target::Player(2)]));
    assert_eq!(life(&g), vec![41, 40, 39, 40]);
    kill(&mut g, v, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![42, 39, 39, 40]);
    let v = hand(&mut g, 0, "Susurian Voidborn");
    act(&mut g, Action::CastAlternative(v));
    settle(&mut g);
    assert_eq!(zone(&g, v), Zone::Battlefield);
}

#[test]
fn eumidian_terrabotanist_gains_on_landfall() {
    let mut g = game2();
    put(&mut g, 0, "Eumidian Terrabotanist");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn drill_too_deep_charges_or_destroys() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Hearthhull, the Worldseed");
    let planet = put(&mut g, 0, "Susur Secundi, Void Altar");
    let theirs = put(&mut g, 1, "Hearthhull, the Worldseed");
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Drill Too Deep");
    act(&mut g, Action::CastModal(c, 0));
    let t = object_targets(&g);
    assert!(t.contains(&planet) && t.contains(&mine) && !t.contains(&theirs) && !t.contains(&ring));
    run(&mut g, pick(vec![Target::Object(planet)]));
    assert_eq!(g.obj(planet).kind_counters, 5);
    let c = hand(&mut g, 0, "Drill Too Deep");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

#[test]
fn the_crystals_chosen_makes_four_heroes_with_counters() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "The Crystal's Chosen");
    cast_with(&mut g, c, first);
    let h = tokens(&g, 0, "Hero");
    assert_eq!(h.len(), 4);
    assert!(h.iter().all(|&x| g.power(x) == 2 && counters(&g, x) == 1));
    assert_eq!(counters(&g, bear), 1);
}

#[test]
fn fire_magic_costs_more_for_each_tier() {
    let mut g = game_with(2, 1); // five lands
    let (bear, big) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 1, "Colossal Dreadmaw"),
    );
    let c = hand(&mut g, 0, "Fire Magic");
    assert!(g.legal_actions().contains(&Action::CastModal(c, 1)));
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 2)),
        "{{5}}{{R}} is six mana"
    );
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(
        (zone(&g, bear), zone(&g, big)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    let mut g = game2();
    let (hydra, big) = (
        put(&mut g, 0, "Giant Cindermaw"),
        put(&mut g, 1, "Colossal Dreadmaw"),
    );
    let c = hand(&mut g, 0, "Fire Magic");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert_eq!(
        (zone(&g, hydra), zone(&g, big)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    let s = hand(&mut g, 0, "Fire Magic");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::CastModal(s, 0));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Battlefield, "one damage");
}

#[test]
fn rydias_return_pumps_or_regrows() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let (a, b) = (graveyard(&mut g, 0, "Forest"), graveyard(&mut g, 0, "Sol Ring"));
    let s = graveyard(&mut g, 0, "Shock");
    let c = hand(&mut g, 0, "Rydia's Return");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!((g.power(bear), g.toughness(bear)), (5, 5));
    let c = hand(&mut g, 0, "Rydia's Return");
    act(&mut g, Action::CastModal(c, 1));
    assert!(!object_targets(&g).contains(&s));
    run(&mut g, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Hand));
}

#[test]
fn locke_cole_loots() {
    let mut g = game_n(4);
    let l = put(&mut g, 0, "Locke Cole");
    let lens = |g: &Game| (0..4).map(|p| (hand_len(g, p), yard(g, p))).collect::<Vec<_>>();
    let before = lens(&g);
    attack(&mut g, &[l], 2, first);
    unblocked(&mut g, |g| {
        assert_eq!(g.pending, Pending::Decide(0), "you discard");
        first(g)
    });
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
    let after = lens(&g);
    assert_eq!(after[0], (before[0].0, before[0].1 + 1));
    assert_eq!(after[1..], before[1..]);
}

#[test]
fn paladins_arms_make_a_warded_knight() {
    let mut g = game2();
    let e = hand(&mut g, 0, "Paladin's Arms");
    cast_with(&mut g, e, first);
    let h = tokens(&g, 0, "Hero")[0];
    assert_eq!((g.power(h), g.toughness(h)), (3, 2));
    assert!(g.has_subtype(h, "Knight") && g.has_subtype(h, "Hero"));
    // Ward {1}: the opponent, with one land for Shock, can't pay.
    let lands: Vec<ObjId> = g.permanents(1).filter(|&x| g.types_of(x).land).collect();
    let mut keep = true;
    for x in lands {
        if g.def_of(x).name == "Mountain" && keep {
            keep = false;
        } else {
            g.objects[x.0 as usize].tapped = true;
        }
    }
    act(&mut g, Action::PassPriority);
    let s = hand(&mut g, 1, "Shock");
    if !matches!(g.pending, Pending::Priority(1)) {
        advance(&mut g, |g| matches!(g.pending, Pending::Priority(1)));
    }
    act(&mut g, Action::Cast(s));
    run(&mut g, pick(vec![Target::Object(h)]));
    assert_eq!((zone(&g, h), zone(&g, s)), (Zone::Battlefield, Zone::Graveyard));
}

#[test]
fn warriors_sword_makes_a_warrior_and_equips_for_five() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Warrior's Sword");
    cast_with(&mut g, e, first);
    let h = tokens(&g, 0, "Hero")[0];
    assert_eq!(
        (g.power(h), g.toughness(h), g.has_subtype(h, "Warrior")),
        (4, 3, true)
    );
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(
        (g.power(bear), g.power(h), g.has_subtype(h, "Warrior")),
        (5, 1, false)
    );
}

#[test]
fn dreams_of_laguna_surveils_draws_and_flashes_back() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Dreams of Laguna");
    for k in 0..2 {
        let t = top(&mut g, 0, "Grizzly Bears");
        let h = hand_len(&g, 0);
        act(
            &mut g,
            if k == 0 {
                Action::Cast(c)
            } else {
                Action::CastFlashback(c)
            },
        );
        let mut seen = false;
        run(&mut g, |g| {
            seen |= matches!(g.decision, Some(Decision::Surveil { ref cards }) if cards == &[t]);
            first(g)
        });
        assert!(seen);
        assert_eq!(hand_len(&g, 0), h + k);
    }
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn stuck_in_summoners_sanctum_locks_a_permanent() {
    let mut g = game2();
    let f = put(&mut g, 1, "Curious Farm Animals");
    let land = named(&g, 1, "Forest")[0];
    let c = hand(&mut g, 0, "Stuck in Summoner's Sanctum");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&land));
    run(&mut g, pick(vec![Target::Object(f)]));
    assert!(g.obj(f).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(f).tapped, "doesn't untap");
    assert!(!g.legal_actions().contains(&Action::Activate(f, 0)));
    // Flash: at instant speed, on an artifact.
    act(&mut g, Action::PassPriority);
    let c = hand(&mut g, 0, "Stuck in Summoner's Sanctum");
    assert!(g.legal_actions().contains(&Action::Cast(c)));
}

#[test]
fn resentful_revelation_takes_one_of_three() {
    let mut g = game2();
    let t: Vec<ObjId> = (0..3).map(|_| top(&mut g, 0, "Plains")).collect();
    let c = hand(&mut g, 0, "Resentful Revelation");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert!(!g.legal_actions().contains(&Action::No), "one must be taken");
        Action::Pick(t[1])
    });
    let z: Vec<Zone> = t.iter().map(|&x| zone(&g, x)).collect();
    assert_eq!(z, vec![Zone::Graveyard, Zone::Hand, Zone::Graveyard]);
    act(&mut g, Action::CastFlashback(c));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn hill_gigas_cycles_for_a_mountain() {
    let mut g = game2();
    let m = top(&mut g, 0, "Mountain");
    let c = hand(&mut g, 0, "Hill Gigas");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert_eq!(
        g.players[0]
            .hand
            .iter()
            .filter(|&&x| g.def_of(x).name == "Mountain")
            .count(),
        1
    );
    let _ = m;
    let c = put(&mut g, 0, "Hill Gigas");
    assert!(has(&g, c, Keywords::TRAMPLE) && has(&g, c, Keywords::HASTE));
}

#[test]
fn gohn_and_windurst_enter_tapped_for_two_colors() {
    for (name, colors) in [
        ("Gohn, Town of Ruin", [false, false, true, false, true]),
        ("Windurst, Federation Center", [true, false, false, false, true]),
    ] {
        let mut g = game2();
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        assert!(g.obj(l).tapped);
        assert_eq!(g.def_of(l).mana.unwrap().colors, colors);
    }
}

#[test]
fn exhaust_abilities_work_once() {
    let mut g = game_with(2, 3);
    let p = put(&mut g, 0, "Pacesetter Paragon");
    let s = put(&mut g, 0, "Skystreak Engineer");
    let m = put(&mut g, 0, "Stampeding Scurryfoot");
    for (x, n) in [(p, 1), (s, 2), (m, 1)] {
        act(&mut g, Action::Activate(x, 0));
        settle(&mut g);
        assert_eq!(counters(&g, x), n);
        assert!(!g.legal_actions().contains(&Action::Activate(x, 0)), "only once");
    }
    assert!(has(&g, p, Keywords::DOUBLE_STRIKE));
    let e = tokens(&g, 0, "Elephant");
    assert_eq!(e.len(), 1);
    assert_eq!(
        (g.power(e[0]), g.toughness(e[0]), g.def_of(e[0]).colors[4]),
        (3, 3, true)
    );
    advance(&mut g, |g| g.active == 1);
    assert!(!has(&g, p, Keywords::DOUBLE_STRIKE));
}

#[test]
fn plow_through_fights_or_destroys_a_vehicle() {
    let mut g = game2();
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let car = put(&mut g, 1, VEHICLE);
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Plow Through");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!(
        (zone(&g, bear), zone(&g, big)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    let c = hand(&mut g, 0, "Plow Through");
    act(&mut g, Action::CastModal(c, 1));
    assert!(!object_targets(&g).contains(&ring) && !object_targets(&g).contains(&big));
    run(&mut g, pick(vec![Target::Object(car)]));
    assert_eq!(zone(&g, car), Zone::Graveyard);
}

const VEHICLE: &str = "Great Gilded Boat";

#[test]
fn gearseeker_serpent_has_affinity_and_gets_unblockable() {
    let mut g = game_with(2, 1); // five lands
    let c = hand(&mut g, 0, "Gearseeker Serpent");
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
    put(&mut g, 0, "Ornithopter");
    put(&mut g, 0, "Ornithopter");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "{{U}}{{U}} from one Island"
    );
    let mut g = game2();
    let c = put(&mut g, 0, "Gearseeker Serpent");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert!(has(&g, c, Keywords::UNBLOCKABLE));
    assert_eq!(
        g.def_of(c).reduction,
        Some(bolt_core::Reduction::PerArtifactYouControl)
    );
}

#[test]
fn grim_javelineer_surveils_when_the_attacker_dies() {
    let mut g = game2();
    let j = put(&mut g, 0, "Grim Javelineer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bear], 1, |g| {
        assert!(!object_targets(g).contains(&j), "attacking creatures only");
        Action::Target(Target::Object(bear))
    });
    assert_eq!(g.power(bear), 3);
    let mut seen = false;
    kill(&mut g, bear, |g| {
        seen |= matches!(g.decision, Some(Decision::Surveil { ref cards }) if cards.len() == 1);
        first(g)
    });
    assert!(seen);
}

#[test]
fn syphon_fuel_and_bestow_greatness_change_a_creature() {
    let mut g = game2();
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Syphon Fuel");
    cast_with(&mut g, c, pick(vec![Target::Object(big)]));
    assert_eq!((zone(&g, big), life(&g)[0]), (Zone::Graveyard, 42));
    let c = hand(&mut g, 0, "Bestow Greatness");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (6, 6));
    assert!(has(&g, bear, Keywords::TRAMPLE));
}

#[test]
fn ball_lightning_is_sacrificed_at_the_end_step() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Ball Lightning");
    cast_with(&mut g, b, first);
    attack(&mut g, &[b], 1, first);
    unblocked(&mut g, first);
    assert_eq!((life(&g)[1], zone(&g, b)), (34, Zone::Battlefield));
    advance(&mut g, |g| g.active == 1);
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn leonin_vanguard_needs_three_creatures() {
    let mut g = game2();
    let v = put(&mut g, 0, "Leonin Vanguard");
    put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.step == Step::BeginCombat && g.items.is_empty());
    settle(&mut g);
    assert_eq!((g.power(v), life(&g)[0]), (1, 40));
    let mut g = game2();
    let v = put(&mut g, 0, "Leonin Vanguard");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.step == Step::BeginCombat);
    settle(&mut g);
    assert_eq!((g.power(v), g.toughness(v), life(&g)[0]), (2, 2, 41));
}

#[test]
fn goblin_oriflamme_pumps_attackers() {
    let mut g = game2();
    put(&mut g, 0, "Goblin Oriflamme");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    attack(&mut g, &[a], 1, first);
    assert_eq!((g.power(a), g.toughness(a), g.power(b)), (3, 2, 2));
}

#[test]
fn giant_cindermaw_stops_life_gain_for_everyone() {
    let mut g = game2();
    let c = put(&mut g, 1, "Giant Cindermaw");
    let h = put(&mut g, 0, "Herald of Faith");
    attack(&mut g, &[h], 1, first);
    assert_eq!(life(&g)[0], 40);
    assert!(has(&g, c, Keywords::TRAMPLE));
}

#[test]
fn herald_of_faith_gains_two_on_attack() {
    let mut g = game2();
    let h = put(&mut g, 0, "Herald of Faith");
    attack(&mut g, &[h], 1, first);
    assert_eq!(life(&g)[0], 42);
}

#[test]
fn goblin_smuggler_smuggles_another_small_creature() {
    let mut g = game2();
    let s = put(&mut g, 0, "Goblin Smuggler");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(s, 0));
    let t = object_targets(&g);
    assert!(!t.contains(&s) && !t.contains(&big));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(has(&g, bear, Keywords::UNBLOCKABLE) && g.obj(s).tapped);
}

#[test]
fn dive_down_saves_your_creature() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dive Down");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (2, 5));
    assert!(has(&g, bear, Keywords::HEXPROOF));
}

#[test]
fn vampire_interloper_cant_block() {
    let mut g = game2();
    let v = put(&mut g, 1, "Vampire Interloper");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bear], 1, first);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 100);
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Block { blocker, .. } if *blocker == v)));
        let a = if matches!(g.pending, Pending::DeclareBlockers(_)) {
            Action::FinishBlocks
        } else {
            first(&g)
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g)[1], 38);
}

#[test]
fn susur_secundi_stations_then_turns_creatures_into_cards() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Susur Secundi, Void Altar");
    act(&mut g, Action::PlayLand(s));
    assert!(g.obj(s).tapped);
    g.objects[s.0 as usize].tapped = false;
    let (a, b) = (
        put(&mut g, 0, "Colossal Dreadmaw"),
        put(&mut g, 0, "Colossal Dreadmaw"),
    );
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(s, 0, a));
    settle(&mut g);
    assert_eq!(g.obj(s).kind_counters, 6);
    assert!(!g.legal_actions().contains(&Action::ActivateWith(s, 1, bear)));
    act(&mut g, Action::ActivateWith(s, 0, b));
    settle(&mut g);
    let h = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(s, 1, bear));
    settle(&mut g);
    assert_eq!(
        (zone(&g, bear), hand_len(&g, 0), life(&g)[0]),
        (Zone::Graveyard, h + 2, 38)
    );
    assert!(g.obj(s).tapped && !g.types_of(s).creature);
}

#[test]
fn singularity_rupture_wipes_and_mills_chosen_players() {
    for chosen in [vec![2], vec![0, 2], vec![]] {
        let mut g = game_n(4);
        let bear = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Singularity Rupture");
        let lib: Vec<usize> = g.players.iter().map(|p| p.library.len()).collect();
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            let l = g.legal_actions();
            let mut want = chosen.iter().map(|&q| Action::Target(Target::Player(q)));
            if let Some(a) = want.find(|a| l.contains(a)) {
                return a;
            }
            if l.contains(&Action::No) {
                Action::No
            } else {
                first(g)
            }
        });
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        for (q, p) in g.players.iter().enumerate() {
            let milled = if chosen.contains(&q) { lib[q] / 2 } else { 0 };
            assert_eq!(p.library.len(), lib[q] - milled, "seat {q}");
        }
    }
}

#[test]
fn doc_ocks_tentacles_attach_to_big_creatures() {
    let mut g = game_with(2, 6);
    let e = put(&mut g, 0, "Doc Ock's Tentacles");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, yes_or_first);
    assert!(g.obj(e).attached_to.is_none(), "mana value 2");
    let c = hand(&mut g, 0, "Colossal Dreadmaw");
    cast_with(&mut g, c, no_or_first);
    assert!(g.obj(e).attached_to.is_none(), "declined");
    let c = hand(&mut g, 0, "Iron Giant");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!((g.power(c), g.toughness(c)), (10, 10));
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 6);
}

#[test]
fn scout_the_city_mills_and_gains_or_destroys_a_flier() {
    let mut g = game2();
    let bird = put(&mut g, 1, "Serra Angel");
    put(&mut g, 1, "Grizzly Bears");
    let (a, b, s) = (
        top(&mut g, 0, "Sol Ring"),
        top(&mut g, 0, "Plains"),
        top(&mut g, 0, "Shock"),
    );
    let c = hand(&mut g, 0, "Scout the City");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(l.contains(&Action::No) && !l.contains(&Action::Pick(s)));
        Action::Pick(a)
    });
    assert_eq!(
        (zone(&g, a), zone(&g, b), zone(&g, s)),
        (Zone::Hand, Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(life(&g)[0], 43);
    let c = hand(&mut g, 0, "Scout the City");
    act(&mut g, Action::CastModal(c, 1));
    assert_eq!(object_targets(&g), vec![bird]);
    settle(&mut g);
    assert_eq!(zone(&g, bird), Zone::Graveyard);
}

/// Four of the lane's cards have only keywords, or no text: they need no script.
#[test]
fn textless_and_keyword_cards_are_supported() {
    let mut g = game2();
    for (name, power, toughness, keywords) in [
        (
            "Iron Giant",
            6,
            6,
            Keywords::REACH.with(Keywords::VIGILANCE).with(Keywords::TRAMPLE),
        ),
        ("Sundial, Dawn Tyrant", 3, 3, Keywords::NONE),
        ("Bishop's Soldier", 2, 2, Keywords::LIFELINK),
        ("Highborn Vampire", 4, 3, Keywords::NONE),
    ] {
        supported(name);
        let x = put(&mut g, 0, name);
        assert_eq!((g.power(x), g.toughness(x)), (power, toughness), "{name}");
        assert!(has(&g, x, keywords), "{name}");
    }
}

fn is_goblin(g: &Game, x: ObjId) -> bool {
    (g.power(x), g.toughness(x)) == (1, 1)
        && g.def_of(x).colors == [false, false, true, true, false]
        && g.has_subtype(x, "Goblin")
        && g.types_of(x).creature
}

#[test]
fn gravpack_monoist_leaves_a_tapped_robot() {
    let mut g = game2();
    let c = put(&mut g, 0, "Gravpack Monoist");
    assert!(has(&g, c, Keywords::FLYING));
    kill(&mut g, c, first);
    let r = tokens(&g, 0, "Robot");
    assert_eq!(r.len(), 1);
    assert_eq!((g.power(r[0]), g.toughness(r[0])), (2, 2));
    assert_eq!(g.def_of(r[0]).colors, [false; 5]);
    assert!(g.types_of(r[0]).artifact && g.types_of(r[0]).creature && g.obj(r[0]).tapped);
}

#[test]
fn elder_auntie_brings_one_black_red_goblin() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Elder Auntie");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Goblin");
    assert_eq!(t.len(), 1);
    assert!(is_goblin(&g, t[0]));
}

#[test]
fn boggart_mischief_blights_one_for_two_goblins_or_not() {
    for yes in [true, false] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 0, "Serra Angel");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Boggart Mischief");
        let mut offered = Vec::new();
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            offered.extend(l.iter().copied());
            if yes && l.contains(&Action::Pick(angel)) {
                Action::Pick(angel)
            } else if yes {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert!(offered.contains(&Action::Pick(bears)) && offered.contains(&Action::Pick(angel)));
        assert!(!offered.contains(&Action::Pick(theirs)));
        assert_eq!(counters(&g, angel), if yes { -1 } else { 0 });
        assert_eq!((counters(&g, bears), counters(&g, theirs)), (0, 0));
        let t = tokens(&g, 0, "Goblin");
        assert_eq!(t.len(), if yes { 2 } else { 0 });
        assert!(t.iter().all(|&x| is_goblin(&g, x)));
    }
    // Nothing to blight: no tokens.
    let mut g = game2();
    put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Boggart Mischief");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert!(tokens(&g, 0, "Goblin").is_empty());
}

#[test]
fn boggart_mischief_drains_all_three_for_your_goblin_creatures_only() {
    let mut g = game_n(4);
    let c = put(&mut g, 0, "Boggart Mischief");
    let gob = put(&mut g, 0, "Skirk Prospector");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Skirk Prospector");
    let auntie = hand(&mut g, 0, "Elder Auntie");
    cast_with(&mut g, auntie, first);
    let token = tokens(&g, 0, "Goblin")[0];
    let bolt = |g: &mut Game, x: ObjId| {
        let b = hand(g, 0, "Lightning Bolt");
        cast_with(g, b, pick(vec![Target::Object(x)]));
        assert_ne!(zone(g, x), Zone::Battlefield);
    };
    let l = life(&g);
    bolt(&mut g, bears);
    bolt(&mut g, theirs);
    assert_eq!(life(&g), l, "not a Goblin; not yours");
    bolt(&mut g, gob);
    assert_eq!(life(&g), [l[0] + 1, l[1] - 1, l[2] - 1, l[3] - 1]);
    bolt(&mut g, token);
    assert_eq!(life(&g), [l[0] + 2, l[1] - 2, l[2] - 2, l[3] - 2]);
    let d = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, d, pick(vec![Target::Object(c)]));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(
        life(&g),
        [l[0] + 2, l[1] - 2, l[2] - 2, l[3] - 2],
        "a Goblin, but no creature"
    );
}

#[test]
fn the_gold_saucer_flips_for_treasure_and_trades_two_named_artifacts() {
    let mut g = game2();
    let c = put(&mut g, 0, "The Gold Saucer");
    let mana = g.def_of(c).mana.expect("mana");
    assert!(mana.colorless && mana.colors == [false; 5]);
    let (mut wins, mut flips) = (0, 24);
    let l = life(&g);
    for _ in 0..flips {
        for x in g.permanents(0).collect::<Vec<_>>() {
            g.objects[x.0 as usize].tapped = false;
        }
        act(&mut g, Action::Activate(c, 0));
        assert!(g.obj(c).tapped);
        let had = tokens(&g, 0, "Treasure").len();
        settle(&mut g);
        let now = tokens(&g, 0, "Treasure").len();
        assert!(now == had || now == had + 1);
        wins += now - had;
    }
    flips -= wins;
    assert!(wins > 0 && flips > 0, "{wins} won, {flips} lost");
    assert_eq!(life(&g), l, "a lost flip does nothing");
    // The player names both artifacts.
    let mut g = game2();
    let c = put(&mut g, 0, "The Gold Saucer");
    let offers = |g: &Game| -> Vec<ObjId> {
        g.legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::ActivateWith(x, 1, v) if x == c => Some(v),
                _ => None,
            })
            .collect()
    };
    let a = put(&mut g, 0, "Ornithopter");
    put(&mut g, 1, "Ornithopter");
    assert!(offers(&g).is_empty(), "one artifact isn't enough");
    let keep = put(&mut g, 0, "Ornithopter");
    let b = put(&mut g, 0, "Ornithopter");
    assert_eq!(offers(&g).len(), 3);
    let h = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(c, 1, a));
    assert!(g.legal_actions().contains(&Action::Pick(keep)));
    act(&mut g, Action::Pick(b));
    settle(&mut g);
    assert_eq!(
        [a, b, keep].map(|x| zone(&g, x)),
        [Zone::Graveyard, Zone::Graveyard, Zone::Battlefield]
    );
    assert_eq!(hand_len(&g, 0), h + 1);
    assert!(g.obj(c).tapped);
}
