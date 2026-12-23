//! Cards push 4, lane PC13. Scripts in src/scripts/w4_pc13.rs. Helpers from handoff/push4/test_helpers.rs.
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

/// Puts `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Seat 0 attacks seat `q` with `attackers` (no blocks), to the second main phase.
fn swing(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let attack = if g.n_players() == 2 {
            Action::Attack(a)
        } else {
            Action::AttackPlayer(a, q)
        };
        act(g, attack);
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

/// Activates ability `n` of `id`, answering with `f`.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn attach(g: &mut Game, what: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[what.0 as usize].attached_to = Some((to, zcc));
}

fn exhaust_lands(g: &mut Game, p: usize) {
    let mine: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for x in mine {
        g.objects[x.0 as usize].tapped = true;
    }
}

#[test]
fn every_lane_w4_pc13_card_is_supported() {
    for name in bolt_cards::scripts::W4_PC13_SCRIPTED {
        supported(name);
    }
    // Held by another lane:
    // Mage Slayer: already scripted on atktrig
    // Ready once a core branch is merged:
    // Drawn from Dreams: [needs:other] ready once merged: lane p4. "the rest on the bottom of your library in a random order" (two taken)
    // Arcanist's Owl: [needs:other] ready once merged: lane p4. "You may reveal an artifact or enchantment card from among them"
    // Raiders' Karve: [needs:other] ready once merged: lane p4. "If it's a land card, you may put it onto the battlefield tapped", else it stays on top
    // Peacewalker Colossus: [needs:other] ready once merged: lane targets. "Another target Vehicle you control becomes an artifact creature until end of turn"
    // Shacklegeist: [needs:other] ready once merged: lane restrict. "This creature can block only creatures with flying"
    // Stalwart Pathlighter: [needs:branch] ready once merged: lane cond. "if you control three or more creatures with different powers"
    // Parked, the missing piece first:
    // Denry Klin, Editor in Chief: [needs:counters][needs:choice] counters2: "enters with your choice of a +1/+1, first strike, or vigilance counter on it", "put the same number of each kind of counter on that creature"
    // Exotic Pets: [needs:counters][needs:token=fish_1_1_blue_unblockable] counters2: "for each kind of counter among creatures you control, put a counter of that kind on either of those tokens"
    // Skyship Plunderer: [needs:counters] counters2: "for each kind of counter on target permanent or player, give that permanent or player another counter of that kind"
    // Slippery Bogbonder: [needs:counters] counters2: "move any number of counters from among creatures you control onto that creature": lane H's MoveAnyOntoSource takes one kind and moves onto the source only
    // Storm of Forms: [needs:copy][needs:count] counters2: "copy it for each kind of counter among permanents you control"
    // Mimic Vat: [needs:copy] copy2: "return each other card exiled with this artifact to its owner's graveyard" (lane C's exile doesn't link the card to the source either)
    // Haunting Imitation: [needs:copy][needs:multiplayer] copy2: "Each player reveals the top card of their library. For each creature card revealed this way, create a token that's a copy of that card, except it's 1/1"
    // Shadow Kin: [needs:copy][needs:choice] copy2: "exile a creature card from among the cards milled this way. If you do, this creature becomes a copy of that card, except it has this ability"
    // Kosei, Penitent Warlord: [needs:branch] cond: "As long as Kosei is enchanted, equipped, and has a counter on it"; also "deals that much damage to each other opponent" (lane batch has only a fixed number)
    // Syrix, Carrier of the Flame: [needs:branch][needs:zone-cast] cond: "if a creature card left your graveyard this turn" (lane cond has any card); "Whenever another Phoenix you control dies, you may cast this card from your graveyard"
    // Wave of Rats: [needs:branch] cond: "if it dealt combat damage to a player this turn", asked of the source as it died
    // Wall of Mourning: [needs:choice][needs:branch] cond: "put a card exiled with this creature into its owner's hand" (coven is on lane cond); "exile a card from the top of your library face down for each opponent you have"
    // Curse of Conformity: [needs:multiplayer][needs:other] scope: "Nonlegendary creatures enchanted player controls have base power and toughness 3/3 and lose all creature types"
    // Kaima, the Fractured Calm: [needs:count] scope: "goad each creature your opponents control that's enchanted by an Aura you control", "for each creature goaded this way"
    // Riders of Gavony: [needs:other] scope: "Human creatures you control have protection from creatures of the chosen type"
    // In Too Deep: [needs:other] scope: "Enchanted permanent is a colorless Clue artifact with ... and loses all other abilities" (lane type has the Treasure one only), "Enchant creature, planeswalker, or Clue"
    // Armed and Armored: [needs:choice][needs:other] scope: "Vehicles you control become artifact creatures until end of turn. Choose a Dwarf you control. Attach any number of Equipment you control to it"
    // Sizzling Soloist: [needs:other] restrict2: "that creature attacks during its controller's next combat phase if able", "If this is the second time this ability has resolved this turn"
    // Berserker's Frenzy: [needs:choice][needs:random] restrict2: "Choose any number of creatures. They block this turn if able", "You choose which creatures block this turn and how those creatures block"
    // Zurzoth, Chaos Rider: [needs:keyword-trigger][needs:multiplayer] atktrig: "Whenever one or more Devils you control attack one or more players, you and those players each draw a card, then discard a card at random"; "Whenever an opponent draws their first card each turn, if it's not their turn"
    // Skyboon Evangelist: [needs:keyword-trigger] atktrig: "Whenever a creature with a counter on it attacks one of your opponents": lane p910's Attacks trigger knows +1/+1 counters only (support 6 is fine)
    // Unquenchable Fury: [needs:keyword-trigger] atktrig: "Enchanted creature has 'Whenever this creature attacks, it deals X damage to defending player, where X is the number of cards in their hand'": the source is the creature, not the Aura
    // Parhelion II: [needs:keyword-trigger] atktrig: "create two 4/4 white Angel creature tokens with flying and vigilance that are attacking": every attacking-token effect also taps them
    // Indulge // Excess: [needs:count][needs:multiplayer] atktrig: "Whenever a creature you control attacks this turn, create a ... token that's tapped and attacking"; Excess counts creatures that dealt combat damage to a player this turn
    // Drogskol Reinforcements: [needs:other] prevent: "Prevent all noncombat damage that would be dealt to Spirits you control" as a static; "Other Spirits you control have melee"
    // Undead Alchemist: [needs:other][needs:keyword-trigger] prevent: "If a Zombie you control would deal combat damage to a player, instead that player mills that many cards"; "Whenever a creature card is put into an opponent's graveyard from their library, exile that card"
    // Primeval Protector: [needs:cost] reduce: "costs {1} less to cast for each creature your opponents control"
    // Oskar, Rubbish Reclaimer: [needs:cost][needs:zone-cast] reduce: "{1} less to cast for each different mana value among cards in your graveyard" (lane D counts instants and sorceries only); "Whenever you discard a nonland card, you may cast it from your graveyard"
    // Rooftop Storm: [needs:cost][needs:choice] castcost: "You may pay {0} rather than pay the mana cost for Zombie creature spells you cast"
    // Gorex, the Tombshell: [needs:cost][needs:random] castcost: "you may exile any number of creature cards from your graveyard. This spell costs {2} less to cast for each card exiled this way"
    // Skyway Robber: [needs:zone-cast] zonecast2: escapes with "you may cast an artifact, instant, or sorcery spell from among cards exiled with this creature without paying its mana cost"
    // Avacyn's Judgment: [needs:madness] zonecast2: "Madness {X}{R}", "If this spell's madness cost was paid, it deals X damage divided as you choose"
    // Falkenrath Gorger: [needs:madness] zonecast2: "Each Vampire creature card you own that isn't on the battlefield has madness"
    // Shadowgrange Archfiend: [needs:madness][needs:count] zonecast2: "Madness—{2}{B}, Pay 8 life"; "You gain life equal to the greatest power among creatures sacrificed this way"
    // Bag of Devouring: [needs:keyword-trigger][needs:choice] dietrig: "Whenever you sacrifice another nontoken artifact or creature, exile it"; "Return up to X cards from among cards exiled with this artifact to their owners' hands"
    // Next of Kin: [needs:keyword-trigger][needs:zone-cast] dietrig: "you may put a creature card you own with lesser mana value from your hand or from the command zone onto the battlefield", "return this card to the battlefield attached to that creature at the beginning of the next end step"
    // Boreas Charger: [needs:choice][needs:count] dietrig: "choose an opponent who controls more lands than you. Search your library for a number of Plains cards equal to the difference"; When::LeavesBattlefield also triggers for the owner, not its last controller
    // Rekindling Phoenix: [needs:token=elemental_0_1_red_returns_rekindling_phoenix] tokens: "sacrifice this token and return target card named Rekindling Phoenix from your graveyard to the battlefield. It gains haste until end of turn"
    // Prodigy's Prototype: [needs:token=pilot_1_1_colorless_crews] tokens: "This token crews Vehicles as though its power were 2 greater": the engine's Pilot also saddles that way
    // Smoke Spirits' Aid: [needs:token=smoke_blessing] tokens: "create a red Aura enchantment token named Smoke Blessing attached to that creature", "For each of up to X target creatures"
    // Curse of the Restless Dead: [needs:multiplayer][needs:keyword-trigger] acttrig: "Whenever a land enchanted player controls enters": lane enters has the enchanted player, but no land test
    // Empty the Laboratory: [needs:count][needs:choice] reveal: "Sacrifice X Zombies, then reveal cards from the top of your library until you reveal a number of Zombie creature cards equal to the number of Zombies sacrificed this way"
    // Industrial Advancement: [needs:count] reveal: "look at the top X cards of your library, where X is that creature's mana value", the creature just sacrificed: lane p4 has no such count
    // Protection Racket: [needs:choice][needs:multiplayer] reveal: "for each opponent in turn order. Reveal the top card of your library. That player may pay life equal to that card's mana value. If they do, exile that card. Otherwise, put it into your hand"
    // Benevolent Offering: [needs:multiplayer][needs:choice] group: "Choose an opponent. You and that player each create three 1/1 white Spirit creature tokens with flying", then again for "2 life for each creature they control"
    // Imposing Grandeur: [needs:multiplayer][needs:count] group: "Each player may discard their hand and draw cards equal to the greatest mana value of a commander they own on the battlefield or in the command zone"
    // Declaration in Stone: [needs:other][needs:count] count2: "Exile target creature and all other creatures its controller controls with the same name", "That player investigates for each nontoken creature exiled this way"
    // Sudden Salvation: [needs:multiplayer][needs:count] count2: "You draw a card for each opponent who controls one or more of those permanents" (targets put there from the battlefield this turn exist)
    // Flood of Tears: [needs:count][needs:choice] count2: "If you return four or more nontoken permanents you control this way, you may put a permanent card from your hand onto the battlefield": lane A's return doesn't note what it moved
    // Vivien's Stampede: [needs:count][needs:keyword-trigger] delay: "At the beginning of the next main phase this turn, draw a card for each player who was dealt combat damage this turn"; "gains ... melee until end of turn"
    // Jailbreak: [needs:other] delay: "When that permanent enters, return up to one target permanent card with equal or lesser mana value from your graveyard to the battlefield"; "to the battlefield under their control"
    // Sever the Bloodline: [needs:other] "Exile target creature and all other creatures with the same name as that creature": DestroyWithSameName destroys, and AndSameName takes enchantments
    // First Responder: [needs:choice][needs:counters] "you may return another creature you control to its owner's hand, then put a number of +1/+1 counters equal to that creature's power on this creature"
    // Urge to Feed: [needs:choice] "You may tap any number of untapped Vampire creatures you control. If you do, put a +1/+1 counter on each of those Vampires"
    // Grime Gorger: [needs:choice] "exile up to one card of each card type from defending player's graveyard"
    // Celestial Judgment: [needs:choice] "For each different power among creatures on the battlefield, choose a creature with that power. Destroy each creature not chosen this way"
    // Sigarda's Vanguard: [needs:choice] "choose any number of creatures with different powers. Those creatures gain double strike until end of turn"
    // Sigardian Zealot: [needs:choice][needs:count] "choose any number of creatures with different powers. Each of them gets +X/+X and gains vigilance until end of turn, where X is this creature's power"
}

