//! Cards push 4, lane PC2 (Commander precon cards). Scripts in src/scripts/w4_pc2.rs. Helpers copied from
//! handoff/push4/test_helpers.rs.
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
fn every_lane_w4_pc2_card_is_supported() {
    supported("Alpha Deathclaw");
    supported("Ceaseless Conflict");
    supported("Changing Loyalty");
    supported("Connive // Concoct");
    supported("Dream-Thief's Bandana");
    supported("Drown in Dreams");
    supported("Expansion Algorithm");
    supported("Jolted Awake");
    supported("Kirol, History Buff");
    supported("Mana Bloom");
    supported("Mistveil Plains");
    supported("Pest Rescuer");
    supported("Prismari Pianist");
    supported("Radical Idea");
    supported("Ribtruss Roaster");
    supported("T-45 Power Armor");
    supported("Turntimber Sower");
    supported("Vile Redeemer");
    supported("Witherbloom Command");

    // Waiting for a lane already written (claims kept).
    // Ingenious Prodigy: waits for lane restrict's skulk; the rest is ready.
    // Primary Research: waits for lane cond's CardLeftYourGraveyard; the rest is ready.
    //
    // Parked, from Secrets of Strixhaven (claims released).
    // Abstract Performance: [needs:choice] "An opponent chooses one of those piles": a face-down and a
    //   face-up pile of exiled cards, then a free cast from the other pile.
    // Ao, the Dawn Sky: [needs:choice] "any number of nonland permanent cards with total mana value 4
    //   or less from among" the top seven; [needs:counters] counters on each creature or Vehicle you
    //   control.
    // Augusta, Order Returned: [needs:choice] "each player exiles a card from their graveyard", then a
    //   reflexive trigger with the number of nonland ones.
    // Conspiracy Theorist: [needs:keyword-trigger][needs:zone-cast] "Whenever you discard one or more
    //   nonland cards, you may exile one of them from your graveyard. If you do, you may cast it this
    //   turn."
    // Dirgur Focusmage: [needs:keyword-trigger] "Whenever you cast an instant or sorcery spell with
    //   mana value 5 or greater from your hand": W3cCast has no least mana value.
    // Eiganjo Dynastorian: [needs:choice] Replenish: ReturnAllEnchantmentCardsFromGraveyard leaves
    //   Auras behind instead of letting you choose what they enchant (CR 303.4f).
    // Elusive Otter // Grove's Bounty: [needs:counters] "Distribute X +1/+1 counters among any number
    //   of target creatures": Ability::divide is a printed number only.
    // Excava, the Risen Past: [needs:other] a returned card with a finality counter that is "a 1/1
    //   Spirit creature with flying in addition to its other types".
    // Fateful Tempest: [needs:multiplayer] council's dilemma, past or present, with a number for each.
    // Forum Filibuster: [needs:other] "When you do, return up to one target Aura or Equipment card from
    //   your graveyard to the battlefield attached to that token."
    // Galazeth Prismari: [needs:other] "Artifacts you control have" a mana ability whose mana is only
    //   for instants and sorceries: LpPbGrant has no artifacts and no restriction.
    // Hofri Ghostforge: [needs:copy] the token's "When this token leaves the battlefield, return the
    //   exiled card to its owner's graveyard", linked to the card exiled as it was made.
    // Inspired Skypainter // Maestro's Gift: [needs:keyword-trigger] "whenever one or more creature
    //   tokens you control deal combat damage to a player".
    // Intermediate Chirography: [needs:keyword-trigger] "Whenever you lose life for the first time each
    //   turn"; [needs:count] "if a modified creature died under your control this turn".
    // Killian, Ink Duelist: [needs:cost] "Spells you cast that target a creature cost {2} less":
    //   W3cDSpells has no such spells.
    // Kinetic Ooze: [needs:branch] an enters trigger's X (CR 107.3m): the item's X is 0 there, for
    //   "mana value X or less" and "If X is 5 or more" alike.
    // Leitmotif Composer: [needs:keyword-trigger] "an instant or sorcery spell with mana value 5 or
    //   greater" (as Dirgur Focusmage); [needs:other] "Creatures named Leitmotif Composer can't be
    //   blocked this turn."
    // Lorehold Archivist: [needs:count] "if there are three or more artifact and/or creature cards in
    //   your graveyard" as a trigger's condition.
    // Ominous Harvest: [needs:copy] gravestorm, which lane copy2 has for Follow the Bodies.
    // Pearl-Ear, Imperial Advisor: [needs:keyword-trigger] "Whenever you cast an Aura spell that
    //   targets a modified permanent you control". The affinity is ready (lane D).
    // Primo, the Unbounded: [needs:keyword-trigger] "Whenever one or more creatures you control with
    //   base power 0 deal combat damage to a player", with the damage dealt.
    // Quintorius, Loremaster: [needs:zone-cast] "Choose target card exiled with Quintorius", cast free
    //   this turn, then to the bottom of the library instead of a graveyard.
    // Scriv, the Obligator: [needs:token=contract_aura_white] the Aura token Contract, attached to a
    //   target as it's created, with an attack trigger that branches on who is attacked.
    // Tanazir Quandrix: [needs:other] others' "base power and toughness ... become equal to" the
    //   source's until end of turn.
    // The Goose Mother: [needs:count] an enters trigger's X (as Kinetic Ooze), half of it in Food
    //   tokens; [needs:choice] "you may sacrifice a Food. If you do" (lane p1 has the sacrifice).
    // Unbound Flourishing: [needs:copy] "double the value of X" of a permanent spell; copying an
    //   activated ability with {X} in its cost.
    // Vanguard of the Restless: [needs:keyword-trigger] "Whenever a Spirit you control enters" from the
    //   graveyard. The pump is ready (lane A).
    // Venerable Warsinger: [needs:count] a target limited by the trigger's amount: "mana value X or
    //   less ... where X is the amount of damage".
    // Zimone, All-Questioning: [needs:count] "you control a prime number of lands";
    //   [needs:token=primo_indivisible_0_0_gu]
    //
    // Parked. Some belong to engine lanes now (actcost2: Lazotep Quarry, Sunken Palace, Hostile
    // Desert; acttrig: Brotherhood Scribe, Watchful Radstag, Thoughtbound Phantasm; atktrig:
    // Acquired Mutation, Animal Friend; borrow: Rex, Cyber-Hound; castcost: Elder Deep-Fiend,
    // Marshland Bloodcaster; casttrig: Kozilek's Return, Dogged Detective; cond: Angelic
    // Sell-Sword, Descend upon the Sinful, Ian the Reckless; copy2: March from Velis Vel, Crackling
    // Spellslinger, Follow the Bodies; count2: Jyoti, Moag Ancient, Cataclysmic Prospecting; delay:
    // Predators' Hour; reduce: Pteramander, Rumbleweed; restrict2: Silhana Ledgewalker; reveal:
    // Telling Time; scope: Dune Chanter, Kirri, Talented Sprout, Vihaan, Goldwaker, General's
    // Enforcer, Duskana, the Rage Mother; zonecast2: Amped Raptor, Coram, the Undertaker, Cunning
    // Rhetoric, Eye of Duskmantle).
    //
    // Acquired Mutation: [needs:multiplayer] "Whenever enchanted creature attacks, defending player gets
    //   two rad counters": `When::EnchantedAttacks` doesn't store the player attacked, so with the Aura
    //   on an opponent's creature `Who::DefendingPlayer` names the wrong player, at two seats too.
    // Amped Raptor: [needs:zone-cast] "exile cards from the top of your library until you exile a nonland
    //   card. You may cast that card by paying an amount of {E} equal to its mana value".
    // Angelic Sell-Sword: [needs:token=mercenary_1_1_red_pump] the 1/1 red Mercenary with a pump ability, on
    //   branch core-w4-tokens.
    // Animal Friend: [needs:keyword-trigger][needs:count] a granted "Whenever this creature attacks", with a
    //   counter "for each Aura and Equipment attached to this creature other than Animal Friend".
    // Aradesh, the Founder: [needs:keyword-trigger] "Enlist", and "if it enlisted a creature this combat".
    // Armed with Proof: [needs:other] "Clues you control are Equipment in addition to their other types and
    //   have [a static ability] and equip {2}".
    // Boltbender: [needs:other] "Disguise" (lane facedown); [needs:choice] "you may choose new targets for
    //   any number of other spells and/or abilities".
    // Brotherhood Scribe: [needs:keyword-trigger] "Whenever you get one or more {E} during your turn".
    // Cataclysmic Prospecting: [needs:count] "For each mana from a Desert spent to cast this spell".
    // Coram, the Undertaker: [needs:zone-cast][needs:count] "play a land and cast a spell from among cards in
    //   graveyards that were put there from libraries this turn"; "the greatest power among creature
    //   cards in all graveyards".
    // Crackling Spellslinger: [needs:copy] "the next instant or sorcery spell you cast this turn has storm":
    //   `Effect::CopyNextInstantOrSorceryThisTurn` triggers without the number of spells cast before.
    // Cunning Rhetoric: [needs:multiplayer][needs:zone-cast] "Whenever an opponent attacks you and/or one or
    //   more planeswalkers you control", once per combat, about that player; their top card is playable
    //   "for as long as it remains exiled" with mana of any color.
    // Dead Before Sunrise: [needs:other] "outlaw creatures you control get +1/+0 and gain" an activated
    //   ability until end of turn.
    // Descend upon the Sinful: [needs:branch] "Create a 4/4 white Angel ... if there are four or more card
    //   types among cards in your graveyard" as it resolves (delirium is only a `StaticCondition`).
    // Dogged Detective: [needs:keyword-trigger] "Whenever an opponent draws their second card each turn",
    //   from the graveyard; [needs:choice] surveil 2: the kept cards' order.
    // Dune Chanter: [needs:other] "Lands you control and land cards you own that aren't on the battlefield are
    //   Deserts"; [needs:count] "1 life for each land card milled this way".
    // Duskana, the Rage Mother: [needs:count][needs:keyword-trigger] creatures "with base power and
    //   toughness 2/2", counted and as attackers.
    // Elder Deep-Fiend: [needs:cost] "Emerge {5}{U}{U}".
    // Expert-Level Safe: [needs:choice] "You and target opponent each secretly choose 1, 2, or 3";
    //   [needs:other] cards exiled face down with it, put "into their owners' hands".
    // Eye of Duskmantle: [needs:zone-cast] "cards in your graveyard you've surveilled this turn", paying life
    //   rather than the mana cost.
    // Felix Five-Boots: [needs:keyword-trigger] combat damage causes a trigger: "that ability triggers an
    //   additional time".
    // Follow the Bodies: [needs:copy] "Gravestorm": the permanents put into graveyards this turn.
    // Garruk, Apex Predator: [needs:token=beast_3_3_black_deathtouch], on branch core-w4-tokens;
    //   [needs:other] the emblem "Whenever a creature attacks you, it gets +5/+5 and gains trample until end of turn".
    // General's Enforcer: [needs:other] "Legendary Humans you control have indestructible";
    //   [needs:branch] "If it was a creature card".
    // Harold and Bob, First Numens: [needs:other] it returns as an Aura that isn't a creature, "with enchant
    //   Forest you control", granting a mana ability that also gives rad counters.
    // Heaven // Earth: [needs:other] "X damage to each creature with flying" and to nothing else (lane mass).
    // Hostile Desert: [needs:cost] "Exile a land card from your graveyard" (lane actcost).
    // Ian the Reckless: [needs:branch] "Whenever Ian the Reckless attacks, if it's modified": no such condition.
    // Jyoti, Moag Ancient: [needs:count] "for each time you've cast your commander from the command zone this
    //   game"; "land creatures you control get +X/+X until end of turn, where X is Jyoti's power".
    // Kirri, Talented Sprout: [needs:other] "Other Plants and Treefolk you control get +2/+0", once for one
    //   that's both; target "Plant, Treefolk, or land card".
    // Kozilek's Return: [needs:keyword-trigger] "Whenever you cast an Eldrazi creature spell with mana value 7
    //   or greater", from the graveyard.
    // Lazotep Quarry: [needs:cost] "{X}{2}, {T}, Sacrifice a Desert": with {X} in an ability's cost the engine
    //   names no permanent for `sacrifice_subtype`, so the Desert would never be sacrificed.
    // March from Velis Vel: [needs:choice] "Choose a nonbasic land type"; [needs:copy] "Each land you control of
    //   that type becomes a copy of target creature you control until end of turn".
    // Marshland Bloodcaster: [needs:cost] "Rather than pay the mana cost of the next spell you cast this turn,
    //   you may pay life equal to that spell's mana value".
    // Moira Brown, Guide Author: [needs:token=colorless Book Equipment artifact named Wasteland Survival Guide];
    //   [needs:counters] "put a quest counter on target nonland permanent you control".
    // Nantuko Cultivator: [needs:choice] "you may discard any number of land cards. Put that many +1/+1 counters
    //   on this creature and draw that many cards".
    // Obscuring Aether: [needs:cost] "Face-down creature spells you cast cost {1} less"; [needs:other] "Turn this
    //   enchantment face down" (lane facedown).
    // Overencumbered: [needs:cost] "that player may pay {1} for each artifact they control. If they don't,
    //   creatures can't attack this combat".
    // Panoptic Projektor: [needs:cost] "The next face-down creature spell you cast this turn costs {3} less";
    //   [needs:keyword-trigger] turning face up: "that ability triggers an additional time" (lane facedown).
    // Port of Karfell: [needs:choice] "return a creature card from your graveyard to the battlefield tapped",
    //   untargeted, picked after the mill.
    // Predators' Hour: [needs:keyword-trigger] every creature you control gains a combat damage trigger until end
    //   of turn; [needs:zone-cast] "exile the top card of that player's library face down", playable while exiled.
    // Pteramander: [needs:cost] "This ability costs {1} less to activate for each instant and sorcery card in
    //   your graveyard".
    // Rampant Frogantua: [needs:count] "+10/+10 for each player who has lost the game"; [needs:choice] "mill that
    //   many cards. Put any number of land cards from among them onto the battlefield tapped".
    // Rex, Cyber-Hound: [needs:other] "has all activated abilities of all cards in exile with brain counters".
    // Rumbleweed: [needs:cost] "This spell costs {1} less to cast for each land card in your graveyard".
    // Silhana Ledgewalker: [needs:other] "can't be blocked except by creatures with flying" (lane restrict).
    // Sunken Palace: [needs:cost] "Exile seven cards from your graveyard"; [needs:copy] "When you spend this mana
    //   to cast a spell or activate an ability, copy that spell or ability".
    // Tato Farmer: [needs:other] "target land card in a graveyard that was milled this turn": the filter exists
    //   for artifact and creature cards only.
    // Telling Time: [needs:choice] "Put one of those cards into your hand, one on top of your library, and one on
    //   the bottom of your library" (lane p4).
    // Thelonite Hermit: [needs:other] "Morph" (lane facedown), "All Saprolings get +1/+1".
    // Thoughtbound Phantasm: [needs:keyword-trigger] "Whenever you surveil" (the base has only "scry or surveil").
    // Ulamog's Nullifier: [needs:cost] "you may put two cards your opponents own from exile into their owners'
    //   graveyards. If you do".
    // Vault 13: Dweller's Journey: [needs:choice] "Return two cards exiled with this Saga to the battlefield under
    //   their owners' control and put the rest on the bottom of their owners' libraries".
    // Vault 21: House Gambit: [needs:choice] "Reveal up to five nonland cards from your hand"; [needs:count] those
    //   with "the same mana value as another card revealed this way".
    // Vihaan, Goldwaker: [needs:other] Treasures "become 3/3 Construct Assassin artifact creatures in addition to
    //   their other types until end of turn" (lane type).
    // Void Attendant: [needs:cost] "Put a card an opponent owns from exile into that player's graveyard".
    // Watchful Radstag: [needs:keyword-trigger] "Whenever this creature evolves".
    // Winding Way: [needs:choice] "Choose creature or land" as it resolves, then all cards of that type to hand.
    //
    // Den Protector, Hidden Dragonslayer and Mastery of the Unseen belong to lane facedown.
}

