//! Cards push 5, lane SD. Scripts in src/scripts/w5_sd.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// Steps until attackers are declared, then declares `attackers` at seat 1; the attack triggers wait.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        let action = if g.multi_combat {
            Action::AttackPlayer(a, 1)
        } else {
            Action::Attack(a)
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

/// Attacks seat 1 with `attackers`, unblocked, through combat, with the first legal answers.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat, with the first legal answers.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Puts a card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Player 0 casts Lightning Bolt at seat `q` and holds priority with it on the stack.
fn bolt_at(g: &mut Game, q: usize) -> ObjId {
    let b = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(b));
    act(g, Action::Target(Target::Player(q)));
    b
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Seat 0 Bolts its own Grizzly Bears: a permanent left the battlefield under its control.
fn lose_a_permanent(g: &mut Game) {
    let bears = put(g, 0, "Grizzly Bears");
    let b = hand(g, 0, "Lightning Bolt");
    cast_with(g, b, pick(vec![obj(bears)]));
    assert_eq!(zone(g, bears), Zone::Graveyard);
}

/// Plays through seat 0's end step to seat 1's turn 4, counting the decisions asked on the way.
fn through_end_step(g: &mut Game) -> usize {
    let mut asked = 0;
    let mut guard = 0;
    while !(g.turn == 4 && g.step == Step::Main1 && g.items.is_empty()) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => {
                if g.turn == 3 && format!("{:?}", g.decision).contains("Scry") {
                    asked += 1;
                }
                first(g)
            }
        };
        act(g, a);
    }
    asked
}

