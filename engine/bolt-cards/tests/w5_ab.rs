//! Cards push 5, lane AB. Scripts in src/scripts/w5_ab.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Seat `q` blocks `attacker` with `blocker` (seat 0 attacks seat 1 with `attacker` first).
fn block_with(g: &mut Game, attacker: ObjId, blocker: ObjId) {
    declare(g, &[attacker]);
    settle(g);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        step(g);
    }
    act(g, Action::Block { blocker, attacker });
    act(g, Action::FinishBlocks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Answers a cipher encode question with `on` (or declines).
fn encode(on: Option<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| match g.decision {
        Some(Decision::LpPbAsk { .. }) => on.map_or(Action::No, Action::Pick),
        _ => first(g),
    }
}

/// Seat 0 attacks seat `q` with `attackers` (unblocked) through combat; every free cast offered
/// is taken, targets and other questions go to `f`. Returns whether a free cast was offered.
fn hit_seat(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) -> bool {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
    let mut free = false;
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::FreeCast(p) => {
                assert_eq!(p, 0, "its controller casts the copy");
                free = true;
                g.legal_actions()
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast(_)))
                    .expect("may cast the copy")
            }
            _ => f(g),
        };
        act(g, a);
    }
    free
}

fn gy(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

#[test]
fn every_lane_w5_ab_card_is_supported() {
    for name in bolt_cards::scripts::W5_AB_SCRIPTED {
        supported(name);
    }
    // Already supported before this lane (keyword-only lines):
    for name in ["Plated Slagwurm", "Midnight Assassin"] {
        supported(name);
    }
    // Parked:
    // Loyal Fire Sage: [needs:other] firebending mana that lasts until end of combat (pools empty at every step change).
    // Ricochet Trap: [needs:cost] alternative {R} cost only if an opponent cast a blue spell this turn; changing a spell's target.
    // Rebel Salvo: [needs:cost][needs:other] affinity for Equipment; "loses indestructible until end of turn".
    // Contraband Livestock: [needs:random] d20 table whose tokens go to the exiled creature's controller.
    // Skalla Wolf: [needs:other] look at five, reveal a green card into hand, rest on the bottom at random.
    // Skanos Dragonheart: [needs:count] greatest power among other Dragons you control and Dragon cards in your graveyard.
    // Enlarge: [needs:other] "It must be blocked this turn if able" on a targeted creature.
    // Axebane Ferox: [needs:cost] Ward—Collect evidence 4.
    // Scalding Viper // Steam Clean: [needs:other] "Whenever an opponent casts a spell with mana value 3 or less" (no MV-capped opponent-cast trigger); omen half untested.
    // Bravado: [needs:count] +1/+1 per OTHER creature you control, "other" relative to the enchanted creature.
    // No More Lies: [needs:other] counter-unless-pays that exiles the countered spell.
    // Demonmail Hauberk: [needs:cost] Equip—Sacrifice a creature.
    // Wickerfolk Thresher: [needs:branch] delirium look at the top: land may go onto the battlefield, else to hand.
    // Myr Custodian: [needs:multiplayer] "each opponent may scry 1".
    // Restoration Specialist: [needs:other] up to one artifact card and up to one enchantment card: overlapping filter slots (an artifact enchantment).
    // Ingenious Mastery: [needs:choice] opponent creates Treasures and scries; X-or-alternative-cost branch.
    // Wizard's Rockets: [needs:other] "{X}, {T}, Sacrifice: Add X mana in any combination of colors".
    // Protector of the Crown: [needs:other] all damage dealt to you is dealt to this creature instead.
    // Secrets of the Golden City: [needs:branch] ascend, then draw three instead of two with the city's blessing.
    // Death-Priest of Myrkul: [needs:other] three-subtype lord plus "if a creature died this turn, you may pay {1}" end-step trigger.
    // Kraken's Eye: [needs:other] "Whenever a player casts a blue spell" (only YouCastColor exists).
    // Atraxa's Skitterfang: [needs:counters] remove an oil counter; reflexive keyword of your choice.
    // Primal Adversary: [needs:count] pay {1}{G} any number of times, then that many counters and lands.
    // Bind: [needs:other] counter target activated ability.
    // See Beyond: [needs:other] shuffle a card from your hand into your library.
    // Fortune Thief: [needs:other] life can't go below 1; morph.
    // The Belligerent: [needs:zone-cast] play lands and cast spells from the top of your library this turn.
    // _____ Goblin: [needs:other] name stickers.
    // Pyxis of Pandemonium: [needs:other] face-down exiled piles per player, later put onto the battlefield.
    // Nissa's Triumph: [needs:branch] up to two basic Forests, or three lands if you control a Nissa.
    // Argentum Masticore: [needs:branch] discard-or-sacrifice upkeep with reflexive MV-compared destroy.
    // Sliversmith: [needs:token=1/1 colorless Sliver artifact creature token named Metallic Sliver]
    // Blight Herder: [needs:other] cast trigger moving opponents' exiled cards; Scion tokens.
    // Garruk, Caller of Beasts: [needs:other] reveal five, creatures to hand, rest bottom in any order; emblem.
    // Treefolk Harbinger: [needs:other] search for a Treefolk or Forest card and put it on top.
    // Oath of Liliana: [needs:other] end-step condition "if a planeswalker entered under your control this turn".
    // Heart of Ramos: [needs:other] sacrifice-for-mana ability beside a {T} mana ability (needs no tap).
    // Wicked Visitor: [needs:other] "Whenever an enchantment you control is put into a graveyard from the battlefield".
    // Reenact the Crime: [needs:copy] copy a card put into a graveyard this turn and cast the copy.
    // Anoint with Affliction: [needs:branch] exile if MV 3 or less, or if its controller has three poison counters.
    // Curse of Shaken Faith: [needs:other] enchant player; casts other than the first each turn or copies.
    // Guardian of Tazeem: [needs:branch] landfall tap, plus doesn't-untap if that land is an Island.
    // Predatory Hunger: [needs:other] "Whenever an opponent casts a creature spell" counter on the enchanted creature.
    // Adéwalé, Breaker of Chains: [needs:other] reveal six for an Assassin, Pirate or Vehicle; Vehicle-damage trigger.
    // The Rack: [needs:choice] choose an opponent as it enters.
    // Jadzi, Oracle of Arcavios // Journey to the Oracle: [needs:other] magecraft cast-revealed-for-{1}; MDFC.
    // Ice-Fang Coatl: [needs:other] deathtouch while you control three other snow permanents.
    // Undercellar Sweep: [needs:multiplayer] initiative, "a player you're attacking has the initiative".
    // Goblin Assassin: [needs:random] each player flips a coin.
    // Nimble Brigand: [needs:other] can't be blocked if you've committed a crime this turn.
    // Priority Boarding: [needs:random] die-roll-triggered reveal compared to the result.
    // Spy Network: [needs:other] look at a hand, a top card and face-down creatures; reorder your top four.
    // Choice of Damnations: [needs:choice] opponent chooses a number.
    // Tyrant's Choice: [needs:other] will of the council death-or-torture vote.
    // Dwarven Scorcher: [needs:choice] damage unless the creature's controller takes 2.
    // Dire Flail // Dire Blunderbuss: [needs:other] craft with artifact.
    // Umbilicus: [needs:other] each player's upkeep: pay 2 life or return a permanent they control.
    // Aether Membrane: [needs:other] bounce the blocked creature at end of combat.
    // Harvestrite Host: [needs:other] "this or another Rabbit you control enters" with a second-resolution draw.
    // Distorting Lens: [needs:choice] color of your choice.
    // Ascendant Evincar: [needs:other] all other black creatures +1/+1, all nonblack -1/-1 (color scopes).
    // That Which Was Taken: [needs:counters] divinity counters granting indestructible.
    // Ogre Chitterlord: [needs:branch] each Rat +2/+0 if you control five or more Rats.
    // Brackish Blunder: [needs:branch] Map token if the bounced creature was tapped.
    // Inferno Hellion: [needs:other] shuffle into library if it attacked or blocked this turn.
    // Mark of Sakiko: [needs:other] combat damage as {G} that doesn't empty.
    // Psychic Puppetry: [needs:other] splice onto Arcane.
    // Hollow Marauder: [needs:cost][needs:multiplayer] cost per creature card in graveyard; any number of target opponents discard.
    // Horned Sliver: [needs:other] "All Sliver creatures" misses changelings.
    // Iron Fist, Hero for Hire: [needs:keyword-trigger] power-up; 5 damage divided among up to five targets.
    // Nissa Revane: [needs:other] search for a card named Nissa's Chosen; gain 2 per Elf.
    // Aphelia, Viper Whisperer: [needs:other] Gorgon/Snake combat-damage delayed trigger.
    // Vantress Gargoyle: [needs:other] attack and block restrictions by graveyard and hand sizes.
    // Kefnet's Last Word: [needs:other] lands don't untap during your next untap step.
    // Thing in the Ice // Awoken Horror: [needs:counters] ice counters removed per instant/sorcery, then transform.
    // Goblin Javelineer: [needs:other] "target creature blocking it".
    // Vitaspore Thallid: [needs:counters] remove three spore counters cost.
    // Aeve, Progenitor Ooze: [needs:other] storm on a creature; not legendary if a token.
    // Tolsimir, Midnight's Light: [needs:token=Voja Fenstalker, a legendary 5/5 green and white Wolf creature token with trample]
    // Three Bowls of Porridge: [needs:other] modes that haven't been chosen.
    // Chandra's Firemaw: [needs:other] search library and/or graveyard for a named card.
    // Dimir Machinations: [needs:other] exile any number of the top three and reorder; transmute.
    // Yavimaya Steelcrusher: [needs:keyword-trigger] enlist.
    // Smoky Lounge // Misty Salon: [needs:other] Rooms.
    // Genku, Future Shaper: [needs:other] token modes not chosen this turn.
    // Skullcrack: [needs:other] players can't gain life and damage can't be prevented this turn.
    // Alpine Guide: [needs:other] leaves-the-battlefield "sacrifice a Mountain".
    // Orochi Leafcaller: [needs:other] {G}: Add one mana of any color (filter mana ability).
    // Emergency Weld: [needs:other] target artifact or creature card in your graveyard.
    // Vernal Bloom: [needs:other] every Forest adds an additional {G}.
    // Goblin Goliath: [needs:other] double damage to opponents this turn.
    // Akki Ronin: [needs:other] a Samurai or Warrior attacks alone.
    // Dutiful Knowledge Seeker: [needs:other] cards put into a library from anywhere.
    // Track Down: [needs:branch] reveal the top, draw if creature or land.
    // Forbidden Friendship: [needs:token=1/1 red Dinosaur creature token with haste]
    // Match the Odds: [needs:count] counters on the new token per creature your opponents control.
    // Ahn-Crop Crasher: [needs:keyword-trigger] exert with a reflexive target.
    // Starseer Mentor: [needs:other] "if you gained or lost life this turn"; sacrifice-or-discard choice.
    // Behold the Unspeakable // Vision of the Unspeakable: [needs:other] Saga that returns transformed.
    // Cryptic Coat: [needs:other] cloak.
    // Chandra's Regulator: [needs:copy] copy a loyalty ability.
    // Veteran Soldier: [needs:other] Background granting a per-opponent attack trigger.
    // Jinxed Idol: [needs:other] target opponent gains control of it.
    // Skybind: [needs:other] nonenchantment permanent filter; flicker until next end step.
    // Avabruck Caretaker // Hollowhenge Huntmaster: [needs:other] daybound.
    // Central Elevator // Promising Stairs: [needs:other] Rooms.
    // Adventure Awaits: [needs:branch] draw if you didn't take a creature.
    // Gideon's Avenger: [needs:other] opponent-creature-becomes-tapped hook skips attack declarations.
    // Blades of Velis Vel: [needs:other] gain all creature types.
    // Feywild Visitor: [needs:other] Background grant.
    // Sosuke's Summons: [needs:zone-cast] graveyard trigger returning the card to hand.
    // Edifice of Authority: [needs:counters] brick-counter condition.
    // Thran Turbine: [needs:other] mana that can't be spent on spells.
    // Fall of the Impostor: [needs:choice] exile a creature with the greatest power (a tie is a choice).
    // Grand Master of Flowers: [needs:other] creature while seven loyalty.
    // Life's Finale: [needs:other] search an opponent's library for creature cards.
    // Ashnod's Intervention: [needs:other] granted dies-or-exiled return trigger.
    // Edward Kenway: [needs:other] Treasure per tapped Assassin/Pirate/Vehicle; play from opponent's library.
    // Recoil: [needs:other] "Then that player discards a card" (the bounced permanent's owner).
    // Machine Over Matter: [needs:cost] {1} less if you control an artifact creature.
    // Jolrael, Voice of Zhalfir: [needs:count] land becomes X/X Bird, X cards in hand.
    // Shared Triumph: [needs:choice] creatures of the chosen type, everyone's.
    // Mysterious Egg: [needs:other] mutate.
    // Gamma Grotesque: [needs:keyword-trigger] power-up.
    // Amazing Alliance: [needs:count] gain life per attacking legendary creature.
    // Hurkyl's Final Meditation: [needs:other] end the turn.
    // Akawalli, the Seething Tower: [needs:other] descend.
    // Vector Asp: [needs:other] self-granted infect.
    // Vengeful Pharaoh: [needs:other] graveyard trigger putting itself on top.
    // Disciple of Deceit: [needs:other] search for a card with the discarded card's mana value.
    // Fight or Flight: [needs:choice] separate into two piles.
    // Fear of Isolation: [needs:cost] additional cost: return a permanent you control.
    // Rangers of Ithilien: [needs:other] GainControlWhileSource isn't rechecked after the source dies to state-based actions (control returns only at the next continuous-effects pass; Roil Elemental shares it).
    // Nantuko Elder: [needs:other] "{T}: Add {C}{G}" on a creature: the two-mana source (paid_mana) ignores summoning sickness.
}

#[test]
fn shuko_equips_for_free() {
    let mut g = game_with(2, 0);
    let shuko = put(&mut g, 0, "Shuko");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(shuko, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 3);
}

#[test]
fn nikko_onna_destroys_an_enchantment_and_returns_on_a_spirit_spell() {
    let mut g = game_with(2, 10);
    let ench = put(&mut g, 1, "Contemplation");
    let a = hand(&mut g, 0, "Nikko-Onna");
    cast_with(&mut g, a, pick(vec![Target::Object(ench)]));
    assert_eq!(g.obj(ench).zone, Zone::Graveyard);
    let b = hand(&mut g, 0, "Nikko-Onna");
    cast_with(&mut g, b, yes_or_first);
    assert_eq!(g.obj(a).zone, Zone::Hand, "a Spirit spell: may return");
    let c = hand(&mut g, 0, "Nikko-Onna");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(g.obj(b).zone, Zone::Battlefield, "declined");
}

#[test]
fn akrasan_squire_exalts_a_lone_attacker() {
    let mut g = game2();
    put(&mut g, 0, "Akrasan Squire");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bears]);
    assert_eq!(life(&g)[1], 37);
}