// ---- Dodgy Jalopy ----

#[test]
fn dodgy_jalopy_measures_your_creatures_and_crews() {
    let mut g = game2();
    let jalopy = put(&mut g, 0, "Dodgy Jalopy");
    assert_eq!(g.power(jalopy), 0, "no creatures");
    put(&mut g, 1, "Colossal Dreadmaw");
    put(&mut g, 0, "Gilded Lotus");
    assert_eq!(g.power(jalopy), 0, "only creatures, only yours");
    let angel = put(&mut g, 0, "Serra Angel");
    assert_eq!(g.power(jalopy), 5);
    let crew = g
        .legal_actions()
        .into_iter()
        .find(|a| match *a {
            Action::Activate(x, n) | Action::ActivateWith(x, n, _) => {
                x == jalopy && g.def_of(x).activated[n].crew > 0
            }
            _ => false,
        })
        .expect("crew");
    act(&mut g, crew);
    settle(&mut g);
    assert!(g.obj(angel).tapped && g.types_of(jalopy).creature);
    assert_eq!((g.power(jalopy), g.toughness(jalopy)), (5, 5));
}

#[test]
fn dodgy_jalopy_scavenges_for_its_power_in_the_graveyard() {
    let mut g = game2();
    let jalopy = graveyard(&mut g, 0, "Dodgy Jalopy");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Serra Angel");
    let n = g
        .def_of(jalopy)
        .activated
        .iter()
        .position(|a| a.from_graveyard)
        .expect("scavenge");
    activate(&mut g, jalopy, n, pick(vec![at(bears)]));
    assert_eq!(g.obj(jalopy).zone, Zone::Exile);
    assert_eq!(g.obj(bears).counters, 5, "Serra Angel's mana value");
}

