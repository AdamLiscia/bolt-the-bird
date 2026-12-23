//! Cards push 4, lane PC9. Scripts in src/scripts/w4_pc9.rs. Helpers copied from handoff/push4/test_helpers.rs.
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


fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &(c, q) in attacks {
        if g.n_players() == 2 || !g.multi_combat {
            act(g, Action::Attack(c));
        } else {
            act(g, Action::AttackPlayer(c, q));
        }
    }
    act(g, Action::FinishAttacks);
}

fn at_object(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

#[test]
fn every_lane_w4_pc9_card_is_supported() {
    for name in bolt_cards::scripts::W4_PC9_SCRIPTED {
        supported(name);
    }
    // Already supported without a script of this lane (keywords only; Kongming is pre_rb's).
    for name in [
        "Tidehollow Strix",
        "Tower Gargoyle",
        "Deadly Recluse",
        "Plumeveil",
        "Kongming, \"Sleeping Dragon\"",
    ] {
        supported(name);
    }
    // Ready once merged (claims kept):
    // McCoy, Not a Bricklayer: [needs:counters] ready once merged: core-w4-p910 ("Creatures you control with counters on them have lifelink", any kind)
    // Sam Kirk, Xenoanthropologist: [needs:keyword-trigger] ready once merged: core-w4-p910 ("Whenever an opponent casts a creature spell")
    // Lattice Library: [needs:keyword-trigger][needs:counters] ready once merged: core-w4-p910 (first spell with {X} each turn), lanes H and V (Fractal with counters equal to the study counters)
    // Jar of Eyeballs: [needs:cost][needs:count] ready once merged: lane H ("Remove all eyeball counters") and core-w4-p4 ("look at the top X cards")
    // Deploy the Gatewatch: [needs:choice] ready once merged: core-w4-p4 (up to two planeswalker cards from the top seven onto the battlefield)
    // Boromir, Gondor's Hope: [needs:choice] ready once merged: core-w4-p4 ("a Human or artifact card" from the top six)
    // Picklock Prankster // Free the Fae: [needs:choice] ready once merged: core-w4-p4 (an instant, sorcery or Faerie card from among the milled cards)
    // Transmogrifying Wand: [needs:token=ox_2_4_white] ready once merged: the token is on core-w3-j, m and w; lane A's Tokens for W3cAWho::Slot now gives it to the last controller
    // Round two (r2-pc9.txt), on the merged base:
    // Trial of a Time Lord: [needs:other] group: "each player votes for innocent or guilty. If guilty gets more votes, the owner of each card exiled with this Saga puts that card on the bottom of their library"
    // Vrestin, Menoptra Leader: [needs:token=1/1 green and white Alien Insect with flying] only the token
    // Weeping Angel: [needs:other] "this creature isn't a creature until end of turn"; "if this creature would deal combat damage to a creature, prevent that damage and that creature's owner shuffles it into their library"
    // Aura Gnarlid: [needs:count] count2: "+1/+1 for each Aura on the battlefield": a continuous count of Auras that sees bestowed ones (Scale::W3cA reads base subtypes, and Object::bestowed isn't one)
    // Blightwing Bandit: [needs:keyword-trigger][needs:zone-cast] casttrig: "Whenever you cast your first spell during each opponent's turn"; zonecast2: look at that player's top card, then exile it face down
    // Careful Cultivation: [needs:branch][needs:token=1/1 green Human Monk with "{T}: Add {G}."] cond: "As long as enchanted permanent is a creature"; it has "{T}: Add {G}{G}."
    // Eidolon of Countless Battles: [needs:count] count2: "+1/+1 for each Aura you control": as Aura Gnarlid, itself included while bestowed
    // Gylwain, Casting Director: [needs:token=Sorcerer Role, "Whenever this creature attacks, scry 1."] and a Role attached to "that creature"
    // Halo Forager: [needs:zone-cast] zonecast2: "you may pay {X}. When you do, you may cast target instant or sorcery card with mana value X from a graveyard": the target is chosen after the payment
    // Liberated Livestock: [needs:choice][needs:token=ox_2_4_white] "For each of those tokens, you may put an Aura card from your hand and/or graveyard onto the battlefield attached to it"
    // Nettling Nuisance: [needs:token=4/2 red Pirate with "This token can't block."][needs:multiplayer] that player creates it, goaded for the rest of the game
    // Shadow Puppeteers: [needs:keyword-trigger][needs:other] atktrig: "Whenever a creature you control with flying attacks"; it becomes "a red Dragon with base power and toughness 4/4 in addition to its other colors and types until end of turn"
    // Siona, Captain of the Pyleas: [needs:keyword-trigger] "Whenever an Aura you control becomes attached to a creature you control" (moved as well as entering)
    // Timber Paladin: [needs:branch] cond: base power and toughness and keywords "As long as this creature is enchanted by exactly one Aura", "exactly two", "three or more"
    // Verdant Embrace: [needs:other] enchanted creature has "At the beginning of each upkeep, create a 1/1 green Saproling creature token": an upkeep trigger that belongs to the creature's controller
    // Warbriar Blessing: [needs:other] "enchanted creature fights up to one target creature you don't control": a fight by the permanent the source is attached to
    // Ajani Steadfast: [needs:other] prevent: an emblem with "If a source would deal damage to you or a planeswalker you control, prevent all but 1 of that damage"
    // Battle for Bretagard: [needs:choice][needs:copy][needs:token=1/1 green Elf Warrior] copy2: "Choose any number of artifact tokens and/or creature tokens you control with different names. For each of them, create a token that's a copy of it"
    // Cacophony Unleashed: [needs:other] scope: "destroy all nonenchantment creatures"; "becomes a legendary 6/6 Nightmare God creature with menace and deathtouch" until end of turn
    // Cartographer's Hawk: [needs:branch] cond: "return it to its owner's hand. If you do, you may search": W3cBEffect::Must has no return of the source
    // Chandra, Awakened Inferno: [needs:other] "Each opponent gets an emblem with ..." untargeted; "If a permanent dealt damage this way would die this turn, exile it instead" for X damage to a planeswalker as well
    // Chandra, Torch of Defiance: [needs:zone-cast] zonecast2: "You may cast that card. If you don't, Chandra deals 2 damage to each opponent": W3cEEffect::CastNow has no "if you don't"
    // Clot Sliver: [needs:other] scope: "All Slivers have" an activated ability, whoever controls them
    // Constricting Sliver: [needs:keyword-trigger] scope: a granted "When this creature enters, you may exile target creature an opponent controls until this creature leaves", linked to the entering Sliver
    // Firewake Sliver: [needs:other] scope: "All Slivers have" an activated ability with "Sacrifice this permanent"
    // Geode Golem: [needs:zone-cast] zonecast2: "you may cast your commander from the command zone without paying its mana cost" (additional costs, the tax included, are still paid)
    // Harsh Mercy: [needs:choice] group: "Each player chooses a creature type. Destroy all creatures that aren't of a type chosen this way. They can't be regenerated"
    // Interplanar Beacon: [needs:other] "Add two mana of different colors. Spend this mana only to cast planeswalker spells": core-w4-mana has the restriction, not two different colors
    // Investigator's Journal: [needs:counters] counters2: enters with own-kind counters "equal to the greatest number of creatures a player controls"
    // Jace, Mirror Mage: [needs:count] count2: "Draw a card and reveal it. Remove a number of loyalty counters equal to that card's mana value from Jace" (lane C can make the kicked copy)
    // Lavabelly Sliver: [needs:keyword-trigger] scope: a granted "When this creature enters, it deals 1 damage ...": damage by the entered Sliver, also once it has left (the ability is dropped when its triggering slot is gone)
    // Lazotep Sliver: [needs:keyword-trigger][needs:token=0/0 black Sliver Army] scope: granting afflict 2
    // Leori, Sparktouched Hunter: [needs:copy] copy2: "choose a planeswalker type. Until end of turn, whenever you activate an ability of a planeswalker of that type, copy that ability"
    // Love Song of Night and Day: [needs:choice] read ahead
    // Myriad Construct: [needs:counters][needs:token=1/1 colorless Construct artifact creature] "If this creature was kicked, it enters with a +1/+1 counter on it for each nonbasic land your opponents control"
    // Nahiri, the Harbinger: [needs:other] "target enchantment, tapped artifact, or tapped creature" in one slot; a found card with haste, returned to hand at the next end step
    // Narci, Fable Singer: [needs:keyword-trigger] dietrig: "Whenever you sacrifice an enchantment"; "Whenever the final chapter ability of a Saga you control resolves"
    // Nyxborn Behemoth: [needs:cost] reduce: "the total mana value of noncreature enchantments you control"; actcost2: "Sacrifice another enchantment"
    // Omarthis, Ghostfire Initiate: [needs:keyword-trigger][needs:count] counters2: "Whenever you put one or more +1/+1 counters on another colorless creature" (anyone's); manifest as many cards as it had counters
    // Onakke Oathkeeper: [needs:other] restrict2: an attack tax for attacks on planeswalkers you control only
    // Repeated Reverberation: [needs:copy] copy2: "When you next cast an instant spell, cast a sorcery spell, or activate a loyalty ability this turn, copy that spell or ability twice"
    // Rukarumel, Biologist: [needs:other] scope: Slivers and nontoken creatures you control, your creature spells and your creature cards elsewhere are the chosen type as well
    // Sarkhan the Masterless: [needs:keyword-trigger][needs:other] "each Dragon you control deals 1 damage to that creature"; "each planeswalker you control becomes a 4/4 red Dragon creature and gains flying"
    // Shifting Sliver: [needs:other] restrict2: "Slivers can't be blocked except by Slivers": core-w4-restrict's blockers have no "without this subtype"
    // Sparkshaper Visionary: [needs:other] "any number of target planeswalkers ... become 3/3 blue Bird creatures with flying, hexproof, and" a combat damage trigger, "no longer planeswalkers"
    // Teyo, Geometric Tactician: [needs:multiplayer][needs:token=0/4 white Wall with defender and flying] restrict2: "Choose left or right. Until your next turn, each player may attack only the nearest opponent in the last chosen direction"
    // Vronos, Masked Inquisitor: [needs:other] delay: "phase out at the beginning of the next end step"
    // Assemble the Entmoot: [needs:counters][needs:token=X/X green Treefolk] counters2: tapped tokens with X the life gained this turn and "a reach counter on each of them"
    // Bilbo, Birthday Celebrant: [needs:other] "If you would gain life, you gain that much life plus 1 instead": the affected player orders it with other replacements (CR 616.1); the engine's order is fixed
    // Call for Aid: [needs:other] restrict2: "You can't attack that player this turn. You can't sacrifice those creatures this turn"
    // Celeborn the Wise: [needs:keyword-trigger] acttrig: "Whenever you scry", with the number of cards looked at
    // Champions of Minas Tirith: [needs:other] restrict2, cond: "if you're the monarch, that opponent may pay {X}, where X is the number of cards in their hand. If they don't, they can't attack you this combat"
    // Crown of Gondor: [needs:branch][needs:cost] cond: "if there is no monarch"; reduce: "costs {3} less to activate if you're the monarch"
    // Erestor of the Council: [needs:keyword-trigger] group: "Whenever players finish voting", with who voted for what
    // Faramir, Steward of Gondor: [needs:branch] cond: an intervening "if you're the monarch" (W3cBCond::YouAreMonarch is read only as it resolves); a legendary creature "with mana value 4 or greater enters" trigger
    // Fealty to the Realm: [needs:other] hold: "The monarch controls enchanted creature"
    // Feasting Hobbit: [needs:other] "Devour Food 3": devour for a subtype
    // Gandalf, Westward Voyager: [needs:copy][needs:choice] reveal: each opponent reveals their top card, compared with the cast spell's card types
    // Gilraen, Dúnedain Protector: [needs:choice] delay: exile, then "You may return that card"; if not, at the next end step with a vigilance counter and a lifelink counter
    // The Sound of Drums: already claimed by lane prevent (elsewhere)
    // Parked, Star Trek:
    // Assimilation Assessor: [needs:other] "assimilate a creature card exiled with it": put it onto the battlefield under you with a +1/+1 counter as a Borg artifact creature losing other creature types
    // Cmdr. Troi, Outgoing Empath: [needs:zone-cast][needs:copy] "Target opponent whose turn it is may cast a spell from their hand without paying its mana cost. If they do, you copy that spell ... If they don't, you draw a card"
    // Curzon Dax, Bound by Blood: [needs:choice] "you may put a creature card with mana value 3 or less from your hand onto the battlefield": core-w4-asl's Put has no mana-value kind
    // Ensign Harry Kim, Operations: [needs:cost][needs:keyword-trigger] "Remove two +1/+1 counters from among creatures you control" as a cost; "if it has greater power than" the source
    // Extraction Integrant: [needs:keyword-trigger] granting artifact creatures you control "Whenever a creature blocks this creature, that creature gets -1/-1 until end of turn" (once per blocker)
    // Galvanizing Tenor: [needs:count] "goad up to X target creatures, where X is the number of opponents you attacked this turn": a target count from that number
    // Glory to the Empire!: [needs:keyword-trigger] "Creatures you control have melee": granting melee
    // Hugh, First of Many: [needs:copy] "Artifact spells you cast have replicate {2}{U}": granting replicate
    // Janice Rand, Essential Aide: [needs:keyword-trigger] "Whenever a commander you control enters or attacks, put a +1/+1 counter on it": a trigger that carries that commander
    // Merciful Mandate: [needs:other] "If it's a combat phase, you may end the combat phase"
    // On the Shoulders of Giants: [needs:other] "Historic creatures you control have flying": a static scope for legendary creatures you control
    // One, Borg Evolved: [needs:other] "Artifact creatures you control have ... ward {2}": granting ward to artifact creatures (the rest is possible)
    // Reclamation Specialist: [needs:cost] "Sacrifice an artifact creature": both types at once (core-w4-actcost's types are any-of)
    // Right of Vengeance: [needs:keyword-trigger] "Until end of turn, whenever a creature deals combat damage to you, destroy that creature and create ...": that delayed trigger
    // Rite of Ascension: [needs:count] "for each opponent you attacked this turn, create a tapped and attacking 2/1 red Klingon Warrior": repeated by that count, you choosing whom each one attacks
    // S.S. Botany Bay: [needs:choice] "Each opponent exiles a card from their graveyard. You may exile a card from your graveyard", then "return each creature card you own exiled with it"
    // The Promise of Kahless: [needs:cost][needs:other] "You may sacrifice a Klingon or Warrior. If you do, return all other Klingon and Warrior creature cards from your graveyard"
    // Parked, Reality Fracture:
    // Mass Polymorph: [needs:count] "reveal cards from the top of your library until you reveal that many creature cards": core-w4-p4's Until can't read the number just exiled (lane A's ThisWay)
    // The Ur-Sphinx: [needs:zone-cast] "each player mills that many cards. For each player, you may cast a card that player milled this way without paying its mana cost"
    // Parked, Secrets of Strixhaven:
    // Armored Skyhunter: [needs:choice] "You may put an Aura or Equipment card from among them onto the battlefield ... you may attach it": core-w4-p4 puts it, core-w4-asl attaches only what its own Put put
    // Balefire Liege: [needs:other] "Other red creatures you control get +1/+1", "Other white creatures ...": static scopes by color
    // Relic Retriever: [needs:other] "At the beginning of each end step, if a card left your graveyard this turn": that condition on a trigger
    // Screams from Within: [needs:other] "return this card from your graveyard to the battlefield": an Aura returning by itself, attached to what you choose
    // Spirit of Resilience: [needs:copy] "become a copy of an artifact or creature card from among those cards until end of turn", the cards that left your graveyard
    // Yavimaya Bloomsage: [needs:branch][needs:cost] "if that creature has power 7 or greater"; Channel's "any time you could activate a mana ability, you may pay 1 life. If you do, add {C}"
    // Parked, older precons:
    // Alliance of Arms: [needs:count][needs:token=soldier_1_1_white] join forces with "Each player creates X 1/1 white Soldier creature tokens", X the total paid (EachPlayerMayPayAnyManaForTokens gives each what they paid themselves)
    // Chorus of the Conclave: [needs:cost] "As an additional cost to cast creature spells, you may pay any amount of mana"
    // Crescendo of War: [needs:other] static scopes "Attacking creatures" (anyone's) and "Blocking creatures you control"
    // Fiery Justice: [needs:choice] 5 damage divided over "any number of targets" with a separate "Target opponent": the division covers every target slot
    // Goblin Cadets: [needs:other] an attacker it blocked must stay blocked after "target opponent gains control of it" (CR 509.1h): lppd_give_control drops the block, and is_blocked reads the blocks (read, not run)
    // Gomazoa: [needs:other] "Put this creature and each creature it's blocking on top of their owners' libraries, then those players shuffle"
    // Hooded Horror: [needs:other] "can't be blocked as long as defending player controls the most creatures or is tied for the most"
    // Jötun Grunt: [needs:cost] cumulative upkeep "Put two cards from a single graveyard on the bottom of their owner's library"
    // Molten Disaster: [needs:other] "If this spell was kicked, it has split second"
    // Night Soil: [needs:cost][needs:token=saproling_1_1_green] "Exile two creature cards from a single graveyard" as a cost
    // Punishing Fire: [needs:keyword-trigger] "Whenever an opponent gains life" working from your graveyard
    // Serene Master: [needs:other] "exchange its power and the power of target creature it's blocking until end of combat"
    // Sigil Captain: [needs:branch] "Whenever a creature you control enters, if that creature is 1/1"
    // Springjack Pasture: [needs:cost] "Sacrifice X Goats: Add X mana of any one color. You gain X life": a mana ability with that cost
    // Spurnmage Advocate: [needs:multiplayer] "two target cards from an opponent's graveyard" and "target attacking creature": Ability::same_graveyard also limits the third slot to that opponent's permanents
    // Stormscape Battlemage: [needs:cost] "Kicker {W} and/or {2}{B}": two kickers paid separately
    // Street Spasm: [needs:cost] "Overload {X}{X}{R}{R}": an overload cost with X (core-w4-mass has the damage to creatures without flying you don't control)
    // Trade Secrets: [needs:choice] "you draw up to four cards. That opponent may repeat this process as many times as they choose"
    // Trench Gorger: [needs:count] "search your library for any number of land cards, exile them ... base power and base toughness each equal to the number of cards exiled this way"
    // Vengeful Rebirth: [needs:branch] "If you return a nonland card to your hand this way, Vengeful Rebirth deals damage equal to that card's mana value to any target" (lane F has only a gain-life form)
    // Widespread Panic: [needs:keyword-trigger] "Whenever a spell or ability causes its controller to shuffle their library"
}

#[test]
fn tuvok_redirects_up_to_two_attackers() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Savannah Lions");
    let b = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Llanowar Elves");
    let tuvok = hand(&mut g, 0, "Tuvok, Chief Tactical Officer");
    attack(&mut g, &[(a, 1), (b, 1)]);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.step, Step::DeclareAttackers);
    act(&mut g, Action::Cast(tuvok)); // flash
    let (mut offers, mut asked) = (Vec::new(), Vec::new());
    run(&mut g, |g| {
        let l = g.legal_actions();
        if let Some(Decision::LpPaReselectAttack { attacker }) = g.decision {
            asked.push(attacker);
            assert!(!l.contains(&Action::ChoosePlayer(0)), "not its controller");
            return if attacker == a { Action::ChoosePlayer(2) } else { Action::No };
        }
        let o = object_targets(g);
        assert!(!o.contains(&home) && !o.contains(&tuvok), "attackers only");
        offers.push(o);
        if l.contains(&at_object(a)) {
            at_object(a)
        } else {
            at_object(b)
        }
    });
    assert_eq!(offers, vec![vec![a, b], vec![b]], "two different creatures");
    assert_eq!(asked, vec![a, b]);
    assert_eq!((g.defending_player(a), g.defending_player(b)), (2, 1));
    // "Up to two": none is fine.
    let mut g = multi(4);
    let a = put(&mut g, 0, "Savannah Lions");
    let tuvok = hand(&mut g, 0, "Tuvok, Chief Tactical Officer");
    attack(&mut g, &[(a, 1)]);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Cast(tuvok));
    run(&mut g, |g| {
        let l = g.legal_actions();
        *l.iter().find(|a| !matches!(a, Action::Target(_))).expect("may stop")
    });
    assert_eq!(g.defending_player(a), 1);
    // Outside the declare attackers step nothing triggers.
    let mut g = game2();
    let tuvok = hand(&mut g, 0, "Tuvok, Chief Tactical Officer");
    act(&mut g, Action::Cast(tuvok));
    run(&mut g, |g| panic!("asked {:?} {:?}", g.pending, g.decision));
    assert_eq!(g.obj(tuvok).zone, Zone::Battlefield);
}

