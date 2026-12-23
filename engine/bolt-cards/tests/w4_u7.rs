//! Cards push 4, lane U7. Scripts in src/scripts/w4_u7.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// The first legal of `want`, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// The ways to activate an ability of `id` now.
fn activations(g: &Game, id: ObjId) -> Vec<Action> {
    g.legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if *x == id))
        .collect()
}

fn to_attackers(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

#[test]
fn every_lane_w4_u7_card_is_supported() {
    // Parked, one line per card:
    // Scrap Trawler: [needs:other] no target filter for "artifact card with lesser mana value than the artifact that was put into the graveyard".
    // Wonder: [needs:other] no static that works from the graveyard ("as long as this card is in your graveyard and you control an Island").
    // Flowering of the White Tree: [needs:other] no "legendary creatures you control" / "nonlegendary creatures you control" scope, no ward {1} for the first.
    // Raise the Palisade: [needs:choice] no return-to-hand of every creature not of a chosen type (Kindred Dominance's effect only destroys).
    // Alexios, Deimos of Kosmos: [needs:multiplayer] no "each player's upkeep: that player gains control", no "can't attack its owner".
    // Brave the Elements: [needs:choice] no protection from one chosen color for all white creatures you control.
    // The Water Crystal: [needs:other] no "mill that many plus four" replacement, no each-opponent mill per card in hand.
    // Dread Summons: [needs:count] no tapped token for each creature card milled this way by every player; token zombie_2_2_black must enter tapped.
    // Wake the Past: [needs:other] no return of all artifact cards from your graveyard with haste until end of turn.
    // Pearl-Ear, Imperial Advisor: [needs:cost] no affinity for Auras on enchantment spells, no "Aura spell that targets a modified permanent you control" trigger.
    // Plargg and Nassari: [needs:zone-cast][needs:choice] no opponent-picks-one exile with up to two free casts from the rest.
    // Dark Depths: [needs:counters][needs:token=Marit Lage, legendary 20/20 B Avatar, flying, indestructible] no "when it has no ice counters" state trigger (only "N or more").
    // Mimic Vat: [needs:copy] no imprint of a card that died (returning the others), nor a hasty copy of the imprinted card.
    // Fog Bank: [needs:other] no static "prevent all combat damage dealt to and dealt by this creature" (only the until-end-of-turn effect).
    // O'aka, Traveling Merchant: [needs:counters] no cost "remove a counter (any kind) from a nonland permanent you control".
    // Summon: Leviathan: [needs:other] no bounce of creatures without any of five types, no until-end-of-turn "whenever one of these types attacks" trigger.
    // Overgrowth: [needs:count] an enchanted land's extra mana is one mana; {G}{G} doesn't exist.
    // Starfall Invocation: [needs:keyword-trigger] no return of a creature card "put into your graveyard this way" on a promised gift.
    // Mount Doom: [needs:cost][needs:choice] no cost "sacrifice this land and a legendary artifact", no "choose up to two creatures, then destroy the rest".
    // Eidolon of Countless Battles: [needs:count] Scale::PerYouControlSubtype("Aura") reads printed subtypes and misses bestowed Auras, itself included.
    // Gemrazer: [needs:keyword-trigger] mutate.
    // Dovin, Grand Arbiter: [needs:other] no "look at the top ten, put three into your hand"; the +1's combat-damage trigger also has no players-only version for the turn.
    // Worldsoul's Rage: [needs:choice] no "up to X land cards from your hand and/or graveyard onto the battlefield tapped".
    // Thief of Sanity: [needs:zone-cast] no look at three of the damaged player's cards, exiling one face down castable with mana of any type.
    // Smothering Abomination: [needs:other] no "whenever you sacrifice a creature" trigger (only artifact-or-creature, or by color).
    // Dire Fleet Daredevil: [needs:zone-cast] no exile of an opponent's instant or sorcery castable this turn with mana of any type, exiled afterwards.
    // Gyome, Master Chef: [needs:count] no count of nontoken creatures that entered under your control this turn.
    // Silent-Blade Oni: [needs:zone-cast] no free cast from the damaged player's hand.
    // Thunderdrum Soloist: [needs:branch] opus: no "instant or sorcery spell, five or more mana spent, 3 instead of 1".
    // Memory Lapse: [needs:other] no counter that puts the spell on top of its owner's library.
    // Pentad Prism: [needs:counters] sunburst: no charge counters for each color of mana spent.
    // Lockjaw, Slobbering Teleporter: [needs:branch] no "if you've cast a noncreature spell this turn" condition.
    // Feral Appetite: [needs:branch][needs:other] no "attacking Pests you control" scope, no token only if the exiled card was a creature card.
    // Skullwinder: [needs:choice] no "choose an opponent; that player returns a card from their graveyard to their hand".
    // Skyline Despot: [needs:branch] no "if you're the monarch" condition (the monarch token effect always makes one token or another).
    // Apex of Power: [needs:zone-cast][needs:branch] no cast-only window for seven exiled cards, no "if cast from your hand, ten mana of one color".
    // Unbound Flourishing: [needs:copy] no doubling of X, no copy of {X} spells and abilities.
    // Hammerhead Tyrant: [needs:other] no target filter "mana value at most the triggering spell's".
    // Afterlife from the Loam: [needs:choice] delve exile choice; also no added creature type for the reanimated cards of each player.
    // My Precious // Allure of Power: [needs:cost] an Adventure half can't have an additional cost (sacrifice a creature).
    // Dauntless Dismantler: [needs:other] no "destroy each artifact with mana value exactly X".
    // Selfless Samurai: [needs:keyword-trigger] no "a Samurai or Warrior you control attacks alone" trigger that grants lifelink.
    // Commodore Guff: [needs:count][needs:token=1/1 R Wizard with "{T}: Add {R}. Spend this mana only to cast a planeswalker spell."] no draw and damage equal to planeswalkers you control.
    // Doom's Time Platform: [needs:zone-cast] no exile of a target graveyard card with two time counters.
    // Dance with Calamity: [needs:zone-cast][needs:choice] no repeated optional exile with a total mana value check.
    // Shadowgrange Archfiend: [needs:madness][needs:count] madness, and no life gain equal to the greatest power sacrificed.
    // Temple Altisaur: [needs:other] no "prevent all but 1 of that damage" for other Dinosaurs.
    // Inspiring Refrain: [needs:counters] no resolving spell that exiles itself with three time counters.
    // Bayek of Siwa: [needs:other] disguise (face down with ward {2}), no "other historic creatures you control" scope.
    // Tangletrove Kelp: [needs:other] no "other Clues you control become 6/6 Plant creatures until end of turn".
    // Tiller Engine: [needs:other] a modal trigger can't refer to the land that entered tapped (the triggering object isn't kept through the mode choice).
    // Party Dude: [needs:other] no "whenever one or more of your opponents are attacked" trigger, no +X/+X by cards in hand on a target.
    // Summon: Good King Mog XII: [needs:copy][needs:token=moogle_1_2_white_lifelink] no copy of a chosen non-Saga token for each noncreature spell this turn.
    // Trespasser's Curse: [needs:other] no "a creature enchanted player controls enters" trigger.
    // Malcolm, Keen-Eyed Navigator: [needs:multiplayer] When::YourSubtypeDealDamageToPlayer triggers once for each combat damage step, not once for each opponent hit.
    // The Reaper, King No More: [needs:counters] no "a creature an opponent controls with a -1/-1 counter dies, you may put that card onto the battlefield, once each turn".
    // Hofri Ghostforge: [needs:copy] no Spirit copy that returns the exiled card to the graveyard when it leaves.
    // Firja's Retribution: [needs:token=4/4 W Angel Warrior, flying, vigilance][needs:other] no activated ability granted to Angels until end of turn.
    // Felisa, Fang of Silverquill: [needs:count][needs:token=2/1 WB Inkling, flying] no tapped tokens for each counter on a nontoken creature that died.
    // Valley Questcaller: [needs:other] no "one or more other creatures of these types enter" trigger (only one trigger for each creature).
    // Hero's Heirloom: [needs:branch] no "as long as equipped creature is legendary" condition.
    // Desert: [needs:other] no "activate only during the end of combat step".
    // Yawgmoth's Vile Offering: [needs:other] two different "up to one target" slots: the first can't be skipped to take only the second.
    // Harbinger of the Seas: [needs:other] no "nonbasic lands are Islands" (only Mountains).
    // Psychic Paper: [needs:choice] no choice of a creature card name and type as it becomes attached.
    // Gishath, Sun's Avatar: [needs:choice] no "reveal that many, put any number of Dinosaur creature cards onto the battlefield".
    // Split Decision: [needs:copy] no denial or duplication vote.
    // Let the Galaxy Burn: [needs:other] no X plus 2 damage to each creature that didn't enter this turn.
    // Savage Stomp: [needs:cost] no reduction for targeting a Dinosaur you control.
    // Trap the Trespassers: [needs:counters][needs:choice] no secret vote for creatures with stun counters for each vote.
    // Nev, the Practical Dean: [needs:counters] no "first spell with {X} in its mana cost each turn" trigger with X.
    // Hourglass of the Lost: [needs:counters] no cost "remove X time counters", no return of every card with mana value X.
    // Grub, Storied Matriarch // Grub, Notorious Auntie: [needs:copy] back: no attacking copy of the blighted creature sacrificed at the end step.
    // Oreskos Explorer: [needs:count] no search for X cards by the number of players who control more lands than you.
    // Wand of the Worldsoul: [needs:cost] no "the next spell you cast this turn has convoke".
    // Sword Coast Sailor: [needs:branch][needs:multiplayer] no "if no opponent has more life than that player" for an attack trigger granted to commanders.
    // Risk Factor: [needs:zone-cast][needs:choice] jump-start, and no "target opponent may take 4 damage, else you draw three".
    // V.A.T.S.: [needs:other] no "any number of target creatures with equal toughness".
    // Primal Empathy: [needs:branch] no "if you control a creature with the greatest power, draw; otherwise a counter" on resolution.
    // Shellshock: [needs:count][needs:token=mutagen] no token for each creature dealt damage this way.
    // Transcendent Dragon: [needs:zone-cast] no free cast from exile of the spell it countered.
    // Manaform Hellkite: [needs:token=X/X R Dragon Illusion, flying, haste] and no exile of that token at the next end step.
    // Shriekwood Devourer: [needs:count] no untapping of up to X lands by the greatest power among the attackers.
    // Basri's Lieutenant: [needs:other] protection from multicolored.
    // Midnight Crusader Shuttle: [needs:choice][needs:multiplayer] no such villainous choice for the defending player.
    // Vampiric Link: [needs:other] no "whenever enchanted creature deals damage" trigger with the amount (only damage to an opponent).
    // Notorious Throng: [needs:count] no tokens equal to damage dealt to opponents this turn, no extra turn if prowled.
    // Cayth, Famed Mechanist: [needs:keyword-trigger] no fabricate granted to other nontoken creatures.
    // God-Pharaoh's Gift: [needs:copy] the 4/4 black Zombie copy needs a target; no untargeted "you may exile a creature card", no haste.
    // Astrid Peth: [needs:other] no "this creature explores" from a sacrifice trigger (Explore needs a target slot), no "Clue or Food" sacrifice trigger.
    // Transmogrifying Wand: [needs:token=2/4 W Ox] all else exists.
    // Mardu Ascendancy: [needs:other] no "nontoken creature you control attacks" trigger.
    // Wand of Orcus: [needs:other] no "equipped creature blocks" trigger.
    for name in bolt_cards::scripts::W4_U7_SCRIPTED {
        supported(name);
    }
}

#[test]
fn sai_makes_a_thopter_for_each_artifact_spell_and_draws_for_two_artifacts() {
    let mut g = game2();
    let sai = put(&mut g, 0, "Sai, Master Thopterist");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert!(tokens(&g, 0, "Thopter").is_empty(), "not an artifact");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    let t = tokens(&g, 0, "Thopter");
    assert_eq!(t.len(), 1);
    assert_eq!(pt(&g, t[0]), (1, 1));
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
    let ty = g.types_of(t[0]);
    assert!(ty.artifact && ty.creature);
    assert_eq!(g.colors_of(t[0]), [false; 5]);
    // The player names both: the Manalith stays.
    let stays = put(&mut g, 0, "Manalith");
    let n = hand_len(&g, 0);
    let a = *activations(&g, sai)
        .iter()
        .find(|a| matches!(a, Action::ActivateWith(_, _, v) if *v == t[0]))
        .expect("the Thopter can be sacrificed");
    act(&mut g, a);
    run(&mut g, prefer(vec![Action::Pick(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert!(tokens(&g, 0, "Thopter").is_empty());
    assert_eq!(zone(&g, stays), Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert!(activations(&g, sai).is_empty(), "one artifact isn't enough");
}

#[test]
fn sai_ignores_an_opponents_artifact_spell() {
    let mut g = game2();
    put(&mut g, 0, "Sai, Master Thopterist");
    let ring = hand(&mut g, 1, "Sol Ring");
    turn_of(&mut g, 4, 1);
    cast_with(&mut g, ring, first);
    assert!(tokens(&g, 0, "Thopter").is_empty() && tokens(&g, 1, "Thopter").is_empty());
}

#[test]
fn lorehold_charm_each_opponent_chooses_a_nontoken_artifact() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Sol Ring");
    let pairs: Vec<(ObjId, ObjId)> = (1..4)
        .map(|p| (put(&mut g, p, "Sol Ring"), put(&mut g, p, "Manalith")))
        .collect();
    let c = hand(&mut g, 0, "Lorehold Charm");
    act(&mut g, Action::CastModal(c, 0));
    let mut asked = vec![];
    let want: Vec<Action> = pairs.iter().map(|x| Action::Pick(x.1)).collect();
    run(&mut g, |g| {
        if let Pending::Decide(p) = g.pending {
            asked.push(p);
        }
        prefer(want.clone())(g)
    });
    assert_eq!(asked, [1, 2, 3], "each opponent chooses their own");
    for (kept, gone) in pairs {
        assert_eq!(
            (zone(&g, kept), zone(&g, gone)),
            (Zone::Battlefield, Zone::Graveyard)
        );
    }
    assert_eq!(zone(&g, mine), Zone::Battlefield);
}

#[test]
fn lorehold_charm_doesnt_take_tokens() {
    let mut g = game2();
    let sai = put(&mut g, 1, "Sai, Master Thopterist");
    let ring = hand(&mut g, 1, "Sol Ring");
    turn_of(&mut g, 4, 1);
    cast_with(&mut g, ring, first);
    turn_of(&mut g, 5, 0);
    let c = hand(&mut g, 0, "Lorehold Charm");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!(zone(&g, ring), Zone::Graveyard, "the only nontoken artifact");
    assert_eq!(tokens(&g, 1, "Thopter").len(), 1);
    assert_eq!(zone(&g, sai), Zone::Battlefield);
}

#[test]
fn lorehold_charm_returns_a_small_artifact_or_creature() {
    let mut g = game2();
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 0, "Manalith"); // mana value 3
    graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Lorehold Charm");
    act(&mut g, Action::CastModal(c, 1));
    let mut offered = object_targets(&g);
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, [bear, ring]);
    run(&mut g, pick(vec![obj(ring)]));
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn lorehold_charm_pumps_your_team_until_end_of_turn() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Lorehold Charm");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert_eq!((pt(&g, mine), pt(&g, theirs)), ((3, 3), (2, 2)));
    assert!(g.keywords(mine).has(Keywords::TRAMPLE));
    assert!(!g.keywords(theirs).has(Keywords::TRAMPLE));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, mine), (2, 2));
    assert!(!g.keywords(mine).has(Keywords::TRAMPLE));
}

#[test]
fn undead_butler_mills_three_and_may_be_exiled_for_a_creature_card() {
    for exile in [true, false] {
        let mut g = game2();
        let b = hand(&mut g, 0, "Undead Butler");
        cast_with(&mut g, b, first);
        assert_eq!(g.players[0].graveyard.len(), 3);
        assert_eq!(g.players[1].graveyard.len(), 0);
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, 1, "Shivan Dragon");
        let ring = graveyard(&mut g, 0, "Sol Ring");
        let m = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(m));
        act(&mut g, Action::Target(obj(b)));
        let mut offered = vec![];
        run(&mut g, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                offered = object_targets(g);
                return Action::Target(obj(angel));
            }
            if exile {
                Action::Yes
            } else {
                Action::No
            }
        });
        if exile {
            offered.sort_by_key(|x| x.0);
            assert_eq!(
                offered,
                [angel, bear],
                "your creature cards; not the exiled Butler"
            );
            assert_eq!((zone(&g, b), zone(&g, angel)), (Zone::Exile, Zone::Hand));
        } else {
            assert!(offered.is_empty(), "declined");
            assert_eq!((zone(&g, b), zone(&g, angel)), (Zone::Graveyard, Zone::Graveyard));
        }
        assert_eq!(
            (zone(&g, theirs), zone(&g, ring)),
            (Zone::Graveyard, Zone::Graveyard)
        );
    }
}

