//! Cards push 4, lane U10. Scripts in src/scripts/w4_u10.rs. Helpers from handoff/push4/test_helpers.rs.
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

/// Names each of `want` that's offered, in order, then finishes choosing targets (`No`).
fn only(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut left = want.into_iter();
    move |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            if let Some(x) = left.next() {
                assert!(l.contains(&Action::Target(obj(x))), "{l:?}");
                return Action::Target(obj(x));
            }
        }
        if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    }
}

/// Seat 0 attacks seat `q` with `attackers`; attack triggers are left on the stack.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize) {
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn every_lane_w4_u10_card_is_supported() {
    for name in bolt_cards::scripts::W4_U10_SCRIPTED {
        supported(name);
    }
    // Parked: what each card needs from bolt-core.
    // Combustible Gearhulk: [needs:choice][needs:count] a target opponent's choice between your drawing three and mill three with damage equal to the milled cards' total mana value
    // Fell the Mighty: [needs:other] destroy all creatures with power greater than a target's
    // Archfiend of Depravity: [needs:choice] a player keeps up to two creatures and sacrifices the rest
    // Metalwork Colossus: [needs:cost] cost reduction by the total mana value of your noncreature artifacts, and "sacrifice two artifacts" naming both
    // Teval's Judgment: [needs:token=2/2 black Zombie Druid] the base token zombie_druid (scripts.rs) has no color set; otherwise scriptable (on_modal, CardsLeaveYourGraveyard, modes_once_each_turn)
    // Mask of Griselbrand: [needs:count] pay life equal to the dead equipped creature's power — LpFEquippedDies carries no amount
    // Forge of Heroes: [needs:other] target commander that entered this turn, with a +1/+1 or a loyalty counter by its type
    // Phelia, Exuberant Shepherd: [needs:branch] a +1/+1 counter only if the card returned at the end step under your control
    // Explorer's Scope: [needs:choice] look at the top card, may put a land onto the battlefield tapped, else it stays on top — every LookRest moves it or offers the graveyard
    // Tectonic Giant: [needs:keyword-trigger] becomes the target of a spell (not an ability) an opponent controls — BecomesTargetOfSpell is any player's, LpWBecomesTargetOfOpponent counts abilities
    // Isshin, Two Heavens as One: [needs:keyword-trigger] attack triggers trigger an additional time — attack_triggers_again_in_mode works only for a permanent with a chosen mode
    // Summon: Yojimbo: [needs:multiplayer][needs:count] an attack tax until your next turn, and Treasures per opponent with a creature of power 4 or greater
    // My Precious // Allure of Power: [needs:cost] an additional cost on the Adventure half
    // Starnheim Courser: [needs:cost] one discount for artifact and enchantment spells — the two separate ones both apply to an artifact enchantment
    // Spider-Man, Brooklyn Visionary: [needs:cost] web-slinging
    // Thranduil, the Elvenking: [needs:other] has the activated abilities of Elf cards in your graveyard
    // Lightning, Army of One: [needs:multiplayer] damage to one player and their permanents doubled until your next turn
    // Stormtide Leviathan: [needs:other] all lands are Islands too, and creatures without flying or islandwalk can't attack
    // Harsh Mentor: [needs:keyword-trigger] an opponent activates an artifact's, creature's or land's nonmana ability — artifacts aren't covered
    // Cantankerous Keepers: [needs:other] mill four, then put all Elf cards among them into your hand
    // Mob Rule: [needs:other] gain control of all creatures by power until end of turn
    // Flourishing Defenses: [needs:keyword-trigger][needs:counters] a -1/-1 counter is put on a creature
    // Summon: Titan: [needs:count] +X/+X with X the lands you control
    // Tezzeret, Betrayer of Flesh: [needs:cost] the first artifact ability each turn costs {2} less
    // The Chain Veil: [needs:other] activate each planeswalker's loyalty ability once more this turn
    // Will of the Sultai: [needs:count] X +1/+1 counters with X the lands you control
    // Carnifex Demon: [needs:cost][needs:counters] remove a -1/-1 counter as a cost — remove_any_counter would pick the kind
    // Price of Fame: [needs:choice] surveil 2
    // Esika, God of the Tree // The Prismatic Bridge: [needs:other] other legendary creatures have the any-color mana ability; reveal until a creature or planeswalker card onto the battlefield
    // Cartographer's Hawk: [needs:multiplayer][needs:branch] damage to a player who controls more lands than you, and a search only if it was returned
    // Goblin Recruiter: [needs:choice] search for any number of Goblins and put them on top in any order
    // Molecule Man: [needs:zone-cast] miracle {0} for every nonland card in hand
    // Eternal Skylord: [needs:choice] amass
    // Incandescent Soulstoke: [needs:other] SneakAttack limited to a creature type
    // Rampant Rejuvenator: [needs:count] search for up to X basic lands, X its last known power
    // Virtue of Strength // Garenbrig Growth: [needs:other] basic lands tapped for three times the mana — triples_mana_tapped is every permanent's
    // Final Showdown: [needs:other] all creatures lose all abilities until end of turn, keeping their power and toughness
    // Ensnaring Bridge: [needs:other] creatures can't attack by power against your hand size
    // Quick Sliver: [needs:other] any player casts Slivers with flash
    // Ulamog's Dreadsire: [needs:cost] ward with sacrificing a permanent of mana value 1 or greater
    // Hoarding Dragon: [needs:other] exile a card from a search linked to this creature, returned to hand as it dies
    // Keen Duelist: [needs:other] you and target opponent reveal top cards and each loses the other's mana value
    // Brood Sliver: [needs:keyword-trigger] any player's Sliver deals combat damage, its controller may create the token
    // Surge to Victory: [needs:copy] copy the exiled card on each combat damage this turn; +X/+0 by its mana value
    // Powerbalance: [needs:zone-cast] reveal the top card and cast it free if the mana values match
    // Sawtusk Demolisher: [needs:other] mutate
    // Soul of Windgrace: [needs:choice] a land card from any graveyard onto the battlefield tapped
    // Descendants' Fury: [needs:choice] sacrifice one of the creatures that dealt the damage, then reveal until one shares a type
    // Grim Reaper's Sprint: [needs:cost] costs {3} less if a creature died this turn
    // Trenzalore Clocktower: [needs:cost][needs:other] remove twelve time counters as a cost; shuffle your own hand and graveyard, then draw seven
    // Angelic Arbiter: [needs:multiplayer] an opponent who cast can't attack, and one who attacked can't cast
    // Welcome the Dead: [needs:count][needs:token=2/2 black Zombie Druid] cards put into your graveyard from hand or library this turn
    // Scythe Specter: [needs:multiplayer] each player who discarded the greatest mana value loses that much life
    // Whisperwood Elemental: [needs:other] manifest your top card, and grant that as a dies trigger
    // Killmonger, Ruthless Usurper: [needs:count][needs:multiplayer] +1/+0 per artifact the defending player controls; the damaged player sacrifices an artifact
    // Demon of Fate's Design: [needs:cost] once each turn cast an enchantment for life equal to its mana value
    // Rot Hulk: [needs:count] up to X targets, X your opponents
    // Observed Stasis: [needs:count] draw a card for each tapped creature the enchanted creature's controller controls
    // Behind the Scenes: [needs:other] skulk
    // Mindblade Render: [needs:multiplayer] once per batch of combat damage to your opponents with a Warrior in it
    // Brutal Hordechief: [needs:choice] opponents' creatures must block, and you choose how
    // Slippery Bogbonder: [needs:counters] move any number of counters among your creatures onto the target
    // Zegana, Utopian Speaker: [needs:branch] you control another creature with a +1/+1 counter — ControlCreatureWithCounter counts any kind, and Zegana
    // Flameblast Dragon: [needs:cost] may pay {X}{R} as the trigger resolves
    // Famished Worldsire: [needs:other] devour land; put any number of lands from the top X onto the battlefield, X its power
    // Séance Board: [needs:other] X mana of one color, spent only on instants, sorceries, Demons and Spirits
    // Fumiko the Lowblood: [needs:other] bushido X, and opponents' creatures attack each combat if able
    // Franklin Richards, Ascendant: [needs:branch] a condition for having cast a noncreature spell this turn
    // Emperor Mihail II: [needs:token=1/1 blue Merfolk] otherwise scriptable
    // Cactus Preserve: [needs:count] becomes X/X, X the greatest mana value among your commanders
    // Haliya, Ascendant Cadet: [needs:keyword-trigger] one or more creatures with +1/+1 counters deal combat damage to a player
    // Sarevok's Tome: [needs:branch][needs:zone-cast] {C}{C} with the initiative; exile until a nonland card and cast it free
    // Monastery Siege: [needs:cost] opponents' spells that target you or your permanents cost {2} more
    // Cruelclaw's Heist: [needs:zone-cast] cast the exiled card for as long as it stays exiled, only if the gift was promised
    // Demolisher Spawn: [needs:branch] a delirium condition on a trigger — only StaticCondition::LpPbDelirium exists
    // Infesting Radroach: [needs:multiplayer][needs:count] that many rad counters on the damaged player; an opponent mills a nonland card, from the graveyard
    // Ulalek, Fused Atrocity: [needs:copy] copy all spells you control, then all other abilities
    // Rhet-Tomb Mystic: [needs:other] creature cards in your hand have cycling {1}{U}
    // Elsewhere.
    // Midnight Clock: already scripted on core-h
    // Doc Aurlock, Grizzled Genius: already scripted on core-d
    // Bladegraft Aspirant: already scripted on core-d
    // Consuming Corruption: already scripted on w3_c_a
    // Guide of Souls: already scripted on w3_c_h
    // Big Game Hunter: already scripted on lane-w3-d13
    // Relm's Sketching: already scripted on lane-w3-s10
    // Daily Bugle Building: already scripted on lane-w3-s10
    // Torrential Gearhulk: already scripted on core-w3-e
    // Mirrorworks: already scripted on core-w3-c
    // Renewed Solidarity: already scripted on core-w3-c
    // Orcish Siegemaster: already scripted on core-w3-a
    // Villainous Wealth: already scripted on core-w3-e
    // Court of Ire: already scripted on core-w3-b
    // Access Denied: already scripted on core-w3-a
    // Nalfeshnee: already scripted on w3_c_c
    // Firebird, Blazing Ranger: already scripted on w3_c_a
    // Thranduil's Decree: already scripted on core-w3-e
    // Grim Poppet: already scripted on w3_c_h
    // Fractured Identity: already scripted on core-w3-c
    // Creative Technique: already scripted on w3_c_f
    // Archghoul of Thraben: already scripted on core-w3-b
    // Demonic Embrace: already scripted on core-w3-e
    // Kangee's Lieutenant: already scripted on w3_c_f
    // Inspired Sphinx: already scripted on w3_c_a
    // Wild Beastmaster: already scripted on w3_c_a
    // Gempalm Incinerator: already scripted on core-w3-a
    // Drover Grizzly: already scripted on w3_c_o
    // Divergent Equation: already scripted on lane-w3-s15
    // Savage Mansion: already scripted on lane-w3-s12
    // Doctor Doom, King of Latveria: already scripted on w3_c_f
    // Mist Dancer: already scripted on w3_c_f
    // Traverse Eternity: already scripted on w3_c_a
    // Bosh, Iron Golem: already scripted on core-w3-a
}