// ---- Flawless Forgery ----

/// Aims the forgeries at `cards` in turn, casts every free copy, and aims those at seat 1.
fn forging(cards: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(&a) = l.iter().find(|a| matches!(a, Action::Cast(_))) {
            return a;
        }
        cards
            .iter()
            .map(|&c| Action::Target(at(c)))
            .chain([Action::Target(Target::Player(1))])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// `run`, answering `Pending::FreeCast` too.
fn run_free(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || !matches!(g.pending, Pending::Priority(_) | Pending::GameOver)
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn flawless_forgery_casts_a_copy_of_an_opponents_card() {
    let mut g = multi(4);
    let mine = graveyard(&mut g, 0, "Shock");
    let bolt = graveyard(&mut g, 2, "Lightning Bolt");
    let other = graveyard(&mut g, 3, "Divination");
    let bears = graveyard(&mut g, 2, "Grizzly Bears");
    let forgery = hand(&mut g, 0, "Flawless Forgery");
    let mut offered = Vec::new();
    let mut f = forging(vec![bolt]);
    act(&mut g, Action::Cast(forgery));
    run_free(&mut g, |g| {
        if offered.is_empty() {
            offered = object_targets(g);
        }
        f(g)
    });
    offered.sort();
    assert_eq!(offered, vec![bolt, other], "not yours, not a creature card");
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    assert_eq!(
        (g.obj(mine).zone, g.obj(bears).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(life(&g), vec![40, 37, 40, 40]);
}

#[test]
fn flawless_forgery_casualty_copy_may_take_another_card() {
    let mut g = multi(4);
    let bolt = graveyard(&mut g, 2, "Lightning Bolt");
    let shock = graveyard(&mut g, 3, "Shock");
    let small = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    let forgery = hand(&mut g, 0, "Flawless Forgery");
    assert!(!can(&g, Action::CastWith(forgery, small)), "power 2");
    act(&mut g, Action::CastWith(forgery, angel));
    // The spell takes the Bolt, its copy the Shock.
    let mut first_target = true;
    let (mut a, mut b) = (forging(vec![bolt]), forging(vec![shock]));
    run_free(&mut g, |g| {
        if first_target && !object_targets(g).is_empty() {
            first_target = false;
            return a(g);
        }
        b(g)
    });
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!((g.obj(bolt).zone, g.obj(shock).zone), (Zone::Exile, Zone::Exile));
    assert_eq!(life(&g), vec![40, 35, 40, 40]);
}

// ---- Mezzio Mugger ----

#[test]
fn mezzio_mugger_plays_each_players_top_card_this_turn() {
    let mut g = multi(4);
    let mugger = put(&mut g, 0, "Mezzio Mugger");
    let names = ["Grizzly Bears", "Colossal Dreadmaw", "Serra Angel", "Forest"];
    let tops: Vec<ObjId> = (0..4).map(|p| top(&mut g, p, names[p])).collect();
    swing(&mut g, &[mugger], 2);
    for &c in &tops {
        assert_eq!(g.obj(c).zone, Zone::Exile);
    }
    act(&mut g, Action::PlayLand(tops[3]));
    act(&mut g, Action::Cast(tops[2]));
    settle(&mut g);
    assert_eq!(g.obj(tops[2]).zone, Zone::Battlefield);
    assert_eq!((g.obj(tops[2]).controller, g.obj(tops[3]).controller), (0, 0));
    assert!(can(&g, Action::Cast(tops[1])));
    turn_of(&mut g, 7, 0);
    assert!(!can(&g, Action::Cast(tops[1])), "only that turn");
}

#[test]
fn mezzio_mugger_blitzed_has_haste_and_draws_as_it_dies() {
    let mut g = game2();
    let mugger = hand(&mut g, 0, "Mezzio Mugger");
    act(&mut g, Action::CastAlternative(mugger));
    settle(&mut g);
    assert!(g.keywords(mugger).has(Keywords::HASTE));
    let n = library(&g, 0);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(mugger).zone, Zone::Graveyard);
    assert_eq!(library(&g, 0), n - 1);
}

// ---- Oracle's Vault ----

#[test]
fn oracles_vault_adds_bricks_then_plays_free() {
    let mut g = game2();
    let vault = put(&mut g, 0, "Oracle's Vault");
    let bears = top(&mut g, 0, "Grizzly Bears");
    activate(&mut g, vault, 0, first);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(g.obj(vault).kind_counters, 1);
    assert!(can(&g, Action::Cast(bears)));
    turn_of(&mut g, 5, 0);
    assert!(!can(&g, Action::Cast(bears)), "until end of turn");
    g.objects[vault.0 as usize].kind_counters = 2;
    assert!(!can(&g, Action::Activate(vault, 1)));
    g.objects[vault.0 as usize].kind_counters = 3;
    let angel = top(&mut g, 0, "Serra Angel");
    activate(&mut g, vault, 1, first);
    exhaust_lands(&mut g, 0);
    act(&mut g, Action::Cast(angel));
    settle(&mut g);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield, "free");
    assert_eq!(g.obj(vault).kind_counters, 3, "no brick from the second ability");
}

// ---- Planar Outburst ----

#[test]
fn planar_outburst_spares_lands_and_awakens_one() {
    for awakened in [false, true] {
        let mut g = multi(4);
        let doomed: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Serra Angel")).collect();
        let arbor = put(&mut g, 2, "Dryad Arbor");
        let land = named(&g, 0, "Forest")[0];
        let outburst = hand(&mut g, 0, "Planar Outburst");
        let cast = if awakened {
            Action::CastKicked(outburst)
        } else {
            Action::Cast(outburst)
        };
        let before = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
        act(&mut g, cast);
        run(&mut g, |g| {
            assert!(object_targets(g).iter().all(|&x| g.obj(x).controller == 0));
            Action::Target(at(land))
        });
        for &x in &doomed {
            assert_eq!(g.obj(x).zone, Zone::Graveyard);
        }
        assert_eq!(g.obj(arbor).zone, Zone::Battlefield, "a land creature");
        let spent = g.permanents(0).filter(|&x| g.obj(x).tapped).count() - before;
        assert_eq!(spent, if awakened { 8 } else { 5 });
        assert_eq!(g.types_of(land).creature, awakened);
        if awakened {
            assert!(g.types_of(land).land && g.has_subtype(land, "Elemental"));
            assert_eq!((g.power(land), g.toughness(land)), (4, 4));
            assert!(g.keywords(land).has(Keywords::HASTE));
        }
    }
}

// ---- Primal Empathy ----

#[test]
fn primal_empathy_draws_with_the_greatest_power_or_grows_a_creature() {
    for tied in [true, false] {
        let mut g = multi(4);
        put(&mut g, 0, "Primal Empathy");
        put(&mut g, 2, "Serra Angel");
        put(&mut g, 0, "Llanowar Elves");
        let bears = put(&mut g, 0, "Grizzly Bears");
        if tied {
            g.objects[bears.0 as usize].counters = 2;
        }
        let n = library(&g, 0);
        let mut asked = 0;
        // Its next upkeep is turn 7's; then the draw step.
        advance(&mut g, |g| {
            g.turn == 7 && (matches!(g.pending, Pending::Decide(_)) || g.step == Step::Main1)
        });
        if matches!(g.pending, Pending::Decide(0)) {
            asked += 1;
            assert_eq!(g.step, Step::Upkeep);
            act(&mut g, Action::Pick(bears));
        }
        turn_of(&mut g, 7, 0);
        let (drawn, counters) = if tied { (2, 2) } else { (1, 1) };
        assert_eq!(asked, i32::from(!tied), "you choose the creature");
        assert_eq!(n - library(&g, 0), drawn);
        assert_eq!(g.obj(bears).counters, counters);
    }
}

// ---- Wingspan Mentor ----

#[test]
fn wingspan_mentor_lifts_a_creature_and_grows_the_fliers() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Serra Angel");
    let mentor = hand(&mut g, 0, "Wingspan Mentor");
    let mut offered = Vec::new();
    cast_with(&mut g, mentor, |g| {
        offered = object_targets(g);
        Action::Target(at(bears))
    });
    assert!(offered.contains(&bears) && offered.contains(&elves));
    assert!(!offered.contains(&mentor), "a Human");
    assert!(!offered.contains(&theirs));
    assert!(g.keywords(bears).has(Keywords::FLYING));
    g.objects[mentor.0 as usize].since_turn = 0;
    activate(&mut g, mentor, 0, first);
    let counters = [bears, elves, theirs, mentor].map(|x| g.obj(x).counters);
    assert_eq!(counters, [1, 0, 0, 0]);
    turn_of(&mut g, 5, 0);
    assert!(g.keywords(bears).has(Keywords::FLYING), "a counter stays");
}

// ---- Concord with the Kami ----

/// Seat 0's end step, as Concord asks for its modes.
fn concord(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && matches!(g.pending, Pending::Decide(0))
    });
}