#[test]
fn eccentric_pestfinder_is_prepared_at_each_end_step_and_makes_a_pest_per_opponent() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Eccentric Pestfinder");
    assert!(g.keywords(p).has(Keywords::TRAMPLE));
    turn_of(&mut g, 4, 1);
    assert!(!g.is_prepared(p), "no life gained on turn 3");
    // Life gained on seat 1's turn: prepared at that turn's end step.
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    let bears = put(&mut g, 1, "Grizzly Bears");
    let kiss = hand(&mut g, 0, "Last Kiss");
    cast_with(&mut g, kiss, pick(vec![Target::Object(bears)]));
    assert_eq!(life(&g)[0], 42);
    assert!(!g.is_prepared(p), "only at the end step");
    turn_of(&mut g, 5, 2);
    assert!(g.is_prepared(p));
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::CastOmen(p));
    settle(&mut g);
    assert!(!g.is_prepared(p));
    let pests = tokens(&g, 0, "Pest");
    assert_eq!(pests.len(), 3, "one per opponent");
    for q in 1..4 {
        assert!(tokens(&g, q, "Pest").is_empty());
    }
    let pest = pests[0];
    assert_eq!((g.power(pest), g.toughness(pest)), (1, 1));
    assert_eq!(g.colors_of(pest), [false, false, true, false, true], "black and green");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(pest)]));
    assert_eq!(life(&g)[0], 43, "the Pest died");
}