/// Seat 0 attacks seat 1 with `attacker` and stops at its declare blockers step with priority.
fn to_blockers(g: &mut Game, attacker: ObjId) {
    declare(g, &[attacker]);
    advance(g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
}

#[test]
fn every_lane_w5_sd_card_is_supported() {
    // Parked:
    // Putrid Pals: [needs:other] disappear on enters-with-counters: CardDef::enters_counters doesn't read Condition::W3cFRevolt (game.rs enters_counters match).
    // South Wind Avatar: [needs:other] When::AnotherCreatureYouControlDies carries no trigger object, so the dead creature's toughness (N::Extra) reads 0.
    // North Wind Avatar: [needs:other] cards from outside the game: no sideboard in the engine.
    // Raphael, Ninja Destroyer: [needs:other] must be blocked if able, and red mana equal to the damage dealt that lasts through the turn
    // Technodrome: [needs:branch] can't attack or block unless its power is 6 or greater
    // The Cloning of Shredder: [needs:copy] token copy of an exiled card, not legendary and also a Mutant, for each chapter
    // The Last Ronin: [needs:other] chapter III makes a this-turn "a creature you control attacks alone" trigger (AttacksAlone exists only as a printed trigger); chapter II's reflexive return after the mill
    // Turtles in Time: [needs:choice] each player may shuffle hand and graveyard in, then those who did draw seven
    // April O'Neil, Hacktivist: [needs:count] draw for each card type among the spells you've cast this turn
    // Don & Leo, Problem Solvers: [needs:choice] needs two different up-to target words at the end step — skipping the artifact but not the creature
    // Don & Raph, Hard Science: [needs:cost] the next noncreature spell this turn has affinity for artifacts
    // Donatello, Gadget Master: [needs:cost] needs sneak on a creature — enters tapped and attacking
    // Krang & Shredder: [needs:zone-cast] exile until a nonland card for each opponent, then cast one of the cards exiled with it free (disappear)
    // Leatherhead, Swamp Stalker: [needs:counters][needs:branch] enters with a hexproof counter; may remove a counter of your choice, then a reflexive destroy
    // Leonardo, Cutting Edge: [needs:cost] sneak on a creature spell: a sneaked permanent entering tapped and attacking (sneak covers instants and sorceries only)
    // Madame Null, Power Broker: [needs:cost] pay life equal to the entering creature's power
    // Michelangelo's Technique: [needs:choice] up to two creature cards with total mana value 6 or less from the top eight
    // Mikey & Don, Party Planners: [needs:zone-cast] cast Mutant, Ninja or Turtle spells from the top of your library, with an extra +1/+1 counter
    // Mutagen Man, Living Ooze: [needs:cost] activated abilities of artifact tokens cost {1} less
    // Ninja Teen: [needs:zone-cast] sneak for creature cards in your graveyard
    // Northampton Farm: [needs:other] linked exile — return the creature card exiled with this land, the rest to hand
    // Prehistoric Pet: [needs:other] "can't be blocked by creatures with greater power"
    // Raphael's Technique: [needs:choice] each player may discard their hand and draw seven cards
    // Raphael, the Nightwatcher: [needs:cost] needs sneak on a creature — enters tapped and attacking
    // Shark Shredder, Killer Clone: [needs:cost][needs:other] sneak on a creature; reanimate from the damaged player's graveyard tapped and attacking that player
    // Splinter, Radical Rat: [needs:other] a trigger doubler for a subtype: none for "a Ninja creature you control".
    // Tokka & Rahzar, Terrible Twos: [needs:keyword-trigger] whenever a player casts a spell for less mana than its mana value
    // Turncoat Kunoichi: [needs:cost][needs:branch] sneak on a creature; exile for good if its sneak cost was paid
    // Turtle Van: [needs:other] crewed-it-this-turn target, plus doubling counters if it's a Mutant, Ninja, or Turtle
    // Turtles Forever: [needs:other] cards from outside the game, and a search for exactly four with an opponent choosing two
    // Brilliance Unleashed: [needs:other] a noncreature artifact card returning as a 3/3 Robot artifact creature with flying
    // Courier of Comestibles: [needs:branch] search for a Food card, else create a Food token.
    // Fugitive Droid: [needs:branch] can't be blocked if an artifact entered under your control this turn; counter a spell that targets an artifact or creature you control
    // General Traag, Heart of Stone: [needs:branch] may sacrifice another artifact, then a reflexive 4 damage to target creature
    // Karai's Technique: [needs:cost] sneak on a modal spell — a sneak cast can't name its modes
    // Karai, Future of the Foot: [needs:cost] sneak on a permanent spell: sneak covers instants and sorceries only.
    // Koya, Death from Above: [needs:branch] the exiled card returns at the next end step unless you pay {3}{B}
    // Leonardo, Leader in Blue: [needs:cost] needs sneak on a creature — enters tapped and attacking
    // Michelangelo, Mutant BFF: [needs:other] "can't be blocked by more than one creature" granted to your creatures with counters
    // Novel Nunchaku: [needs:other] the attached creature to fight a target: FightBetween takes two target slots.
    // Old Hob, Alleycat Blues: [needs:other] destroy the created token at the beginning of the next end step
    // Pizza Face, Gastromancer: [needs:branch] needs disappear — counters on a target that becomes a 0/0 Mutant creature
    // Quintessential Katana: [needs:other] granted "deals combat damage" (to anything) trigger
    // Raphael, Most Attitude: [needs:zone-cast] needs play a card exiled with the source — one card, until end of turn
    // Shredder's Armor: [needs:cost] needs equip by sacrificing another nonland permanent — of your choice, once each turn
    // Shredder, Unrelenting: [needs:cost] sneak on a permanent — core never puts it onto the battlefield tapped and attacking
    // Splinter, Hamato Yoshi: [needs:cost] sneak on a creature spell (sneak covers instants and sorceries only)
    // Tainted Treats: [needs:branch] a Food only if the destroyed permanent's mana value was 4 or less.
    // The Last Ronin's Technique: [needs:branch] no sneak-paid condition.
    // The Neutrinos: [needs:other] exile a creature you own and return it tapped and attacking
    // Turtle Lair: [needs:other] restricted mana takes one subtype, not "a Ninja or Turtle spell"
    // West Wind Avatar: [needs:branch] needs disappear — an end-step draw, and "sacrifice a token or a land"
    // Wingnut, Bat on the Belfry: [needs:choice] your choice of flying, menace, or haste on resolution (the attack pump exists)
    // April O'Neil, Kunoichi Trainee: [needs:other] can't be blocked by creatures with power 3 or greater — only "power N or less" exists
    // Foot Ninjas: [needs:cost] sneak on a permanent spell: sneak covers instants and sorceries only.
    // Ice Cream Kitty: [needs:cost] sacrifice another creature or token as a cost
    // Leonardo, Big Brother: [needs:cost] sneak on a creature spell (sneak covers instants and sorceries only)
    // Manhole Missile: [needs:branch] may put a card from your hand on the bottom of your library; if you do, draw
    // Mind Transfer Protocol: [needs:other] SlotBecomesCreatureUntilEot sets base 4/5 but doesn't add the artifact type to a creature
    // Oroku Saki, Shredder Rising: [needs:cost] sneak on a creature spell (sneak covers instants and sorceries only)
    // Purple Dragon Punks: [needs:other] mana only for artifact spells or any ability — the core limit is abilities of artifacts
    // Ragamuffin Raptor: [needs:other] graveyard target "creature or Food card"
    // Retro-Mutation: [needs:other] "can't attack" alone (the engine's flag also stops blocking), and becomes a Turtle losing other creature types
    // Rocksteady, Crash Courser: [needs:other] needs can't be blocked by more than one creature for a subtype — "Boars you control"
    // Stomped by the Foot: [needs:cost] kicker of sacrificing an artifact or creature — only a creature exists
    // Uneasy Alliance: [needs:other] "exile enchanted creature" after the Aura is sacrificed as a cost: ExileEnchanted needs the Aura on the battlefield
    // Ajani, Outland Chaperone: [needs:count] look at the top X cards, X your life total, any number of small nonland permanents onto the battlefield, then shuffle
    // Catharsis: [needs:cost] colours-spent choice — castable only from a single-colour pool, so {W}{W}{R}{R} can't be paid to get both effects
    // Celestial Reunion: [needs:cost] needs behold two creatures of a chosen type — an optional additional cost
    // Curious Colossus: [needs:other] each creature target opponent controls loses all abilities, becomes a Coward and is base 1/1
    // Eirdu, Carrier of Dawn // Isilu, Carrier of Twilight: [needs:cost] convoke for creature spells; transform by paying {B} at first main
    // Emptiness: [needs:cost] colours-spent choice — castable only from a single-colour pool, so {W}{W}{B}{B} can't be paid to get both effects
    // Meek Attack: [needs:other] a creature card from hand by total power and toughness: no such limit on putting a card onto the battlefield.
    // Moonshadow: [needs:counters] permanent cards to your graveyard from anywhere remove a -1/-1 counter — no such trigger, and none gated on the source having a -1/-1 counter
    // Oko, Lorwyn Liege // Oko, Shadowmoor Scion: [needs:other][needs:token=3/3 G Elk] an emblem for a chosen creature type, and gaining all creature types for good
    // Soul Immolation: [needs:cost] blight X as an additional cost, X at most the greatest toughness among your creatures
    // Spinerock Tyrant: [needs:copy] copy a single-target spell, with both gaining wither
    // Vibrance: [needs:cost] colours-spent choice — castable only from a single-colour pool, so {R}{R}{G}{G} can't be paid to get both effects
    // Bre of Clan Stoutarm: [needs:zone-cast] exile until a nonland card, cast free if its mana value is at most the life you gained this turn
    // Bristlebane Battler: [needs:counters] enters with five -1/-1 counters; remove one when another creature enters
    // Champion of the Path: [needs:other] another Elemental enters: it deals damage equal to its power (behold and exile exists)
    // Champion of the Weird: [needs:choice] blight chosen by an opponent
    // Collective Inferno: [needs:other] double damage from your sources of the chosen creature type
    // Deepway Navigator: [needs:other] attacked-with-three-Merfolk-this-turn condition; untap each other Merfolk
    // Dream Harvest: [needs:zone-cast] each opponent exiles until total mana value 5, castable free this turn
    // Figure of Fable: [needs:other] protection from each of your opponents; type-checked level-ups
    // Grub's Command: [needs:other] each Goblin card among the five milled cards to hand
    // Grub, Storied Matriarch // Grub, Notorious Auntie: [needs:branch][needs:other] may pay {R} at your first main phase to transform; the transforms-into trigger
    // Mornsong Aria: [needs:other] players can't draw cards
    // Raiding Schemes: [needs:cost] noncreature spells you cast gain conspire
    // Selfless Safewright: [needs:choice] choose a creature type, then a grant until end of turn: ChooseTypeThen has only Kindred Charge's and Orcrist's results.
    // Shadow Urchin: [needs:count][needs:zone-cast] exile a card for each counter on the dead creature, playable until your next end step
    // Slumbering Walker: [needs:counters] may remove a counter of any kind from it, with a reflexive reanimation
    // Sunderflock: [needs:cost] costs {X} less, X the greatest mana value among Elementals you control (no such Reduction)
    // Sygg, Wanderwine Wisdom // Sygg, Wanderbrine Shield: [needs:other] granted "deals combat damage to a player or planeswalker" trigger
    // Taster of Wares: [needs:count][needs:zone-cast] opponent reveals a card for each Goblin; cast the exiled card while you control the source
    // Bark of Doran: [needs:other] assigns combat damage by toughness only while toughness is greater than power
    // Bristlebane Outrider: [needs:other] no static condition for another creature having entered under your control this turn
    // Dose of Dawnglow: [needs:branch] needs conditional mandatory blight — no "blight N if it isn't your main phase" on a spell
    // Glamer Gifter: [needs:other] a target creature gains all creature types until end of turn
    // Gutsplitter Gang: [needs:branch][needs:counters] "you may blight 2. If you don't, you lose 3 life" — lane B's May has no blight act
    // Illusion Spinners: [needs:branch] flash if you control a Faerie — core has only the Human version
    // Kindle the Inner Flame: [needs:cost] needs flashback with behold three as a cost — no such cost
    // Kithkeeper: [needs:count] needs vivid tokens — X tokens for the colors among your permanents
    // Meanders Guide: [needs:branch][needs:choice] may tap another untapped Merfolk, then a reflexive return
    // Mudbutton Cursetosser: [needs:choice] the engine picks which Goblin is beheld instead of the player
    // Nameless Inversion: [needs:other] needs lose creature types until end of turn — the +3/-3 exists, nothing removes all creature types
    // Perfect Intimidation: [needs:other] needs a target player exiling two cards from their hand — no such effect
    // Pitiless Fists: [needs:other] needs enchanted creature fights a target — Fight and FightBetween take the source or a target slot, not the attached creature
    // Prismabasher: [needs:count] "up to X" targets and +X/+X by colors among your permanents
    // Puca's Eye: [needs:other] becomes the chosen color; activate only with five colors among your permanents
    // Retched Wretch: [needs:other] needs dies trigger on a -1/-1 counter — no return with loss of all abilities
    // Rime Chill: [needs:cost] vivid cost reduction per color among your permanents
    // Silvergill Mentor: [needs:choice] behold a Merfolk or pay {2}: the engine never asks which Merfolk is beheld (its token merfolk_1_1_white_blue exists)
    // Soulbright Seeker: [needs:choice] the engine picks which Elemental is beheld (lane P behold choice); parked at the batch-2 merge.
    // Swat Away: [needs:other] top or bottom of library for a slot that may be a spell or a creature (Tuck and TuckSpell each take one kind)
    // Unbury: [needs:other] needs targets that share a creature type — two graveyard targets checked against each other
    // Wanderwine Farewell: [needs:count] a Merfolk token for each permanent returned to its owner's hand this way — no effect counts the permanents a bounce returned (merfolk_1_1_white_blue exists now)
    // Barbed Bloodletter: [needs:other] needs wither until end of turn — wither is only a printed flag, it can't be granted
    // Brambleback Brute: [needs:choice] needs choosing which counter to remove as a cost — the engine picks the kind for "Remove a counter from this creature"
    // Chaos Spewer: [needs:branch] needs "if you don't pay, blight 2" — a declined payment can only stop
    // Foraging Wickermaw: [needs:other] needs becomes the colour of the mana added — no colour change linked to a mana ability
    // Gravelgill Scoundrel: [needs:choice] may tap another untapped creature on resolution (no Decision picks it)
    // Reluctant Dounguard: [needs:counters] trigger only while it has a -1/-1 counter; remove one
    // Spiral into Solitude: [needs:other] exile enchanted creature after the Aura is sacrificed for the cost (ExileEnchanted needs the Aura on the battlefield)
    // Wary Farmer: [needs:other] "another creature entered under your control this turn": CreaturesEnteredUnderYouThisTurn counts the source too
    // Wildvine Pummeler: [needs:cost] vivid cost reduction per color among your permanents
    // Avatar Aang // Aang, Master of Elements: [needs:cost] needs waterbend — no "whenever you waterbend, earthbend, firebend, or airbend" trigger; also needs firebending
    // Bumi, Unleashed: [needs:other] an extra combat phase only land creatures can attack in
    // Fated Firepower: [needs:counters][needs:other] enters with X fire counters; damage to opponents and their permanents increased by them
    // Koh, the Face Stealer: [needs:other] gains all activated and triggered abilities of a chosen exiled card
    // Phoenix Fleet Airship: [needs:other] needs "you sacrificed a permanent this turn" and eight permanents of one name — neither exists
    // Planetarium of Wan Shi Tong: [needs:zone-cast] needs a free cast from the top of your library once each turn — no such permission
    // Secret of Bloodbending: [needs:cost] needs waterbend — no waterbend spell cost; also no control of a player during one combat phase
    // Sozin's Comet: [needs:keyword-trigger] firebending mana: nothing adds mana that lasts until end of combat (an attack trigger's AddMana empties with the step).
    // The Legend of Kuruk // Avatar Kuruk: [needs:cost][needs:token=1/1 colorless Spirit with "This token can't block or be blocked by non-Spirit creatures."] exhaust with a waterbend {20} cost
    // The Legend of Kyoshi // Avatar Kyoshi: [needs:count] earthbend X by cards in hand, the land also an Island
    // The Legend of Roku // Avatar Roku: [needs:keyword-trigger][needs:token=4/4 red Dragon creature with flying and firebending 4] the back's firebending 4 (mana until end of combat) and its {8} Dragon; chapters I-II are card-only (ExileTopPlayableUntilYourNextTurn x3, any-color mana)
    // The Legend of Yangchen // Avatar Yangchen: [needs:choice] chapter I: each player chooses one of your opponents' permanents
    // The Rise of Sozin // Fire Lord Sozin: [needs:other] firebending mana that lasts until end of combat, plus a named-card exile from graveyard, hand and library
    // White Lotus Tile: [needs:count] X mana by the greatest number of your creatures sharing a creature type
    // Aang's Iceberg: [needs:cost] needs waterbend cost on an activated ability — only ward-waterbend (The Unagi) exists
    // Aang, Swift Savior // Aang and La, Ocean's Fury: [needs:cost] needs waterbend activation cost — and airbend on "creature or spell"
    // Aang, at the Crossroads // Aang, Destined Savior: [needs:other] needs delayed trigger at the beginning of the next upkeep — only "your next upkeep" exists
    // Avatar Destiny: [needs:count] mill by the enchanted creature's last power, then put a milled creature card onto the battlefield
    // Azula, Cunning Usurper: [needs:keyword-trigger][needs:zone-cast] firebending mana: nothing adds mana that lasts until end of combat; and casting cards exiled by a target opponent.
    // Beifong's Bounty Hunters: [needs:count] earthbend X by the dead creature's power, for nonland creatures only
    // Boiling Rock Rioter: [needs:zone-cast] needs cards exiled with this creature castable on attack — and a tap-an-Ally graveyard exile link
    // Diligent Zookeeper: [needs:count] needs scale by creature types — nothing counts a creature's own types for a static
    // Earthen Ally: [needs:count] needs the number of colors among Allies you control — no such count
    // Elemental Teachings: [needs:choice] opponent splits a land search onto the battlefield.
    // Fire Lord Azula: [needs:keyword-trigger][needs:copy] firebending mana until end of combat; copy spells cast while it's attacking
    // Fire Lord Zuko: [needs:other] needs "a permanent you control enters from exile" — no such trigger
    // Firebender Ascension: [needs:keyword-trigger][needs:token=2/2 red Soldier creature with firebending 1][needs:counters] firebending; attack-caused triggers copied at four quest counters
    // Firebending Student: [needs:keyword-trigger] firebending X mana that lasts until end of combat (attack-trigger mana empties with the declare attackers step)
    // Foggy Swamp Visions: [needs:cost] needs waterbend — no waterbend {X} spell cost
    // Iroh, Grand Lotus: [needs:keyword-trigger][needs:zone-cast] firebending mana until end of combat; granted flashback on your turn
    // Iroh, Tea Master: [needs:count] needs counters on a token for each permanent you own that opponents control — also a may-donate with a "when you do"
    // Katara, Water Tribe's Hope: [needs:cost] waterbend in an activation cost: only ward's cost can be paid by tapping artifacts and creatures.
    // Obsessive Pursuit: [needs:count] the number of permanents you've sacrificed this turn
    // Ran and Shaw: [needs:copy] needs "three or more Dragon and/or Lesson cards in your graveyard" condition — plus a nonlegendary self-copy token
    // Raven Eagle: [needs:branch] needs exile from a graveyard with a Clue if it was a creature card — no such check
    // Secret Tunnel: [needs:other] two targets that share a creature type: lp_pd_pair has no such relation.
    // Spirit Water Revival: [needs:cost] needs waterbend — no optional waterbend spell cost
    // Suki, Courageous Rescuer: [needs:keyword-trigger] "another permanent you control leaves the battlefield" trigger: limited to your turn and once each turn.
    // The Earth King: [needs:count] search for up to that many basics per attacking power-4 creature.
    // The Last Agni Kai: [needs:cost] needs excess damage of a fight as an amount — also needs unspent red mana kept until end of turn
    // The Lion-Turtle: [needs:count] can't attack or block without three Lesson cards in your graveyard
    // Toph, Hardheaded Teacher: [needs:other] "if that spell is a Lesson" on a cast trigger
    // Toph, the First Metalbender: [needs:other] nontoken artifacts you control are lands
    // Ty Lee, Chi Blocker: [needs:other] "doesn't untap for as long as you control this" lock
    // Waterbender Ascension: [needs:cost][needs:counters] waterbend activation cost (tapping artifacts and creatures); quest counters
    // Yue, the Moon Spirit: [needs:cost] needs waterbend cost on an activated ability — only ward-waterbend (The Unagi) exists
    // Zhao, the Moon Slayer: [needs:counters] a counter-gated "nonbasic lands are Mountains": Blood Moon's flag has no condition.
    for name in bolt_cards::scripts::W5_SD_SCRIPTED {
        supported(name);
    }
}

#[test]
fn donatellos_technique_sneaks_in_for_two_cards() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let t = hand(&mut g, 0, "Donatello's Technique");
    assert!(!g.legal_actions().contains(&Action::CastWith(t, elf)));
    to_blockers(&mut g, elf);
    let before = hand_len(&g, 0);
    act(&mut g, Action::CastWith(t, elf));
    settle(&mut g);
    assert_eq!(zone(&g, elf), Zone::Hand);
    // The technique left, the Elves came back, two cards drawn.
    assert_eq!(hand_len(&g, 0), before - 1 + 1 + 2);
    assert_eq!(life(&g)[0], 40, "sneak costs no life");
}

