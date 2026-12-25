//! Cards push 5, lane SA: post-rotation Standard cards. Scripts in src/scripts/w5_sa.rs. Helpers from handoff/push4/test_helpers.rs.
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

fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Through combat damage to the second main phase, no blocks, triggers answered with the first choice.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

fn creature_targets_of(g: &Game) -> Vec<ObjId> {
    object_targets(g)
}

fn power(g: &Game, x: ObjId) -> i32 {
    g.power(x)
}

fn toughness(g: &Game, x: ObjId) -> i32 {
    g.toughness(x)
}

fn plus(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

#[test]
fn every_lane_w5_sa_card_is_supported() {
    // Parked, one line per card:
    // Theorist's Sanctum: [needs:other] behold-a-Jace land (Temple of the Dragon Queen's reveal-or-control flag leaves it unsupported and it entered untapped)
    // Federation Field Medic: [needs:branch] mode 2 "draw a card if you control a permanent with a counter on it" (only Condition::ControlCreatureWithCounter, creatures only)
    // Borg Cube: [needs:other] assimilate (exiled-with link, Borg artifact creature, +1/+1 counter); station 12+ grant
    // Captain James T. Kirk: [needs:branch] "choose one; with no cards in hand, one or more instead"
    // Captain Jean-Luc Picard: [needs:other] search a Spacecraft onto the battlefield with seven charge counters
    // Death Is Irrelevant: [needs:other] assimilate
    // Dr. Beverly Crusher: [needs:other] a lifegain trigger of your permanents triggers an additional time
    // Dr. Joseph M'Benga: [needs:counters] doubling every kind of counter put on your creatures (only +1/+1 doubling exists)
    // Georgiou, Terran Emperor: [needs:other] "you don't lose the game for having 0 or less life"
    // Infinite Diversity: [needs:count][needs:copy] Federation (creature types among non-Borg creatures); X copies cast free
    // Khan, Vengeful Heart: [needs:choice] "sacrifice another creature or artifact": MaySacrificeArtifactOrCreature offers the source too
    // Lieutenant Commander Data: [needs:counters] remove three counters (any kinds) from among creatures you control as a cost, the player choosing
    // Mr. Spock, Science Officer: [needs:other] "if you would draw a card, draw two instead" (only the not-first-in-draw-step version exists)
    // Q, Stacking the Deck: [needs:other] grants an exiled card an activated ability usable from exile (copy and cast)
    // Quark, Humble Proprietor: [needs:other] "You can't sacrifice Treasure tokens"
    // Rok-Tahk, Budding Scientist: [needs:token=Murf, legendary 0/1 green Ooze Slug creature token with indestructible] (grant "{T}: Add {G}{G}" to your creatures unchecked)
    // Scotty, Miracle Worker: [needs:zone-cast] beam me up granted to graveyard cards
    // Seven of Nine, Unassimilated: [needs:other] activated "base power and toughness become 7/9" with no duration
    // Starfleet Academy: [needs:count] Federation (creature types among non-Borg creatures you control)
    // All Good Things...: [needs:other] cards exiled with the Saga from hand, and "all share a card type"
    // Branching Timeline: [needs:other] reveal the top X, all permanent cards onto the battlefield tapped, rest bottom random
    // Brazen Bluff: [needs:branch][needs:zone-cast] that player may exile the spell; if not, cast a noncreature spell from hand free
    // Captain Benjamin Sisko: [needs:keyword-trigger] dilemma (modes chosen) count; [needs:zone-cast] free casts from exiled cards
    // Captain Jonathan Archer: [needs:token=Porthos, legendary 1/1 green Dog creature token][needs:count] Federation
    // Dathon, His Heart Open: [needs:counters] "choose a counter on target enchantment, put another of that kind"; Saga-spell branch on cast
    // Deep Space Scan: [needs:other] "no maximum hand size until your next turn" on its own (only bundled in Enter the Infinite)
    // Dr. Leonard "Bones" McCoy: [needs:other] mode 2: a chosen creature's "when it dies this turn, return it at the next end step with a +1/+1 counter"
    // Elim Garak, Simple Tailor: [needs:keyword-trigger] dilemma ("whenever you face a dilemma")
    // Federation Resupply: [needs:zone-cast] beam me up
    // Gowron, Eager for Battle: [needs:branch] "if you sacrificed a Klingon this way" on a sacrifice-another cost
    // Gwyndala, the Progeny: [needs:token=Neuroflux Heirloom, colorless Equipment artifact token with "Equipped creature gets +1/+1" and equip {2}][needs:copy] Equipment tokens become copies
    // H.M.S. Bounty, Unlikely Timeship: [needs:branch] extra turn if you control a Whale and haven't begun an extra turn this game
    // Holo-Engineer: [needs:other] token replacement: created tokens become 3/3 Illusion artifact creature tokens
    // Kai Winn, Faithless Leader: [needs:choice] choose a nonland card name, cast or activate by that name
    // Kira Nerys, Firebrand: [needs:other] your creatures enter tapped and attacking while you control an attacker
    // Live Long and Prosper: [needs:other] "no maximum hand size until your next turn" on its own
    // Lt. Cmdr. Geordi La Forge: [needs:counters] doubling charge counters put on your artifacts
    // Lwaxana Troi, Charming Guest: [needs:other] a chosen creature's triggers trigger twice while she stays tapped
    // Miles O'Brien, Transporter Ops: [needs:branch] "if a permanent was returned to your hand from the battlefield this turn"
    // Nog, Ambitious Cadet: [needs:other] becomes another creature type with base P/T and granted abilities, no duration
    // Nyota Uhura, Communications: [needs:other] chosen number 0-10, MV only (OpponentCastsChosenNumber also matches power/toughness, 1-10)
    // Overflow Submatrix: [needs:zone-cast] cast an artifact creature spell from your graveyard once each turn with a finality counter
    // Peace in Our Time: [needs:other] each player may draw at their combat; they can't attack; peace counters, alt win
    // Romulan Bird-of-Prey: [needs:branch] hexproof and charge-counter trigger only while it isn't a creature
    // Salt Vampire: [needs:branch] "if you do, that player exiles it, then draws": ChooseExileFromHandLinked has no if-you-do, so the draw would happen when nothing is chosen
    // Sarek, Federation Ambassador: [needs:count] Federation
    // Sulu, Space Swashbuckler: [needs:branch] "if an Equipment or Spacecraft entered under your control this turn"
    // The Caretaker: [needs:keyword-trigger] dilemma
    // The City on the Edge of Forever: [needs:other] phase out all artifacts and creatures; "permanents can't phase in" token
    // The Holodeck: [needs:zone-cast] play a permanent card from graveyard once each turn
    // The Inner Light: [needs:other] II: a chosen creature's "deals combat damage to a player this turn, draw that many"
    // The Wrath of Khan: [needs:other] I: delayed "at the next combat this turn, gain control"
    // U.S.S. Enterprise-D, Galaxy-Class: [needs:keyword-trigger] "charge counters put on it for the first time each turn"
    // U.S.S. Reliant, From Hell's Heart: [needs:other] reanimate with a finality counter (only cast-from-graveyard finality exists)
    // Will Riker, First in the Field: [needs:other] reveal until two lands, onto the battlefield, sacrifice them at your next end step
    // Worf, Intelligence Contractor: [needs:other] stolen creatures become Warriors until end of turn (no until-EOT subtype)
    // 70,000 Light-Years from Home: [needs:other] exiled permanent's controller may search a basic land to hand
    // Adversary by Algorithm: [needs:zone-cast] beam me up
    // Beckett Mariner, Impetuous Ensign: [needs:counters] promotion counters
    // Brad Boimler, Eager Ensign: [needs:counters] "that many plus one" counter replacement until end of turn
    // Cloak and Phaser: [needs:cost] costs {X} less, X differently named lands
    // Combadge: [needs:copy] "When you cast this spell, copy it"; Communicator-attached check
    // Conquest Mission: [needs:keyword-trigger] "a nontoken artifact you control enters" (lane TB parked it)
    // Daniels, Temporal Agent: [needs:cost] graveyard ability "put this card from your graveyard on the bottom of your library"
    // Dominion Saboteur: [needs:copy] clone with copied counters
    // Dr. McCoy, Surly Surgeon: [needs:other] destroy replacement: remove +1/+1 counters and heal
    // Energize: [needs:zone-cast] beam me up
    // Ensign Pavel Chekov: [needs:other] each opponent exiles top X; choose a land per opponent to play
    // Erica Ortegas, Plucky Pilot: [needs:other] delayed "return a land you control to hand at the next end step" after the may
    // Exploratory Mission: [needs:other] exile until a nonland card, play this turn; conditional mana
    // Gabriel Lorca, Mirror Menace: [needs:keyword-trigger] dilemma
    // Hoshi Sato, Exolinguist: [needs:count] Federation
    // Jett Reno, Problem Solver: [needs:keyword-trigger] dilemma
    // Ravenous Cosmozoan: [needs:cost] {1} less per noncreature, nonland card in your graveyard
    // Saavik, Stoic Student: [needs:count] Federation
    // Seven of Nine: [needs:keyword-trigger] dilemma
    // Species 8472: [needs:other] can't be the target of abilities from artifact sources opponents control; can't be blocked by artifact creatures
    // Sylvia Tilly, Joy of Discovery: [needs:cost] "pay {1} and exile a card from your graveyard" reflexive at combat
    // Targ Wrangler: [needs:other] "sacrifice a nonland permanent" (only any-permanent or may versions)
    // Tell Me What You See: [needs:keyword-trigger] dilemma
    // The Measure of a Man: [needs:other] III returns "the exiled card" from chapter I
    // There's Coffee in that Nebula: [needs:zone-cast] beam me up
    // Transporter Malfunction: [needs:zone-cast] beam me up
    // U.S.S. Voyager, Lone Wanderer: [needs:other] reveal until two lands, onto the battlefield tapped
    // Vulcan Mind-Meld: [needs:other] face-down exile and cross-play
    // Warp Speed: [needs:cost] activation {X} less, X differently named lands; Planet card search
    // Zefram Cochrane, Warp Pioneer: [needs:zone-cast] cast an artifact spell from the top once each turn
    // Zero, Incorporeal Sensate: [needs:zone-cast] owner may play the exiled card for {2} more
    // Astute Terraformer: [needs:cost] activation {X} less, X differently named lands
    // Automated Warfare System: [needs:choice] "sacrifice another creature or artifact": the offered sacrifice includes the source
    // Boarding Action: [needs:zone-cast] beam me up
    // Dahar Master: [needs:choice] "sacrifice another nonland permanent": MaySacrificeNonland offers the source too
    // Eject the Warp Core: [needs:cost] kicker—sacrifice an artifact or creature (only creature)
    // Final Frontier: [needs:zone-cast] beam me up
    // Guidance Failure: [needs:cost] {1} less if it targets an attacking creature
    // Melkotian Adjudicator: [needs:keyword-trigger] dilemma
    // Obsidian Order Operative: [needs:keyword-trigger] dilemma
    // Open Communications: [needs:zone-cast] beam me up
    // Pattern Buffer Preservation: [needs:zone-cast] beam me up
    // Pure Energy: [needs:zone-cast] beam me up
    // Suus Mahna Practitioner: [needs:cost] activation {X} less, X differently named lands
    // Loyal Tutor: [needs:other] search for a planeswalker card (no SearchFor)
    // Entrust the Spark: [needs:other] search for a planeswalker card
    // Gideon's Memorial: [needs:other] mana spendable only on planeswalker spells
    // Guiding Hydra: [needs:counters] "you may remove a +1/+1 counter from this creature. If you do"
    // The Doctor, EMH: [needs:counters] "each creature you control with a counter on it" (any kind) for putting counters
    // Those Old Scientists: [needs:other] II "artifact, instant, or sorcery card" graveyard target; III targeted graveyard cards shuffled into their owners' libraries
    // V'Ger, the Intruder: [needs:other] mode 2: creatures your opponents control get -1/-0 until your next turn (only one-slot PumpUntilYourNextTurn)
    // Dathon and Picard at El-Adrel: [needs:other] mode 2: each opponent sacrifices a nontoken artifact or enchantment
    // First Contact: [needs:branch] "if this spell is the first spell you've cast this game"; may put a milled permanent card into hand
    // I'm a Doctor, Not a . . .: [needs:other] becomes a Doctor and loses all other creature types until end of turn
    // Pet Sehlat: [needs:other] "This creature can't attack alone"
    // Starfleet Spanner Jockey: [needs:other] attacks as though it didn't have defender while you've cast a noncreature spell this turn
    // Stray from History: [needs:other] mode 1 "one or two target creature and/or Spacecraft cards"; mode 2 reveal-and-exile a nonland card
    // Temporal Conqueror: [needs:branch] "return a land card from your graveyard to your hand. If you can't, create a Treasure"
    // Ajani Resolute: [needs:other] −10 emblem "Creatures you control get +2/+2" (no such EmblemKind)
    // Ajani Unrelenting: [needs:keyword-trigger] "Whenever you activate a loyalty ability"
    // Avatar of Burgeoning Echoes: [needs:other] planeswalkers you control gain a loyalty ability
    // Bloodline Recollector // Ancestral Craving: [needs:count] "if three or more creatures died this turn"
    // Chandra, Chill of Compliance: [needs:other] +1 surveil-then-hand branch; mana only for noncreature spells; −X stun counters
    // Chandra, Torch of Defiance: [needs:branch] +1 "you may cast that card. If you don't, 2 damage to each opponent"
    // Darklight Phoenix: [needs:count] "if two or more creatures died this turn"
    // Enlightened Confidant: [needs:branch] surveil, then the card back to hand if its MV is at most the life gained this turn
    // Garruk, Curse Breaker: [needs:other] −4: until your next turn, creatures attacking your opponents get +2/+2 and trample
    // Garruk, Veiled Butcher: [needs:branch] −2 "if you sacrificed a creature this way"; −3 "for each opponent who didn't discard two nonland cards"
    // Hexhaven Invigorator: [needs:keyword-trigger] "whenever this creature is dealt damage", search up to that many lands
    // Omnipresence: [needs:zone-cast] free casts with MV at most your creature count
    // Overwrite the Multiverse: [needs:count] empower Jace X, X creatures exiled this way
    // Seasoned Cryomancer: [needs:other] reflexive "when you discard one or more nonland cards this way, tap up to that many"; graveyard-exile cost
    // Uldaros Theorix: [needs:copy][needs:zone-cast] copies of exiled cards cast free with total MV 6
    // Codie, Ravenous Codex: [needs:copy] "whenever you cast a prepared spell, copy it"; each creature becomes prepared
    // Cruel Calculations: [needs:count] cards put into target player's graveyard from their library this turn
    // Dark Matter Manipulator: [needs:count] "+2/+0 for every seven cards in your graveyard"
    // Extrapolate the Impossible: [needs:other] cards from outside the game
    // Gideon the Oathless: [needs:keyword-trigger] "whenever an opponent activates a loyalty ability"
    // Hungering Puppetbeast: [needs:choice] "your choice of trample, hexproof, or haste" on an activated ability
    // Identity Echo: [needs:other] reveal until a creature or planeswalker card, onto the battlefield, rest bottom random
    // Jace's Machinations: [needs:other] Jace loyalty abilities at instant speed
    // Jace, Reality Sculptor: [needs:count] empower Jace X (Islands); −3 attackers get -5/-0 until your next turn; 0: library exile
    // Liliana the Faultless: [needs:keyword-trigger] "another creature or planeswalker you control enters"
    // Liliana the Repentant: [needs:keyword-trigger] "another creature or planeswalker you control enters"
    // Lyra, Tolarian Archangel: [needs:token=3/3 blue Angel creature token with flying][needs:count] drawn three or more cards this turn
    // Master of Barbs: [needs:keyword-trigger] "whenever one or more opponents are dealt noncombat damage"
    // Null Summoner: [needs:zone-cast] cast the exiled card with threshold
    // Proctor of Potential: [needs:zone-cast] return from graveyard "only if you've scried or surveilled this turn"
    // Puppet Crafting: [needs:other] enchanted artifact/enchantment becomes a 5/5 Construct creature; graveyard return ability
    // Pyre Rhymer // Molten Tide: [needs:other] Molten Tide: Mountains tapped for mana add an additional {R} until end of turn
    // Repurposed Enforcer: [needs:count] empower Jace X, X creatures you control
    // Sanctum Lurker: [needs:other] planeswalkers survive 0 loyalty; granted loyalty ability
    // Solarium Sentry: [needs:keyword-trigger] "whenever an opponent casts a spell with mana value 2 or less"
    // Solitary Cell: [needs:cost] "discard a legendary card" as a cost
    // Tam, the Possibility: [needs:count] proliferate X, planeswalker types among your planeswalkers; planeswalker cost reduction
    // Variable Chaser // Arc of Fortune: [needs:other] Arc of Fortune: each player may discard their hand and draw seven
    // Verdant Kraken: [needs:token=3/3 green Forest Tentacle land creature token with "{T}: Add {G}."]
    // Vindictive Triumph: [needs:branch] "if that permanent's mana value was 3 or less, return it tapped under your control"
    // Arni, Renowned Champion: [needs:keyword-trigger] the entering creature's power (parked in w3_c_a too)
    // Clash of Elements: [needs:choice] owner chooses top of library (then 2 damage) or bottom
    // Command the Stage: [needs:other] counters on each other Wizard token (other than the new Cadet); noncombat-damage-last-turn return
    // Countersculpt: [needs:cost] "behold a Jace or pay {1}" (only the optional behold exists)
    // Danitha, Spear of Agony: [needs:keyword-trigger] "whenever you cast a spell that targets an opponent or their creature"
    // Danitha, Sword of Hope: [needs:keyword-trigger] "an Equipment spell or a spell that targets a creature you control", once each turn
    // Desperate Futurescribe: [needs:branch] "if you've scried or surveilled this turn"
    // Edgar, Ancient Bloodlord: [needs:cost] "sacrifice another creature or planeswalker"; creature-or-planeswalker dies trigger
    // Essence Burn: [needs:other] target "black or green creature or planeswalker" (one-color filter only)
    // Fblthp, Impossibly Lost: [needs:keyword-trigger] opponents dealt combat damage during your turn; win on empty library; shuffles himself
    // Edgar, Moonlit Sovereign: [needs:other] "if you didn't cast a spell this turn" (W3cESpellsCastThisTurnAtLeast inside a W3cB If leaves the card unsupported)
    // Ajani's Anguish: [needs:other] the enters trigger's DamageX doesn't read the X the permanent was cast with
    for &name in bolt_cards::scripts::W5_SA_SCRIPTED {
        supported(name);
    }
}

fn obj_t(x: ObjId) -> Target {
    Target::Object(x)
}

fn top(g: &Game, p: usize) -> ObjId {
    *g.players[p].library.last().unwrap()
}

#[test]
fn excalbian_gamemaster_makes_an_officer_per_land_name_and_grows_on_deaths() {
    let mut g = game2();
    let gm = hand(&mut g, 0, "Excalbian Gamemaster");
    cast_with(&mut g, gm, first);
    // Five basic land names.
    assert_eq!(tokens(&g, 0, "Officer").len(), 5);
    let gm = named(&g, 0, "Excalbian Gamemaster")[0];
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![obj_t(bears), obj_t(gm)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(plus(&g, gm), 1);
}

#[test]
fn maco_strike_team_makes_a_tapped_officer_when_a_far_opponent_targets_your_creature() {
    let mut g = game_n(4);
    put(&mut g, 0, "MACO Strike Team");
    let bears = put(&mut g, 0, "Grizzly Bears");
    // Your own spell: nothing.
    let giant = hand(&mut g, 0, "Giant Growth");
    act(&mut g, Action::Cast(giant));
    run(&mut g, pick(vec![obj_t(bears)]));
    assert!(tokens(&g, 0, "Officer").is_empty());
    turn_of(&mut g, 5, 2);
    let shock = hand(&mut g, 2, "Shock");
    act(&mut g, Action::Cast(shock));
    run(&mut g, pick(vec![obj_t(bears)]));
    let t = tokens(&g, 0, "Officer");
    assert_eq!(t.len(), 1);
    assert!(g.obj(t[0]).tapped);
    assert!(tokens(&g, 2, "Officer").is_empty());
}

#[test]
fn hologram_janeway_counters_a_creature_when_attacking_with_total_power_8() {
    let mut g = game2();
    let jane = put(&mut g, 0, "Hologram Janeway");
    let big = put(&mut g, 0, "Fusion Elemental");
    attack_with(&mut g, &[big], 1, pick(vec![obj_t(jane)]));
    assert_eq!(plus(&g, jane), 1);
}

#[test]
fn hologram_janeway_does_nothing_below_total_power_8() {
    let mut g = game2();
    let jane = put(&mut g, 0, "Hologram Janeway");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[bears], 1, first);
    assert_eq!(plus(&g, jane) + plus(&g, bears), 0);
}

#[test]
fn kirk_commanding_officer_impulses_on_a_big_attack_and_sacrifices_to_destroy() {
    let mut g = game2();
    let kirk = put(&mut g, 0, "Kirk, Commanding Officer");
    let big = put(&mut g, 0, "Fusion Elemental");
    let card = top(&g, 0);
    attack_with(&mut g, &[big], 1, first);
    assert_eq!(g.obj(card).zone, Zone::Exile);
    finish_combat(&mut g);
    let ring = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(kirk, 0));
    run(&mut g, pick(vec![obj_t(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(kirk).zone, Zone::Graveyard);
}

#[test]
fn laan_stops_a_blocker_on_a_big_attack() {
    let mut g = game2();
    put(&mut g, 0, "La'An Noonien-Singh, Security");
    let big = put(&mut g, 0, "Fusion Elemental");
    let bears = put(&mut g, 1, "Grizzly Bears");
    attack_with(&mut g, &[big], 1, pick(vec![obj_t(bears)]));
    assert!(g.keywords(bears).has(Keywords::CANT_BLOCK));
}

#[test]
fn una_chin_riley_pumps_an_attacker_with_first_strike() {
    let mut g = game2();
    let una = put(&mut g, 0, "Una Chin-Riley, Number One");
    let big = put(&mut g, 0, "Fusion Elemental");
    attack_with(&mut g, &[big], 1, |g: &Game| {
        assert!(!object_targets(g).contains(&una), "only attackers");
        pick(vec![obj_t(big)])(g)
    });
    assert_eq!(g.power(big), 10);
    assert!(g.keywords(big).has(Keywords::FIRST_STRIKE));
}

#[test]
fn picard_leading_by_example_gives_his_power() {
    let mut g = game2();
    let picard = put(&mut g, 0, "Picard, Leading by Example");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(picard, 0));
    assert!(!object_targets(&g).contains(&picard));
    run(&mut g, pick(vec![obj_t(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    assert!(g.obj(picard).tapped);
}

#[test]
fn dominion_supervisor_counters_and_tramples_creatures_with_counters() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let sup = hand(&mut g, 0, "Dominion Supervisor");
    act(&mut g, Action::Cast(sup));
    run(&mut g, pick(vec![obj_t(bears)]));
    let sup = named(&g, 0, "Dominion Supervisor")[0];
    assert_eq!(g.power(bears), 3);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    assert!(!g.keywords(sup).has(Keywords::TRAMPLE));
}

#[test]
fn anthropological_mission_rummages_until_three_quests() {
    let mut g = game2();
    let m = put(&mut g, 0, "Anthropological Mission");
    for k in 1..=3 {
        let spell = hand(&mut g, 0, "Divination");
        let size = g.players[0].hand.len();
        cast_with(&mut g, spell, first);
        assert_eq!(g.obj(m).quest, k);
        // -Divination, +1 from the Mission, -1 discarded (not at three), +2 from Divination.
        let want = if k < 3 { size + 1 } else { size + 2 };
        assert_eq!(g.players[0].hand.len(), want, "cast {k}");
    }
}

#[test]
fn support_mission_counters_entering_creatures_two_at_five_quests() {
    let mut g = game2();
    let m = put(&mut g, 0, "Support Mission");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(plus(&g, b), 1);
    assert_eq!(g.obj(m).quest, 1);
    g.objects[m.0 as usize].quest = 4;
    let b2 = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b2, first);
    assert_eq!(plus(&g, b2), 2);
    assert_eq!(g.obj(m).quest, 5);
}

#[test]
fn vengeance_mission_drains_the_far_opponent_on_each_death() {
    let mut g = game_n(4);
    let m = put(&mut g, 0, "Vengeance Mission");
    for (k, want) in [(0, 39), (6, 37)] {
        g.objects[m.0 as usize].quest = k;
        let bears = put(&mut g, 1, "Grizzly Bears");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        run(&mut g, pick(vec![obj_t(bears), Target::Player(2)]));
        assert_eq!(life(&g), vec![40, 40, want, 40]);
    }
}

#[test]
fn planetary_bombardment_deals_four_after_a_death() {
    let mut g = game2();
    let crab = put(&mut g, 1, "Ancient Crab");
    let pb = hand(&mut g, 0, "Planetary Bombardment");
    act(&mut g, Action::Cast(pb));
    run(&mut g, pick(vec![obj_t(crab)]));
    assert_eq!(g.obj(crab).damage, 2);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![obj_t(bears)]));
    let crab2 = put(&mut g, 1, "Ancient Crab");
    let pb = hand(&mut g, 0, "Planetary Bombardment");
    act(&mut g, Action::Cast(pb));
    run(&mut g, pick(vec![obj_t(crab2)]));
    assert_eq!(g.obj(crab2).damage, 4);
}

#[test]
fn shields_up_protects_and_counters_only_a_creature() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let s = hand(&mut g, 0, "Shields Up!");
    act(&mut g, Action::Cast(s));
    run(&mut g, pick(vec![obj_t(bears)]));
    let k = g.keywords(bears);
    assert!(k.has(Keywords::HEXPROOF) && k.has(Keywords::INDESTRUCTIBLE));
    assert_eq!(plus(&g, bears), 1);
    let s = hand(&mut g, 0, "Shields Up!");
    act(&mut g, Action::Cast(s));
    run(&mut g, pick(vec![obj_t(ring)]));
    assert!(g.keywords(ring).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(plus(&g, ring), 0);
}

#[test]
fn khan_scream_deals_twice_x_and_exiles() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Ordinary Bear");
    let big = put(&mut g, 1, "Fusion Elemental");
    let k = hand(&mut g, 0, "Khaaaaaaaaaaaannn!");
    act(&mut g, Action::CastX(k, 3));
    run(&mut g, pick(vec![obj_t(big)]));
    assert_eq!(g.obj(big).damage, 6);
    let k = hand(&mut g, 0, "Khaaaaaaaaaaaannn!");
    act(&mut g, Action::CastX(k, 3));
    run(&mut g, pick(vec![obj_t(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Exile);
}

#[test]
fn in_the_pale_moonlight_edicts_each_opponent_investigates_then_makes_romulans() {
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let saga = hand(&mut g, 0, "In the Pale Moonlight");
    cast_with(&mut g, saga, first);
    assert!(theirs.iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    turn_of(&mut g, 7, 0);
    let clue = tokens(&g, 0, "Clue");
    assert_eq!(clue.len(), 1);
    let sac = Action::Pick(clue[0]);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Decide(_)) && g.legal_actions().contains(&sac)
    });
    act(&mut g, sac);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Romulan").len(), 2);
    assert!(tokens(&g, 0, "Clue").is_empty());
}

#[test]
fn in_the_pale_moonlight_chapter_one_offers_only_nontoken_creatures() {
    let mut g = game_n(4);
    let token = put(&mut g, 2, "Grizzly Bears");
    g.objects[token.0 as usize].copy_token = true; // stands in for a creature token
    assert!(g.is_token(token));
    let a = put(&mut g, 2, "Savannah Lions");
    let b = put(&mut g, 2, "Serra Angel");
    let saga = hand(&mut g, 0, "In the Pale Moonlight");
    let mut offered = Vec::new();
    cast_with(&mut g, saga, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::Decide(2)) {
            offered = l.clone();
            return Action::Pick(b);
        }
        l[0]
    });
    assert!(offered.contains(&Action::Pick(a)) && offered.contains(&Action::Pick(b)));
    assert!(!offered.contains(&Action::Pick(token)), "a token isn't offered");
    assert_eq!(g.obj(b).zone, Zone::Graveyard, "seat 2's choice");
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert_eq!(g.obj(token).zone, Zone::Battlefield);
}