#[test]
fn furnace_celebration_pays_two_for_two_damage() {
    let mut g = multi(4);
    let f = put(&mut g, 0, "Furnace Celebration");
    let feeder = put(&mut g, 0, "Carrion Feeder");
    let sacrifice = |g: &mut Game, yes: bool| {
        let bears = put(g, 0, "Grizzly Bears");
        act(g, Action::Activate(feeder, 0));
        let mut offered = Vec::new();
        run(g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Yes) {
                return if yes { Action::Yes } else { Action::No };
            }
            if l.contains(&Action::Target(Target::Player(2))) {
                offered = l;
                return Action::Target(Target::Player(2));
            }
            *l.iter()
                .find(|a| matches!(a, Action::Pick(x) if *x == bears) || **a == at_object(bears))
                .unwrap_or(&l[0])
        });
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        offered
    };
    let l = sacrifice(&mut g, true);
    assert!(l.contains(&at_object(feeder)) && l.contains(&Action::Target(Target::Player(1))), "any target");
    assert_eq!(life(&g), [40, 40, 38, 40]);
    let untapped = |g: &Game| g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
    let before = untapped(&g);
    assert!(!sacrifice(&mut g, false).is_empty());
    assert_eq!(life(&g), [40, 40, 38, 40], "not paid");
    assert_eq!(untapped(&g), before);
    // An opponent's sacrifice doesn't count.
    let theirs = put(&mut g, 1, "Carrion Feeder");
    let elf = put(&mut g, 1, "Llanowar Elves");
    advance(&mut g, |g| g.pending == Pending::Priority(1));
    act(&mut g, Action::Activate(theirs, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Yes) && !l.contains(&Action::Target(Target::Player(2))));
        *l.iter().find(|a| matches!(a, Action::Pick(x) if *x == elf)).unwrap_or(&l[0])
    });
    assert_eq!(life(&g), [40, 40, 38, 40]);
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Casts with `a`, resolves with the first answers, and says how many lands paid for it.
fn paid(g: &mut Game, a: Action) -> usize {
    let before = untapped_lands(g, 0);
    act(g, a);
    let n = before - untapped_lands(g, 0);
    settle(g);
    n
}