#[test]
fn donatellos_technique_hard_cast_draws_two() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Donatello's Technique");
    let before = hand_len(&g, 0);
    cast_with(&mut g, t, first);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn jennikas_technique_deals_two_to_each_creature() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 1, "Savannah Lions");
    let angel = put(&mut g, 1, "Serra Angel");
    let t = hand(&mut g, 0, "Jennika's Technique");
    cast_with(&mut g, t, first);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, lions), Zone::Graveyard);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
}

#[test]
fn jennikas_technique_sneaks_in() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let lions = put(&mut g, 1, "Savannah Lions");
    let t = hand(&mut g, 0, "Jennika's Technique");
    to_blockers(&mut g, elf);
    act(&mut g, Action::CastWith(t, elf));
    settle(&mut g);
    assert_eq!(zone(&g, elf), Zone::Hand);
    assert_eq!(zone(&g, lions), Zone::Graveyard);
    assert_eq!(life(&g)[0], 40);
}

#[test]
fn insectoid_exterminator_scries_only_after_a_permanent_left() {
    for left in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Insectoid Exterminator");
        if left {
            lose_a_permanent(&mut g);
        }
        assert_eq!(through_end_step(&mut g) > 0, left);
    }
}

#[test]
fn michelangelo_game_master_grows_after_a_permanent_left() {
    for left in [false, true] {
        let mut g = game2();
        let m = put(&mut g, 0, "Michelangelo, Game Master");
        if left {
            lose_a_permanent(&mut g);
        }
        through_end_step(&mut g);
        assert_eq!(g.power(m), if left { 4 } else { 3 });
    }
}