#[test]
fn consign_bounces_and_oblivion_is_aftermath_at_a_far_seat() {
    let mut g = game_n(4);
    let ring = put(&mut g, 2, "Sol Ring");
    let c = hand(&mut g, 0, "Consign // Oblivion");
    cast_with(&mut g, c, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    hand(&mut g, 2, "Grizzly Bears");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let cast = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastOmen(x) | Action::CastFromGraveyard(x) if *x == c))
        .expect("aftermath from the graveyard");
    act(&mut g, cast);
    run(&mut g, pick(vec![Target::Player(2)]));
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![before[0], before[1], before[2] - 2, before[3]]);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn midnight_recovery_returns_a_creature_card_and_ciphers() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Midnight Recovery");
    act(&mut g, Action::Cast(m));
    run(&mut g, |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Object(dead)),
        _ => encode(Some(elf))(g),
    });
    assert_eq!(g.obj(dead).zone, Zone::Hand);
    assert_eq!(g.obj(m).zone, Zone::Exile, "encoded");
}

#[test]
fn midnight_recovery_cipher_copy_on_a_hit_at_a_far_seat() {
    let mut g = multi(4);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    let later = graveyard(&mut g, 0, "Serra Angel");
    let m = hand(&mut g, 0, "Midnight Recovery");
    act(&mut g, Action::Cast(m));
    run(&mut g, |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Object(dead)),
        _ => encode(Some(elf))(g),
    });
    assert_eq!(g.obj(m).zone, Zone::Exile, "encoded");
    let free = hit_seat(&mut g, &[elf], 2, |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Object(later)),
        _ => yes_or_first(g),
    });
    assert!(free, "the hit on seat 2 offers the copy");
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(g.obj(later).zone, Zone::Hand, "the copy returned it");
}

