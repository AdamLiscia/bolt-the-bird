//! Cards push 5, lane Q. Scripts in src/scripts/w5_q.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn face(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn land_of(g: &Game, p: usize, name: &str) -> ObjId {
    g.permanents(p).find(|&x| g.def_of(x).name == name).unwrap()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn can_cast(g: &Game, id: ObjId) -> bool {
    g.legal_actions().iter().any(|a| match *a {
        Action::Cast(x) | Action::CastX(x, _) | Action::CastModal(x, _) => x == id,
        _ => false,
    })
}

fn can_activate(g: &Game, id: ObjId) -> bool {
    g.legal_actions().iter().any(|a| match *a {
        Action::Activate(x, _) | Action::ActivateWith(x, _, _) => x == id,
        Action::ActivateX { id: x, .. } => x == id,
        _ => false,
    })
}

/// Answers with the first of `want` that's legal (else the first legal action).
fn choose(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// `a` attacks player `q`: `Attack` with two players, `AttackPlayer` with more.
fn attack_action(g: &Game, a: ObjId, q: usize) -> Action {
    if g.n_players() > 2 {
        Action::AttackPlayer(a, q)
    } else {
        Action::Attack(a)
    }
}

/// Attacks player `q` with `a` and plays out combat to the second main phase.
fn attack_player(g: &mut Game, a: ObjId, q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, attack_action(g, a, q));
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

/// Declares `a` as an attacker of player `q` and stops at the next priority in combat.
fn declare_attack(g: &mut Game, a: ObjId, q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, attack_action(g, a, q));
    act(g, Action::FinishAttacks);
    advance(g, |g| g.pending == Pending::Priority(0) && g.items.is_empty());
}

fn lib_len(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

/// Bolts `x` (player 0's Lightning Bolt), answering what follows with `f`.
fn bolt(g: &mut Game, x: ObjId, f: impl FnMut(&Game) -> Action) {
    let b = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(b));
    act(g, at(x));
    run(g, f);
}

/// Opens a madness window for `card` by casting Bitter Triumph, discarding it (as w3_d2's).
fn madness_window(g: &mut Game, card: ObjId, target: ObjId) {
    let bt = hand(g, 0, "Bitter Triumph");
    act(g, Action::CastWith(bt, card));
    act(g, Action::Target(Target::Object(target)));
    while !g.items.is_empty() && !matches!(g.pending, Pending::FreeCast(_)) {
        act(g, Action::PassPriority);
    }
    assert!(matches!(g.pending, Pending::FreeCast(0)), "the madness window");
    assert_eq!(g.obj(card).zone, Zone::Exile);
}