#[test]
fn lord_dregg_makes_an_insect_and_sacrifices_tokens_to_draw() {
    for left in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Lord Dregg, Insect Invader");
        if left {
            lose_a_permanent(&mut g);
        }
        through_end_step(&mut g);
        let insects = tokens(&g, 0, "Insect Warrior");
        assert_eq!(insects.len(), usize::from(left));
        if left {
            let x = insects[0];
            assert!(g.keywords(x).has(Keywords::FLYING));
            assert_eq!((g.power(x), g.toughness(x)), (1, 1));
        }
    }
    let mut g = game2();
    let dregg = put(&mut g, 0, "Lord Dregg, Insect Invader");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(dregg, 0, bears)),
        "a token only"
    );
    lose_a_permanent(&mut g);
    through_end_step(&mut g);
    turn_of(&mut g, 5, 0);
    let before = hand_len(&g, 0);
    let insect = tokens(&g, 0, "Insect Warrior")[0];
    assert!(!g.legal_actions().contains(&Action::ActivateWith(dregg, 0, bears)));
    act(&mut g, Action::ActivateWith(dregg, 0, insect));
    settle(&mut g);
    assert!(tokens(&g, 0, "Insect Warrior").is_empty());
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn foot_mystic_makes_a_ninja_only_after_a_permanent_left() {
    for left in [false, true] {
        let mut g = game2();
        let m = hand(&mut g, 0, "Foot Mystic");
        if left {
            lose_a_permanent(&mut g);
        }
        cast_with(&mut g, m, first);
        let ninjas = tokens(&g, 0, "Ninja");
        assert_eq!(ninjas.len(), usize::from(left));
        if left {
            assert_eq!((g.power(ninjas[0]), g.toughness(ninjas[0])), (1, 1));
        }
    }
}