#[test]
fn in_the_pale_moonlight_chapter_three_may_be_declined() {
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let saga = hand(&mut g, 0, "In the Pale Moonlight");
    cast_with(&mut g, saga, first);
    turn_of(&mut g, 7, 0);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    let mut asked = false;
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Decide(0)) && g.legal_actions().contains(&Action::No)
    });
    if matches!(g.pending, Pending::Decide(0)) {
        asked = true;
        act(&mut g, Action::No);
    }
    settle(&mut g);
    assert!(asked, "the sacrifice is optional");
    assert!(tokens(&g, 0, "Romulan").is_empty(), "no sacrifice, no Romulans");
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}

#[test]
fn deanna_troi_gives_other_entering_creatures_a_counter() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Deanna Troi, Psychic Counsel");
    cast_with(&mut g, d, first);
    let d = named(&g, 0, "Deanna Troi, Psychic Counsel")[0];
    assert_eq!(plus(&g, d), 0);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(plus(&g, b), 1);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(plus(&g, theirs), 0);
}

#[test]
fn captain_pike_counts_land_names_and_plays_lands_from_the_top() {
    let mut g = game2();
    let pike = put(&mut g, 0, "Captain Pike, Fullness of Time");
    assert_eq!((g.power(pike), g.toughness(pike)), (5, 5));
    put(&mut g, 0, "Command Tower");
    assert_eq!((g.power(pike), g.toughness(pike)), (6, 6));
    let t = top(&g, 0);
    act(&mut g, Action::PlayLand(t));
    assert_eq!(g.obj(t).zone, Zone::Battlefield);
}