#[test]
fn every_lane_w5_q_card_is_supported() {
    for &name in bolt_cards::scripts::W5_Q_SCRIPTED {
        supported(name);
    }
    // Keywords only, supported before this lane:
    supported("Vault Skirge");
    supported("Force of Savagery");
    // Parked, one line per card:
    // Banefire: [needs:branch] "If X is 5 or more, this spell can't be countered and the damage can't be prevented"
    // Senu, Keen-Eyed Protector: [needs:zone-cast] trigger from exile when a legendary creature you control attacks unblocked, onto the battlefield attacking
    // Alania, Divergent Storm: [needs:copy][needs:multiplayer] first instant/sorcery/Otter spell each turn; target opponent draws, then copy that spell
    // Tenacious Underdog: [needs:zone-cast][needs:cost] blitz with a life payment, cast from the graveyard with blitz
    // Dryad Sophisticate: [needs:other] nonbasic landwalk on the creature itself (only Trailblazer's Boots' equipped grant exists)
    // Sequestered Stash: [needs:choice] mill five, then you may put an artifact card from your graveyard on top of your library
    // Mind Funeral: [needs:count] reveal until four land cards are revealed, all into the graveyard
    // Aya of Alexandria: [needs:token=1/1 B Assassin creature with menace] historic creature combat-damage trigger
    // Djeru and Hazoret: [needs:zone-cast] exile a legendary creature card from the top six, free cast this turn
    // Kellan, the Kid: [needs:zone-cast][needs:branch] free permanent spell from hand of lesser mana value, else a land
    // Bow of Nylea: [needs:other] mode "up to four target cards from your graveyard on the bottom of your library in any order"
    // Captive Audience: [needs:multiplayer][needs:choice] enters under an opponent's control; modes that haven't been chosen
    // Surestrike Trident: [needs:other] granted "{T}, Unattach: damage equal to its power to target player or planeswalker"
    // Minthara, Merciless Soul: [needs:count][needs:counters] ward {X} by experience counters; permanent-left end-step experience
    // Jaya, Venerated Firemage: [needs:other] another red source's damage +1 replacement
    // Lapse of Certainty: [needs:other] counter a spell onto the top of its owner's library
    // Commander Liara Portyr: [needs:cost][needs:zone-cast] exile-cast discount by players attacked, exile top X playable
    // Breya's Apprentice: [needs:other] modal activated ability ("{T}, Sacrifice an artifact: Choose one")
    // Nimblewright Schematic: [needs:token=1/1 colorless Construct artifact creature] on entering or to the graveyard from the battlefield
    // Scrapheap: [needs:other] trigger on an artifact or enchantment put into your graveyard from the battlefield
    // The Infamous Cruelclaw: [needs:zone-cast][needs:cost] exile until nonland, cast it by discarding a card
    // Furystoke Giant: [needs:other] other creatures gain "{T}: 2 damage to any target" until end of turn
    // Phyrexian Fleshgorger: [needs:other] "Ward—Pay life equal to this creature's power" (ward_life is fixed; prototype changes power)
    // Calamity, Galloping Inferno: [needs:copy] tapped attacking token copies of creatures that saddled it
    // Evra, Halcyon Witness: [needs:other] exchange your life total with its power
    // Scourge of the Skyclaves: [needs:count] P/T 20 minus the highest life total; kicked cast trigger, each player loses half rounded up
    // Saradoc, Master of Buckland: [needs:token=1/1 W Halfling creature][needs:cost] "Tap two other untapped Halflings you control"
    // Balefang the Unslayable: [needs:token=Baneslayer Angel 5/5 W Angel flying, first strike, lifelink, pro Demons and Dragons][needs:other] protection from Angels and Archons; goaded for the rest of the game
    // Anax, Hardened in the Forge: [needs:token=1/1 R Satyr creature with "This token can't block."][needs:branch] two if it had power 4 or greater
    // Purphoros, Bronze-Blooded: [needs:other] put a red or artifact creature card from hand onto the battlefield, sacrifice it at the next end step
    // Slumbering Dragon: [needs:counters] can't attack or block unless it has five or more +1/+1 counters
    // Thunderclap: [needs:cost] sacrifice a Mountain rather than pay its mana cost
    // Zoyowa's Justice: [needs:other] owner shuffles it in, then discovers X for that player
    // Charitable Levy: [needs:counters][needs:branch] collection counters, sacrifice at three, then draw and may fetch a Plains
    // Field Marshal: [needs:other] "Other Soldier creatures" of every player (LpJSubtypeCreatures includes the source)
    // Helm of Obedience: [needs:count] mill until a creature card or X cards, then reanimate one of them
    // Possessed Portal: [needs:other] players skip draws; [needs:branch] each player sacrifices unless they discard
    // Backlash: [needs:other] the tapped creature deals damage equal to its power to its controller
    // Shang-Chi, Martial Mentor: [needs:counters][needs:keyword-trigger] +1/+1 counter doubling for your creatures; power-up
    // Omen Machine: [needs:zone-cast] players can't draw; each draw step exile top, land onto battlefield or free cast
    // Shelob, Child of Ungoliant: [needs:copy] Food copies of creatures dealt damage by your Spiders
    // The Swarmweaver: [needs:token=1/1 B/G Insect creature with flying] (insect_1_1_black_green has no flying); delirium for Insects and Spiders
    // Copycrook: [needs:copy] enter as a copy with a connive attack trigger
    // The Magic Mirror: [needs:counters][needs:cost] knowledge counters, draw per counter; discount per instant and sorcery card
    // Sojourner's Companion: [needs:other] artifact landcycling (search for an artifact land card)
    // Krav, the Unredeemed: [needs:count][needs:cost] sacrifice X creatures
    // Kami of Transience: [needs:zone-cast] end-step return from the graveyard if an enchantment went to your graveyard this turn
    // Glowspore Shaman: [needs:choice] mill three, then you may put a land card from your graveyard on top of your library
    // Lilah, Undefeated Slickshot: [needs:zone-cast] plot a multicolored instant or sorcery as it resolves
    // Redirect: [needs:other] choose new targets for target spell
    // This Town Ain't Big Enough: [needs:cost] {3} less if it targets a permanent you control
    // Cosmos Charger: [needs:cost] cheaper foretell on any turn
    // Dr. Eggman: [needs:multiplayer][needs:choice] villainous choice for each opponent
    // Familiar's Ruse: [needs:cost] return a creature you control as an additional cost
    // Hulkling, Young Avenger: [needs:copy] becomes a copy of another creature until end of turn
    // Trepanation Blade: [needs:count] defending player reveals until a land, +1/+0 per card
    // Dragonstorm: [needs:copy] storm
    // Geistblast: [needs:copy] copy target instant or sorcery spell from the graveyard
    // Innocuous Rat: [needs:other] manifest dread
    // Lighthouse Chronologist: [needs:counters] level up
    // Consume Spirit: [needs:cost] spend only black mana on X
    // Cast Through Time: [needs:zone-cast] rebound for your instants and sorceries
    // Tavern Brawler: [needs:zone-cast] commander grant: exile top, +X/+0, play it this turn
    // Stern Lesson: [needs:token=Powerstone artifact with "{T}: Add {C}. This mana can't be spent to cast a nonartifact spell."]
    // Sphinx of Foresight: [needs:other] reveal from the opening hand, scry 3 at the first upkeep
    // Lost Isle Calling: [needs:counters] verse counters on scry, draw per counter, extra turn at seven
    // Ochre Jelly: [needs:copy] split copy token with half the counters
    // Eladamri's Vineyard: [needs:other] each player adds {G}{G} at their first main phase
    // Storm, Force of Nature: [needs:copy] the next instant or sorcery has storm
    // Archon of the Wild Rose: [needs:other] base 4/4 and flying for your creatures enchanted by your Auras
    // Blind Seer: [needs:choice] target spell or permanent becomes the color of your choice
    // Crush of Tentacles: [needs:cost] surge
    // Parcelbeast: [needs:other] mutate
    // Tidal Bore: [needs:cost][needs:choice] return an Island alt cost; tap or untap
    // Icy Blast: [needs:count] X target creatures; ferocious doesn't-untap rider
    // Timely Interference: [needs:other] kicked "blocks this turn if able"
    // Basri Ket: [needs:count] "that many" tapped and attacking Soldier tokens for nontoken attackers; emblem
    // Huatli, Radiant Champion: [needs:count][needs:counters] loyalty per creature; emblem
    // Dino DNA: [needs:copy] imprint and a 6/6 Dinosaur copy
    // Staff of the Sun Magus: [needs:other] no "Whenever a Plains you control enters" for lands (SubtypeYouControlEnters fires for creatures only)
    // Urza's Rebuff: [needs:other] "Tap up to two target creatures": two creature slots can overlap
    // Glaring Spotlight: [needs:other] target opponents' hexproof creatures; hexproof and unblockable for yours
    // Hurska Sweet-Tooth: [needs:cost][needs:count] pay {G/W} on life gain, +X/+X by the amount
    // Protect the Negotiators: [needs:count] counter unless pays {1} per creature you control
    // Haystack: [needs:other] phase out
    // Mindswipe: [needs:count] counter unless pays {X}, X damage to its controller
    // Faerie Slumber Party: [needs:count][needs:token=1/1 U Faerie with flying and "This token can block only creatures with flying."]
    // Yurlok of Scorch Thrash: [needs:other] mana burn; each player adds {B}{R}{G}
    // Tolaria: [needs:other] banding
    // Distended Mindbender: [needs:cost] emerge; choose two cards from the revealed hand
    // Sins of the Past: [needs:zone-cast] free cast from graveyard, exile it
    // Pyretic Rebirth: [needs:count] damage equal to the returned card's mana value
    // Campus Renovation: [needs:zone-cast] exile top two playable until your next turn
    // Silumgar's Scorn: [needs:branch][needs:cost] reveal a Dragon to counter outright
    // Collector's Cage: [needs:zone-cast] hideaway; creatures with different powers
    // Safe Passage: [needs:other] prevent all damage to you and creatures you control this turn
    // Moment of Truth: [needs:choice] one to hand, one to graveyard, one to bottom
    // Psychic Possession: [needs:other] enchant opponent; skip your draw step; draw when they draw
    // Storm of Memories: [needs:copy][needs:random] storm; random graveyard card cast free
    // X-23, Deadly Weapon: [needs:counters] +1/+1 counter on the entering Mutant and on itself
    // The First Sliver: [needs:other] Sliver spells you cast have cascade
    // Hero of the Dunes: [needs:other] static for creatures you control with mana value 3 or less
    // Pack's Disdain: [needs:choice][needs:count] choose a creature type, -1/-1 per permanent of it
    // Chains of Mephistopheles: [needs:other] draw replacement
    // The Elderspell: [needs:count] any number of target planeswalkers, loyalty per destroyed
    // Chosen of Markov // Markov's Servant: [needs:cost] tap an untapped Vampire you control
    // Dimensional Infiltrator: [needs:branch] return it if the exiled card is a land
    // Frenzied Gorespawn: [needs:multiplayer] goad one creature per opponent; menace when creatures attack your opponents
    // Bjorna, Nightfall Alchemist: [needs:other] goad from an activated ability
    // Witch-king, Bringer of Ruin: [needs:choice] sacrifice a creature with the least power
    // Ring of Xathrid: [needs:branch] counter only if the equipped creature is black
    // Tolarian Contempt: [needs:counters][needs:multiplayer] rejection counters, one target per opponent
    // Mirrorhall Mimic // Ghastly Mimicry: [needs:copy]
    // Fated Infatuation: [needs:copy][needs:branch] token copy, scry if it's your turn
    // Mirage Mockery: [needs:copy] entwined token copies
    // Biowaste Blob: [needs:copy] upkeep token copy if you control a commander
    // Nature's Chosen: [needs:cost] tap enchanted creature cost; white-only condition
    // Slaughter Singer: [needs:other] trigger on another creature you control with toxic attacking
    // Fleshwrither: [needs:other] transfigure
    // Kick in the Door: [needs:other] can't be blocked by Walls
    // Threats Around Every Corner: [needs:other] manifest dread; face-down permanent enters trigger
    // Vannifar, Evolved Enigma: [needs:other] cloak
    // Mirrorshell Crab: [needs:other] channel: counter target spell or ability unless its controller pays {3}
    // Stone Haven Outfitter: [needs:other] "Whenever an equipped creature you control dies"
    // Ebondeath, Dracolich: [needs:zone-cast] cast from the graveyard if another creature died this turn
    // Werewolf Pack Leader: [needs:keyword-trigger] pack tactics; becomes 5/3 trample Werewolf
    // Root Maze: [needs:other] artifacts and lands enter tapped
    // Martyr's Cause: [needs:choice] prevent the next damage from a source of your choice
    // Frodo Baggins: [needs:other] must be blocked if able as your Ring-bearer
    // Council's Deliberation: [needs:zone-cast] exile from the graveyard on scry to draw
    // Skystrike Officer: [needs:token=1/1 colorless Soldier artifact creature][needs:cost] tap three untapped Soldiers
    // Feasting Troll King: [needs:zone-cast] if cast from hand; return from graveyard by sacrificing three Foods
    // Avacyn's Memorial: [needs:other] other legendary permanents you control have indestructible
    // Miraculous Recovery: [needs:counters] reanimate, then a +1/+1 counter on the returned creature
    // Kastral, the Windcrested: [needs:counters] finality counter; Birds batch trigger modes
    // Piru, the Volatile: [needs:branch] sacrifice unless you pay {R}{W}{B}; 7 damage to each nonlegendary creature
    // The Balrog, Durin's Bane: [needs:cost][needs:other] discount per permanent sacrificed this turn; blockable only by legendary creatures
    // Insult // Injury: [needs:other] damage can't be prevented and doubles; aftermath with two targets
    // Door to Nothingness: [needs:other] target player loses the game
    // Vessel of Nascency: [needs:other] reveal four, a permanent card to hand, rest to the graveyard
    // Knucklebone Witch: [needs:other] a Goblin you control put into a graveyard from the battlefield
    // Daretti, Ingenious Iconoclast: [needs:copy][needs:token=1/1 colorless Construct artifact creature with defender]
    // Gollum, Scheming Guide: [needs:other] opponent guesses land or nonland
    // Driven // Despair: [needs:other] granted combat-damage triggers; aftermath
    // Minas Tirith Garrison: [needs:count][needs:choice] tap any number of Humans, draw per Human
    // Quest for Ula's Temple: [needs:counters] quest counters; sea creature from hand
    // Brand: [needs:other] gain control of all permanents you own
    // Combine Guildmage: [needs:counters] extra counter on entering; move a +1/+1 counter
    // Defiled Crypt // Cadaver Lab: [needs:token=2/2 B Horror enchantment creature][needs:other] Room
    // Marut: [needs:count] a Treasure per Treasure mana spent
    // Totentanz, Swarm Piper: [needs:token=1/1 B Rat creature with "This token can't block."]
    // Eyes Everywhere: [needs:other] exchange control of this and target nonland permanent
    // Geistflame Reservoir: [needs:counters] remove any number of charge counters for damage
    // Greatsword of Tyr: [needs:multiplayer] tap up to one target creature defending player controls (untested at 3+ seats here)
    // Arcbound Condor: [needs:counters] modular
    // Virtue of Courage // Embereth Blaze: [needs:other] exile that many on noncombat damage to an opponent; adventure
    // Gornog, the Red Reaper: [needs:other] Coward type
    // Mishra, Excavation Prodigy: [needs:other] discard artifact cards trigger, once each turn
    // Mordor Muster: [needs:choice] amass (the engine picks the Army)
    // Iron Man, Tony Stark: [needs:token=2/1 colorless Robot Hero artifact creature with flying]
    // Iroh, Dragon of the West: [needs:keyword-trigger] mentor; firebending grant
    // Hissing Miasma: [needs:other] "attacks you" only (LpNCreatureAttacksYou also fires for attacks on your planeswalkers)
    // Toph, Earthbending Master: [needs:counters][needs:count] experience counters, earthbend X
    // Earthshape: [needs:count] creatures with power at most the land's power
    // Signature Slam: [needs:count] each modified creature you control deals damage
    // Overwhelming Victory: [needs:count] excess damage
    // Samite Elder: [needs:other] protection from a permanent's colors
    // Master's Guidance: [needs:other] attack with two or more legendary creatures trigger
    // Ironscale Hydra: [needs:other] combat damage prevention into counters
    // Quicken: [needs:other] the next sorcery has flash
    // Selfless Glyphweaver // Deadly Vanity: [needs:other] Deadly Vanity's choose-one, destroy all other creatures and planeswalkers
    // Saltskitter: [needs:other] exile itself when another creature enters, return at the next end step
    // Doomskar Warrior: [needs:keyword-trigger] backup
    // Saruman the White: [needs:choice] amass (the engine picks the Army)
    // Fires of Mount Doom: [needs:zone-cast] play exiled top card; damage when played
    // Season of the Bold: [needs:other] pawprint modes
    // Downhill Charge: [needs:cost][needs:count] sacrifice a Mountain alt cost; +X/+0 per Mountain
    // Pelargir Survivor: [needs:other] mana only for instant or sorcery spells on itself
    // Peculiar Lighthouse: [needs:other] enters tapped unless a player has 13 or less life
    // Silver-Fur Master: [needs:cost] ninjutsu abilities cost {1} less
    // Smoke Shroud: [needs:zone-cast] return from the graveyard attached when a Ninja enters
    // Daring Piracy: [needs:token=1/1 R Pirate creature with menace and haste]
    // Dovescape: [needs:count][needs:token=1/1 W/U Bird creature with flying]
    // Garland, Royal Kidnapper: [needs:other] monarch-linked control
    // Edea, Possessed Sorceress: [needs:other] creature you control but don't own dies trigger
    // Nathan Drake, Treasure Hunter: [needs:zone-cast]
    // Dead of Winter: [needs:count] snow permanents
    // Body Snatcher: [needs:branch] exile unless you discard a creature card
    // Megatron, Tyrant // Megatron, Destructive Force: [needs:other] convert; mana per life lost
    // Vito, Fanatic of Aclazotz: [needs:count][needs:token=4/3 W/B Vampire Demon creature with flying]
    // Atarka's Command: [needs:other] "Your opponents can't gain life this turn"
    // Thada Adel, Acquisitor: [needs:zone-cast] search their library, play it this turn
    // Niveous Wisps: [needs:other] becomes white until end of turn
    // Artificer's Intuition: [needs:cost] discard an artifact card
    // The Torment of Gollum: [needs:choice] amass (the engine picks the Army)
    // Voracious Vermin: [needs:token=1/1 B Rat creature with "This token can't block."]
}