#[test]
fn sapling_nursery_costs_less_per_forest_and_makes_treefolk() {
    // Seven lands, three of them Forests: {6}{G}{G} less three.
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Forest");
    put(&mut g, 0, "Forest");
    let n = hand(&mut g, 0, "Sapling Nursery");
    assert!(g.legal_actions().contains(&Action::Cast(n)));
    let tapped = |g: &Game| {
        g.permanents(0)
            .filter(|&x| g.def_of(x).types.land && g.obj(x).tapped)
            .count()
    };
    assert_eq!(tapped(&g), 0);
    cast_with(&mut g, n, first);
    assert_eq!(zone(&g, n), Zone::Battlefield);
    assert_eq!(tapped(&g), 5, "exactly 8 mana less three Forests");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    let tree = tokens(&g, 0, "Treefolk");
    assert_eq!(tree.len(), 1);
    let x = tree[0];
    assert_eq!((g.power(x), g.toughness(x)), (3, 4));
    assert!(g.keywords(x).has(Keywords::REACH));
    assert!(g.def_of(x).colors[4], "green");
}

#[test]
fn sapling_nursery_exiles_itself_for_indestructible_treefolk_and_forests() {
    let mut g = game2();
    let n = put(&mut g, 0, "Sapling Nursery");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    let tree = tokens(&g, 0, "Treefolk")[0];
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = *g
        .legal_actions()
        .iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == n))
        .expect("activate");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(zone(&g, n), Zone::Exile);
    assert!(g.keywords(tree).has(Keywords::INDESTRUCTIBLE));
    assert!(g.keywords(land).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn the_ooze_makes_a_mutagen_per_plus_counter_on_a_creature_that_left() {
    let mut g = game2();
    put(&mut g, 0, "The Ooze");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    g.objects[bears.0 as usize].counters = 2;
    let doom = hand(&mut g, 0, "Doom Blade");
    cast_with(&mut g, doom, pick(vec![obj(lions)]));
    assert_eq!(tokens(&g, 0, "Mutagen").len(), 0, "no counters, no token");
    let doom = hand(&mut g, 0, "Doom Blade");
    cast_with(&mut g, doom, pick(vec![obj(bears)]));
    assert_eq!(tokens(&g, 0, "Mutagen").len(), 2);
}

#[test]
fn the_ooze_exiles_a_graveyard_card_for_a_mutagen() {
    let mut g = game2();
    let ooze = put(&mut g, 0, "The Ooze");
    let dead = graveyard(&mut g, 1, "Grizzly Bears");
    let a = *g
        .legal_actions()
        .iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == ooze))
        .expect("activate");
    act(&mut g, a);
    run(&mut g, pick(vec![obj(dead)]));
    assert_eq!(zone(&g, dead), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Mutagen").len(), 1);
}

