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
    supported("Turntimber Sower");

    // Parked, ready once merged (claims kept).
    //
    // Alpha Deathclaw: [needs:counters] "Monstrosity 4": a fixed number; the base has only
    //   `LpHEffect::MonstrosityX`. Ready once merged: lane H (`W3cHEffect::With` a fixed 4).
    // Drown in Dreams: [needs:count] "Target player mills twice X cards" in one event.
    //   Ready once merged: lane A (`W3cACount::Times(2, X)` with `W3cADo::Mill`).
    // Dream-Thief's Bandana: [needs:zone-cast] "exile it face down. For as long as it remains exiled,
    //   you may play it, and mana of any type can be spent": the damaged player's top card.
    //   Ready once merged: lane E (`W3cEEffect::ExileTop` from `W3cEWho::DamagedPlayer`).
    // Jolted Awake: [needs:cost] "you may pay an amount of {E} equal to that card's mana value".
    //   Ready once merged: lane H (`W3cHEffect::MayPayEnergy`, `W3cHCount::ManaValueOfSlot`).
    // Radical Idea: [needs:zone-cast] "Jump-start". Ready once merged: lane E (`W3cEWay::JUMP_START`).
    // T-45 Power Armor: [needs:cost][needs:counters] "you may pay {E}. If you do, untap equipped
    //   creature, then put your choice of a menace, trample, or lifelink counter on it".
    //   Ready once merged: lane H (`W3cHEffect::MayPayEnergy`, `W3cHEffect::PutChoice`).
    // Vile Redeemer: [needs:count] "for each nontoken creature that died under your control this turn"
    //   (the base counts every player's). Ready once merged: lane A (`W3cACount::CreaturesDied`).
    //
    // Parked (claims released).
    //
    // Acquired Mutation: [needs:multiplayer] "Whenever enchanted creature attacks, defending player gets
    //   two rad counters": `When::EnchantedAttacks` doesn't store the player attacked, so with the Aura
    //   on an opponent's creature `Who::DefendingPlayer` names the wrong player, at two seats too.
    // Amped Raptor: [needs:zone-cast] "exile cards from the top of your library until you exile a nonland
    //   card. You may cast that card by paying an amount of {E} equal to its mana value".
    // Angelic Sell-Sword: [needs:token=1/1 red Mercenary with "{T}: Target creature you control gets +1/+0
    //   until end of turn. Activate only as a sorcery."]
    // Animal Friend: [needs:keyword-trigger][needs:count] a granted "Whenever this creature attacks", with a
    //   counter "for each Aura and Equipment attached to this creature other than Animal Friend".
    // Aradesh, the Founder: [needs:keyword-trigger] "Enlist", and "if it enlisted a creature this combat".
    // Armed with Proof: [needs:other] "Clues you control are Equipment in addition to their other types and
    //   have [a static ability] and equip {2}".
    // Boltbender: [needs:other] "Disguise" (lane facedown); [needs:choice] "you may choose new targets for
    //   any number of other spells and/or abilities".
    // Brotherhood Scribe: [needs:keyword-trigger] "Whenever you get one or more {E} during your turn".
    // Cataclysmic Prospecting: [needs:count] "For each mana from a Desert spent to cast this spell".
    // Connive // Concoct: [needs:choice] Concoct's "Surveil 3, then return a creature card from your
    //   graveyard to the battlefield": the kept cards' order, and an untargeted pick as it resolves.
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
    // Garruk, Apex Predator: [needs:token=3/3 black Beast with deathtouch]; [needs:other] the emblem "Whenever a
    //   creature attacks you, it gets +5/+5 and gains trample until end of turn".
    // General's Enforcer: [needs:token=1/1 W Human Soldier]; [needs:other] "Legendary Humans you control have
    //   indestructible"; [needs:branch] "If it was a creature card".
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
    //   creatures can't attack this combat"; [needs:token=Junk].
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
    // Thelonite Hermit: [needs:other] "Morph" (lane facedown), "All Saprolings get +1/+1"; [needs:token=1/1 G Saproling].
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