#[test]
fn leap_and_cloak_of_feathers_grant_flying_and_draw() {
    for card in ["Leap", "Cloak of Feathers"] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, card);
        let n = hand_len(&g, 0);
        cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
        assert!(g.keywords(bears).has(Keywords::FLYING), "{card}");
        assert_eq!(hand_len(&g, 0), n, "{card}: cast one, drew one");
    }
}

#[test]
fn hamato_ninpo_hits_only_attacking_or_blocking_creatures() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let idle = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Hamato Ninpō");
    assert!(!can_cast(&g, c), "nothing is attacking or blocking");
    declare_attack(&mut g, a, 1);
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&a) && !t.contains(&idle));
    act(&mut g, at(a));
    settle(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
}

#[test]
fn flensermite_and_razor_swine_deal_poison() {
    for (card, poison) in [("Flensermite", 1), ("Razor Swine", 2)] {
        let mut g = game2();
        let x = put(&mut g, 0, card);
        attack_player(&mut g, x, 1);
        assert_eq!(g.players[1].poison, poison, "{card}");
        assert_eq!(g.players[1].life, 40, "{card}: infect deals no life loss");
    }
    let mut g = game2();
    let x = put(&mut g, 0, "Flensermite");
    attack_player(&mut g, x, 1);
    assert_eq!(g.players[0].life, 41, "lifelink");
}