#[test]
fn destruction_of_praxis_shrinks_everything_and_makes_klingons_at_six_names() {
    let mut g = game2();
    let big = put(&mut g, 1, "Fusion Elemental");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "The Destruction of Praxis");
    cast_with(&mut g, p, first);
    assert_eq!(g.power(big), 3);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert!(tokens(&g, 0, "Klingon Warrior").is_empty());
    put(&mut g, 0, "Command Tower");
    let p = hand(&mut g, 0, "The Destruction of Praxis");
    cast_with(&mut g, p, first);
    assert_eq!(g.obj(big).zone, Zone::Graveyard);
    // The tokens come after the -6/-6, so they survive.
    assert_eq!(tokens(&g, 0, "Klingon Warrior").len(), 2);
}

fn to_combat_target(g: &mut Game, x: ObjId) {
    advance(g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(g, Action::Target(obj_t(x)));
    settle(g);
}

#[test]
fn cantankerous_captain_pumps_and_adds_menace_only_at_total_power_8() {
    let mut g = game2();
    put(&mut g, 0, "Cantankerous Captain");
    let bears = put(&mut g, 0, "Grizzly Bears");
    to_combat_target(&mut g, bears);
    assert_eq!(g.power(bears), 3);
    assert!(!g.keywords(bears).has(Keywords::MENACE));
    let mut g = game2();
    put(&mut g, 0, "Cantankerous Captain");
    let big = put(&mut g, 0, "Fusion Elemental");
    to_combat_target(&mut g, big);
    assert_eq!(g.power(big), 9);
    assert!(g.keywords(big).has(Keywords::MENACE));
}

#[test]
fn sarcophagus_pumps_others_and_charges_on_deaths() {
    let mut g = game2();
    let sarc = put(&mut g, 0, "Sarcophagus, Ship of the Dead");
    let mine = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(mine), 3);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![obj_t(theirs)]));
    assert_eq!(g.obj(sarc).kind_counters, 1);
    // A creature at ten: no more counters.
    g.objects[sarc.0 as usize].kind_counters = 10;
    let other = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![obj_t(other)]));
    assert_eq!(g.obj(sarc).kind_counters, 10);
}