#[test]
fn final_parting_puts_one_in_hand_and_the_other_in_the_graveyard() {
    let mut g = game2();
    let keep = common_library(&mut g, "Serra Angel");
    let bury = common_library(&mut g, "Grizzly Bears");
    let c = hand(&mut g, 0, "Final Parting");
    let l = g.players[0].library.len();
    let mut want = [keep, bury].into_iter();
    cast_with(&mut g, c, |g| {
        assert!(
            matches!(g.decision, Some(Decision::Search { .. })),
            "{:?}",
            g.decision
        );
        Action::Pick(want.next().expect("two searches"))
    });
    assert_eq!(g.obj(keep).zone, Zone::Hand);
    assert_eq!(g.obj(bury).zone, Zone::Graveyard);
    assert_eq!(g.players[0].library.len(), l - 2);
}

/// A card at the bottom of seat 0's library.
fn common_library(g: &mut Game, name: &str) -> ObjId {
    let c = g.add_card(0, cid(name), Zone::Library);
    g.players[0].library.rotate_right(1);
    c
}

#[test]
fn wrathful_raptors_sends_a_dinosaurs_damage_to_seat_two() {
    let mut g = multi(4);
    let raptors = put(&mut g, 0, "Wrathful Raptors");
    let other = put(&mut g, 0, "Colossal Dreadmaw");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Colossal Dreadmaw");
    assert!(g.keywords(raptors).has(Keywords::TRAMPLE));
    let before = life(&g);
    // Another Dinosaur you control: that much, to a player.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let mut offered = Vec::new();
    let mut n = 0;
    cast_with(&mut g, bolt, |g| {
        n += 1;
        if n == 1 {
            return Action::Target(obj(other));
        }
        offered = object_targets(g);
        assert!(g.legal_actions().contains(&Action::Target(Target::Player(0))));
        Action::Target(Target::Player(2))
    });
    assert_eq!(n, 2, "one trigger");
    assert!(offered.contains(&bear), "a creature");
    assert!(
        ![raptors, other, theirs].iter().any(|x| offered.contains(x)),
        "no Dinosaur"
    );
    let mut want = before.clone();
    want[2] -= 3;
    assert_eq!(life(&g), want);
    // Itself, and one that isn't a Dinosaur doesn't trigger.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let mut answers = [obj(raptors), obj(bear)].into_iter();
    cast_with(&mut g, bolt, |_| {
        Action::Target(answers.next().expect("one trigger"))
    });
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(life(&g), want);
}