#[test]
fn season_of_renewal_returns_both() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let ench = graveyard(&mut g, 0, "Contemplation");
    let s = hand(&mut g, 0, "Season of Renewal");
    act(&mut g, Action::CastModal(s, 2));
    run(&mut g, pick(vec![Target::Object(bears), Target::Object(ench)]));
    assert_eq!((g.obj(bears).zone, g.obj(ench).zone), (Zone::Hand, Zone::Hand));
}

#[test]
fn spellgorger_weird_grows_on_noncreature_spells() {
    let mut g = game2();
    let w = put(&mut g, 0, "Spellgorger Weird");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.obj(w).counters, 1);
}

#[test]
fn spore_swarm_makes_three_saprolings() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Spore Swarm");
    cast_with(&mut g, s, first);
    let t = tokens(&g, 0, "Saproling");
    assert_eq!(t.len(), 3);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (1, 1));
}

#[test]
fn lost_leonin_deals_poison() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lost Leonin");
    attack(&mut g, &[l]);
    assert_eq!(g.players[1].poison, 2);
    assert_eq!(life(&g)[1], 40);
}

#[test]
fn jewel_eyed_cobra_leaves_a_treasure() {
    let mut g = game2();
    let c = put(&mut g, 0, "Jewel-Eyed Cobra");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Object(c)]));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn hidden_footblade_attaches_with_first_strike_and_haste() {
    let mut g = game2();
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    let f = hand(&mut g, 0, "Hidden Footblade");
    cast_with(&mut g, f, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 3);
    let k = g.keywords(bears);
    assert!(k.has(Keywords::HASTE) && k.has(Keywords::FIRST_STRIKE));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(bears).has(Keywords::FIRST_STRIKE));
    assert!(g.keywords(bears).has(Keywords::HASTE));
}

#[test]
fn aether_figment_kicked_enters_with_counters_and_is_unblockable() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Aether Figment");
    act(&mut g, Action::CastKicked(f));
    settle(&mut g);
    assert_eq!(g.obj(f).counters, 2);
    assert!(g.keywords(f).has(Keywords::UNBLOCKABLE));
    let f2 = hand(&mut g, 0, "Aether Figment");
    cast_with(&mut g, f2, first);
    assert_eq!(g.obj(f2).counters, 0);
}