/// Seat 0 at its declare attackers step with priority, `attacks` declared.
fn attacking(g: &mut Game, attacks: &[(ObjId, usize)]) {
    attack(g, attacks);
    settle(g);
    advance(g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.step, Step::DeclareAttackers);
}

#[test]
fn collective_override_counts_everyones_attackers() {
    for (mode, borgs, cards) in [(0, 2, 0), (1, 0, 2), (2, 2, 2)] {
        let mut g = multi(4);
        let a = put(&mut g, 0, "Savannah Lions");
        let b = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Llanowar Elves");
        let c = hand(&mut g, 0, "Collective Override");
        if mode == 2 {
            assert!(!g.legal_actions().contains(&Action::CastModal(c, 2)), "no commander");
            let bello = g.commanders[0].expect("a commander");
            cast_with(&mut g, bello, first);
        }
        attacking(&mut g, &[(a, 2), (b, 3)]);
        let before = g.players[0].hand.len() - 1;
        act(&mut g, Action::CastModal(c, mode));
        settle(&mut g);
        let made = tokens(&g, 0, "Borg");
        assert_eq!((made.len(), g.players[0].hand.len() - before), (borgs, cards));
        for t in made {
            assert!(g.types_of(t).artifact && g.types_of(t).creature);
            assert_eq!((g.power(t), g.toughness(t), g.colors_of(t)), (1, 1, [false; 5]));
        }
    }
    // An opponent's attack counts too.
    let mut g = multi(4);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Collective Override");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    act(&mut g, Action::AttackPlayer(theirs, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.step, Step::DeclareAttackers);
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Borg").len(), 1);
}