#[test]
fn wrathful_raptors_ignores_other_players_dinosaurs() {
    let mut g = multi(4);
    put(&mut g, 0, "Wrathful Raptors");
    let theirs = put(&mut g, 2, "Colossal Dreadmaw");
    let before = life(&g);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let mut n = 0;
    cast_with(&mut g, bolt, |_| {
        n += 1;
        Action::Target(obj(theirs))
    });
    assert_eq!((n, life(&g)), (1, before));
}

#[test]
fn deekah_makes_fractals_for_casts_and_copies_and_a_token_unblockable() {
    let mut g = game2();
    let deekah = put(&mut g, 0, "Deekah, Fractal Theorist");
    let bear = put(&mut g, 0, "Grizzly Bears");
    // Mana value 3.
    let div = hand(&mut g, 0, "Divination");
    cast_with(&mut g, div, first);
    let f = tokens(&g, 0, "Fractal");
    assert_eq!(f.len(), 1);
    let f = f[0];
    assert_eq!((g.power(f), g.toughness(f), g.obj(f).counters), (3, 3, 3));
    assert_eq!(
        g.colors_of(f),
        [false, true, false, false, true],
        "green and blue"
    );
    // A creature spell doesn't count.
    let c = hand(&mut g, 0, "Savannah Lions");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Fractal").len(), 1);
    // {3}{U}: a creature token only.
    act(&mut g, Action::Activate(deekah, 0));
    let mut offered = Vec::new();
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        offered = object_targets(&g);
    }
    run(&mut g, pick(vec![obj(f)]));
    assert!(!offered.contains(&bear), "tokens only");
    assert!(g.keywords(f).has(Keywords::UNBLOCKABLE));
    turn_of(&mut g, 5, 0);
    assert!(!g.keywords(f).has(Keywords::UNBLOCKABLE), "this turn");
    // The copy as well: Bolt (1), Reverberate (2), and the copied Bolt (1).
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let rev = hand(&mut g, 0, "Reverberate");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Cast(rev));
    let mut answer = pick(vec![obj(bolt), Target::Player(1)]);
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::No) {
            Action::No
        } else {
            answer(g)
        }
    });
    let mut sizes: Vec<i32> = tokens(&g, 0, "Fractal").iter().map(|&x| g.power(x)).collect();
    sizes.sort_unstable();
    assert_eq!(sizes, [1, 1, 2, 3]);
}