/// One Plant for lands milled together, none for an opponent's; then the player names three creatures
/// and gets one of their own land cards back.
#[test]
fn turntimber_sower_makes_plants_and_trades_three_creatures_for_a_land_card() {
    let mut g = game2();
    let sower = put(&mut g, 0, "Turntimber Sower");
    let scour = hand(&mut g, 0, "Thought Scour");
    cast_with(&mut g, scour, pick(vec![Target::Player(1)]));
    assert!(tokens(&g, 0, "Plant").is_empty(), "their graveyard");
    let scour = hand(&mut g, 0, "Thought Scour");
    cast_with(&mut g, scour, pick(vec![Target::Player(0)]));
    let plants = tokens(&g, 0, "Plant");
    assert_eq!(plants.len(), 1, "two land cards at once: one trigger");
    let plant = plants[0];
    assert_eq!((g.power(plant), g.toughness(plant)), (0, 1));
    assert!(tokens(&g, 1, "Plant").is_empty());

    let ability = Action::Activate(sower, 0);
    assert!(!g.legal_actions().contains(&ability), "two creatures");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let keep = put(&mut g, 0, "Savannah Lions");
    let theirs = graveyard(&mut g, 1, "Forest");
    let spell = graveyard(&mut g, 0, "Thought Scour");
    let island = graveyard(&mut g, 0, "Island");
    act(&mut g, ability);
    let (mut offered, mut targets) = (Vec::new(), Vec::new());
    run(&mut g, |g| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::SacrificeCreaturesForCost { .. })) {
            offered.extend(l.iter().copied());
            return [sower, plant, bears]
                .into_iter()
                .map(Action::Pick)
                .find(|a| l.contains(a))
                .expect("a creature to name");
        }
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            targets = object_targets(g);
            return Action::Target(obj(island));
        }
        first(g)
    });
    assert!(offered.contains(&Action::Pick(keep)), "the player's choice");
    assert!(targets.contains(&island));
    assert!(!targets.contains(&theirs) && !targets.contains(&spell));
    assert_eq!(g.obj(sower).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert!(
        tokens(&g, 0, "Plant").is_empty(),
        "sacrificed, and creature cards make none"
    );
    assert_eq!(g.obj(keep).zone, Zone::Battlefield);
    assert_eq!(g.obj(island).zone, Zone::Hand);
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// `yes_or_first`, but the first target is `t`.
fn at(t: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if can(g, Action::Target(obj(t))) {
            Action::Target(obj(t))
        } else {
            yes_or_first(g)
        }
    }
}