#[test]
fn rockface_villages_red_mana_is_for_creature_spells_only() {
    let mut g = game_with(2, 0);
    let v = put(&mut g, 0, "Rockface Village");
    let goblin = hand(&mut g, 0, "Mogg Fanatic"); // {R}
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Activate(v, 0));
    assert!(g.obj(v).tapped);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(goblin)));
    assert!(!l.contains(&Action::Cast(bolt)));
    cast_with(&mut g, goblin, first);
    assert_eq!(zone(&g, goblin), Zone::Battlefield);
}

#[test]
fn rockface_village_pumps_and_hastens_one_of_its_types_at_sorcery_speed() {
    let mut g = game2();
    let v = put(&mut g, 0, "Rockface Village");
    let lizard = put(&mut g, 0, "Sprouting Thrinax");
    let now = g.turn;
    g.objects[lizard.0 as usize].since_turn = now; // summoning sick
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Sprouting Thrinax");
    act(&mut g, Action::Activate(v, 1));
    assert_eq!(object_targets(&g), [lizard], "one of its types, and yours");
    act(&mut g, Action::Target(obj(lizard)));
    settle(&mut g);
    assert!(g.obj(v).tapped, "tapping it is part of the cost");
    assert_eq!(pt(&g, lizard), (4, 3));
    assert!(g.keywords(lizard).has(Keywords::HASTE));
    to_attackers(&mut g);
    assert!(g.legal_actions().contains(&Action::Attack(lizard)), "haste");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, lizard), (3, 3));
    assert!(!g.keywords(lizard).has(Keywords::HASTE));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    // Everything untapped, so that only the timing can rule it out.
    let all: Vec<ObjId> = g.permanents(0).collect();
    for x in all {
        g.objects[x.0 as usize].tapped = false;
    }
    assert!(
        !g.legal_actions().contains(&Action::Activate(v, 1)),
        "only as a sorcery"
    );
    turn_of(&mut g, 5, 0);
    assert!(
        g.legal_actions().contains(&Action::Activate(v, 1)),
        "on your own main phase it can be"
    );
}