#[test]
fn imposing_sovereign_taps_a_far_opponents_creature() {
    let mut g = game_n(4);
    put(&mut g, 0, "Imposing Sovereign");
    let mine = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, mine, first);
    assert!(!g.obj(mine).tapped);
    let theirs = hand(&mut g, 2, "Grizzly Bears");
    turn_of(&mut g, 5, 2);
    cast_with(&mut g, theirs, first);
    assert!(g.obj(theirs).tapped);
}

#[test]
fn phantom_warrior_cant_be_blocked() {
    let mut g = game2();
    let p = put(&mut g, 0, "Phantom Warrior");
    assert!(g.keywords(p).has(Keywords::UNBLOCKABLE));
}

#[test]
fn archivist_draws() {
    let mut g = game2();
    let a = put(&mut g, 0, "Archivist");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn insatiable_gorgers_madness_and_must_attack() {
    let mut g = game2();
    let ig = hand(&mut g, 0, "Insatiable Gorgers");
    let thrill = hand(&mut g, 0, "Thrill of Possibility");
    act(&mut g, Action::CastWith(thrill, ig));
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
    act(&mut g, Action::CastAlternative(ig));
    settle(&mut g);
    assert_eq!(g.obj(ig).zone, Zone::Battlefield);
    assert!(g.def_of(ig).must_attack);
}

#[test]
fn recollect_returns_any_card() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Lightning Bolt");
    let r = hand(&mut g, 0, "Recollect");
    cast_with(&mut g, r, pick(vec![Target::Object(c)]));
    assert_eq!(g.obj(c).zone, Zone::Hand);
}

#[test]
fn swift_response_only_hits_tapped_creatures() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    g.objects[b.0 as usize].tapped = true;
    let s = hand(&mut g, 0, "Swift Response");
    act(&mut g, Action::Cast(s));
    let t = object_targets(&g);
    assert!(t.contains(&b) && !t.contains(&a));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn claustrophobia_taps_and_locks() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Claustrophobia");
    cast_with(&mut g, c, pick(vec![Target::Object(a)]));
    assert!(g.obj(a).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(a).tapped, "doesn't untap");
}

#[test]
fn last_thoughts_draws_and_ciphers() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let l = hand(&mut g, 0, "Last Thoughts");
    let n = hand_len(&g, 0);
    cast_with(&mut g, l, encode(Some(elf)));
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.obj(l).zone, Zone::Exile);
}

#[test]
fn last_thoughts_cipher_copy_on_a_hit_at_a_far_seat() {
    let mut g = multi(4);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let l = hand(&mut g, 0, "Last Thoughts");
    cast_with(&mut g, l, encode(Some(elf)));
    assert_eq!(g.obj(l).zone, Zone::Exile);
    let n = hand_len(&g, 0);
    let free = hit_seat(&mut g, &[elf], 2, yes_or_first);
    assert!(free, "the hit on seat 2 offers the copy");
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(hand_len(&g, 0), n + 1, "the copy drew");
}

#[test]
fn logic_knot_counters_unless_x_is_paid() {
    let mut g = game_n(4);
    let b = bolt_at(&mut g, 2);
    let k = hand(&mut g, 0, "Logic Knot");
    act(&mut g, Action::CastX(k, 20));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 40, 40], "countered");
}

#[test]
fn remember_the_fallen_returns_both() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let r = hand(&mut g, 0, "Remember the Fallen");
    act(&mut g, Action::CastModal(r, 2));
    run(&mut g, pick(vec![Target::Object(bears), Target::Object(ring)]));
    assert_eq!((g.obj(bears).zone, g.obj(ring).zone), (Zone::Hand, Zone::Hand));
}

#[test]
fn doublecast_copies_the_next_instant() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Doublecast");
    cast_with(&mut g, d, first);
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 34);
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 31, "only the next one");
}

#[test]
fn pause_for_reflection_prevents_combat_damage() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let p = hand(&mut g, 0, "Pause for Reflection");
    cast_with(&mut g, p, first);
    attack(&mut g, &[bears]);
    assert_eq!(life(&g)[1], 40);
}

#[test]
fn millstone_mills_a_far_player() {
    let mut g = game_n(4);
    let m = put(&mut g, 0, "Millstone");
    let before: Vec<usize> = (0..4).map(|p| gy(&g, p)).collect();
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![Target::Player(2)]));
    let after: Vec<usize> = (0..4).map(|p| gy(&g, p)).collect();
    assert_eq!(after, vec![before[0], before[1], before[2] + 2, before[3]]);
}

#[test]
fn fortuitous_find_returns_an_artifact() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let f = hand(&mut g, 0, "Fortuitous Find");
    act(&mut g, Action::CastModal(f, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
}

#[test]
fn colossal_collision_bites_and_landcycles() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Colossal Collision");
    cast_with(
        &mut g,
        c,
        pick(vec![Target::Object(bears), Target::Object(angel)]),
    );
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(g.obj(angel).damage, 3);
    assert_eq!(g.obj(bears).damage, 0, "one-sided");
    let c = hand(&mut g, 0, "Colossal Collision");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((g.obj(c).zone, hand_len(&g, 0)), (Zone::Graveyard, n));
}

#[test]
fn accelerate_hastes_and_draws() {
    let mut g = game2();
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    let a = hand(&mut g, 0, "Accelerate");
    let n = hand_len(&g, 0);
    cast_with(&mut g, a, pick(vec![Target::Object(bears)]));
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn battle_rage_blessing_grants_deathtouch_and_indestructible() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Battle-Rage Blessing");
    cast_with(&mut g, b, pick(vec![Target::Object(bears)]));
    let k = g.keywords(bears);
    assert!(k.has(Keywords::DEATHTOUCH) && k.has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn spare_supplies_enters_tapped_draws_and_cashes_in() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Spare Supplies");
    let n = hand_len(&g, 0);
    cast_with(&mut g, s, first);
    assert!(g.obj(s).tapped);
    assert_eq!(hand_len(&g, 0), n);
    let s2 = put(&mut g, 0, "Spare Supplies");
    act(&mut g, Action::Activate(s2, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(s2).zone, Zone::Graveyard);
}

#[test]
fn bastion_inventor_improvises() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Island");
    for _ in 0..5 {
        put(&mut g, 0, "Shuko");
    }
    let b = hand(&mut g, 0, "Bastion Inventor");
    assert!(g.legal_actions().contains(&Action::Cast(b)));
    cast_with(&mut g, b, first);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert!(g.keywords(b).has(Keywords::HEXPROOF));
}

#[test]
fn black_poplar_shaman_regenerates_only_treefolk() {
    let mut g = game2();
    let shaman = put(&mut g, 0, "Black Poplar Shaman");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(shaman, 0));
    let t = object_targets(&g);
    assert!(t.contains(&shaman) && !t.contains(&bears), "a Treefolk only");
    run(&mut g, pick(vec![Target::Object(shaman)]));
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Object(shaman)]));
    assert_eq!(g.obj(shaman).zone, Zone::Battlefield, "regenerated");
}