/// `c` attacks seat `q` alone, unblocked, to the second main phase.
fn combat(g: &mut Game, c: ObjId, q: usize) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

#[test]
fn alpha_deathclaw_destroys_as_it_enters_and_as_it_becomes_monstrous() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let lions = put(&mut g, 1, "Savannah Lions");
    let claw = hand(&mut g, 0, "Alpha Deathclaw");
    cast_with(&mut g, claw, at(ring));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard, "any permanent");
    act(&mut g, Action::Activate(claw, 0));
    run(&mut g, at(bears));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(
        (g.obj(claw).counters, g.power(claw), g.toughness(claw)),
        (4, 10, 10)
    );
    act(&mut g, Action::Activate(claw, 0));
    run(&mut g, at(lions));
    assert_eq!(g.obj(claw).counters, 4, "already monstrous");
    assert_eq!(g.obj(lions).zone, Zone::Battlefield);
}

#[test]
fn connive_takes_a_small_creature() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Connive // Concoct");
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        Action::Target(obj(bears))
    });
    assert!(
        offered.contains(&bears) && !offered.contains(&angel),
        "power 2 or less"
    );
    assert_eq!((g.obj(bears).controller, g.obj(angel).controller), (0, 1));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(bears).controller, 0, "no duration");
}

#[test]
fn concoct_returns_a_creature_card_it_just_surveilled() {
    let mut g = game2();
    let ring = library(&mut g, 0, "Sol Ring");
    let angel = library(&mut g, 0, "Serra Angel");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Savannah Lions");
    let c = hand(&mut g, 0, "Connive // Concoct");
    act(&mut g, Action::CastOmen(c));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Surveil { .. })) {
            return Action::Yes; // all three to the graveyard
        }
        offered = g.legal_actions();
        Action::Pick(angel)
    });
    assert!(offered.contains(&Action::Pick(bears)), "your choice");
    assert!(!offered.contains(&Action::Pick(ring)) && !offered.contains(&Action::Pick(theirs)));
    assert!(!offered.contains(&Action::No), "not optional");
    assert_eq!(
        (g.obj(angel).zone, g.obj(angel).controller),
        (Zone::Battlefield, 0)
    );
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