#[test]
fn concord_with_the_kami_does_all_three() {
    let mut g = multi(4);
    put(&mut g, 0, "Concord with the Kami");
    let grown = put(&mut g, 2, "Grizzly Bears");
    let plain = put(&mut g, 0, "Llanowar Elves");
    let angel = put(&mut g, 0, "Serra Angel");
    g.objects[grown.0 as usize].counters = 1;
    let aura = put(&mut g, 2, "Pacifism");
    attach(&mut g, aura, angel);
    let blade = put(&mut g, 0, "Bonesplitter");
    attach(&mut g, blade, angel);
    let n = library(&g, 0);
    concord(&mut g);
    act(&mut g, Action::Mode(6));
    run(&mut g, |g| {
        assert_eq!(object_targets(g), vec![grown], "only one with a counter");
        Action::Target(at(grown))
    });
    assert_eq!((g.obj(grown).counters, g.obj(plain).counters), (2, 0));
    assert_eq!(library(&g, 0), n - 1);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 1);
    assert_eq!((g.power(spirits[0]), g.colors_of(spirits[0])), (1, [false; 5]));
}

#[test]
fn concord_with_the_kami_checks_for_an_aura_and_an_equipment() {
    // Mode 5 is the card and the Spirit: an opponent's equipped or enchanted creature is no help.
    for (enchanted, equipped) in [(false, false), (true, false), (false, true)] {
        let mut g = multi(4);
        put(&mut g, 0, "Concord with the Kami");
        let mine = put(&mut g, 0, "Serra Angel");
        let theirs = put(&mut g, 2, "Serra Angel");
        let aura = put(&mut g, 0, "Pacifism");
        attach(&mut g, aura, if enchanted { mine } else { theirs });
        for _ in 0..2 {
            let blade = put(&mut g, 0, "Bonesplitter");
            attach(&mut g, blade, if equipped { mine } else { theirs });
        }
        let n = library(&g, 0);
        concord(&mut g);
        assert!(!can(&g, Action::Mode(0)), "no creature with a counter");
        act(&mut g, Action::Mode(5));
        settle(&mut g);
        assert_eq!(n - library(&g, 0), usize::from(enchanted));
        assert_eq!(tokens(&g, 0, "Spirit").len(), usize::from(equipped));
    }
}