#[test]
fn skywhalers_shot_destroys_power_three_or_more_and_scries() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let s = hand(&mut g, 0, "Skywhaler's Shot");
    act(&mut g, Action::Cast(s));
    let t = object_targets(&g);
    assert!(t.contains(&angel) && !t.contains(&bears));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
}

#[test]
fn thoughtrender_lamia_each_opponent_discards() {
    let mut g = game_n(4);
    for p in 1..4 {
        hand(&mut g, p, "Grizzly Bears");
    }
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let l = hand(&mut g, 0, "Thoughtrender Lamia");
    cast_with(&mut g, l, first);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(
        after,
        vec![before[0], before[1] - 1, before[2] - 1, before[3] - 1]
    );
    let c = hand(&mut g, 0, "Claustrophobia");
    let bears = put(&mut g, 2, "Grizzly Bears");
    hand(&mut g, 2, "Grizzly Bears");
    let h2 = hand_len(&g, 2);
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(hand_len(&g, 2), h2 - 1, "another enchantment entering");
}

#[test]
fn dark_bargain_takes_two_and_bins_one() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Dark Bargain");
    let (h, y) = (hand_len(&g, 0), gy(&g, 0));
    cast_with(&mut g, d, first);
    assert_eq!(hand_len(&g, 0), h - 1 + 2);
    assert_eq!(gy(&g, 0), y + 2, "the third card and the spell");
    assert_eq!(life(&g)[0], 38);
}

#[test]
fn marchesa_pays_on_a_crime_and_digs() {
    let mut g = game_n(4);
    put(&mut g, 0, "Marchesa, Dealer of Death");
    let (h, y) = (hand_len(&g, 0), gy(&g, 0));
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Player(2)),
        _ => yes_or_first(g),
    });
    assert_eq!(life(&g)[2], 37);
    assert_eq!(hand_len(&g, 0), h + 1);
    assert_eq!(gy(&g, 0), y + 2, "the Bolt and the other card");
    let b = hand(&mut g, 0, "Lightning Bolt");
    let h = hand_len(&g, 0);
    cast_with(&mut g, b, |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Player(3)),
        _ => no_or_first(g),
    });
    assert_eq!(hand_len(&g, 0), h - 1, "declined to pay");
}

#[test]
fn blade_blizzard_kitsune_ninjutsus_in() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let k = hand(&mut g, 0, "Blade-Blizzard Kitsune");
    declare(&mut g, &[bears]);
    while g.step != Step::DeclareBlockers || !matches!(g.pending, Pending::Priority(0)) {
        step(&mut g);
    }
    act(&mut g, Action::ActivateWith(k, 0, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(g.obj(k).zone, Zone::Battlefield);
    while g.step != Step::Main2 {
        step(&mut g);
    }
    assert_eq!(life(&g)[1], 36, "double strike");
}

#[test]
fn terminal_moraine_fetches_a_basic_tapped() {
    let mut g = game2();
    let m = put(&mut g, 0, "Terminal Moraine");
    on_top(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
    let basics = named(&g, 0, "Forest").len() + named(&g, 0, "Plains").len();
    assert_eq!(basics, 11);
    assert!(g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Forest" || g.def_of(x).name == "Plains")
        .any(|x| g.obj(x).tapped));
}

#[test]
fn kazandu_blademaster_grows_on_allies() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Kazandu Blademaster");
    cast_with(&mut g, k, yes_or_first);
    assert_eq!(g.obj(k).counters, 1, "itself");
    let k2 = hand(&mut g, 0, "Kazandu Blademaster");
    cast_with(&mut g, k2, yes_or_first);
    assert_eq!(g.obj(k).counters, 2, "another Ally");
}

#[test]
fn earthshaker_giant_pumps_the_others() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Earthshaker Giant");
    cast_with(&mut g, e, first);
    assert_eq!(g.power(bears), 5);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    assert_eq!(g.power(e), 6);
}

#[test]
fn natures_way_bites_one_sided() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let n = hand(&mut g, 0, "Nature's Way");
    cast_with(
        &mut g,
        n,
        pick(vec![Target::Object(bears), Target::Object(angel)]),
    );
    assert_eq!((g.obj(angel).damage, g.obj(bears).damage), (2, 0));
    let k = g.keywords(bears);
    assert!(k.has(Keywords::VIGILANCE) && k.has(Keywords::TRAMPLE));
}

#[test]
fn kobold_taskmaster_pumps_other_kobolds() {
    let mut g = game2();
    let a = put(&mut g, 0, "Kobold Taskmaster");
    let b = put(&mut g, 0, "Kobold Taskmaster");
    assert_eq!((g.power(a), g.toughness(a)), (2, 2));
    assert_eq!(g.power(b), 2);
}

#[test]
fn phalanx_leader_heroic_counters_the_team() {
    let mut g = game2();
    let p = put(&mut g, 0, "Phalanx Leader");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Accelerate");
    cast_with(&mut g, a, pick(vec![Target::Object(p)]));
    assert_eq!((g.obj(p).counters, g.obj(bears).counters), (1, 1));
}

#[test]
fn executioners_hood_grants_intimidate() {
    let mut g = game2();
    let h = put(&mut g, 0, "Executioner's Hood");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert!(g.keywords(bears).has(Keywords::INTIMIDATE));
}

#[test]
fn bladed_pinions_grant_flying_and_first_strike() {
    let mut g = game2();
    let h = put(&mut g, 0, "Bladed Pinions");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    let k = g.keywords(bears);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::FIRST_STRIKE));
}

#[test]
fn protective_bubble_unblockable_and_shroud() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Protective Bubble");
    cast_with(&mut g, b, pick(vec![Target::Object(bears)]));
    let k = g.keywords(bears);
    assert!(k.has(Keywords::UNBLOCKABLE) && k.has(Keywords::SHROUD));
}