#[test]
fn merchant_of_venom_edicts_the_table_and_grows_for_each() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 2, "Grizzly Bears");
    let b = put(&mut g, 2, "Llanowar Elves");
    let c = put(&mut g, 3, "Grizzly Bears");
    // Seat 1 has no creature to sacrifice.
    let m = hand(&mut g, 0, "Merchant of Venom");
    cast_with(&mut g, m, |g| {
        let l = g.legal_actions();
        for x in [mine, b] {
            if l.contains(&Action::Pick(x)) {
                return Action::Pick(x);
            }
        }
        l[0]
    });
    assert!(g.keywords(m).has(Keywords::MENACE));
    for x in [mine, b, c] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(a).zone, Zone::Battlefield, "their choice");
    assert_eq!(g.obj(m).counters, 3, "one for each, yours too");
    // Any permanent, any player's: seat 2's Mind Stone.
    let stone = put(&mut g, 2, "Mind Stone");
    turn_of(&mut g, 5, 2);
    let n = g
        .legal_actions()
        .into_iter()
        .find(|x| matches!(x, Action::Activate(s, _) if *s == stone));
    act(&mut g, n.expect("Mind Stone's draw"));
    settle(&mut g);
    assert_eq!(g.obj(stone).zone, Zone::Graveyard);
    assert_eq!(g.obj(m).counters, 4);
}