#[test]
fn ashlings_command_draws_for_you_and_burns_a_far_opponents_creatures() {
    let mut g = multi(4);
    let near = put(&mut g, 1, "Grizzly Bears");
    let far = put(&mut g, 2, "Grizzly Bears");
    let angel = put(&mut g, 2, "Serra Angel");
    let c = hand(&mut g, 0, "Ashling's Command");
    let before = hand_len(&g, 0);
    act(&mut g, Action::CastModal(c, 3)); // draw + damage
                                          // The draw's player first (seat 0), then the damage's (seat 2, not adjacent).
    let mut answers = vec![Target::Player(2), Target::Player(0)];
    run(&mut g, |g| {
        let l = g.legal_actions();
        match answers.last() {
            Some(&t) if l.contains(&Action::Target(t)) => Action::Target(answers.pop().expect("an answer")),
            _ => l[0],
        }
    });
    assert!(answers.is_empty());
    assert_eq!(hand_len(&g, 0), before - 1 + 2);
    assert_eq!(zone(&g, far), Zone::Graveyard);
    assert_eq!(zone(&g, near), Zone::Battlefield);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
    assert_eq!(g.obj(angel).damage, 2);
}

#[test]
fn ashlings_command_may_name_one_player_for_two_modes() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Ashling's Command");
    let before = hand_len(&g, 0);
    act(&mut g, Action::CastModal(c, 4)); // draw + Treasures
    let mut seen = 0;
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Target(Target::Player(0))) {
            seen += 1;
            return Action::Target(Target::Player(0));
        }
        first(g)
    });
    assert_eq!(seen, 2, "seat 0 offered for both words");
    assert_eq!(hand_len(&g, 0), before - 1 + 2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn burning_curiosity_exiles_two_or_three_playable_through_your_next_turn() {
    let mut g = multi(4);
    let bolts: Vec<ObjId> = (0..3).map(|_| on_top(&mut g, 0, "Lightning Bolt")).collect();
    let c = hand(&mut g, 0, "Burning Curiosity");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    let exiled = bolts.iter().filter(|&&b| zone(&g, b) == Zone::Exile).count();
    assert_eq!(exiled, 2);
    let playable = |g: &Game| {
        bolts
            .iter()
            .filter(|&&b| zone(g, b) == Zone::Exile && g.legal_actions().contains(&Action::Cast(b)))
            .count()
    };
    assert_eq!(playable(&g), 2);
    turn_of(&mut g, 7, 0);
    assert_eq!(playable(&g), 2, "still on your next turn (seats 1-3 took theirs)");
    turn_of(&mut g, 11, 0);
    assert_eq!(playable(&g), 0, "gone after your next turn");
}

#[test]
fn burning_curiosity_blighted_exiles_three() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Colossal Dreadmaw");
    let bolts: Vec<ObjId> = (0..3).map(|_| on_top(&mut g, 0, "Lightning Bolt")).collect();
    let c = hand(&mut g, 0, "Burning Curiosity");
    assert!(!g.legal_actions().contains(&Action::CastModal(c, 1)));
    act(&mut g, Action::CastWith(c, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).counters, -1);
    assert_eq!(bolts.iter().filter(|&&b| zone(&g, b) == Zone::Exile).count(), 3);
}