#[test]
fn necropede_may_shrink_a_creature_when_it_dies() {
    let mut g = game2();
    let n = put(&mut g, 0, "Necropede");
    let bears = put(&mut g, 1, "Grizzly Bears");
    bolt(&mut g, n, choose(vec![Action::Yes, at(bears)]));
    assert_eq!(g.obj(n).zone, Zone::Graveyard);
    assert_eq!((g.power(bears), g.toughness(bears)), (1, 1));
}

#[test]
fn wily_goblin_makes_a_treasure() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Wily Goblin");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn shimmering_grotto_filters_one_mana() {
    for (lands, ok) in [
        (&["Plains"][..], false),
        (&["Shimmering Grotto"], false),
        (&["Shimmering Grotto", "Plains"], true),
    ] {
        let mut g = game_with(2, 0);
        for l in lands {
            put(&mut g, 0, l);
        }
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        assert_eq!(can_cast(&g, bolt), ok, "{lands:?}");
    }
}

#[test]
fn thorn_of_amethyst_taxes_noncreature_spells() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Thorn of Amethyst");
    put(&mut g, 0, "Mountain");
    put(&mut g, 0, "Forest");
    let b = hand(&mut g, 0, "Lightning Bolt");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert!(can_cast(&g, b), "{{R}} + {{1}} from two lands");
    assert!(can_cast(&g, bears));
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Thorn of Amethyst");
    put(&mut g, 0, "Mountain");
    let b = hand(&mut g, 0, "Lightning Bolt");
    assert!(!can_cast(&g, b), "one land can't pay {{1}}{{R}}");
}

#[test]
fn komas_faithful_mills_each_player_three() {
    let mut g = multi(4);
    let k = put(&mut g, 0, "Koma's Faithful");
    let before: Vec<usize> = (0..4).map(|p| lib_len(&g, p)).collect();
    bolt(&mut g, k, first);
    for p in 0..4 {
        assert_eq!(lib_len(&g, p), before[p] - 3, "seat {p}");
    }
}

#[test]
fn terminal_agony_destroys_and_has_madness() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Terminal Agony");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);

    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let bait = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Terminal Agony");
    madness_window(&mut g, c, bait);
    let lands = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    act(&mut g, Action::CastAlternative(c));
    act(&mut g, at(bears));
    let paid = g.permanents(0).filter(|&x| g.obj(x).tapped).count() - lands;
    assert_eq!(paid, 2, "madness {{B}}{{R}}");
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

#[test]
fn renegade_map_enters_tapped_and_finds_a_basic() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Renegade Map");
    cast_with(&mut g, c, first);
    assert!(g.obj(c).tapped);
    let m = put(&mut g, 0, "Renegade Map");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn holy_mantle_gives_two_two() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Holy Mantle");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
}

#[test]
fn prophet_of_distortion_is_colorless_and_needs_colorless_mana() {
    let mut g = game2();
    let p = put(&mut g, 0, "Prophet of Distortion");
    assert_eq!(g.def_of(p).colors, [false; 5]);
    assert!(!can_activate(&g, p), "no {{C}} source");
    put(&mut g, 0, "Sol Ring");
    assert!(can_activate(&g, p));
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn scale_the_heights_counters_gains_draws_and_gives_a_land_drop() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Scale the Heights");
    let l1 = hand(&mut g, 0, "Forest");
    let l2 = hand(&mut g, 0, "Forest");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(life(&g)[0], 42);
    assert_eq!(hand_len(&g, 0), n, "cast one, drew one");
    act(&mut g, Action::PlayLand(l1));
    assert!(can(&g, Action::PlayLand(l2)), "the additional land");
}

#[test]
fn teferis_tutelage_mills_the_targeted_opponent_per_draw() {
    let mut g = multi(4);
    put(&mut g, 0, "Teferi's Tutelage");
    let before: Vec<usize> = (0..4).map(|p| lib_len(&g, p)).collect();
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, pick(vec![Target::Player(2)]));
    assert_eq!(lib_len(&g, 2), before[2] - 4, "two draws, two each");
    assert_eq!(lib_len(&g, 1), before[1]);
    assert_eq!(lib_len(&g, 3), before[3]);
}

#[test]
fn teferis_tutelage_loots_on_entering() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Teferi's Tutelage");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n - 1, "cast it, drew one, discarded one");
}

#[test]
fn black_cat_makes_the_targeted_opponent_discard_at_random() {
    let mut g = multi(4);
    let cat = put(&mut g, 0, "Black Cat");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    bolt(&mut g, cat, pick(vec![Target::Player(2)]));
    assert_eq!(hand_len(&g, 2), before[2] - 1);
    assert_eq!(hand_len(&g, 1), before[1]);
    assert_eq!(hand_len(&g, 3), before[3]);
}

#[test]
fn aragorn_and_arwen_grow_the_others_and_gain_on_entering_and_attacking() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Aragorn and Arwen, Wed");
    cast_with(&mut g, c, first);
    assert_eq!(
        (g.obj(a).counters, g.obj(b).counters, g.obj(c).counters),
        (1, 1, 0)
    );
    assert_eq!(life(&g)[0], 42, "two other creatures");
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let aa = put(&mut g, 0, "Aragorn and Arwen, Wed");
    attack_player(&mut g, aa, 1);
    assert_eq!(g.obj(a).counters, 1);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn ill_gotten_inheritance_drains_each_opponent_and_sacrifices_for_four() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Ill-Gotten Inheritance");
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
    act(&mut g, Action::Activate(e, 0));
    act(&mut g, face(2));
    settle(&mut g);
    assert_eq!(life(&g), vec![45, 39, 35, 39]);
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
}