#[test]
fn gnarling_targ_pumps_klingons_and_warriors_once() {
    let mut g = multi(4);
    let targ = put(&mut g, 0, "Gnarling Targ");
    assert!(g.keywords(targ).has(Keywords::TRAMPLE));
    let both = put(&mut g, 0, "Grilka, Widowed Warrior"); // a Klingon Warrior
    let klingon = put(&mut g, 0, "Galvanizing Tenor");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Galvanizing Tenor");
    let base = |g: &Game| [both, klingon, bears, theirs, targ].map(|x| (g.power(x), g.toughness(x)));
    let before = base(&g);
    attacking(&mut g, &[(bears, 2)]);
    let after = base(&g);
    for i in 0..5 {
        let more = if i < 2 { 2 } else { 0 };
        assert_eq!(after[i], (before[i].0 + more, before[i].1), "{i}");
    }
    assert!(g.keywords(both).has(Keywords::TRAMPLE) && g.keywords(klingon).has(Keywords::TRAMPLE));
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE) && !g.keywords(theirs).has(Keywords::TRAMPLE));
    turn_of(&mut g, 4, 1);
    assert_eq!(base(&g), before, "until end of turn");
}

#[test]
fn grilka_steals_a_creature_that_makes_tapped_treasures() {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let mine = put(&mut g, 0, "Grizzly Bears");
    g.objects[angel.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Grilka, Widowed Warrior");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let o = object_targets(g);
        assert_eq!(o, vec![angel], "an opponent's creature");
        assert!(!o.contains(&mine));
        at_object(angel)
    });
    assert_eq!((g.obj(angel).controller, g.obj(angel).tapped), (0, false));
    let k = g.keywords(angel);
    assert!(k.has(Keywords::TRAMPLE) && k.has(Keywords::HASTE));
    attack(&mut g, &[(angel, 2)]);
    advance(&mut g, |g| g.step == Step::Main2 && g.pending == Pending::Priority(0));
    assert_eq!(life(&g), [40, 40, 36, 40]);
    let made = tokens(&g, 0, "Treasure");
    assert_eq!(made.len(), 4);
    assert!(made.iter().all(|&t| g.obj(t).tapped));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(angel).controller, 2, "until end of turn");
    assert!(tokens(&g, 2, "Treasure").is_empty());
}

