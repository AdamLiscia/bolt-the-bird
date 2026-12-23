//! Cards push 4, lane PC7: Commander precon cards. Scripts in src/scripts/w4_pc7.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn commander(g: &Game, p: usize) -> ObjId {
    let mut all = g.command.iter().copied();
    all.find(|&c| g.obj(c).owner == p).expect("the commander")
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Declares `attackers` against seat `q`, with the attack triggers still to resolve.
fn declare(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        if g.multi_combat {
            act(g, Action::AttackPlayer(a, q));
        } else {
            act(g, Action::Attack(a));
        }
    }
    act(g, Action::FinishAttacks);
}

/// Casts Chromeshell Crab face down and turns it up, answering its trigger with `f`.
fn crab_up(g: &mut Game, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, "Chromeshell Crab");
    act(g, Action::CastAlternative(c));
    settle(g);
    assert_eq!((g.power(c), g.toughness(c)), (2, 2), "face down");
    let lands = untapped_lands(g, 0);
    act(g, Action::Activate(c, 0));
    assert_eq!(untapped_lands(g, 0), lands - 5, "morph {{4}}{{U}}");
    run(g, f);
    assert_eq!((g.power(c), g.toughness(c)), (3, 3), "face up");
    c
}

#[test]
fn chromeshell_crab_turned_up_exchanges_two_creatures() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n / 2; // seat 1 of 2, seat 2 of 4
        let lions = put(&mut g, 0, "Savannah Lions");
        let angel = put(&mut g, q, "Serra Angel");
        let mut offers = Vec::new();
        let crab = crab_up(&mut g, |g| {
            let l = object_targets(g);
            if !l.is_empty() {
                offers.push(l.clone());
            }
            let wanted = [lions, angel].into_iter().find(|x| l.contains(x));
            wanted.map_or_else(|| yes_or_first(g), |x| Action::Target(obj(x)))
        });
        assert_eq!(offers.len(), 2, "{n} seats: two targets");
        assert!(offers[0].contains(&crab) && offers[0].contains(&lions) && !offers[0].contains(&angel));
        assert_eq!(offers[1], [angel], "{n} seats: only an opponent's creature");
        assert_eq!(g.obj(angel).controller, 0, "{n} seats");
        assert_eq!(g.obj(lions).controller, q, "{n} seats");
        // The exchange has no duration.
        let (turn, next) = (g.turn + 1, (g.active + 1) % n);
        turn_of(&mut g, turn, next);
        assert_eq!((g.obj(angel).controller, g.obj(lions).controller), (0, q));
    }
}

#[test]
fn chromeshell_crab_may_decline_and_does_nothing_cast_face_up() {
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let angel = put(&mut g, 1, "Serra Angel");
    let mut asked = false;
    crab_up(&mut g, |g| {
        asked |= g.legal_actions().contains(&Action::No);
        no_or_first(g)
    });
    assert!(asked, "you may");
    assert_eq!((g.obj(lions).controller, g.obj(angel).controller), (0, 1));
    let c = hand(&mut g, 0, "Chromeshell Crab");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!((g.power(c), g.obj(c).zone), (3, Zone::Battlefield));
    assert_eq!((g.obj(lions).controller, g.obj(angel).controller), (0, 1));
}

#[test]
fn road_of_return_returns_a_permanent_card_or_your_commander() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let (mine, other) = (commander(&g, 0), commander(&g, 1));
    let road = hand(&mut g, 0, "Road of Return");
    act(&mut g, Action::CastModal(road, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        first(g)
    });
    assert!(!offered.contains(&bolt) && !offered.contains(&theirs));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(g.obj(mine).zone, Zone::Command, "only the first mode");
    assert_eq!(untapped_lands(&g, 0), 25 - 2, "{{G}}{{G}}");

    let ring = graveyard(&mut g, 0, "Sol Ring");
    let road = hand(&mut g, 0, "Road of Return");
    act(&mut g, Action::CastModal(road, 1));
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Hand);
    assert_eq!(g.obj(other).zone, Zone::Command);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard, "only the second mode");
}

#[test]
fn road_of_return_entwined_does_both_for_two_more() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let mine = commander(&g, 0);
    let road = hand(&mut g, 0, "Road of Return");
    act(&mut g, Action::CastModal(road, 2));
    run(&mut g, pick(vec![obj(ring)]));
    assert_eq!((g.obj(ring).zone, g.obj(mine).zone), (Zone::Hand, Zone::Hand));
    assert_eq!(untapped_lands(&g, 0), 25 - 4, "{{G}}{{G}} and {{2}}");
}