#[test]
fn horn_of_valhalla_scales_with_creatures_and_its_adventure_makes_soldiers() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let h = put(&mut g, 0, "Horn of Valhalla // Ysgard's Call");
    act(&mut g, Action::Activate(h, 0));
    act(&mut g, at(bears));
    settle(&mut g);
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4), "two creatures");

    let mut g = game2();
    let h = hand(&mut g, 0, "Horn of Valhalla // Ysgard's Call");
    act(&mut g, Action::CastOmen(h));
    act(&mut g, Action::Amount(2));
    settle(&mut g);
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!(soldiers.len(), 2);
    assert_eq!(g.def_of(soldiers[0]).colors, [true, false, false, false, false]);
    assert_eq!(g.obj(h).zone, Zone::Exile);
}

#[test]
fn walker_of_the_wastes_counts_your_wastes() {
    let mut g = game2();
    let w = put(&mut g, 0, "Walker of the Wastes");
    put(&mut g, 0, "Wastes");
    put(&mut g, 0, "Wastes");
    put(&mut g, 1, "Wastes");
    assert_eq!((g.power(w), g.toughness(w)), (6, 6));
}

#[test]
fn zof_consumption_drains_each_opponent_and_its_back_is_a_tapped_swamp() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Zof Consumption // Zof Bloodbog");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![44, 36, 36, 36]);
    let back = g.def_of(c).back.as_ref().expect("the land").clone();
    assert!(back.enters_tapped);
}

#[test]
fn valiant_veteran_pumps_other_soldiers_and_counters_from_the_graveyard() {
    let mut g = game2();
    let v = put(&mut g, 0, "Valiant Veteran");
    let s = put(&mut g, 0, "Thraben Inspector");
    let o = put(&mut g, 1, "Thraben Inspector");
    assert_eq!(g.power(s), 2);
    assert_eq!(g.power(o), 1, "yours only");
    assert_eq!(g.power(v), 2, "others only");
    let mut g = game2();
    let v = graveyard(&mut g, 0, "Valiant Veteran");
    let s = put(&mut g, 0, "Thraben Inspector");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert_eq!((g.obj(s).counters, g.obj(bears).counters), (1, 0));
    assert_eq!(g.obj(v).zone, Zone::Exile);
}

#[test]
fn honor_of_the_pure_pumps_your_white_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Honor of the Pure");
    let w = put(&mut g, 0, "Thraben Inspector");
    let gb = put(&mut g, 0, "Grizzly Bears");
    let o = put(&mut g, 1, "Thraben Inspector");
    assert_eq!(g.power(w), 2);
    assert_eq!(g.power(gb), 2);
    assert_eq!(g.power(o), 1);
}

#[test]
fn howling_golem_makes_each_player_draw_when_it_attacks() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Howling Golem");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    attack_player(&mut g, h, 2);
    for p in 0..4 {
        assert_eq!(hand_len(&g, p), before[p] + 1, "seat {p}");
    }
}

#[test]
fn generous_visitor_counters_on_enchantment_casts() {
    let mut g = game2();
    let v = put(&mut g, 0, "Generous Visitor");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Honor of the Pure");
    cast_with(&mut g, e, pick(vec![Target::Object(bears)]));
    assert_eq!((g.obj(bears).counters, g.obj(v).counters), (1, 0));
}

#[test]
fn subjugator_angel_taps_every_opponents_creature() {
    let mut g = multi(4);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 3, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Subjugator Angel");
    cast_with(&mut g, c, first);
    assert!(g.obj(a).tapped && g.obj(b).tapped && !g.obj(mine).tapped);
}

#[test]
fn deepchannel_mentor_makes_your_blue_creatures_unblockable() {
    let mut g = game2();
    put(&mut g, 0, "Deepchannel Mentor");
    let blue = put(&mut g, 0, "Silver Raven");
    let green = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Silver Raven");
    assert!(g.keywords(blue).has(Keywords::UNBLOCKABLE));
    assert!(!g.keywords(green).has(Keywords::UNBLOCKABLE));
    assert!(!g.keywords(theirs).has(Keywords::UNBLOCKABLE));
}

#[test]
fn frogmite_and_myr_enforcer_have_affinity_for_artifacts() {
    for (card, artifacts) in [("Frogmite", 4), ("Myr Enforcer", 7)] {
        let mut g = game_with(2, 0);
        for _ in 0..artifacts {
            put(&mut g, 0, "Ornithopter");
        }
        let c = hand(&mut g, 0, card);
        assert!(can_cast(&g, c), "{card} for free");
        let mut g = game_with(2, 0);
        for _ in 0..artifacts - 1 {
            put(&mut g, 0, "Ornithopter");
        }
        let c = hand(&mut g, 0, card);
        assert!(!can_cast(&g, c), "{card} one short");
    }
}

#[test]
fn thraben_inspector_investigates() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Thraben Inspector");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn bond_of_discipline_taps_opponents_and_gives_lifelink() {
    let mut g = multi(4);
    let a = put(&mut g, 2, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Bond of Discipline");
    cast_with(&mut g, c, first);
    assert!(g.obj(a).tapped && !g.obj(mine).tapped);
    assert!(g.keywords(mine).has(Keywords::LIFELINK));
    assert!(!g.keywords(a).has(Keywords::LIFELINK));
}

#[test]
fn dissolve_counters_and_scries() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Dissolve");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, face(1));
    act(&mut g, Action::Cast(d));
    run(&mut g, choose(vec![Action::Target(Target::Object(b))]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g)[1], 40);
}

#[test]
fn silver_raven_scries_on_entering() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Silver Raven");
    act(&mut g, Action::Cast(c));
    let mut asked = false;
    run(&mut g, |g| {
        asked |= matches!(g.pending, Pending::Decide(_));
        first(g)
    });
    assert!(asked, "the scry");
}

#[test]
fn pygmy_kavu_draws_for_each_opposing_black_creature() {
    let mut g = multi(4);
    put(&mut g, 1, "Black Cat");
    put(&mut g, 3, "Black Cat");
    put(&mut g, 0, "Black Cat");
    put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Pygmy Kavu");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 2);
}

#[test]
fn primalcrux_counts_green_symbols() {
    let mut g = game2();
    let p = put(&mut g, 0, "Primalcrux");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(p), g.toughness(p)), (7, 7));
}

#[test]
fn fungal_sprouting_makes_saprolings_by_greatest_power() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Walker of the Wastes");
    let c = hand(&mut g, 0, "Fungal Sprouting");
    cast_with(&mut g, c, first);
    let s = tokens(&g, 0, "Saproling");
    assert_eq!(s.len(), 4);
    assert_eq!(g.def_of(s[0]).colors, [false, false, false, false, true]);
}

/// Player 0 activates `src`'s first ability, with whatever sacrifice choice it offers first.
fn activate_any(g: &mut Game, src: ObjId) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if x == src))
        .expect("the ability");
    act(g, a);
}