// ---- Release to Memory ----

#[test]
fn release_to_memory_makes_a_spirit_for_each_creature_card() {
    let mut g = multi(4);
    let gone: Vec<ObjId> = ["Grizzly Bears", "Serra Angel", "Shock", "Forest"]
        .iter()
        .map(|n| graveyard(&mut g, 2, n))
        .collect();
    let kept = graveyard(&mut g, 1, "Grizzly Bears");
    let release = hand(&mut g, 0, "Release to Memory");
    act(&mut g, Action::Cast(release));
    assert!(!can(&g, Action::Target(Target::Player(0))), "an opponent");
    run(&mut g, pick(vec![Target::Player(2)]));
    for &c in &gone {
        assert_eq!(g.obj(c).zone, Zone::Exile);
    }
    assert_eq!(g.obj(kept).zone, Zone::Graveyard);
    let made: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Spirit").len()).collect();
    assert_eq!(made, vec![2, 0, 0, 0]);
    let spirit = tokens(&g, 0, "Spirit")[0];
    assert_eq!((g.power(spirit), g.toughness(spirit)), (1, 1));
    assert_eq!(g.colors_of(spirit), [false; 5]);
}

// ---- Ulasht, the Hate Seed ----

#[test]
fn ulasht_counts_red_and_green_and_spends_its_counters() {
    let mut g = multi(4);
    put(&mut g, 0, "Fire Elemental");
    put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 0, "Bloodbraid Elf"); // red and green: counted twice
    put(&mut g, 0, "Serra Angel");
    put(&mut g, 2, "Fire Elemental");
    let elves = put(&mut g, 2, "Llanowar Elves");
    let ulasht = hand(&mut g, 0, "Ulasht, the Hate Seed");
    cast_with(&mut g, ulasht, first);
    assert_eq!(g.obj(ulasht).counters, 4);
    activate(&mut g, ulasht, 0, pick(vec![at(elves)]));
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
    activate(&mut g, ulasht, 1, first);
    let made = tokens(&g, 0, "Saproling");
    assert_eq!(made.len(), 1);
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (1, 1));
    assert_eq!(g.colors_of(made[0]), [false, false, false, false, true]);
    assert_eq!(g.obj(ulasht).counters, 2);
}