#[test]
fn join_the_collective_counts_only_nonartifact_creatures() {
    let mut g = multi(4);
    let all = [
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 1, "Llanowar Elves"),
        put(&mut g, 2, "Serra Angel"),
        put(&mut g, 2, "Tower Gargoyle"), // an artifact creature
    ];
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Join the Collective");
    cast_with(&mut g, c, first);
    for x in all {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Borg").len(), 3);
}

#[test]
fn sins_of_the_father_through_its_three_chapters() {
    let mut g = multi(4);
    let elves = put(&mut g, 2, "Llanowar Elves");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let only = put(&mut g, 3, "Savannah Lions");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sins of the Father");
    act(&mut g, Action::Cast(c));
    let mut chose = Vec::new();
    run(&mut g, |g| {
        if let Pending::Decide(q) = g.pending {
            chose.push(q);
            assert_eq!(g.legal_actions().len(), 2, "elves or bears");
            return Action::Pick(bears);
        }
        first(g)
    });
    assert_eq!(chose, vec![2], "that opponent chooses");
    let zones = [elves, bears, only, mine].map(|x| g.obj(x).zone);
    assert_eq!(zones, [Zone::Battlefield, Zone::Graveyard, Zone::Graveyard, Zone::Battlefield]);
    turn_of(&mut g, 7, 0);
    settle(&mut g);
    let made = tokens(&g, 0, "Klingon Warrior");
    assert_eq!(made.len(), 3, "one per opponent");
    assert!(g.keywords(made[0]).has(Keywords::HASTE));
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 1));
    graveyard(&mut g, 2, "Serra Angel");
    graveyard(&mut g, 2, "Sol Ring");
    let before = life(&g);
    advance(&mut g, |g| g.turn == 11 && g.pending == Pending::ChooseTarget(0));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert!(g.players[2].graveyard.is_empty());
    assert!(!g.players[3].graveyard.is_empty());
    let lost: Vec<i32> = (0..4).map(|p| before[p] - life(&g)[p]).collect();
    assert_eq!(lost, [0, 2, 2, 2], "two creature cards");
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "sacrificed after III");
}