#[test]
fn drown_in_filth_shrinks_by_lands_in_your_graveyard_after_milling() {
    let mut g = game2();
    let big = put(&mut g, 1, "Primalcrux");
    graveyard(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Drown in Filth");
    cast_with(&mut g, c, pick(vec![Target::Object(big)]));
    // One land card already there plus four Plains milled.
    assert_eq!(g.power(big), 6 - 5);
}

#[test]
fn peer_through_depths_finds_an_instant() {
    let mut g = game2();
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    let c = hand(&mut g, 0, "Peer Through Depths");
    cast_with(&mut g, c, choose(vec![Action::Pick(bolt), Action::Yes]));
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
}

#[test]
fn grisly_spectacle_destroys_and_mills_its_controller_by_power() {
    let mut g = multi(4);
    let x = put(&mut g, 2, "Walker of the Wastes");
    let art = put(&mut g, 2, "Ornithopter");
    let before = lib_len(&g, 2);
    let c = hand(&mut g, 0, "Grisly Spectacle");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&x) && !t.contains(&art), "nonartifact only");
    act(&mut g, at(x));
    settle(&mut g);
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
    assert_eq!(lib_len(&g, 2), before - 4);
}

#[test]
fn team_transmitter_gains_on_heroes_and_taps_for_any_color() {
    let mut g = game2();
    put(&mut g, 0, "Team Transmitter");
    let h = hand(&mut g, 0, "X-23, Deadly Weapon");
    cast_with(&mut g, h, first);
    assert_eq!(life(&g)[0], 41);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g)[0], 41, "not a Hero");
}

#[test]
fn mouse_trapper_taps_an_opposing_creature_when_you_target_it() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mouse Trapper");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let gg = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, gg, pick(vec![Target::Object(m), Target::Object(theirs)]));
    assert!(g.obj(theirs).tapped);
}

#[test]
fn mechanical_glider_attaches_on_entering_for_flying() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Mechanical Glider");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert!(g.keywords(bears).has(Keywords::FLYING));
    assert_eq!(g.power(bears), 2);
}

#[test]
fn trail_of_evidence_investigates_on_instants() {
    let mut g = game2();
    put(&mut g, 0, "Trail of Evidence");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn yotian_dissident_counters_when_an_artifact_enters() {
    let mut g = game2();
    let y = put(&mut g, 0, "Yotian Dissident");
    let o = hand(&mut g, 0, "Ornithopter");
    cast_with(&mut g, o, pick(vec![Target::Object(y)]));
    assert_eq!(g.obj(y).counters, 1);
}

#[test]
fn skyreaping_hits_fliers_by_devotion_to_green() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let orn = put(&mut g, 1, "Ornithopter");
    let angel = put(&mut g, 1, "Serra Angel");
    let ground = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Skyreaping");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(orn).zone, Zone::Graveyard);
    assert_eq!(g.obj(angel).damage, 2);
    assert_eq!(g.obj(ground).damage, 0);
}

#[test]
fn arms_dealer_sacrifices_a_goblin_for_four_damage() {
    let mut g = game2();
    let a = put(&mut g, 0, "Arms Dealer");
    let gob = put(&mut g, 0, "Wily Goblin");
    let angel = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::ActivateWith(a, 0, gob));
    run(&mut g, choose(vec![at(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.obj(gob).zone, Zone::Graveyard);
}

#[test]
fn death_cultist_drains_the_targeted_player() {
    let mut g = multi(4);
    let d = put(&mut g, 0, "Death Cultist");
    act(&mut g, Action::Activate(d, 0));
    act(&mut g, face(2));
    settle(&mut g);
    assert_eq!(life(&g), vec![41, 40, 39, 40]);
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
}

#[test]
fn boots_of_speed_and_gorgon_flail_equip() {
    for (card, p, t, k) in [
        ("Boots of Speed", 3, 2, Keywords::HASTE),
        ("Gorgon Flail", 3, 3, Keywords::DEATHTOUCH),
    ] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        let e = put(&mut g, 0, card);
        act(&mut g, Action::Activate(e, 0));
        act(&mut g, at(bears));
        settle(&mut g);
        assert_eq!((g.power(bears), g.toughness(bears)), (p, t), "{card}");
        assert!(g.keywords(bears).has(k), "{card}");
    }
}

#[test]
fn sorins_thirst_deals_two_and_gains_two() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sorin's Thirst");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], 42);
}

#[test]
fn cremate_exiles_a_graveyard_card_and_draws() {
    let mut g = game2();
    let x = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cremate");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![Target::Object(x)]));
    assert_eq!(g.obj(x).zone, Zone::Exile);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn malcators_watcher_draws_when_it_dies() {
    let mut g = game2();
    let w = put(&mut g, 0, "Malcator's Watcher");
    let n = hand_len(&g, 0);
    bolt(&mut g, w, first);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn flick_a_coin_pings_makes_a_treasure_and_draws() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Flick a Coin");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 39);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn inspiring_veteran_pumps_other_knights() {
    let mut g = game2();
    let a = put(&mut g, 0, "Inspiring Veteran");
    let b = put(&mut g, 0, "Inspiring Veteran");
    let c = put(&mut g, 1, "Inspiring Veteran");
    assert_eq!((g.power(a), g.power(b), g.power(c)), (3, 3, 2));
}

#[test]
fn uruk_hai_berserker_tempts_you() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Uruk-hai Berserker");
    cast_with(&mut g, c, first);
    assert_eq!(g.ring_tempted[0], 1);
}

#[test]
fn the_black_breath_shrinks_every_opponents_creatures_and_tempts() {
    let mut g = multi(4);
    let a = put(&mut g, 2, "Grizzly Bears");
    let b = put(&mut g, 3, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "The Black Breath");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(a), g.power(b), g.power(mine)), (1, 1, 2));
    assert_eq!(g.ring_tempted[0], 1);
}

#[test]
fn scatter_arc_counters_only_noncreature_spells() {
    let mut g = game2();
    let arc = hand(&mut g, 0, "Scatter Arc");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    assert!(!can_cast(&g, arc), "a creature spell");
    settle(&mut g);
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, face(1));
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(arc));
    run(&mut g, choose(vec![at(b)]));
    assert_eq!(life(&g)[1], 40);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn stony_strength_counters_and_untaps() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Stony Strength");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
    assert!(!g.obj(bears).tapped);
}

#[test]
fn sandstorm_verge_stops_a_blocker() {
    let mut g = game2();
    let v = put(&mut g, 0, "Sandstorm Verge");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(v, 0));
    act(&mut g, at(bears));
    settle(&mut g);
    assert!(g.keywords(bears).has(Keywords::CANT_BLOCK));
}

#[test]
fn mardu_banner_taps_for_three_colors_and_cashes_in() {
    for (card, ok) in [("Lightning Bolt", true), ("Opt", false)] {
        let mut g = game_with(2, 0);
        put(&mut g, 0, "Mardu Banner");
        let c = hand(&mut g, 0, card);
        assert_eq!(can_cast(&g, c), ok, "{card}");
    }
    let mut g = game2();
    let b = put(&mut g, 0, "Mardu Banner");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn need_for_speed_sacrifices_a_land_for_haste() {
    let mut g = game2();
    let n = put(&mut g, 0, "Need for Speed");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    activate_any(&mut g, n);
    run(&mut g, choose(vec![at(bears)]));
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands - 1);
}