#[test]
fn shredders_technique_costs_life_only_for_an_enchantment() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let t = hand(&mut g, 0, "Shredder's Technique");
    cast_with(&mut g, t, pick(vec![obj(bears)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40]);
    let anthem = put(&mut g, 1, "Glorious Anthem");
    let t = hand(&mut g, 0, "Shredder's Technique");
    cast_with(&mut g, t, pick(vec![obj(anthem)]));
    assert_eq!(zone(&g, anthem), Zone::Graveyard);
    assert_eq!(life(&g), vec![38, 40]);
}

#[test]
fn go_ninja_go_blinks_and_hits_with_the_greatest_power() {
    // Damage only: the Dreadmaw's 6 kills a Serra Angel.
    let mut g = game2();
    put(&mut g, 0, "Colossal Dreadmaw");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Go Ninja Go");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    // Both: blink the tapped Bears (it comes back untapped), then 2 damage (the Bears' power).
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let lions = put(&mut g, 1, "Savannah Lions");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Go Ninja Go");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, pick(vec![obj(bears), obj(lions)]));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert!(!g.obj(bears).tapped);
    assert_eq!(zone(&g, lions), Zone::Graveyard);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
}

#[test]
fn go_ninja_go_returns_a_borrowed_creature_to_its_owner() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.objects[bears.0 as usize].controller = 0;
    let c = hand(&mut g, 0, "Go Ninja Go");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.obj(bears).controller, 1, "under its owner's control");
    assert!(named(&g, 0, "Grizzly Bears").is_empty());
}