#[test]
fn dream_thiefs_bandana_takes_the_damaged_players_top_card() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = game_with(n, 0);
        g.multi_combat = n > 2;
        for _ in 0..3 {
            put(&mut g, 0, "Swamp");
        }
        let gear = put(&mut g, 0, "Dream-Thief's Bandana");
        let lions = put(&mut g, 0, "Savannah Lions");
        let tops: Vec<ObjId> = (0..n).map(|p| library(&mut g, p, "Grizzly Bears")).collect();
        act(&mut g, Action::Activate(gear, 0));
        run(&mut g, at(lions));
        combat(&mut g, lions, q);
        for p in 0..n {
            let want = if p == q { Zone::Exile } else { Zone::Library };
            assert_eq!(g.obj(tops[p]).zone, want, "seat {p} of {n}");
        }
        // {1}{G} from two Swamps, and still there once the turn has ended.
        turn_of(&mut g, 3 + n as u32, 0);
        act(&mut g, Action::Cast(tops[q]));
        settle(&mut g);
        assert_eq!(
            (g.obj(tops[q]).zone, g.obj(tops[q]).controller),
            (Zone::Battlefield, 0)
        );
    }
}

/// Seat 0 casts Drown in Dreams with X = 2 in `mode`, naming `who` in order.
fn drown(g: &mut Game, c: ObjId, mode: u8, who: &[usize]) {
    act(g, Action::CastModal(c, mode));
    let mut who = who.iter();
    run(g, |g| {
        if matches!(g.decision, Some(Decision::ChooseCastX { .. })) {
            return Action::Amount(2);
        }
        Action::Target(Target::Player(*who.next().expect("one more target")))
    });
}