#[test]
fn cloak_of_the_bat_gives_flying_and_haste() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let e = put(&mut g, 0, "Cloak of the Bat");
    act(&mut g, Action::Activate(e, 0));
    act(&mut g, at(bears));
    settle(&mut g);
    assert!(g.keywords(bears).has(Keywords::FLYING) && g.keywords(bears).has(Keywords::HASTE));
}

#[test]
fn aegis_of_the_gods_gives_you_hexproof() {
    let mut g = game2();
    put(&mut g, 1, "Aegis of the Gods");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    assert!(!can(&g, face(1)), "opponent can't target the Aegis player");
    assert!(can(&g, face(0)));
}

#[test]
fn boggart_birth_rite_returns_a_goblin_card() {
    let mut g = game2();
    let gob = graveyard(&mut g, 0, "Wily Goblin");
    let other = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Boggart Birth Rite");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&gob) && !t.contains(&other));
    act(&mut g, at(gob));
    settle(&mut g);
    assert_eq!(g.obj(gob).zone, Zone::Hand);
}

#[test]
fn vedalken_mastermind_returns_your_permanent() {
    let mut g = game2();
    let v = put(&mut g, 0, "Vedalken Mastermind");
    let mine = put(&mut g, 0, "Thorn of Amethyst");
    let theirs = put(&mut g, 1, "Thorn of Amethyst");
    act(&mut g, Action::Activate(v, 0));
    let t = object_targets(&g);
    assert!(t.contains(&mine) && !t.contains(&theirs));
    act(&mut g, at(mine));
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Hand);
}

#[test]
fn basris_solidarity_counters_each_of_yours() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Basri's Solidarity");
    cast_with(&mut g, c, first);
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 0));
}

#[test]
fn savor_shrinks_and_makes_food() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Savor");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn huatlis_raptor_proliferates() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 1;
    let c = hand(&mut g, 0, "Huatli's Raptor");
    cast_with(&mut g, c, choose(vec![Action::Pick(bears), Action::Yes]));
    assert_eq!(g.obj(bears).counters, 2);
}

#[test]
fn armor_of_shadows_pumps_and_saves() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Armor of Shadows");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 3);
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn pyrite_spellbomb_shoots_or_draws() {
    let mut g = game2();
    let s = put(&mut g, 0, "Pyrite Spellbomb");
    act(&mut g, Action::Activate(s, 0));
    act(&mut g, face(1));
    settle(&mut g);
    assert_eq!(life(&g)[1], 38);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    let mut g = game2();
    let s = put(&mut g, 0, "Pyrite Spellbomb");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(s, 1));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn fell_specter_discards_and_punishes_the_discarding_opponent() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Fell Specter");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(hand_len(&g, 2), before[2] - 1);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn vicious_rumors_hits_each_opponent() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Vicious Rumors");
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let libs: Vec<usize> = (0..4).map(|p| lib_len(&g, p)).collect();
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
    for p in 1..4 {
        assert_eq!(hand_len(&g, p), hands[p] - 1, "seat {p}");
        assert_eq!(lib_len(&g, p), libs[p] - 1, "seat {p}");
    }
    assert_eq!(lib_len(&g, 0), libs[0]);
}

#[test]
fn boar_umbra_and_madcap_skills_pump() {
    for (card, p, t) in [("Boar Umbra", 5, 5), ("Madcap Skills", 5, 2)] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, card);
        cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
        assert_eq!((g.power(bears), g.toughness(bears)), (p, t), "{card}");
    }
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Boar Umbra");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "umbra armor");
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn gold_rush_pumps_by_treasures() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Wily Goblin");
    let c = hand(&mut g, 0, "Gold Rush");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 4, "one Treasure");
}

#[test]
fn essence_harvest_drains_the_target_by_greatest_power() {
    let mut g = multi(4);
    put(&mut g, 0, "Walker of the Wastes");
    put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Essence Harvest");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![44, 40, 36, 40]);
}

#[test]
fn foresee_and_vivisurgeons_insight_draw() {
    for (card, n) in [("Foresee", 2), ("Vivisurgeon's Insight", 3)] {
        let mut g = game2();
        let c = hand(&mut g, 0, card);
        let h = hand_len(&g, 0);
        cast_with(&mut g, c, first);
        assert_eq!(hand_len(&g, 0), h - 1 + n, "{card}");
    }
}

#[test]
fn jhoiras_toolbox_regenerates_artifact_creatures() {
    let mut g = game2();
    let t = put(&mut g, 0, "Jhoira's Toolbox");
    let orn = put(&mut g, 0, "Ornithopter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(t, 0));
    let ts = object_targets(&g);
    assert!(ts.contains(&orn) && !ts.contains(&bears));
    act(&mut g, at(orn));
    settle(&mut g);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(orn)]));
    assert_eq!(g.obj(orn).zone, Zone::Battlefield);
}

#[test]
fn war_report_counts_creatures_and_artifacts() {
    let mut g = game2();
    put(&mut g, 0, "Ornithopter");
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Thorn of Amethyst");
    let c = hand(&mut g, 0, "War Report");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g)[0], 44, "two creatures, two artifacts");
}

#[test]
fn vinelasher_kudzu_grows_on_landfall() {
    let mut g = game2();
    let k = put(&mut g, 0, "Vinelasher Kudzu");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(g.obj(k).counters, 1);
}

#[test]
fn braingeyser_makes_the_target_draw_x() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Braingeyser");
    let before = hand_len(&g, 2);
    act(&mut g, Action::CastX(c, 3));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(hand_len(&g, 2), before + 3);
}

#[test]
fn shivan_branch_burner_convokes() {
    let mut g = game_with(2, 0);
    for _ in 0..5 {
        put(&mut g, 0, "Mountain");
    }
    let c = hand(&mut g, 0, "Shivan Branch-Burner");
    assert!(!can_cast(&g, c));
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    assert!(can_cast(&g, c));
}

#[test]
fn heroes_reunion_gains_the_target_seven() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Heroes' Reunion");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 47, 40]);
}

#[test]
fn mad_auntie_pumps_and_regenerates_other_goblins() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mad Auntie");
    let gob = put(&mut g, 0, "Wily Goblin");
    assert_eq!((g.power(m), g.power(gob)), (2, 2));
    act(&mut g, Action::Activate(m, 0));
    let t = object_targets(&g);
    assert!(t.contains(&gob) && !t.contains(&m));
    act(&mut g, at(gob));
    settle(&mut g);
    let k = hand(&mut g, 0, "Murder");
    cast_with(&mut g, k, pick(vec![Target::Object(gob)]));
    assert_eq!(g.obj(gob).zone, Zone::Battlefield);
}

#[test]
fn flying_crane_technique_untaps_and_grants() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Flying Crane Technique");
    cast_with(&mut g, c, first);
    assert!(!g.obj(bears).tapped);
    let k = g.keywords(bears);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn arcane_laboratory_allows_one_spell_each_turn() {
    let mut g = game2();
    put(&mut g, 1, "Arcane Laboratory");
    let a = hand(&mut g, 0, "Lightning Bolt");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, a, pick(vec![Target::Player(1)]));
    assert!(!can_cast(&g, b));
}

#[test]
fn beacon_of_tomorrows_gives_the_target_an_extra_turn_and_shuffles_itself() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Beacon of Tomorrows");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(c).zone, Zone::Library);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.active, 2, "seat 2's extra turn comes next");
}