/// Seat 1's turn: they Bolt seat 0, who answers with Wild Ricochet; `f` answers its choices.
fn ricochet(f: impl FnMut(&Game) -> Action) -> Game {
    let mut g = game2();
    let w = hand(&mut g, 0, "Wild Ricochet");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    let bear = hand(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::Cast(bear));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(
        !g.legal_actions().contains(&Action::Cast(w)),
        "not a creature spell"
    );
    settle(&mut g);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(0)));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(w));
    act(&mut g, Action::Target(obj(bolt)));
    run(&mut g, f);
    g
}

#[test]
fn wild_ricochet_turns_the_spell_and_its_copy_around() {
    let g = ricochet(prefer(vec![Action::Target(Target::Player(1))]));
    assert_eq!(life(&g), [40, 34], "the Bolt and its copy");
}

#[test]
fn wild_ricochet_may_leave_the_spell_and_turn_only_the_copy() {
    let g = ricochet(|g| {
        if matches!(g.pending, Pending::Decide(0)) {
            assert!(matches!(g.decision, Some(Decision::ChooseNewTarget { .. })));
            return Action::No;
        }
        Action::Target(Target::Player(1))
    });
    assert_eq!(life(&g), [37, 37]);
}

#[test]
fn kinsbaile_cavalier_gives_your_knights_double_strike() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Knight of the White Orchid");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Knight of the White Orchid");
    let ds = |g: &Game, x| g.keywords(x).has(Keywords::DOUBLE_STRIKE);
    assert!(!ds(&g, mine));
    let k = put(&mut g, 0, "Kinsbaile Cavalier");
    assert!(ds(&g, mine) && ds(&g, k));
    assert!(!ds(&g, bear) && !ds(&g, theirs));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(k)]));
    assert_eq!(zone(&g, k), Zone::Graveyard);
    assert!(!ds(&g, mine), "it left");
}