#[test]
fn drown_in_dreams_draws_or_mills_and_with_a_commander_both() {
    let sizes = |g: &Game| -> Vec<(usize, usize, usize)> {
        g.players
            .iter()
            .map(|p| (p.hand.len(), p.library.len(), p.graveyard.len()))
            .collect()
    };
    for (n, q) in [(2, 1), (4, 2)] {
        for mode in 0..3u8 {
            let mut g = multi(n);
            let c = hand(&mut g, 0, "Drown in Dreams");
            assert!(!can(&g, Action::CastModal(c, 2)), "no commander: one mode");
            if mode == 2 {
                let leader = (0..g.objects.len() as u32)
                    .map(ObjId)
                    .find(|&x| g.is_commander(x) && g.obj(x).owner == 0)
                    .expect("a commander");
                act(&mut g, Action::Cast(leader));
                settle(&mut g);
            }
            let mut want = sizes(&g);
            want[0].0 -= 1;
            want[0].2 += 1; // the spell itself
            let (draws, mills) = match mode {
                0 => (Some(q), None),
                1 => (None, Some(q)),
                _ => (Some(0), Some(q)),
            };
            if let Some(p) = draws {
                want[p].0 += 2;
                want[p].1 -= 2;
            }
            if let Some(p) = mills {
                want[p].1 -= 4;
                want[p].2 += 4;
            }
            let who: Vec<usize> = draws.into_iter().chain(mills).collect();
            drown(&mut g, c, mode, &who);
            assert_eq!(sizes(&g), want, "{n} seats, mode {mode}");
        }
    }
}