#[test]
fn respite_prevents_combat_damage_and_gains_per_attacker() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.pending == Pending::Priority(1) && g.items.is_empty()
    });
    let r = hand(&mut g, 1, "Respite");
    act(&mut g, Action::Cast(r));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 42]);
}

#[test]
fn chain_devil_makes_each_player_sacrifice_a_nontoken_creature() {
    let mut g = multi(4);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Chain Devil");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(
        g.obj(c).zone,
        Zone::Graveyard,
        "its controller too: it's the only one"
    );
}

#[test]
fn icewind_stalwart_blinks_a_non_warrior() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 2;
    let c = hand(&mut g, 0, "Icewind Stalwart");
    act(&mut g, Action::Cast(c));
    let mut seen = vec![];
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            seen = object_targets(g);
        }
        choose(vec![at(bears)])(g)
    });
    assert!(!seen.contains(&c), "itself a Warrior");
    let back = named(&g, 0, "Grizzly Bears");
    assert!(back.iter().all(|&x| g.obj(x).counters == 0), "a new object");
}

#[test]
fn scaled_herbalist_puts_a_land() {
    let mut g = game2();
    let h = put(&mut g, 0, "Scaled Herbalist");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, choose(vec![Action::Pick(l), Action::Yes]));
    assert_eq!(g.obj(l).zone, Zone::Battlefield);
}

#[test]
fn moltensteel_dragon_pumps_for_red_or_life() {
    let mut g = game_with(2, 0);
    let d = put(&mut g, 0, "Moltensteel Dragon");
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert_eq!(g.power(d), 5);
    assert_eq!(life(&g)[0], 38, "two life for the pip");
}

#[test]
fn dreamdrinker_vampire_adapts_and_gains_menace() {
    let mut g = game2();
    let v = put(&mut g, 0, "Dreamdrinker Vampire");
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert_eq!(g.obj(v).counters, 1);
    assert!(g.keywords(v).has(Keywords::MENACE));
}

#[test]
fn mox_tantalite_suspends_for_free() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Mox Tantalite");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(g.obj(m).zone, Zone::Exile);
    let m2 = put(&mut g, 0, "Mox Tantalite");
    assert_eq!(
        g.def_of(m2).mana,
        Some(bolt_core::ManaSource::of(&bolt_core::Color::ALL))
    );
}

#[test]
fn long_road_home_returns_it_with_a_counter_at_end_step() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Long Road Home");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    advance(&mut g, |g| g.turn == 4);
    let back = named(&g, 0, "Grizzly Bears");
    assert!(back.iter().any(|&x| g.obj(x).counters == 1));
}

#[test]
fn hopeless_nightmare_hits_each_opponent_and_scries_when_sacrificed() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Hopeless Nightmare");
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    for p in 1..4 {
        assert_eq!(hand_len(&g, p), hands[p] - 1, "seat {p}");
    }
    act(&mut g, Action::Activate(c, 0));
    let mut asked = false;
    run(&mut g, |g| {
        asked |= matches!(g.pending, Pending::Decide(_));
        first(g)
    });
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert!(asked, "the scry");
}

#[test]
fn loam_lion_grows_with_a_forest() {
    let mut g = game_with(2, 0);
    let l = put(&mut g, 0, "Loam Lion");
    assert_eq!((g.power(l), g.toughness(l)), (1, 1));
    put(&mut g, 0, "Forest");
    assert_eq!((g.power(l), g.toughness(l)), (2, 3));
}

#[test]
fn munitions_expert_counts_goblins() {
    let mut g = game2();
    put(&mut g, 0, "Wily Goblin");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Munitions Expert");
    cast_with(&mut g, c, choose(vec![Action::Yes, at(angel)]));
    assert_eq!(g.obj(angel).damage, 2, "itself and Wily Goblin");
}

#[test]
fn heartless_pillage_discards_two_and_raids() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Heartless Pillage");
    let before = hand_len(&g, 2);
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(hand_len(&g, 2), before - 2);
    assert!(tokens(&g, 0, "Treasure").is_empty(), "no attack this turn");

    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_player(&mut g, bears, 1);
    let c = hand(&mut g, 0, "Heartless Pillage");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn undertaker_discards_to_return_a_creature_card() {
    let mut g = game2();
    let u = put(&mut g, 0, "Undertaker");
    let x = graveyard(&mut g, 0, "Grizzly Bears");
    activate_any(&mut g, u);
    run(&mut g, choose(vec![at(x)]));
    assert_eq!(g.obj(x).zone, Zone::Hand);
}

#[test]
fn frogify_makes_a_vanilla_blue_frog() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Frogify");
    cast_with(&mut g, c, pick(vec![Target::Object(angel)]));
    assert_eq!((g.power(angel), g.toughness(angel)), (1, 1));
    assert!(!g.keywords(angel).has(Keywords::FLYING));
    assert_eq!(g.colors_of(angel), [false, true, false, false, false]);
}

#[test]
fn samut_gives_haste_and_pumps() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Samut, Tyrant Smasher");
    cast_with(&mut g, s, first);
    assert_eq!(g.obj(s).loyalty, 5);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert!(g.keywords(bears).has(Keywords::HASTE));
    act(&mut g, Action::Loyalty(s, 0));
    run(&mut g, choose(vec![at(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 3));
}

#[test]
fn curse_of_the_bloody_tome_mills_the_enchanted_player_on_their_upkeep() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Curse of the Bloody Tome");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    let libs: Vec<usize> = (0..4).map(|p| lib_len(&g, p)).collect();
    turn_of(&mut g, 5, 2);
    // Seat 2 drew one card and milled two; seat 1 only drew.
    assert_eq!(lib_len(&g, 2), libs[2] - 3);
    assert_eq!(lib_len(&g, 1), libs[1] - 1);
    assert_eq!(lib_len(&g, 0), libs[0]);
}

#[test]
fn gravedig_entwined_makes_a_zombie_for_the_target_and_returns_a_card() {
    let mut g = multi(4);
    let x = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gravedig");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, choose(vec![face(2), at(x)]));
    assert_eq!(tokens(&g, 2, "Zombie").len(), 1);
    assert_eq!(g.obj(x).zone, Zone::Hand);
}

#[test]
fn throat_slitter_destroys_a_nonblack_creature_of_the_player_it_hit() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Throat Slitter");
    let green = put(&mut g, 2, "Grizzly Bears");
    let black = put(&mut g, 2, "Black Cat");
    let elsewhere = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(t, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[2], 38);
    assert_eq!(g.obj(green).zone, Zone::Graveyard);
    assert_eq!(g.obj(black).zone, Zone::Battlefield);
    assert_eq!(g.obj(elsewhere).zone, Zone::Battlefield);
}

#[test]
fn hoarding_ogre_rolls_for_treasure_when_it_attacks() {
    let mut g = game2();
    let o = put(&mut g, 0, "Hoarding Ogre");
    attack_player(&mut g, o, 1);
    let n = tokens(&g, 0, "Treasure").len();
    assert!((1..=3).contains(&n), "{n} Treasures");
}