#[test]
fn victorys_herald_gives_the_attackers_flying_and_lifelink() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let herald = put(&mut g, 0, "Victory's Herald");
        let lions = put(&mut g, 0, "Savannah Lions");
        let home = put(&mut g, 0, "Grizzly Bears");
        let both = Keywords::FLYING.with(Keywords::LIFELINK);
        declare(&mut g, &[herald, lions], q);
        settle(&mut g);
        for x in [herald, lions] {
            assert!(g.keywords(x).has(both), "{n} seats");
        }
        assert!(!g.keywords(home).has(Keywords::FLYING) && !g.keywords(home).has(Keywords::LIFELINK));
        let before = life(&g);
        let turn = g.turn;
        advance(&mut g, |g| g.step == Step::Main2);
        let mut want = before;
        want[0] += 4 + g.power(lions);
        want[q] -= 4 + g.power(lions);
        assert_eq!(life(&g), want, "{n} seats");
        turn_of(&mut g, turn + 1, 1);
        assert!(!g.keywords(lions).has(Keywords::FLYING) && !g.keywords(lions).has(Keywords::LIFELINK));
        assert!(g.keywords(herald).has(Keywords::FLYING), "its own");
        assert!(!g.keywords(herald).has(Keywords::LIFELINK));
    }
}