#[test]
fn worf_honor_bound_taps_two_for_a_counter_and_doubles_on_big_attacks() {
    let mut g = game2();
    let worf = put(&mut g, 0, "Worf, Honor-Bound Warrior");
    let mem = put(&mut g, 0, "Memnite");
    act(&mut g, Action::ActivateWith(worf, 0, mem));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(worf)) {
            Action::Pick(worf)
        } else {
            l[0]
        }
    });
    assert_eq!(plus(&g, worf), 1);
    assert!(g.obj(worf).tapped && g.obj(mem).tapped);
    let mut g = game2();
    let worf = put(&mut g, 0, "Worf, Honor-Bound Warrior");
    let big = put(&mut g, 0, "Fusion Elemental");
    attack_with(&mut g, &[worf, big], 1, first);
    assert_eq!(g.power(worf), 2);
}

#[test]
fn guiding_hydra_enters_with_x_and_may_spread_a_counter() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let h = hand(&mut g, 0, "Guiding Hydra");
    act(&mut g, Action::CastX(h, 3));
    settle(&mut g);
    let h = named(&g, 0, "Guiding Hydra")[0];
    assert_eq!(plus(&g, h), 3);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!((plus(&g, h), plus(&g, bears)), (2, 1));
}

#[test]
fn guiding_hydra_may_decline() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let h = hand(&mut g, 0, "Guiding Hydra");
    act(&mut g, Action::CastX(h, 2));
    settle(&mut g);
    let h = named(&g, 0, "Guiding Hydra")[0];
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!((plus(&g, h), plus(&g, bears)), (2, 0));
}

#[test]
fn marooned_may_pay_to_tap_and_keeps_it_tapped() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Marooned");
    act(&mut g, Action::Cast(m));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            pick(vec![obj_t(bears)])(g)
        }
    });
    assert!(g.obj(bears).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(bears).tapped);
}
