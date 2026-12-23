//! Cards push 4, lane PC5: Commander precon cards. Scripts in src/scripts/w4_pc5.rs. Helpers from handoff/push4/test_helpers.rs.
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
fn every_lane_w4_pc5_card_is_supported() {
    // Parked, one line per card:
    // Nethroi, Apex of Death: [needs:other] mutate (engine lane mutate has it)
    // The Flesh Is Weak: [needs:other] "Creatures you control with +1/+1 counters on them are artifacts in addition to their other types": no static gives a card type to a group; and no static for "Nonartifact creatures get -1/-1" (every player's)
    // The Horus Heresy: [needs:multiplayer][needs:count][needs:choice] I: no control "for as long as this Saga remains on the battlefield" of up to one target for each opponent; II: draw for each creature you control but don't own (lane A has not_owned); III: "each player chooses a creature", any creature, then destroy all chosen together (lane p3's picks are from permanents you or they do, or don't, control)
    // The Red Terror: [needs:keyword-trigger] "Whenever a red source you control deals damage to one or more permanents and/or players": no trigger on any damage by a source of a color
    // Triumph of Saint Katherine: [needs:other] "exile it and the top six cards of your library in a face-down pile. If you do, shuffle that pile and put it back on top of your library": no such effect (miracle exists)
    // Zoanthrope: [needs:count] "When this creature enters, it deals X damage to any target": an enters trigger's X is always 0 (engine_gaps.md item 4); ravenous exists
    // Radiant Flames: [needs:count] converge: no damage to each creature by the number of colors of mana spent
    // Rienne, Angel of Rebirth: [needs:other][needs:keyword-trigger] no static for "Other multicolored creatures you control" (lane p5's tests have single colors only), and no "another multicolored creature you control dies" trigger
    // Shanid, Sleepers' Scourge: [needs:other][needs:keyword-trigger] "Other legendary creatures you control have menace" (lane p5 has it); no trigger for "Whenever you play a legendary land"
    // Zaxara, the Exemplary: [needs:keyword-trigger][needs:count] "Whenever you cast a spell with {X} in its mana cost" (lane C has the trigger), but nothing puts that spell's X as +1/+1 counters on the token just created
    // Archpriest of Iona: [needs:count][needs:branch] power equal to the creatures in your party (lane A has it); no condition "if you have a full party" for the beginning of combat trigger
    // Bygone Bishop: [needs:keyword-trigger] no trigger for "Whenever you cast a creature spell with mana value 3 or less"
    // Dauthi Horror: [needs:other] "can't be blocked by white creatures": not_blocked_by takes a subtype, and lane restrict's blockers have no color (shadow exists)
    // Greater Gargadon: [needs:cost][needs:counters] "Sacrifice an artifact, creature, or land: Remove a time counter from this card. Activate only if this card is suspended": no ability activated from exile
    // Green Slime: [needs:other] no target "activated or triggered ability from an artifact or enchantment source", and no destroying that permanent once its ability is countered
    // Grell Philosopher: [needs:other] "each Horror you control gains all activated abilities of target artifact an opponent controls until end of turn", with blue mana spent as any color for them
    // Nihilith: [needs:keyword-trigger][needs:counters] "Whenever a card is put into an opponent's graveyard from anywhere, if this card is suspended, you may remove a time counter": no trigger works from exile while suspended
    // Order of Whiteclay: [needs:cost] {Q} in its own ability's cost: untap_attached is only for a granted ability
    // Pursued Whale: [needs:token=1/1 red Pirate with "This token can't block" and "Creatures you control attack each combat if able."] also a static for "Creatures you control attack each combat if able" (lane restrict has MustAttack for yours); the {3} tax exists (targeted_tax)
    // Venture Forth: [needs:counters] "Exile Venture Forth with three time counters on it": no resolving spell suspends itself; and no "exile cards until a land card, put that card onto the battlefield" untapped
    // Wandering Fumarole: [needs:other] "Switch this creature's power and toughness until end of turn": no such effect
    // Aven Mimeomancer: [needs:counters] "base power and toughness 3/1 and has flying for as long as it has a feather counter on it": nothing lasts as long as a counter does
    // False Floor: [needs:other] "Creatures enter tapped" for every player (only opponents' creatures has a static), and "Exile all untapped creatures"
    // Family's Favor: [needs:counters][needs:keyword-trigger] "remove a shield counter from it. If you do, draw a card": no effect removes a shield counter with an "if you do" (lane K puts them, lane p2 gives triggers until end of turn)
    // Inkfathom Witch: [needs:other] "Each unblocked creature has base power and toughness 4/1 until end of turn": no unblocked group, no base power and toughness for a group
    // Kros, Defense Contractor: [needs:keyword-trigger][needs:counters] no trigger for "Whenever you put one or more counters on a creature you don't control"; goad exists
    // Mitotic Slime: [needs:token=2/2 green Ooze with "When this token dies, create two 1/1 green Ooze creature tokens."][needs:token=1/1 green Ooze] lane M has a plain 2/2 green Ooze only
    // Phabine, Boss's Confidant: [needs:other][needs:multiplayer][needs:token=1/1 green and white Citizen] parley at the beginning of combat, a token for each land and +1/+1 for each nonland card (only Selvala's parley exists)
    // Riveteers Confluence: [needs:choice] no "You may put a land card from your hand or graveyard onto the battlefield tapped" (hand only exists)
    // Sinister Concierge: [needs:counters] "exile it and put three time counters on it. If you do, exile up to one target creature and put three time counters on it", both with suspend: lane H suspends the source only
    // Smuggler's Buggy: [needs:zone-cast] "you may cast the exiled card without paying its mana cost. If you do, return this Vehicle to its owner's hand": no hideaway cast that says whether you did
    // The Beamtown Bullies: [needs:multiplayer][needs:other] "Target opponent whose turn it is puts target nonlegendary creature card from your graveyard onto the battlefield under their control": no such target, no reanimation under another player's control with haste, goad and exile at the next end step
    // Turf War: [needs:counters][needs:multiplayer][needs:choice] contested counters on a target land of each player, and "that creature's controller gains control of one of those lands of their choice and untaps it"
    // Xander's Pact: [needs:zone-cast] cast from among the cards exiled from each opponent's library, "pay life equal to that spell's mana value rather than pay its mana cost" (casualty exists)
    // Zndrsplt's Judgment: [needs:choice][needs:multiplayer] "For each player, choose friend or foe", then each friend copies and each foe returns a creature of their choice
    // One with the Kami: [needs:keyword-trigger][needs:count] no trigger for "enchanted creature or another modified creature you control dies" with that creature's power as X
    // Shifting Shadow: [needs:other] "Reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield and attach Shifting Shadow to it", in a granted upkeep trigger
    // Swift Reconfiguration: [needs:other] "Enchanted permanent is a Vehicle artifact with crew 5 and it loses all other card types": no Aura changes card types that way or gives crew
    // Tanuki Transplanter: [needs:count] "Whenever this creature or equipped creature attacks, add an amount of {G} equal to its power", kept until end of turn as steps and phases end
    // Custodi Squire: [needs:other][needs:multiplayer] will of the council: a vote among cards in your graveyard
    // Geist of Saint Traft: [needs:other] no token "tapped and attacking" what you choose with "Exile that token at end of combat"
    // Midnight Arsonist: [needs:count][needs:other] "up to X target artifacts without mana abilities", X the Vampires you control: no such filter (lane targets has counted targets)
    // Curse of Clinging Webs: [needs:keyword-trigger][needs:token=spider_1_2_green_reach] no trigger for "Whenever a nontoken creature enchanted player controls dies" (lane M has the token)
    // Curse of Unbinding: [needs:other] "that player reveals cards from the top of their library until they reveal a creature card. Put that card onto the battlefield under your control", the rest into their graveyard: lane p4 looks at your own library only
    // Dawnhart Wardens: [needs:branch] coven: no condition "if you control three or more creatures with different powers" for a trigger
    // Ghouls' Night Out: [needs:choice][needs:multiplayer] a creature card from each graveyard, returned as "black Zombies in addition to their other colors and types" with decayed: lane p3 has the choices, not the changes
    // Kessig Cagebreakers: [needs:multiplayer][needs:choice] with three or more players you choose what each attacking Wolf attacks; and no count of creature cards in your graveyard for tapped and attacking tokens
    // Kurbis, Harvest Celebrant: [needs:counters][needs:other] enters with +1/+1 counters "equal to the amount of mana spent to cast it", and "Prevent all damage that would be dealt this turn to another target creature with a +1/+1 counter on it"
    // Prowling Geistcatcher: [needs:other] "Whenever you sacrifice another creature, exile it", then "return each card exiled with it to the battlefield under your control"
    // Stitcher Geralf: [needs:multiplayer][needs:choice][needs:token=X/X blue Zombie] "Exile up to two creature cards put into graveyards this way", X their total power
    // Fiend of the Shadows: [needs:zone-cast][needs:choice] "that player exiles a card from their hand. You may play that card for as long as it remains exiled"
    // Nihiloor: [needs:multiplayer][needs:choice] "for each opponent, tap up to one untapped creature you control. When you do, gain control of target creature that player controls" of at most that power; and no trigger for attacking with a creature an opponent owns
    // Waiting for an engine lane (still claimed):
    // Their Number Is Legion: [needs:zone-cast][needs:count] ready once merged: lanes E and A (cast this card from your graveyard; X tapped tokens)
    // Thunderwolf Cavalry: [needs:counters] ready once merged: lane H (or A): +1/+1 counter on each other creature you control
    // Tomb Fortress: [needs:choice] ready once merged: lane p3 (return a creature card from your graveyard, not targeted and not optional)
    // Triarch Praetorian: [needs:keyword-trigger] ready once merged: lane enters ("enters from a graveyard"; its test must be kept to this creature alone)
    // Artificer Class: [needs:cost][needs:copy][needs:other] ready once merged: lanes D, p4 and C (first artifact spell each turn; reveal until an artifact card; token copy of target artifact)
    // Clan Crafter: [needs:other] ready once merged: lane p2 (an activated ability for commander creatures you own)
    // Harper Recruiter: [needs:choice] ready once merged: lane p4 (one card for each of four subtypes)
    // Sly Instigator: [needs:other] ready once merged: lane p4 (can't be blocked until your next turn, one creature)
    // Warmonger Hellkite: [needs:other] ready once merged: lane restrict (all creatures attack each combat if able)
    // Power Conduit: [needs:cost] ready once merged: lane H (remove a counter from a permanent you control)
    // Waste Management: [needs:count] ready once merged: lane A (a token for each creature card exiled this way)
    // Arterial Alchemy: [needs:other][needs:count] ready once merged: lanes p2 and A (Blood tokens are Equipment with an ability and equip; a token for each opponent)
    // Angel of Glory's Rise: [needs:other] ready once merged: lane mass (exile all Zombies; return all Human creature cards)
    // Heron's Grace Champion: [needs:other] ready once merged: lane p2 or p5 (other Humans you control get +1/+1 and lifelink)
    // Consuming Vapors: [needs:choice] ready once merged: lane p3 (target player sacrifices a creature, you gain its toughness)
    for name in bolt_cards::scripts::W4_PC5_SCRIPTED {
        supported(name);
    }
    // Supported without a script: keywords only, and no text at all.
    for name in ["Venomthrope", "Fusion Elemental"] {
        supported(name);
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

#[test]
fn eater_of_hope_regenerates_for_another_creature() {
    let mut g = game2();
    let e = put(&mut g, 0, "Eater of Hope");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(e, 0, e)), "another creature");
    assert!(!can(&g, Action::ActivateWith(e, 0, theirs)), "one you control");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let keep = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(e, 0, bear));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard, "sacrificed as a cost");
    settle(&mut g);
    assert_eq!(g.obj(keep).zone, Zone::Battlefield);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).zone, Zone::Battlefield, "regenerated");
    assert!(g.obj(e).tapped);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).zone, Zone::Graveyard, "one shield only");
}

#[test]
fn eater_of_hope_destroys_for_two_others_the_player_picks() {
    let mut g = game2();
    let e = put(&mut g, 0, "Eater of Hope");
    let a = put(&mut g, 0, "Grizzly Bears");
    let prey = put(&mut g, 1, "Serra Angel");
    let safe = put(&mut g, 1, "Grizzly Bears");
    assert!(!can(&g, Action::Activate(e, 1)), "one other creature is too few");
    let keep = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Memnite");
    act(&mut g, Action::Activate(e, 1));
    for x in [a, b] {
        assert!(
            matches!(g.decision, Some(Decision::SacrificeCreaturesForCost { need: 2, .. })),
            "{:?}",
            g.decision
        );
        assert!(!can(&g, Action::Pick(e)), "other creatures");
        assert!(!can(&g, Action::Pick(prey)), "ones you control");
        act(&mut g, Action::Pick(x));
        assert!(!can(&g, Action::Pick(x)), "not twice");
    }
    run(&mut g, pick(vec![Target::Object(prey)]));
    for x in [a, b, prey] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    for x in [e, keep, safe] {
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
    }
}