#[test]
fn every_lane_w4_pc7_card_is_supported() {
    for name in bolt_cards::scripts::W4_PC7_SCRIPTED {
        supported(name);
    }
    // Silumgar Assassin: already scripted on facedown
    // Ready once merged (claims kept):
    // Orim's Thunder: [needs:count] ready once merged: lane A. "it deals damage equal to that permanent's mana value to target creature": Keep(Slot(0, ManaValue)), Destroy, Run(Kept, Damage(Slot(1)))
    // Sublime Exhalation: [needs:cost] ready once merged: lane D. "Undaunted (This spell costs {1} less to cast for each opponent.)": W3cDAmount::Per(Opponents, 1)
    // Full Flowering: [needs:count] ready once merged: lane H. "Populate X times": W3cHEffect::Repeat with X
    // Heart-Piercer Manticore: [needs:copy] ready once merged: lane C. "Embalm {5}{R}": a token copy of the exiled card that is a white Zombie Manticore with no mana cost (W3cTokens of the source with a rider); the enters trigger has a recipe
    //
    // Parked (claims released):
    // Inniaz, the Gale Force: [needs:keyword-trigger][needs:multiplayer][needs:choice] "Whenever three or more creatures you control with flying attack", and "each player gains control of a nonland permanent of your choice controlled by the player to their right"
    // Jeskai Infiltrator: [needs:other] a static condition "as long as you control no other creatures", and "exile it and the top card of your library in a face-down pile, shuffle that pile, then manifest those cards"
    // Journey to Eternity: [needs:other] "then return this card to the battlefield transformed under your control": the source Aura from the graveyard onto its land back, untapped (ReturnSelfTappedTransformed enters tapped)
    // Kolvori, God of Kinship: [needs:count] a static condition "As long as you control three or more legendary creatures"; a LookAtTop pick for a legendary creature card; back face: mana only for "a creature spell of the chosen type or a legendary creature spell"
    // Kytheon, Hero of Akros: [needs:keyword-trigger] "At end of combat, if Kytheon and at least two other creatures attacked this combat"; back face Gideon: "attacks Gideon during its controller's next turn if able", and a planeswalker that becomes a creature with its damage prevented
    // Leadership Vacuum: [needs:other] "Target player returns each commander they control from the battlefield to the command zone"
    // Ludevic, Necrogenius: [needs:cost][needs:copy] an activation cost "Exile X creature cards from your graveyard" (X not 0) that links them; back face: "As this creature transforms", it becomes a copy of one of them, with counters for each
    // Pack Leader: [needs:other] "prevent all combat damage that would be dealt this turn to Dogs you control": prevention for a group you control by subtype, combat damage, this turn
    // Seht's Tiger: [needs:other] "you gain protection from the color of your choice until end of turn": player protection from one colour (only from everything exists)
    // Shaile, Dean of Radiance: [needs:count] "each creature that entered the battlefield under your control this turn": the +1/+1 counters need who controlled it as it entered (lane A's entered_this_turn reads the controller now); back face: "a creature you control with a +1/+1 counter on it dies" is lane H's CreatureDiesWith
    // Shared Fate: [needs:choice][needs:zone-cast] draws replaced by "exiles the top card of one of their opponents' libraries face down", for every player, and each may play the cards they exiled
    // Soothsaying: [needs:count] "Look at the top X cards of your library, then put them back in any order": LookTopReorder takes a fixed number only
    // Tazri, Beacon of Unity: [needs:other] "You may reveal up to two Cleric, Rogue, Warrior, Wizard, and/or Ally cards ... rest on the bottom of your library in a random order": the look is engine lane p4's (UpTo(2)); the party reduction and the {2/U} costs exist
    // The Bears of Littjara: [needs:token=2/2 blue Shapeshifter creature with changeling][needs:other] "Any number of target Shapeshifter creatures you control have base power and toughness 4/4" with no duration, and "Each creature with power 4 or greater you control deals damage equal to its power to that permanent"
    // Bane of the Living: [needs:cost] morph with {X} ("Morph {X}{B}{B}": the engine never offers a morph cost with X), with that X known to "all creatures get -X/-X"
    // Champion of Stray Souls: [needs:cost][needs:choice] "Sacrifice X other creatures", chosen by the player, with X targets (sacrifice_x_of_subtype lets the engine pick, and only by subtype)
    // Doomed Artisan: [needs:token=colorless Sculpture artifact creature with "This token's power and toughness are each equal to the number of Sculptures you control."][needs:other] "Sculptures you control can't attack or block" (lane restrict: CantAttack, CantBlock)
    // Emmara Tandris: [needs:other] "Prevent all damage that would be dealt to creature tokens you control": a static prevention for your creature tokens (lane dmgmod's recipients have no tokens)
    // Fresh Meat: [needs:count] "for each creature put into your graveyard from the battlefield this turn": by owner, tokens included (lane A's CreaturesPutIntoGraveyard leaves tokens out, CreaturesDied goes by controller); the Beast is beast_3_3_green
    // From Under the Floorboards: [needs:madness][needs:count] madness with {X}, and "If this spell's madness cost was paid, instead create X of those tokens and you gain X life"
    // Gerrard, Weatherlight Hero: [needs:other] "exile it and return to the battlefield all artifact and creature cards in your graveyard that were put there from the battlefield this turn": untapped, those two types only (ReturnPermanentsDiedThisTurnTapped is tapped and takes enchantments and lands)
    // Gorgon Recluse: [needs:madness][needs:keyword-trigger] madness; blocks or becomes blocked by a nonblack creature, "destroy that creature at end of combat"
    // Ixidron: [needs:other][needs:count] "As this creature enters, turn all other nontoken creatures face down", and power and toughness equal to the number of face-down creatures
    // Mass Diminish: [needs:multiplayer][needs:other] "Until your next turn, creatures target player controls have base power and toughness 1/1": base power and toughness with that duration (lane type has end of turn and for good)
    // Nightshade Assassin: [needs:madness][needs:choice] madness; "you may reveal X black cards in your hand. If you do, target creature gets -X/-X"
    // Prismatic Strands: [needs:cost][needs:choice] "Prevent all damage that sources of the color of your choice would deal this turn", and "Flashback—Tap an untapped white creature you control"
    // Pristine Angel: [needs:other] "As long as this creature is untapped, it has protection from artifacts and from each color": Static::protection has colours only, no artifacts
    // Rayami, First of the Fallen: [needs:counters][needs:other] "If a nontoken creature would die, exile that card with a blood counter on it instead", and keywords shared from those exiled cards
    // Skyfire Phoenix: [needs:keyword-trigger] "When you cast your commander, return this card from your graveyard to the battlefield": a cast-your-commander trigger that works from the graveyard (lane p910's is enters or attacks)
    // Tahngarth, First Mate: [needs:choice][needs:multiplayer] an opponent gains control "until end of combat", then you choose the player or planeswalker it is attacking
    // Thought Sponge: [needs:count][needs:multiplayer] enters with counters equal to "the greatest number of cards an opponent has drawn this turn": the greatest over opponents (lane A's Drawn adds them up)
    // Vesuvan Shapeshifter: [needs:copy][needs:choice] a copy choice "As this creature enters or is turned face up", lasting until it's turned face down, and "you may turn this creature face down"
    // Vraska the Unseen: [needs:token=1/1 black Assassin creature with "Whenever this token deals combat damage to a player, that player loses the game."][needs:multiplayer] "Until your next turn, whenever a creature deals combat damage to Vraska, destroy that creature"
    // Adarkar Valkyrie: [needs:other] "When target creature other than this creature dies this turn, return that card to the battlefield under your control": DelayedWhenSlotDiesThisTurn doesn't pass on which creature died, and GrantDiesUnderYourControl only sees your own
    // Aethermage's Touch: [needs:other] "Reveal the top four cards", a creature onto the battlefield that "gains 'At the beginning of your end step, return this creature to its owner's hand.'", and the rest on the bottom in any order
    // Borderland Explorer: [needs:choice][needs:multiplayer] "each player may discard a card. Each player who discarded a card this way may search their library for a basic land card"
    // Conundrum Sphinx: [needs:choice][needs:multiplayer] "each player chooses a card name", then each reveals their top card and compares it
    // Djinn of Wishes: [needs:zone-cast] "Reveal the top card of your library. You may play that card without paying its mana cost. If you don't, exile it": as it resolves, lands too, exiled if not played (lane E's CastNow casts spells only and puts the rest on the bottom)
    // Emissary of Grudges: [needs:choice][needs:multiplayer] "secretly choose an opponent", an activation cost "Reveal the player you chose", and "Choose new targets" with a test on the chosen player
    // Genesis Storm: [needs:copy][needs:other] "copy it for each time you've cast your commander" is lane C's (CommanderCasts); "Reveal cards ... until you reveal a nonland permanent card. You may put that card onto the battlefield" is engine lane p4's (Until, UpTo(1))
    // Gyrus, Waker of Corpses: [needs:count][needs:copy] "enters with a number of +1/+1 counters on it equal to the amount of mana spent to cast it" (real mana spent, commander tax included); the attack trigger's copy is lane C's
    // Isolated Watchtower: [needs:count][needs:other] "Activate only if an opponent controls at least two more lands than you", and "you may reveal the top card of your library. If a basic land card is revealed this way, put it onto the battlefield tapped"
    // Kruphix's Insight: [needs:other] "Reveal the top six cards ... up to three enchantment cards ... into your hand and the rest ... into your graveyard": engine lane p4's (Reveal, UpTo(3), Graveyard)
    // Lightform: [needs:other] "it becomes an Aura with enchant creature. Manifest the top card of your library and attach this enchantment to it" (as Cloudform: lane facedown)
    // Loyal Unicorn: [needs:other] "prevent all combat damage that would be dealt to creatures you control this turn": prevention for your creatures, combat damage, this turn
    // Reality Scramble: [needs:other] "Put target permanent you own on the bottom of your library", then reveal until "a card that shares a card type with that permanent" (lane p4 compares with a sacrificed permanent only); retrace exists
    // Treasure Hunt: [needs:other] "Reveal cards from the top of your library until you reveal a nonland card, then put all cards revealed this way into your hand": engine lane p4's (Until, All, Hand)
    // Bitter Feud: [needs:multiplayer][needs:other] sources of one of two chosen players deal double damage to the other and their permanents ("choose two players" exists: MpPcRole::ChooseTwoPlayers)
    // Desecrator Hag: [needs:choice] "return to your hand the creature card in your graveyard with the greatest power", choosing among those tied
    // Disaster Radius: [needs:cost] "reveal a creature card from your hand" as an additional cost (RevealColorlessCreature is colorless only); X from the revealed card's mana value is engine lane mass's (RevealedManaValue)
    // Extractor Demon: [needs:keyword-trigger] "Whenever another creature leaves the battlefield": any player's, to any zone, and those leaving at the same time as this one (trap); unearth exists
    // Faith's Fetters: [needs:other] "its activated abilities can't be activated unless they're mana abilities": enchanted_stops_activations stops mana abilities too
    // Impact Resonance: [needs:count] X is "the greatest amount of damage dealt by a source to a permanent or player this turn"
    // Necroplasm: [needs:count] "destroy each creature with mana value equal to the number of +1/+1 counters on this creature" (Blast Zone's effect counts charge counters and hits every nonland permanent); dredge exists
    // Slipstream Eel: [needs:other] "This creature can't attack unless defending player controls an Island": an attack restriction read for each defending player
    // Spell Crumple: [needs:other] "If that spell is countered this way, put it on the bottom of its owner's library instead", and "Put Spell Crumple on the bottom of its owner's library" as it resolves
    // Stoneshock Giant: [needs:counters][needs:other] "Monstrosity 3" (MonstrosityX takes the ability's X), and "creatures without flying your opponents control can't block this turn" (the existing effect hits everyone's)
    // Svogthos, the Restless Tomb: [needs:count] an animated land whose "power and toughness are each equal to the number of creature cards in your graveyard" until end of turn, kept up to date
    // Triskelavus: [needs:token=1/1 colorless Triskelavite artifact creature with flying and "Sacrifice this token: This token deals 1 damage to any target."] the token is the only thing missing
    // Volcanic Offering: [needs:choice][needs:multiplayer] "target nonbasic land of an opponent's choice you don't control": targets chosen by an opponent
    // Bloodhusk Ritualist: [needs:count] "target opponent discards a card for each time it was kicked": an enters trigger that knows the times kicked (its X is always 0: engine gap 4)
    // Boneyard Scourge: [needs:keyword-trigger] "Whenever a Dragon you control dies while this card is in your graveyard": CreatureYouControlDiesFromGraveyard has no subtype and doesn't say which creature died
}