#[test]
fn own_the_day_costs_less_per_attacked_opponent_and_adds_a_combat() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Savannah Lions");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Own the Day");
    assert_eq!(paid(&mut g.clone(), Action::Cast(c)), 6);
    attack(&mut g, &[(a, 2), (b, 3)]);
    advance(&mut g, |g| g.step == Step::Main2 && g.pending == Pending::Priority(0));
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    assert_eq!(paid(&mut g, Action::Cast(c)), 4);
    assert!(!g.obj(a).tapped && !g.obj(b).tapped);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0) || g.turn > 3);
    assert_eq!(g.turn, 3, "an additional combat phase");
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| (g.step == Step::Main2 && g.pending == Pending::Priority(0)) || g.turn > 3);
    assert_eq!(g.turn, 3, "and another main phase");
}

#[test]
fn court_hussar_stays_only_if_white_was_spent() {
    for (lands, stays) in [
        (["Island", "Island", "Island"], false),
        (["Island", "Island", "Plains"], true),
    ] {
        let mut g = game_with(2, 0);
        for l in lands {
            put(&mut g, 0, l);
        }
        let c = hand(&mut g, 0, "Court Hussar");
        let top: Vec<ObjId> = g.players[0].library.iter().copied().collect();
        let (cards, library) = (g.players[0].hand.len() - 1, top.len());
        act(&mut g, Action::Cast(c));
        let mut offered = 0;
        run(&mut g, |g| {
            let l = g.legal_actions();
            if offered == 0 {
                offered = l.iter().filter(|a| matches!(a, Action::Pick(_))).count();
                assert!(!l.contains(&Action::No), "one must be taken");
            }
            l[0]
        });
        assert_eq!(offered, 3);
        assert_eq!(g.players[0].hand.len(), cards + 1);
        assert_eq!(g.players[0].library.len(), library - 1);
        let zone = if stays { Zone::Battlefield } else { Zone::Graveyard };
        assert_eq!(g.obj(c).zone, zone, "{lands:?}");
    }
}