#[test]
fn jolted_awake_returns_a_card_you_can_pay_energy_for() {
    for (name, pay, back) in [
        ("Sol Ring", true, true),
        ("Sol Ring", false, false),
        ("Serra Angel", true, false),
    ] {
        let mut g = game2();
        let card = graveyard(&mut g, 0, name);
        let spell = graveyard(&mut g, 0, "Thought Scour");
        let theirs = graveyard(&mut g, 1, "Sol Ring");
        let s = hand(&mut g, 0, "Jolted Awake");
        act(&mut g, Action::Cast(s));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            offered.extend(object_targets(g));
            if can(g, Action::Target(obj(card))) {
                Action::Target(obj(card))
            } else if pay {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert!(!offered.contains(&spell) && !offered.contains(&theirs));
        assert_eq!(g.players[0].energy, if back { 1 } else { 2 }, "{name}");
        let want = if back { Zone::Battlefield } else { Zone::Graveyard };
        assert_eq!(g.obj(card).zone, want, "{name}");
    }
    // Up to one: with no target, just the energy.
    let mut g = game2();
    let s = hand(&mut g, 0, "Jolted Awake");
    cast_with(&mut g, s, no_or_first);
    assert_eq!(g.players[0].energy, 2);
    // Cycling.
    let s = hand(&mut g, 0, "Jolted Awake");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before, "discarded, then drew");
}

#[test]
fn radical_idea_jump_starts_once() {
    let mut g = game2();
    let idea = hand(&mut g, 0, "Radical Idea");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let lib = g.players[0].library.len();
    act(&mut g, Action::Cast(idea));
    settle(&mut g);
    assert_eq!(g.obj(idea).zone, Zone::Graveyard);
    let way = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, _) if x == idea))
        .expect("jump-start");
    act(&mut g, way);
    if matches!(g.decision, Some(Decision::W3cE { .. })) {
        act(&mut g, Action::Pick(bears));
    }
    act(&mut g, Action::Cast(idea));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "discarded");
    assert_eq!(g.obj(idea).zone, Zone::Exile);
    assert_eq!(lib - g.players[0].library.len(), 2, "one card each time");
}

#[test]
fn t45_power_armor_untaps_its_creature_for_energy() {
    let mut g = game2();
    let armor = hand(&mut g, 0, "T-45 Power Armor");
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, armor, first);
    assert_eq!(g.players[0].energy, 2);
    act(&mut g, Action::Activate(armor, 0));
    run(&mut g, at(bears));
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 5));
    g.objects[bears.0 as usize].tapped = true;
    advance(&mut g, |g| g.turn == 5 && matches!(g.pending, Pending::Decide(0)));
    assert!(g.obj(bears).tapped, "it doesn't untap in the untap step");
    let mut no = g.clone();
    act(&mut no, Action::No);
    settle(&mut no);
    assert!(no.obj(bears).tapped);
    assert_eq!(no.players[0].energy, 2);
    act(&mut g, Action::Yes);
    let kinds = g.legal_actions();
    assert_eq!(kinds, [Action::Mode(0), Action::Mode(1), Action::Mode(2)]);
    act(&mut g, Action::Mode(1));
    settle(&mut g);
    assert!(!g.obj(bears).tapped);
    assert_eq!(g.obj(bears).keyword_counters, Keywords::TRAMPLE);
    assert_eq!(g.players[0].energy, 1);
}

#[test]
fn vile_redeemer_counts_your_nontoken_dead() {
    for pay in [true, false] {
        let mut g = game2();
        let redeemer = hand(&mut g, 0, "Vile Redeemer");
        for _ in 0..4 {
            put(&mut g, 0, "Swamp");
        }
        for _ in 0..2 {
            put(&mut g, 0, "Sol Ring");
        }
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        for x in [mine, theirs] {
            let murder = hand(&mut g, 0, "Murder");
            act(&mut g, Action::Cast(murder));
            run(&mut g, at(x));
            assert_eq!(g.obj(x).zone, Zone::Graveyard);
        }
        for ring in named(&g, 0, "Sol Ring") {
            g.objects[ring.0 as usize].tapped = false; // {C} for the trigger
        }
        act(&mut g, Action::Cast(redeemer));
        run(&mut g, if pay { yes_or_first } else { no_or_first });
        assert_eq!(g.obj(redeemer).zone, Zone::Battlefield);
        assert_eq!(g.colors_of(redeemer), [false; 5], "devoid");
        let scions = tokens(&g, 0, "Eldrazi Scion").len();
        assert_eq!(scions, usize::from(pay), "only yours");
    }
}