#[test]
fn copper_longlegs_proliferates() {
    let mut g = game2();
    let c = put(&mut g, 0, "Copper Longlegs");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 1;
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            Action::Pick(bears)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).counters, 2);
}

#[test]
fn mutants_prey_needs_a_counter() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 1;
    let foe = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mutant's Prey");
    act(&mut g, Action::Cast(m));
    let t = object_targets(&g);
    assert!(t.contains(&bears) && !t.contains(&other));
    run(&mut g, pick(vec![Target::Object(bears), Target::Object(foe)]));
    assert_eq!(g.obj(foe).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).damage, 2);
}

#[test]
fn splash_lasher_stuns_and_has_offspring() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let s = hand(&mut g, 0, "Splash Lasher");
    cast_with(&mut g, s, pick(vec![Target::Object(angel)]));
    assert!(g.obj(angel).tapped);
    assert!(g.def_of(s).offspring.is_some());
}

#[test]
fn daughter_of_the_deep_makes_merfolk_and_sneaks_one() {
    let mut g = game2();
    let d = put(&mut g, 0, "Daughter of the Deep");
    // The draw step's card was the first; the Archivist's is the second.
    let a = put(&mut g, 0, "Archivist");
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    let m = tokens(&g, 0, "Merfolk");
    assert_eq!(m.len(), 1);
    act(&mut g, Action::Activate(d, 0));
    run(&mut g, pick(vec![Target::Object(m[0])]));
    assert!(g.keywords(m[0]).has(Keywords::UNBLOCKABLE));
}

#[test]
fn hive_stirrings_makes_two_colorless_slivers() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Hive Stirrings");
    cast_with(&mut g, h, first);
    let t = tokens(&g, 0, "Sliver");
    assert_eq!(t.len(), 2);
    assert_eq!(g.def_of(t[0]).colors, [false; 5]);
}

#[test]
fn mad_ratter_makes_two_rats_on_the_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Mad Ratter");
    let a = put(&mut g, 0, "Archivist");
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(
        tokens(&g, 0, "Rat").len(),
        2,
        "the draw step's card, then this one"
    );
}

#[test]
fn expose_evil_taps_two_and_investigates() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let b = put(&mut g, 1, "Grizzly Bears");
    let e = hand(&mut g, 0, "Expose Evil");
    cast_with(&mut g, e, pick(vec![Target::Object(a), Target::Object(b)]));
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn dauthi_trapper_grants_shadow() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dauthi Trapper");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(d, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert!(g.keywords(bears).has(Keywords::SHADOW));
}

#[test]
fn empyrial_armor_scales_with_your_hand() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Empyrial Armor");
    cast_with(&mut g, e, pick(vec![Target::Object(bears)]));
    let n = hand_len(&g, 0) as i32;
    assert_eq!(g.power(bears), 2 + n);
    hand(&mut g, 0, "Lightning Bolt");
    assert_eq!(g.power(bears), 3 + n);
}

#[test]
fn out_cold_stuns_two_and_investigates() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let b = put(&mut g, 1, "Grizzly Bears");
    let o = hand(&mut g, 0, "Out Cold");
    cast_with(&mut g, o, pick(vec![Target::Object(a), Target::Object(b)]));
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(a).tapped, "the stun counter kept it tapped");
}

#[test]
fn archaeomender_returns_an_artifact_card() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let a = hand(&mut g, 0, "Archaeomender");
    cast_with(&mut g, a, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
}

#[test]
fn jayemdae_tome_draws() {
    let mut g = game2();
    let t = put(&mut g, 0, "Jayemdae Tome");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn tramway_station_and_azorius_cluestone_cash_in() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tramway Station");
    let c = put(&mut g, 0, "Azorius Cluestone");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 2);
    assert_eq!((g.obj(t).zone, g.obj(c).zone), (Zone::Graveyard, Zone::Graveyard));
    let t2 = hand(&mut g, 0, "Tramway Station");
    act(&mut g, Action::PlayLand(t2));
    settle(&mut g);
    assert!(g.obj(t2).tapped);
}

#[test]
fn conviction_and_shimmering_wings_return_to_hand() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Conviction");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 5));
    let w = hand(&mut g, 0, "Shimmering Wings");
    cast_with(&mut g, w, pick(vec![Target::Object(bears)]));
    assert!(g.keywords(bears).has(Keywords::FLYING));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!((g.obj(c).zone, g.obj(w).zone), (Zone::Hand, Zone::Hand));
    assert_eq!(g.power(bears), 2);
}

#[test]
fn recruitment_officer_finds_a_small_creature() {
    let mut g = game2();
    let r = put(&mut g, 0, "Recruitment Officer");
    let elf = on_top(&mut g, 0, "Llanowar Elves");
    let angel = on_top(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(r, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(angel)), "mana value 5");
        if l.contains(&Action::Pick(elf)) {
            Action::Pick(elf)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(elf).zone, Zone::Hand);
    assert_eq!(g.obj(angel).zone, Zone::Library);
}

#[test]
fn diamond_lion_discards_the_hand_for_three_mana() {
    let mut g = game_with(2, 0);
    let l = put(&mut g, 0, "Diamond Lion");
    hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Mode(4)))
            .unwrap_or(l[0])
    });
    assert_eq!(hand_len(&g, 0), 0);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
}

#[test]
fn pledge_of_unity_counters_and_life() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let p = hand(&mut g, 0, "Pledge of Unity");
    cast_with(&mut g, p, first);
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 1));
    assert_eq!(life(&g)[0], 42);
}

#[test]
fn bountiful_harvest_counts_lands() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Bountiful Harvest");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g)[0], 65);
}

#[test]
fn seismic_strike_counts_mountains() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let s = hand(&mut g, 0, "Seismic Strike");
    cast_with(&mut g, s, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard, "5 damage");
}

#[test]
fn battle_squadron_counts_your_creatures() {
    let mut g = game2();
    let b = put(&mut g, 0, "Battle Squadron");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(b), g.toughness(b)), (2, 2));
}

#[test]
fn pestilence_rats_counts_every_other_rat() {
    let mut g = game2();
    let r = put(&mut g, 0, "Pestilence Rats");
    put(&mut g, 1, "Pestilence Rats");
    assert_eq!((g.power(r), g.toughness(r)), (1, 3));
}