#[test]
fn plague_boiler_boils_over_at_three_counters() {
    let mut g = game2();
    let p = put(&mut g, 0, "Plague Boiler");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(p).kind_counters, 0, "only your upkeep");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(p).kind_counters, 1);
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(p).kind_counters, 2, "put one on");
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, no_or_first);
    assert_eq!(g.obj(p).kind_counters, 1, "or take one off");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Sol Ring");
    let lands = [0, 1].map(|q| g.permanents(q).filter(|&x| g.types_of(x).land).count());
    g.objects[p.0 as usize].kind_counters = 2;
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, yes_or_first);
    for x in [p, mine, theirs] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    assert_eq!([0, 1].map(|q| g.permanents(q).count()), lands, "the lands stay");
}

#[test]
fn tanglespan_lookout_draws_for_each_of_your_auras() {
    let mut g = game2();
    let lookout = put(&mut g, 0, "Tanglespan Lookout");
    let cards = |g: &Game| g.players[0].hand.len();
    let rancor = hand(&mut g, 0, "Rancor");
    let before = cards(&g) - 1;
    cast_with(&mut g, rancor, pick(vec![Target::Object(lookout)]));
    assert_eq!(cards(&g), before + 1);
    // A bestowed Aura counts; the same card as a creature doesn't.
    let n = hand(&mut g, 0, "Nighthowler");
    let before = cards(&g) - 1;
    act(&mut g, Action::CastAlternative(n));
    run(&mut g, pick(vec![Target::Object(lookout)]));
    assert_eq!(g.obj(n).attached_to.map(|x| x.0), Some(lookout));
    assert_eq!(cards(&g), before + 1);
    graveyard(&mut g, 0, "Grizzly Bears"); // Nighthowler isn't 0/0
    let n = hand(&mut g, 0, "Nighthowler");
    let before = cards(&g) - 1;
    cast_with(&mut g, n, first);
    assert_eq!(g.obj(n).zone, Zone::Battlefield);
    assert_eq!(cards(&g), before);
}

#[test]
fn banquet_guests_enter_with_twice_x_and_eat_food() {
    let food = cid("Food");
    let mut g = game2();
    let c = hand(&mut g, 0, "Banquet Guests");
    assert_eq!(paid(&mut g, Action::CastX(c, 3)), 5);
    assert_eq!((g.obj(c).counters, g.power(c)), (6, 6));
    assert!(!g.legal_actions().contains(&Action::Activate(c, 0)), "no Food");
    // Affinity for Foods.
    for _ in 0..2 {
        g.add_card(0, food, Zone::Battlefield);
    }
    g.add_card(1, food, Zone::Battlefield);
    let d = hand(&mut g, 0, "Banquet Guests");
    assert_eq!(paid(&mut g, Action::CastX(d, 3)), 3, "two of your Foods");
    assert_eq!(g.obj(d).counters, 6);
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert!(g.keywords(d).has(Keywords::INDESTRUCTIBLE) && !g.keywords(c).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(named(&g, 0, "Food").len(), 1);
}