#[test]
fn hammers_of_moradin_taps_one_creature_for_each_opponent_and_has_myriad() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Hammers of Moradin");
    let theirs: Vec<[ObjId; 2]> = (1..4)
        .map(|p| [put(&mut g, p, "Grizzly Bears"), put(&mut g, p, "Grizzly Bears")])
        .collect();
    to_attackers(&mut g);
    act(&mut g, Action::AttackPlayer(h, 2));
    act(&mut g, Action::FinishAttacks);
    // One creature of seat 1 and one of seat 3; none of seat 2.
    let want = [theirs[0][1], theirs[2][0]];
    let mut offers = vec![];
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            let o = object_targets(g);
            offers.push(o.len());
            return want
                .iter()
                .find(|x| o.contains(x))
                .map_or(Action::No, |&x| Action::Target(obj(x)));
        }
        yes_or_first(g)
    });
    assert_eq!(offers, [6, 4, 2], "one for each opponent");
    let tapped: Vec<ObjId> = theirs
        .iter()
        .flatten()
        .copied()
        .filter(|&x| g.obj(x).tapped)
        .collect();
    assert_eq!(tapped, want);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    assert_eq!(life(&g), [40, 37, 37, 37], "a copy attacked each other opponent");
    assert!(
        tokens(&g, 0, "Hammers of Moradin").is_empty(),
        "exiled at end of combat"
    );
}