#[test]
fn armored_armadillo_pumps_by_toughness() {
    let mut g = game2();
    let a = put(&mut g, 0, "Armored Armadillo");
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(g.power(a), 4);
}

#[test]
fn beastbond_outcaster_draws_with_a_big_creature_and_plots() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Beastbond Outcaster");
    let n = hand_len(&g, 0);
    cast_with(&mut g, b, first);
    assert_eq!(hand_len(&g, 0), n - 1, "no 4-power creature");
    put(&mut g, 0, "Serra Angel");
    let b2 = hand(&mut g, 0, "Beastbond Outcaster");
    let n = hand_len(&g, 0);
    cast_with(&mut g, b2, first);
    assert_eq!(hand_len(&g, 0), n);
    let b3 = hand(&mut g, 0, "Beastbond Outcaster");
    act(&mut g, Action::Activate(b3, 0));
    settle(&mut g);
    assert_eq!(g.obj(b3).zone, Zone::Exile, "plotted");
}

#[test]
fn mind_games_taps_and_buys_back() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let m = hand(&mut g, 0, "Mind Games");
    act(&mut g, Action::CastKicked(m));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert!(g.obj(angel).tapped);
    assert_eq!(g.obj(m).zone, Zone::Hand, "bought back");
}

#[test]
fn forked_bolt_splits_between_far_seats() {
    let mut g = game_n(4);
    let f = hand(&mut g, 0, "Forked Bolt");
    act(&mut g, Action::Cast(f));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for t in [Target::Player(2), Target::Player(3)] {
            if l.contains(&Action::Target(t)) {
                return Action::Target(t);
            }
        }
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Amount(1)))
            .unwrap_or(l[0])
    });
    assert_eq!(life(&g), vec![40, 40, 39, 39]);
}

#[test]
fn cloister_gargoyle_ventures() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cloister Gargoyle");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(g.power(c), 0, "no dungeon completed");
    assert!(!g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn mephitic_vapors_shrinks_everything_at_four_seats() {
    let mut g = game_n(4);
    let elves: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Llanowar Elves")).collect();
    let m = hand(&mut g, 0, "Mephitic Vapors");
    cast_with(&mut g, m, first);
    for e in elves {
        assert_eq!(g.obj(e).zone, Zone::Graveyard);
    }
}

#[test]
fn choose_your_weapon_both_modes() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Choose Your Weapon");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Choose Your Weapon");
    act(&mut g, Action::CastModal(c, 1));
    assert!(!object_targets(&g).contains(&bears), "flying only");
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
}

#[test]
fn ghitu_encampment_becomes_a_first_striker() {
    let mut g = game2();
    let l = put(&mut g, 0, "Ghitu Encampment");
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert!(g.types_of(l).creature && g.types_of(l).land);
    assert_eq!((g.power(l), g.toughness(l)), (2, 1));
    assert!(g.keywords(l).has(Keywords::FIRST_STRIKE));
}

#[test]
fn radioactive_man_halves_a_far_player() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Radioactive Man");
    attack_seat(&mut g, &[r], 2);
    assert_eq!(
        life(&g),
        vec![40, 40, 18, 40],
        "40 - 3 = 37, then half rounded up (19)"
    );
}

#[test]
fn mantle_of_the_wolf_leaves_two_wolves() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mantle of the Wolf");
    cast_with(&mut g, m, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 6);
    let b = hand(&mut g, 0, "Swift Response");
    g.objects[bears.0 as usize].tapped = true;
    cast_with(&mut g, b, pick(vec![Target::Object(bears)]));
    let w = tokens(&g, 0, "Wolf");
    assert_eq!(w.len(), 2);
    assert!(g.def_of(w[0]).colors[4]);
}

#[test]
fn bitter_chill_locks_then_pays_to_draw() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Bitter Chill");
    cast_with(&mut g, c, pick(vec![Target::Object(angel)]));
    assert!(g.obj(angel).tapped);
    let n = hand_len(&g, 0);
    let s = hand(&mut g, 0, "Swift Response");
    cast_with(&mut g, s, |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Object(angel)),
        _ => yes_or_first(g),
    });
    assert_eq!(hand_len(&g, 0), n + 1, "paid, scried, drew");
}

#[test]
fn neverwinter_dryad_fetches_a_basic_forest_tapped() {
    let mut g = game2();
    let d = put(&mut g, 0, "Neverwinter Dryad");
    let f = on_top(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
    assert!(g.obj(f).tapped);
}

#[test]
fn cinder_pyromancer_pings_a_far_player_and_untaps_on_red() {
    let mut g = game_n(4);
    let c = put(&mut g, 0, "Cinder Pyromancer");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert!(g.obj(c).tapped);
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Player(2)),
        _ => yes_or_first(g),
    });
    assert!(!g.obj(c).tapped, "a red spell untapped it");
}

#[test]
fn raiders_spoils_pumps_and_warriors_draw() {
    let mut g = game2();
    put(&mut g, 0, "Raiders' Spoils");
    let w = put(&mut g, 0, "Plasma Jockey");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(bears), 3);
    let n = hand_len(&g, 0);
    declare(&mut g, &[w]);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(life(&g)[0], 39, "paid 1 life");
}

#[test]
fn raiders_spoils_warrior_hitting_a_far_seat_draws() {
    let mut g = multi(4);
    put(&mut g, 0, "Raiders' Spoils");
    let w = put(&mut g, 0, "Plasma Jockey");
    let p = g.power(w);
    let n = hand_len(&g, 0);
    hit_seat(&mut g, &[w], 2, yes_or_first);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(life(&g), vec![39, 40, 40 - p, 40], "paid 1 life; seat 2 was hit");
}

#[test]
fn murder_investigation_makes_soldiers_by_power() {
    let mut g = game2();
    let angel = put(&mut g, 0, "Serra Angel");
    let m = hand(&mut g, 0, "Murder Investigation");
    cast_with(&mut g, m, pick(vec![Target::Object(angel)]));
    g.objects[angel.0 as usize].tapped = true;
    let s = hand(&mut g, 0, "Swift Response");
    cast_with(&mut g, s, pick(vec![Target::Object(angel)]));
    let t = tokens(&g, 0, "Soldier");
    assert_eq!(t.len(), 4);
    assert!(g.def_of(t[0]).colors[0]);
}

#[test]
fn fleetwheel_cruiser_animates_on_entering() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Fleetwheel Cruiser");
    cast_with(&mut g, f, first);
    assert!(g.types_of(f).creature);
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(f).creature, "until end of turn");
}