#[test]
fn invisible_force_field_protects_up_to_four_and_rebounds() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let forest = named(&g, 0, "Forest")[0];
    let c = hand(&mut g, 0, "Invisible Force Field");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&forest) && !offered.contains(&theirs),
        "yours, any permanent"
    );
    run(&mut g, only(vec![bear, ring, forest]));
    for x in [bear, ring, forest] {
        assert!(g.keywords(x).has(Keywords::INDESTRUCTIBLE));
    }
    assert_eq!(g.obj(c).zone, Zone::Exile, "rebound");
    // Your next upkeep: free, for a different set.
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
    assert_eq!((g.turn, g.step), (5, Step::Upkeep));
    assert!(
        !g.keywords(bear).has(Keywords::INDESTRUCTIBLE),
        "until end of turn"
    );
    act(&mut g, Action::Cast(c));
    run(&mut g, only(vec![ring]));
    assert!(g.keywords(ring).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(bear).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "rebound only from hand");
}

#[test]
fn footbottom_feast_stacks_the_chosen_creatures_and_draws_the_last() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Serra Angel");
    let left = graveyard(&mut g, 0, "Llanowar Elves");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Footbottom Feast");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&left) && !offered.contains(&bolt) && !offered.contains(&theirs));
    run(&mut g, only(vec![a, b]));
    assert_eq!(g.obj(b).zone, Zone::Hand, "drawn off the top");
    assert_eq!(g.players[0].library.last(), Some(&a));
    assert_eq!(g.obj(left).zone, Zone::Graveyard);
    // No targets: just a card.
    let c = hand(&mut g, 0, "Footbottom Feast");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, only(vec![]));
    assert_eq!(hand_len(&g, 0), n, "one cast, one drawn");
    assert_eq!(g.obj(a).zone, Zone::Hand);
}

#[test]
fn hellrider_burns_whoever_each_attacker_attacks() {
    let mut g = multi(4);
    let rider = put(&mut g, 0, "Hellrider");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let stays = put(&mut g, 0, "Llanowar Elves");
    assert!(g.keywords(rider).has(Keywords::HASTE));
    let before = life(&g);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(rider, 2));
    act(&mut g, Action::AttackPlayer(bear, 3));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(life(&g), [before[0], before[1], before[2] - 1, before[3] - 1]);
    assert!(!g.obj(stays).tapped);
}

#[test]
fn hellrider_burns_the_planeswalker_attacked() {
    let mut g = game2();
    put(&mut g, 0, "Hellrider");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let pw = put(&mut g, 1, "Professor Onyx");
    g.objects[pw.0 as usize].loyalty = 5;
    let before = life(&g);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let l = g.legal_actions();
    act(&mut g, Action::AttackPlaneswalker(bear, pw));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(g.obj(pw).loyalty, 4, "{l:?}");
    assert_eq!(life(&g), before);
}

#[test]
fn psychic_frog_draws_from_seat_two_grows_and_flies() {
    let mut g = multi(4);
    let frog = put(&mut g, 0, "Psychic Frog");
    let card = hand(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::ActivateWith(frog, 0, card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!((g.power(frog), g.toughness(frog)), (2, 3));
    // Three cards, named; not with two.
    let one = graveyard(&mut g, 0, "Sol Ring");
    let offers = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .any(|a| matches!(a, Action::ActivateWith(x, 1, _) | Action::Activate(x, 1) if x == frog))
    };
    assert!(!offers(&g), "two cards");
    let two = graveyard(&mut g, 0, "Mind Stone");
    let keep = graveyard(&mut g, 0, "Serra Angel");
    act(&mut g, Action::ActivateWith(frog, 1, card));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [one, two]
            .into_iter()
            .map(Action::Pick)
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    for x in [card, one, two] {
        assert_eq!(g.obj(x).zone, Zone::Exile);
    }
    assert_eq!(g.obj(keep).zone, Zone::Graveyard);
    assert!(g.keywords(frog).has(Keywords::FLYING));
    // Combat damage to seat 2.
    let (n, before) = (hand_len(&g, 0), life(&g));
    attack(&mut g, &[frog], 2);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[2], before[2] - 2);
    assert_eq!(hand_len(&g, 0), n + 1);
    turn_of(&mut g, 7, 0);
    assert!(!g.keywords(frog).has(Keywords::FLYING), "until end of turn");
}