#[test]
fn scaretiller_puts_a_land_from_hand_or_graveyard_onto_the_battlefield_tapped() {
    // (mode, put the land from hand)
    for (mode, put_it) in [(0, true), (0, false), (1, true)] {
        let mut g = game2();
        let s = put(&mut g, 0, "Scaretiller");
        let held = hand(&mut g, 0, "Forest");
        let dead = graveyard(&mut g, 0, "Island");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, 1, "Island");
        to_attackers(&mut g);
        act(&mut g, Action::Attack(s));
        act(&mut g, Action::FinishAttacks);
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(mode)) {
                return Action::Mode(mode);
            }
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                assert_eq!(object_targets(g), [dead]);
                return Action::Target(obj(dead));
            }
            if put_it {
                Action::Pick(held)
            } else {
                *l.iter()
                    .find(|a| !matches!(a, Action::Pick(_)))
                    .expect("may decline")
            }
        });
        let (h, d) = match (mode, put_it) {
            (0, true) => (Zone::Battlefield, Zone::Graveyard),
            (0, _) => (Zone::Hand, Zone::Graveyard),
            _ => (Zone::Hand, Zone::Battlefield),
        };
        assert_eq!((zone(&g, held), zone(&g, dead)), (h, d), "mode {mode} {put_it}");
        for x in [held, dead] {
            assert!(zone(&g, x) != Zone::Battlefield || g.obj(x).tapped);
        }
        assert_eq!(
            (zone(&g, bear), zone(&g, theirs)),
            (Zone::Graveyard, Zone::Graveyard)
        );
    }
}