// ---- Rhoda, Geist Avenger ----

#[test]
fn rhoda_grows_as_opponents_creatures_are_tapped() {
    let mut g = multi(4);
    let rhoda = put(&mut g, 0, "Rhoda, Geist Avenger");
    let circle = put(&mut g, 0, "Verity Circle"); // {4}{U}: Tap target creature without flying.
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let attacker = put(&mut g, 1, "Grizzly Bears");
    for (x, counters) in [(mine, 0), (theirs, 1)] {
        activate(&mut g, circle, 0, |g| {
            let l = g.legal_actions();
            [Action::Target(at(x)), Action::Yes]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        assert!(g.obj(x).tapped);
        assert_eq!(g.obj(rhoda).counters, counters);
    }
    // Attacking taps it as it's declared.
    advance(&mut g, |g| {
        g.turn == 4 && matches!(g.pending, Pending::DeclareAttackers(1))
    });
    act(&mut g, Action::AttackPlayer(attacker, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(g.obj(attacker).tapped);
    assert_eq!(g.obj(rhoda).counters, 1);
}

#[test]
fn rhoda_finds_timin_for_the_target_player() {
    let mut g = multi(4);
    let timins: Vec<ObjId> = (0..4).map(|p| top(&mut g, p, "Timin, Youthful Geist")).collect();
    let rhoda = hand(&mut g, 0, "Rhoda, Geist Avenger");
    let mut asked = Vec::new();
    cast_with(&mut g, rhoda, |g| {
        if let Pending::Decide(p) = g.pending {
            asked.push(p);
        }
        let l = g.legal_actions();
        [Action::Target(Target::Player(2)), Action::Pick(timins[2])]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(asked, vec![2], "that player searches");
    let zones: Vec<Zone> = timins.iter().map(|&c| g.obj(c).zone).collect();
    assert_eq!(zones, [Zone::Library, Zone::Library, Zone::Hand, Zone::Library]);
}

// ---- Scion of Opulence ----

#[test]
fn scion_of_opulence_pays_for_your_nontoken_vampires_and_itself() {
    let mut g = game_with(4, 12);
    let scion = put(&mut g, 0, "Scion of Opulence");
    let mine = put(&mut g, 0, "Vampire Interloper");
    let token = put(&mut g, 0, "Vampire Interloper");
    g.objects[token.0 as usize].copy_token = true;
    let other = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Vampire Interloper");
    for (x, treasures) in [(token, 0), (other, 0), (theirs, 0), (mine, 1), (scion, 2)] {
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![at(x)]));
        assert_ne!(g.obj(x).zone, Zone::Battlefield);
        assert_eq!(tokens(&g, 0, "Treasure").len(), treasures);
    }
    assert!(tokens(&g, 2, "Treasure").is_empty());
}

#[test]
fn scion_of_opulence_turns_two_artifacts_into_a_card() {
    let mut g = game2();
    let scion = put(&mut g, 0, "Scion of Opulence");
    let ring = put(&mut g, 0, "Sol Ring");
    let ability = |g: &Game| {
        g.legal_actions().into_iter().find(|a| match *a {
            Action::Activate(x, _) | Action::ActivateWith(x, _, _) => x == scion,
            _ => false,
        })
    };
    assert!(ability(&g).is_none(), "one artifact isn't enough");
    let stone = put(&mut g, 0, "Mind Stone");
    let bears = top(&mut g, 0, "Grizzly Bears");
    let a = ability(&g).expect("two artifacts");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(
        (g.obj(ring).zone, g.obj(stone).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert!(can(&g, Action::Cast(bears)));
    turn_of(&mut g, 5, 0);
    assert!(!can(&g, Action::Cast(bears)), "only that turn");
}

// ---- Gisa and Geralf ----

#[test]
fn gisa_and_geralf_mill_and_cast_one_zombie_each_of_your_turns() {
    let mut g = game2();
    let both = hand(&mut g, 0, "Gisa and Geralf");
    let n = library(&g, 0);
    cast_with(&mut g, both, first);
    assert_eq!(library(&g, 0), n - 4);
    let ghouls = [0, 1].map(|_| graveyard(&mut g, 0, "Diregraf Ghoul"));
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Diregraf Ghoul");
    let way = |g: &Game, c: ObjId| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
    };
    assert_eq!((way(&g, bears), way(&g, theirs)), (None, None));
    let a = way(&g, ghouls[0]).expect("a Zombie of yours");
    act(&mut g, a);
    act(&mut g, Action::Cast(ghouls[0]));
    settle(&mut g);
    assert_eq!(g.obj(ghouls[0]).zone, Zone::Battlefield);
    assert_eq!(way(&g, ghouls[1]), None, "once each turn");
    turn_of(&mut g, 5, 0);
    assert!(way(&g, ghouls[1]).is_some());
}

// ---- Apex of Power ----

#[test]
fn apex_of_power_from_hand_adds_ten_mana_of_a_color() {
    let mut g = game2();
    let land = top(&mut g, 0, "Forest");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let apex = hand(&mut g, 0, "Apex of Power");
    let n = library(&g, 0);
    act(&mut g, Action::Cast(apex));
    run(&mut g, |g| {
        assert!(
            can(g, Action::Mode(0)) && can(g, Action::Mode(3)),
            "any one color"
        );
        Action::Mode(3)
    });
    assert_eq!(library(&g, 0), n - 7);
    assert_eq!(g.players[0].pool.len(), 10);
    exhaust_lands(&mut g, 0);
    assert!(!can(&g, Action::PlayLand(land)), "cast, not play");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 37]);
    assert_eq!(g.players[0].pool.len(), 9);
}

#[test]
fn apex_of_power_from_exile_adds_no_mana() {
    let mut g = game2();
    let vault = put(&mut g, 0, "Oracle's Vault");
    g.objects[vault.0 as usize].kind_counters = 3;
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let apex = top(&mut g, 0, "Apex of Power");
    activate(&mut g, vault, 1, first);
    act(&mut g, Action::Cast(apex));
    settle(&mut g);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    assert!(g.players[0].pool.is_empty());
    assert!(can(&g, Action::Cast(bolt)));
}

// ---- Catti-brie of Mithral Hall ----

#[test]
fn catti_brie_counts_her_equipment_and_shoots_a_blocker() {
    let mut g = multi(4);
    let catti = put(&mut g, 0, "Catti-brie of Mithral Hall");
    for _ in 0..2 {
        let blade = put(&mut g, 0, "Bonesplitter");
        attach(&mut g, blade, catti);
    }
    let aura = put(&mut g, 0, "Pacifism");
    let blocker = put(&mut g, 2, "Colossal Dreadmaw");
    let idle = put(&mut g, 2, "Serra Angel");
    attach(&mut g, aura, idle);
    let shots = |g: &Game| -> Vec<u8> {
        g.legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::ActivateX { id, x, .. } if id == catti => Some(x),
                _ => None,
            })
            .collect()
    };
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(catti, 2));
    act(&mut g, Action::FinishAttacks);
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(2)) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        assert!(shots(&g).is_empty(), "nothing of theirs is attacking or blocking");
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(catti).counters, 2, "Equipment only");
    act(
        &mut g,
        Action::Block {
            blocker,
            attacker: catti,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.step, Step::DeclareBlockers);
    assert_eq!(shots(&g), vec![2], "all of them");
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::ActivateX { id, .. } if id == catti))
        .unwrap();
    act(&mut g, a);
    assert_eq!(g.obj(catti).counters, 0, "a cost");
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert_eq!(object_targets(&g), vec![blocker], "not the idle Angel");
        act(&mut g, Action::Target(at(blocker)));
    }
    run(&mut g, first);
    assert_eq!(g.obj(blocker).damage, 2);
}