#[test]
fn ceaseless_conflict_makes_a_spirit_for_each_nontoken_creature_you_lost() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ceaseless Conflict");
    cast_with(&mut g, c, first);
    for x in [bears, lions, theirs] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 2);
    assert_eq!((g.power(spirits[0]), g.toughness(spirits[0])), (3, 2));
    assert_eq!(g.colors_of(spirits[0]), [true, false, false, true, false]);
    // The second time only tokens die.
    for land in named(&g, 0, "Plains") {
        g.objects[land.0 as usize].tapped = false;
    }
    let c = hand(&mut g, 0, "Ceaseless Conflict");
    cast_with(&mut g, c, first);
    assert!(tokens(&g, 0, "Spirit").is_empty());
}

#[test]
fn changing_loyalty_takes_the_dead_and_its_replicate_copy_another() {
    let mut g = game2();
    for _ in 0..4 {
        put(&mut g, 0, "Swamp");
    }
    let bears = put(&mut g, 1, "Grizzly Bears");
    let lions = put(&mut g, 1, "Savannah Lions");
    let c = hand(&mut g, 0, "Changing Loyalty");
    act(&mut g, Action::CastX(c, 1)); // replicated once
    act(&mut g, Action::Target(obj(bears)));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = object_targets(g);
        Action::Target(obj(lions))
    });
    assert!(offered.contains(&lions), "the copy's new target");
    assert_eq!(
        named(&g, 0, "Changing Loyalty").len(),
        2,
        "the copy is a token Aura"
    );
    for x in [bears, lions] {
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, at(x));
        assert_eq!((g.obj(x).zone, g.obj(x).controller), (Zone::Battlefield, 0));
    }
    assert!(named(&g, 0, "Changing Loyalty").is_empty());
}

#[test]
fn expansion_algorithm_proliferates_x_times() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    for x in [mine, theirs] {
        g.objects[x.0 as usize].counters = 1;
    }
    let c = hand(&mut g, 0, "Expansion Algorithm");
    act(&mut g, Action::CastX(c, 3));
    run(&mut g, |g| {
        if can(g, Action::Pick(mine)) {
            Action::Pick(mine)
        } else {
            Action::Yes // done choosing
        }
    });
    assert_eq!((g.obj(mine).counters, g.obj(theirs).counters), (4, 1));
}

#[test]
fn kirol_is_prepared_when_a_card_leaves_the_graveyard_and_not_by_his_own_copy() {
    let mut g = game2();
    let kirol = put(&mut g, 0, "Kirol, History Buff");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    assert!(!g.is_prepared(kirol));
    let jolted = hand(&mut g, 0, "Jolted Awake");
    cast_with(&mut g, jolted, at(ring));
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert!(g.is_prepared(kirol));
    let lib = g.players[0].library.len();
    act(&mut g, Action::CastOmen(kirol));
    run(&mut g, at(bears));
    assert_eq!(g.players[0].library.len(), lib - 1);
    assert_eq!(g.obj(bears).counters, 2);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    assert!(
        !g.is_prepared(kirol),
        "the copy ceasing to exist isn't a card leaving"
    );
}

#[test]
fn mana_bloom_makes_one_mana_a_turn_and_goes_home_empty() {
    for x in [1, 2] {
        let mut g = game2();
        let bloom = hand(&mut g, 0, "Mana Bloom");
        act(&mut g, Action::CastX(bloom, x));
        settle(&mut g);
        assert_eq!(g.obj(bloom).kind_counters, i32::from(x));
        g.players[0].pool.clear();
        act(&mut g, Action::Activate(bloom, 0));
        settle(&mut g);
        assert_eq!(g.players[0].pool.len(), 1);
        assert_eq!(g.obj(bloom).kind_counters, i32::from(x) - 1);
        assert!(!can(&g, Action::Activate(bloom, 0)), "only once each turn");
        turn_of(&mut g, 5, 0);
        let want = if x == 1 { Zone::Hand } else { Zone::Battlefield };
        assert_eq!(g.obj(bloom).zone, want);
        assert_eq!(can(&g, Action::Activate(bloom, 0)), x == 2);
    }
}

#[test]
fn mistveil_plains_buries_a_card_with_two_white_permanents() {
    let mut g = game2();
    let mistveil = put(&mut g, 0, "Mistveil Plains");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Savannah Lions");
    put(&mut g, 1, "Serra Angel");
    assert!(
        !can(&g, Action::Activate(mistveil, 0)),
        "only one of yours is white"
    );
    put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(mistveil, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = object_targets(g);
        Action::Target(obj(bears))
    });
    assert!(!offered.contains(&theirs));
    assert_eq!(g.players[0].library.first(), Some(&bears), "on the bottom");
    assert!(g.obj(mistveil).tapped);
    let second = hand(&mut g, 0, "Mistveil Plains");
    act(&mut g, Action::PlayLand(second));
    settle(&mut g);
    assert!(g.obj(second).tapped, "enters tapped");
    // It's a Plains: its own {W} pays for Savannah Lions.
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Mistveil Plains");
    let lions = hand(&mut g, 0, "Savannah Lions");
    cast_with(&mut g, lions, first);
    assert_eq!(g.obj(lions).zone, Zone::Battlefield);
}