#[test]
fn leonardo_puts_counters_on_your_team_once_each_turn_for_a_token() {
    let mut g = game2();
    let leo = put(&mut g, 0, "Leonardo, the Balance");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, yes_or_first);
    assert_eq!(g.obj(bear).counters, 0, "not a token");
    // Four Goblins: four offers until one is taken.
    let rally = hand(&mut g, 0, "Goblin Rally");
    let mut offers = 0;
    cast_with(&mut g, rally, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            offers += 1;
            return if offers == 2 { Action::Yes } else { Action::No };
        }
        first(g)
    });
    assert_eq!(offers, 2, "declining doesn't use it up; accepting does");
    for x in [leo, bear].into_iter().chain(tokens(&g, 0, "Goblin")) {
        assert_eq!(g.obj(x).counters, 1);
    }
    assert_eq!(tokens(&g, 0, "Goblin").len(), 4);
    assert_eq!(g.obj(theirs).counters, 0);
    // An opponent's tokens, then yours on a later turn.
    let r1 = hand(&mut g, 1, "Goblin Rally");
    turn_of(&mut g, 4, 1);
    cast_with(&mut g, r1, yes_or_first);
    assert_eq!(g.obj(bear).counters, 1, "an opponent's tokens");
    turn_of(&mut g, 5, 0);
    let r2 = hand(&mut g, 0, "Goblin Rally");
    cast_with(&mut g, r2, yes_or_first);
    assert_eq!(g.obj(bear).counters, 2, "once more this turn");
}

#[test]
fn leonardo_gives_three_keywords_until_end_of_turn() {
    let mut g = game2();
    let leo = put(&mut g, 0, "Leonardo, the Balance");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let all = Keywords::MENACE.with(Keywords::TRAMPLE).with(Keywords::LIFELINK);
    act(&mut g, Action::Activate(leo, 0));
    settle(&mut g);
    assert!(g.keywords(leo).has(all) && g.keywords(bear).has(all));
    for k in [Keywords::MENACE, Keywords::TRAMPLE, Keywords::LIFELINK] {
        assert!(!g.keywords(theirs).has(k));
    }
    assert_eq!(g.permanents(0).filter(|&x| g.obj(x).tapped).count(), 5);
    turn_of(&mut g, 4, 1);
    for k in [Keywords::MENACE, Keywords::TRAMPLE, Keywords::LIFELINK] {
        assert!(!g.keywords(bear).has(k) && !g.keywords(leo).has(k));
    }
}