#[test]
fn temporal_cleansing_the_owner_chooses_at_four_seats() {
    let mut g = multi(4);
    let spare = hand(&mut g, 0, "Temporal Cleansing");
    assert!(g.def_of(spare).mana_ext.convoke);
    // Owned by seat 2, controlled by seat 3: seat 2 decides; seat 0 cast it.
    let anthem = put(&mut g, 2, "Glorious Anthem");
    g.objects[anthem.0 as usize].controller = 3;
    let land = put(&mut g, 2, "Forest");
    let c = hand(&mut g, 0, "Temporal Cleansing");
    act(&mut g, Action::Cast(c));
    let mut who = Vec::new();
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) && offered.is_empty() {
            offered = object_targets(g);
        }
        if let Pending::Decide(q) = g.pending {
            who.push(q);
            if g.legal_actions().contains(&Action::No) {
                return Action::No;
            }
        }
        pick(vec![obj(anthem)])(g)
    });
    assert!(
        offered.contains(&anthem) && !offered.contains(&land),
        "nonland only"
    );
    assert_eq!(who, vec![2], "the owner chooses");
    assert_eq!(
        g.players[2].library[0], anthem,
        "the bottom of the owner's library"
    );
    // Second from the top.
    let bears = put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Temporal Cleansing");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::Decide(_)) && g.legal_actions().contains(&Action::Yes) {
            return Action::Yes;
        }
        pick(vec![obj(bears)])(g)
    });
    let lib = &g.players[3].library;
    assert_eq!(lib[lib.len() - 2], bears);
}

#[test]
fn renet_returns_only_other_nonland_permanents_that_entered_this_turn() {
    let mut g = game2();
    let old = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Serra Angel");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    let r = hand(&mut g, 0, "Renet, Temporal Apprentice");
    cast_with(&mut g, r, first);
    assert_eq!(zone(&g, b), Zone::Hand);
    assert_eq!(zone(&g, r), Zone::Battlefield);
    assert_eq!(zone(&g, land), Zone::Battlefield);
    assert_eq!(zone(&g, old), Zone::Battlefield);
    assert_eq!(zone(&g, theirs), Zone::Battlefield);
}

#[test]
fn thoughtweft_imbuer_pumps_a_lone_attacker_per_kithkin() {
    let mut g = game2();
    put(&mut g, 0, "Thoughtweft Imbuer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Thoughtweft Imbuer"); // a Kithkin too: two Kithkin, two triggers
    declare(&mut g, &[bears]);
    settle(&mut g);
    assert_eq!(g.power(bears), 2 + 2 * 2);
    // Two attackers: no trigger.
    let mut g = game2();
    put(&mut g, 0, "Thoughtweft Imbuer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    declare(&mut g, &[bears, lions]);
    settle(&mut g);
    assert_eq!(g.power(bears), 2);
}