#[test]
fn pest_rescuer_keeps_one_pest_token_and_adds_a_life() {
    let mut g = game2();
    put(&mut g, 0, "Pest Rescuer");
    turn_of(&mut g, 4, 1);
    let pests = tokens(&g, 0, "Pest");
    assert_eq!(pests.len(), 1, "each upkeep");
    assert_eq!(g.colors_of(pests[0]), [false, false, true, false, true]);
    turn_of(&mut g, 5, 0);
    assert_eq!(tokens(&g, 0, "Pest").len(), 1, "you still have one");
    let before = g.players[0].life;
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, at(pests[0]));
    assert_eq!(g.players[0].life, before + 2, "1 life plus 1");
    assert!(tokens(&g, 0, "Pest").is_empty());
    turn_of(&mut g, 6, 1);
    assert_eq!(tokens(&g, 0, "Pest").len(), 1);
}

#[test]
fn prismari_pianist_counts_the_spells_mana_value_x_included() {
    for (x, n) in [(2, 1), (3, 3)] {
        let mut g = game2();
        put(&mut g, 0, "Prismari Pianist");
        let lions = hand(&mut g, 0, "Savannah Lions");
        cast_with(&mut g, lions, first);
        assert!(tokens(&g, 0, "Elemental").is_empty(), "a creature spell");
        let c = hand(&mut g, 0, "Expansion Algorithm");
        act(&mut g, Action::CastX(c, x));
        settle(&mut g);
        let made = tokens(&g, 0, "Elemental");
        assert_eq!(made.len(), n, "X = {x}");
        assert_eq!(g.colors_of(made[0]), [false, true, false, true, false]);
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (1, 1));
    }
}

#[test]
fn ribtruss_roaster_makes_pests_for_what_it_devoured() {
    let mut g = game2();
    let food = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Savannah Lions")];
    let kept = put(&mut g, 0, "Serra Angel");
    let troll = hand(&mut g, 0, "Ribtruss Roaster");
    cast_with(&mut g, troll, |g| {
        food.iter()
            .map(|&x| Action::Pick(x))
            .find(|&a| can(g, a))
            .unwrap_or_else(|| no_or_first(g))
    });
    for x in food {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(kept).zone, Zone::Battlefield);
    assert_eq!(g.obj(troll).counters, 2);
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Pest").len(), 2);
    turn_of(&mut g, 5, 0);
    assert_eq!(tokens(&g, 0, "Pest").len(), 2, "your end step only");
}

#[test]
fn witherbloom_command_does_two_things_at_four_seats() {
    // The pairs in order: 1-2, 1-3, 1-4, 2-3, 2-4, 3-4.
    let mut g = multi(4);
    let plains = graveyard(&mut g, 0, "Plains");
    let forest = graveyard(&mut g, 0, "Forest");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let before = life(&g);
    let (lib, yard) = (g.players[2].library.len(), g.players[2].graveyard.len());
    let c = hand(&mut g, 0, "Witherbloom Command");
    act(&mut g, Action::CastModal(c, 2));
    let mut players = [2, 3].into_iter();
    let mut lands = Vec::new();
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            return Action::Target(Target::Player(players.next().expect("two targets")));
        }
        lands = g.legal_actions();
        Action::Pick(forest)
    });
    assert!(lands.contains(&Action::Pick(plains)), "your choice of land card");
    assert!(!lands.contains(&Action::Pick(ring)) && !lands.contains(&Action::No));
    assert_eq!(
        (g.obj(forest).zone, g.obj(plains).zone),
        (Zone::Hand, Zone::Graveyard)
    );
    assert_eq!(
        (g.players[2].library.len(), g.players[2].graveyard.len()),
        (lib - 3, yard + 3)
    );
    assert_eq!(life(&g), [before[0] + 2, before[1], before[2], before[3] - 2]);
    // The other two.
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let angel = put(&mut g, 1, "Serra Angel");
    let lions = put(&mut g, 1, "Savannah Lions");
    let c = hand(&mut g, 0, "Witherbloom Command");
    act(&mut g, Action::CastModal(c, 3));
    assert_eq!(
        object_targets(&g),
        [ring],
        "noncreature, nonland, mana value 2 or less"
    );
    act(&mut g, Action::Target(obj(ring)));
    act(&mut g, Action::Target(obj(angel)));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!((g.power(angel), g.toughness(angel)), (1, 3));
    assert_eq!(g.obj(lions).zone, Zone::Battlefield);
}