#[test]
fn grindclock_mills_a_far_player_by_counters() {
    let mut g = game_n(4);
    let c = put(&mut g, 0, "Grindclock");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    turn_of(&mut g, 7, 0);
    let before: Vec<usize> = (0..4).map(|p| gy(&g, p)).collect();
    act(&mut g, Action::Activate(c, 1));
    run(&mut g, pick(vec![Target::Player(2)]));
    let after: Vec<usize> = (0..4).map(|p| gy(&g, p)).collect();
    assert_eq!(after, vec![before[0], before[1], before[2] + 1, before[3]]);
}

#[test]
fn tel_jilad_stylus_bottoms_your_own_permanent() {
    let mut g = game2();
    let s = put(&mut g, 0, "Tel-Jilad Stylus");
    let mine = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(s, 0));
    let t = object_targets(&g);
    assert!(t.contains(&mine) && !t.contains(&theirs));
    run(&mut g, pick(vec![Target::Object(mine)]));
    assert_eq!(g.obj(mine).zone, Zone::Library);
    assert_eq!(g.players[0].library[0], mine, "the bottom");
}

#[test]
fn primal_order_burns_each_player_by_nonbasics() {
    let mut g = game_n(4);
    put(&mut g, 0, "Primal Order");
    put(&mut g, 2, "Tramway Station");
    put(&mut g, 2, "Terminal Moraine");
    put(&mut g, 1, "Terminal Moraine");
    turn_of(&mut g, 5, 2);
    assert_eq!(life(&g), vec![40, 39, 38, 40]);
}

#[test]
fn twinblade_geist_disturbs_into_an_aura() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let tg = graveyard(&mut g, 0, "Twinblade Geist // Twinblade Invocation");
    let cast = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastFromGraveyard(x) | Action::CastAlternative(x) | Action::CastFromGraveyardAs(x, _) if *x == tg))
        .expect("disturb from the graveyard");
    act(&mut g, cast);
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert!(g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(tg).zone, Zone::Exile);
}

#[test]
fn ajanis_presence_strives() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Llanowar Elves");
    let p = hand(&mut g, 0, "Ajani's Presence");
    act(&mut g, Action::CastModal(p, 1));
    run(&mut g, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!((g.power(a), g.power(b)), (3, 2));
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn bottle_golems_gain_its_last_power() {
    let mut g = game2();
    let b = put(&mut g, 0, "Bottle Golems");
    let s = hand(&mut g, 0, "Swift Response");
    g.objects[b.0 as usize].tapped = true;
    cast_with(&mut g, s, pick(vec![Target::Object(b)]));
    assert_eq!(life(&g)[0], 43);
}

#[test]
fn plague_witch_discards_to_shrink() {
    let mut g = game2();
    let w = put(&mut g, 0, "Plague Witch");
    let elf = put(&mut g, 1, "Llanowar Elves");
    hand(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    let card = hand(&mut g, 0, "Forest");
    act(&mut g, Action::ActivateWith(w, 0, card));
    run(&mut g, pick(vec![Target::Object(elf)]));
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
}

#[test]
fn plasma_jockey_stops_a_blocker_and_blitzes() {
    let mut g = game2();
    let j = hand(&mut g, 0, "Plasma Jockey");
    act(&mut g, Action::CastAlternative(j));
    settle(&mut g);
    assert!(g.keywords(j).has(Keywords::HASTE));
    let elf = put(&mut g, 1, "Llanowar Elves");
    declare(&mut g, &[j]);
    run(&mut g, pick(vec![Target::Object(elf)]));
    assert!(g.keywords(elf).has(Keywords::CANT_BLOCK));
}

#[test]
fn second_wind_taps_and_untaps_the_creature() {
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    let sw = hand(&mut g, 0, "Second Wind");
    cast_with(&mut g, sw, pick(vec![Target::Object(elf)]));
    act(&mut g, Action::Activate(sw, 0));
    settle(&mut g);
    assert!(g.obj(elf).tapped);
    assert!(g.obj(sw).tapped);
}

#[test]
fn taranika_untaps_and_makes_a_4_4() {
    let mut g = game2();
    let t = put(&mut g, 0, "Taranika, Akroan Veteran");
    let elf = put(&mut g, 0, "Llanowar Elves");
    g.objects[elf.0 as usize].tapped = true;
    declare(&mut g, &[t]);
    let targets = object_targets(&g);
    assert!(!targets.contains(&t));
    run(&mut g, pick(vec![Target::Object(elf)]));
    assert!(!g.obj(elf).tapped);
    assert_eq!((g.power(elf), g.toughness(elf)), (4, 4));
    assert!(g.keywords(elf).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn annex_steals_a_land() {
    let mut g = game2();
    let land = put(&mut g, 1, "Tramway Station");
    let a = hand(&mut g, 0, "Annex");
    cast_with(&mut g, a, pick(vec![Target::Object(land)]));
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert_eq!(g.obj(a).attached_to.map(|x| x.0), Some(land));
    assert_eq!(g.obj(land).controller, 0);
}

#[test]
fn twisted_embrace_destroys_and_pumps() {
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let far = put(&mut g, 2, "Serra Angel");
    let te = hand(&mut g, 0, "Twisted Embrace");
    act(&mut g, Action::Cast(te));
    assert!(!object_targets(&g).contains(&far), "enchant yours only");
    run(&mut g, |g: &Game| match g.pending {
        Pending::ChooseTarget(_) if object_targets(g).contains(&bears) => {
            Action::Target(Target::Object(bears))
        }
        Pending::ChooseTarget(_) => Action::Target(Target::Object(far)),
        _ => yes_or_first(g),
    });
    assert_eq!(g.obj(far).zone, Zone::Graveyard);
    assert_eq!(g.power(bears), 3);
}

#[test]
fn viconia_returns_a_random_creature_with_four() {
    let mut g = game2();
    put(&mut g, 0, "Viconia, Drow Apostate");
    let mut dead: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
    turn_of(&mut g, 5, 0);
    assert!(
        dead.iter().all(|&x| g.obj(x).zone == Zone::Graveyard),
        "three: nothing"
    );
    dead.push(graveyard(&mut g, 0, "Llanowar Elves"));
    turn_of(&mut g, 7, 0);
    assert_eq!(dead.iter().filter(|&&x| g.obj(x).zone == Zone::Hand).count(), 1);
}
