//! Cards push 5, lane K. Scripts in src/scripts/w5_k.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Answers `mode` when a mode is chosen, then each of `targets` once as it's offered, and stops
/// choosing optional targets once they are used up; `yes` answers yes-or-no questions.
fn aim(mode: Option<u8>, targets: Vec<Target>, yes: bool) -> impl FnMut(&Game) -> Action {
    let mut left = targets;
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(m) = mode {
            if l.contains(&Action::Mode(m)) {
                return Action::Mode(m);
            }
        }
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            if let Some(i) = left.iter().position(|&t| l.contains(&Action::Target(t))) {
                return Action::Target(left.remove(i));
            }
            if l.contains(&Action::No) {
                return Action::No;
            }
        }
        if let Some(&a) = l.iter().find(|a| matches!(a, Action::Pick(_))) {
            return a;
        }
        match yes {
            true if l.contains(&Action::Yes) => Action::Yes,
            false if l.contains(&Action::No) => Action::No,
            _ => l[0],
        }
    }
}

fn aim_at(targets: Vec<Target>) -> impl FnMut(&Game) -> Action {
    aim(None, targets, true)
}

/// Casts `name` from player 0's hand with `f`'s answers and resolves it all.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

/// Casts mode `m` of `name` at `targets`.
fn cast_mode(g: &mut Game, name: &str, m: u8, targets: Vec<Target>) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::CastModal(c, m));
    run(g, aim_at(targets));
    c
}

fn to_attackers(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(0)) {
        act(g, Action::PassPriority);
    }
}

/// Player 0 attacks with `who`; the attack triggers resolve with `f`'s answers.
fn attack(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    to_attackers(g);
    for &x in who {
        act(g, Action::Attack(x));
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn use_ability(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

/// Answers the first legal action until a target is chosen.
fn to_target(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        guard += 1;
        assert!(guard < 50, "no target choice");
        let a = first(g);
        act(g, a);
    }
}

fn in_graveyard(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Graveyard
}

fn has_sub(g: &Game, x: ObjId, sub: &str) -> bool {
    g.def_of(x).subtypes.iter().any(|s| s == sub)
}

const P0: Target = Target::Player(0);
const P1: Target = Target::Player(1);
const P2: Target = Target::Player(2);
const WHITE: [bool; 5] = [true, false, false, false, false];

#[test]
fn every_lane_w5_k_card_is_supported() {
    // Parked, one line per card:
    // Chandra, Acolyte of Flame: [needs:counters][needs:zone-cast][needs:token=1/1 red Elemental] loyalty on each red planeswalker; cast instant/sorcery MV<=3 from graveyard with exile replacement
    // Unexpected Results: [needs:zone-cast][needs:branch] shuffle, reveal top, free-cast nonland or land-to-battlefield and return the spell to hand
    // Falkenrath Pit Fighter: [needs:cost] discard plus sacrifice-a-Vampire cost, only if an opponent lost life this turn
    // Galvanic Discharge: [needs:count] pay any amount of energy, damage equal to energy paid
    // Stonehorn Dignitary: [needs:other] target opponent skips their next combat phase
    // Kaheera, the Orphanguard: [needs:other] one +1/+1 and vigilance lord for any of five creature types without stacking (plus companion)
    // Kitesail Larcenist: [needs:multiplayer][needs:other] per-player up-to-one targets become Treasures and lose abilities while it stays
    // Katilda, Dawnhart Prime: [needs:other] Humans gain "add one mana of this creature's colours"
    // The Cruelty of Gix: [needs:choice] reveal hand, you choose a creature or planeswalker card (no such discard pick); read ahead
    // Peat Bog: [needs:counters] enters with two depletion counters, remove one to add {B}{B}, sacrifice when none
    // Cemetery Gatekeeper: [needs:other] exile a card from a graveyard, then punish land/spell sharing its card type
    // Magus of the Mirror: [needs:other] exchange life totals with target opponent, upkeep-only activation
    // Memory Deluge: [needs:count] look at X where X is mana spent, two to hand, rest bottom random
    // Teferi, Mage of Zhalfir: [needs:other] creature cards you own have flash in every zone; opponents cast only at sorcery speed
    // Disruption Protocol: [needs:cost] tap an untapped artifact you control or pay {1} as an additional cost
    // Treasure Mage: [needs:other] search for an artifact card with mana value 6 or more
    // The Tabernacle at Pendrell Vale: [needs:branch] every creature gets an upkeep pay-{1}-or-destroy trigger
    // Hugs, Grisly Guardian: [needs:zone-cast][needs:count] exile top X, play them until end of your next turn
    // Padishah Emperor Shaddam IV: [needs:choice] destroy the creature with the greatest power among opponents' (ties are the player's choice)
    // Thalia and The Gitrog Monster: [needs:choice] sacrifice a creature or a land on attack
    // Sacred Cat: [needs:zone-cast] embalm (token copy from the graveyard, white Zombie)
    // Contamination: [needs:other] lands tapped for mana produce {B} instead; upkeep sacrifice-unless-sacrifice
    // Indomitable Creativity: [needs:count] X targets, each controller reveals until artifact/creature and puts it onto the battlefield
    // Jaws, Relentless Predator: [needs:other] noncreature artifact sacrificed or destroyed trigger
    // Cavalier of Dawn: [needs:other] "target artifact or enchantment card from your graveyard" return filter (no artifact-or-enchantment graveyard filter)
    // Metamorphosis: [needs:count][needs:cost] X mana from the sacrificed creature's mana value, spend only on creature spells
    // Generous Plunderer: [needs:multiplayer][needs:choice] each player may create a Treasure; attack damage by artifacts defending player controls
    // Wolverine, Best There Is: [needs:other] double all damage this creature deals; end-step check for damage dealt to another creature
    // Fated Clash: [needs:cost] conditional flash; two targets of different controllers then destroy all
    // Lightning Axe: [needs:cost] additional cost discard a card or pay {5}
    // Bitter Ordeal: [needs:copy] gravestorm
    // Valor: [needs:other] first strike granted from the graveyard while you control a Plains
    // Mastermind Plum: [needs:other] mana-from-Treasure-spent cast trigger
    // Hell to Pay: [needs:token=tapped Treasure][needs:count] tapped Treasures for excess damage (DamageXExcessTokens makes them untapped)
    // Riders of the Mark: [needs:cost][needs:count] affinity for Humans; end-step bounce then Soldiers equal to its toughness
    // Barrow-Blade: [needs:other] blocked-by/blocking creature loses all abilities until end of turn
    // Court of Ardenvale: [needs:branch] monarch upkeep: return permanent MV<=3, or MV<=6 if you're the monarch
    // Kratos, God of War: [needs:count] each player's end step, damage per creature they control that didn't attack
    // Faces of the Past: [needs:choice] tap all or untap all sharing a creature type with the dead creature
    // Teysa, Orzhov Scion: [needs:cost] sacrifice three white creatures cost
    // The Rollercrusher Ride: [needs:other] delirium noncombat damage doubling; X damage to up to X targets
    // Blue Sun's Twilight: [needs:copy][needs:branch] gain control of MV<=X creature, token copy if X>=5
    // Recommission: [needs:other] artifact-or-creature card MV<=3 reanimation with an extra +1/+1 counter only if a creature
    // Starving Revenant: [needs:choice][needs:count] draw per card surveilled to top; descend 8
    // Omnath, Locus of All: [needs:other] unspent mana becomes black; reveal-for-three-mana first-main trigger
    // Recoup: [needs:zone-cast] grant flashback at the card's mana cost to a sorcery card
    // Spikefield Hazard // Spikefield Cave: [needs:other] exile-if-it-would-die replacement on the damaged permanent (MDFC)
    // Cursed Wombat: [needs:counters] permanents you control get an extra +1/+1 counter once each turn
    // Aquitect's Will: [needs:counters] flood counter makes a land an Island while it stays
    // Mass Manipulation: [needs:count] gain control of X target creatures and/or planeswalkers
    // Siren's Ruse: [needs:branch] blink, draw only if a Pirate was exiled
    // Dack Fayden: [needs:other] emblem steals permanents targeted by your spells
    // Memory Jar: [needs:other] exile hands face down, draw seven, return them at end step
    // Talion's Messenger: [needs:other] reflexive "when you discard this way" counter on target Faerie
    // Argothian Elder: [needs:other] two target lands may overlap (nothing enforces different targets)
    // Liliana of the Veil: [needs:choice] -6 separates permanents into piles
    // Pact Weapon: [needs:cost][needs:count] equip by discarding; X from drawn card's MV; can't-lose-at-0-life static
    // Quirion Beastcaller: [needs:counters] distribute X counters among any number of targets on death
    // Golgari Brownscale: [needs:choice] dredge 2; put-into-hand-from-graveyard trigger
    // Advent of the Wurm: [needs:token=5/5 green Wurm creature with trample] t.wurm_5 is colourless
    // Alpha Authority: [needs:other] aura granting "can't be blocked by more than one creature"
    // Zareth San, the Trickster: [needs:cost] return an unblocked attacking Rogue to put it onto the battlefield tapped and attacking
    // Ghired, Mirror of the Wilds: [needs:copy] nontoken creatures gain a copy-token-that-entered-this-turn ability
    // Meatsqueak, Hoard Lord: [needs:count] +3/+3 per seven Foods for Squirrels
    // Osteomancer Adept: [needs:zone-cast][needs:counters] cast creatures from graveyard by foraging, finality counter
    // Themberchaud: [needs:count] X damage to each other non-flying creature and each player by Mountains; exert for flying
    // Justiciar's Portal: [needs:other] grant first strike to the returned card after a blink (new object)
    // Éowyn, Lady of Rohan: [needs:choice][needs:cost] first strike or vigilance choice; equip cost reduction
    // Archive Trap: [needs:cost] free if an opponent searched their library this turn
    // Leyline of Transformation: [needs:choice] chosen creature type in every zone
    // Ashes of the Fallen: [needs:choice] chosen creature type for graveyard creature cards
    // The Irencrag: [needs:other] becomes the Everflame equipment
    // Street Urchin: [needs:other] background grants commander creatures a sacrifice-artifact-or-creature ping
    // Stark's Ingenuity: [needs:branch] pay X to draw X on enters
    // Gravepurge: [needs:count] any number of target creature cards from graveyard on top of library
    // Bone Harvest: [needs:count] any number of target creature cards to library top; next turn's upkeep draw
    // Toralf, God of Fury // Toralf's Hammer: [needs:other] excess noncombat damage redirect trigger (MDFC)
    // Nexus of Becoming: [needs:copy] token copy of a card in hand as a 3/3 Golem artifact
    // Ekthi, Contaminator Priest: [needs:other] equipment you control have living weapon
    // Congregation at Dawn: [needs:other] search up to three creature cards and stack them on top in any order
    // Ayara's Oathsworn: [needs:counters][needs:branch] exactly-four-counters tutor
    // Katara, Waterbending Master: [needs:counters] experience counters
    // Huatli, Poet of Unity // Roar of the Fifth People: [needs:other] transforms into a Saga
    // Cryptic Gateway: [needs:cost] tap two untapped creatures cost with a shared-type put
    // Cunning Nightbonder: [needs:cost] flash spells cost {1} less and can't be countered
    // Silver Surfer, Cosmic Voyager: [needs:count] exile any number of other target permanents until end step
    // Desecrated Tomb: [needs:other] creature cards leaving your graveyard trigger
    // Cult Conscript: [needs:zone-cast] return from graveyard only if a non-Skeleton creature died this turn
    // Commune with Dinosaurs: [needs:other] look-five pick a Dinosaur or land card (no such Pick)
    // Fire Nation Occupation: [needs:token=2/2 red Soldier creature with firebending 1] firebending
    // Cartographer's Survey: [needs:other] up to two lands from top seven onto the battlefield tapped
    // Greymond, Avacyn's Stalwart: [needs:choice] choose two of three keywords
    // Errant, Street Artist: [needs:copy] copy a spell you control that wasn't cast
    // Savage Order: [needs:cost] sacrifice a creature with power 4 or greater; indestructible until your next turn
    // Absorb Identity: [needs:copy] Shapeshifters become copies
    // Breeches, Eager Pillager: [needs:choice] mode not chosen this turn on each Pirate attack
    // Repercussion: [needs:other] creature dealt damage damages its controller
    // Dance of the Tumbleweeds: [needs:cost] spree; X/X Elemental by lands
    // Pyrokinesis: [needs:cost] exile-a-red-card alt cost; 4 divided among any number of targets
    // Ideas Unbound: [needs:other] discard three at the next end step (delayed)
    // Coveted Falcon: [needs:other] disguise; gain control of permanents you own
    // Defiler of Faith: [needs:cost] optional 2-life Phyrexian payment for white permanents
    // Intrepid Adversary: [needs:count][needs:counters] pay {1}{W} any number of times for valor counters
    // Tinybones Joins Up: [needs:count] any number of target players
    // Eternal Thirst: [needs:other] aura grants a creature-dies counter trigger
    // Azure Beastbinder: [needs:other] loses all abilities and base 2/2 until your next turn
    // Altar of Bhaal // Bone Offering: [needs:cost] exile a creature you control as a cost (adventure)
    // Lonis, Genetics Expert: [needs:count] investigate per counters; sacrifice-a-Clue trigger
    // Carth the Lion: [needs:cost] loyalty abilities cost an extra [+1]
    // Arena Rector: [needs:branch] may exile it from the graveyard to search a planeswalker onto the battlefield
    // Jodah, the Unifier: [needs:zone-cast] cascade-like legendary free cast
    // Narset Transcendent: [needs:other] rebound grant; noncreature-spell emblem
    // Angrath, the Flame-Chained: [needs:other] sacrifice at next end step if MV<=3 after threaten
    // Kamahl's Druidic Vow: [needs:other] look X, lands and legendary permanents MV<=X to battlefield
    // Coalition Victory: [needs:other] win if each basic land type and each colour of creature
    // Garth One-Eye: [needs:copy] copy of a named card to cast
    // Yasharn, Implacable Earth: [needs:other] players can't pay life or sacrifice nonlands for costs
    // Rhino, Terrible Trampler: [needs:counters] distribute three counters among up to three targets
    // Chandra, Hope's Beacon: [needs:copy][needs:zone-cast] copy instant/sorcery; cast from exile; -X two targets
    // Mindclaw Shaman: [needs:zone-cast] cast an instant/sorcery from an opponent's hand free
    // Crawling Infestation: [needs:other] creature cards to your graveyard during your turn only, once each turn
    // Enduring Angel // Angelic Enforcer: [needs:other] life-to-0 replacement transforms
    // Kaya, Ghost Assassin: [needs:other] exile until your next upkeep
    // Firbolg Flutist: [needs:other] grant myriad until end of turn to a stolen creature
    // Phoenix Chick: [needs:zone-cast] return from graveyard tapped and attacking with a counter on a three-creature attack
    // Gorilla Shaman: [needs:count] noncreature artifact with mana value exactly X
    // Parallel Evolution: [needs:copy] each creature token's controller copies it
    // Saruman's Trickery: [needs:choice] amass Orcs
    // Gothmog, Morgul Lieutenant: [needs:choice] amass Orcs
    // Warg Rider: [needs:choice] amass Orcs; menace for other Orcs and Goblins
    // Eldrazi Ravager: [needs:cost] sacrifice two Eldrazi from the graveyard-return ability
    // Firemind Vessel: [needs:other] two mana of different colours
    // Kaervek, the Punisher: [needs:copy][needs:zone-cast] commit-a-crime copy-and-cast
    // Detective's Phoenix: [needs:zone-cast][needs:cost] bestow with collect evidence from the graveyard
    // Not Forgotten: [needs:choice] top or bottom of owner's library
    // Hogaak, Arisen Necropolis: [needs:cost] convoke and delve only, cast from graveyard
    // Mausoleum Secrets: [needs:count] black card MV <= creature cards in graveyard search
    // Brilliant Ultimatum: [needs:choice][needs:zone-cast] opponent-separated piles free casts
    // Tithe: [needs:branch] extra Plains if target opponent controls more lands
    // Dreamscape Artist: [needs:cost] discard and sacrifice-a-land costs together
    // Goblin Bomb: [needs:random][needs:counters] coin flip fuse counters
    // Change the Equation: [needs:other] red-or-green spell filter with mana value cap
    // Restricted Office // Lecture Hall: [needs:other] Room unlock
    // Froghemoth: [needs:count] exile up to that many target cards, per-type payoff
    // Clackbridge Troll: [needs:multiplayer][needs:choice][needs:token=0/1 white Goat] any opponent may sacrifice
    // Scion of Halaster: [needs:other] background draw replacement
    // Wyll's Reversal: [needs:random][needs:copy] d20 redirect
    // Rite of Passage: [needs:other] trigger when a creature you control is dealt damage
    // Raphael, Fiendish Savior: [needs:token=1/1 red Devil with "When this token dies, it deals 1 damage to any target"] multi-type lord
    for name in bolt_cards::scripts::W5_K_SCRIPTED {
        supported(name);
    }
}

#[test]
fn batterskull_makes_a_germ_and_returns_to_hand() {
    let mut g = game2();
    let b = cast(&mut g, "Batterskull", first);
    let germ = tokens(&g, 0, "Phyrexian Germ");
    assert_eq!(germ.len(), 1);
    let germ = germ[0];
    assert_eq!(g.obj(b).attached_to.map(|a| a.0), Some(germ));
    assert_eq!((g.power(germ), g.toughness(germ)), (4, 4));
    assert!(g.keywords(germ).has(Keywords::VIGILANCE) && g.keywords(germ).has(Keywords::LIFELINK));
    use_ability(&mut g, b, 0, first);
    assert_eq!(g.obj(b).zone, Zone::Hand);
}

#[test]
fn tune_the_narrative_draws_and_gives_two_energy() {
    let mut g = game2();
    let before = hand_len(&g, 0);
    cast(&mut g, "Tune the Narrative", first);
    assert_eq!(hand_len(&g, 0), before + 1);
    assert_eq!(g.players[0].energy, 2);
}

#[test]
fn unknown_shores_taps_for_colorless_or_filters() {
    let g = game2();
    let d = &g.defs[cid("Unknown Shores")];
    assert!(d.mana.as_ref().is_some_and(|m| m.colorless));
    assert!(d.paid_mana.is_some());
}

#[test]
fn leonin_warleader_makes_two_attacking_lifelink_cats() {
    let mut g = game2();
    let w = put(&mut g, 0, "Leonin Warleader");
    attack(&mut g, &[w], first);
    let cats = tokens(&g, 0, "Cat");
    assert_eq!(cats.len(), 2);
    for &c in &cats {
        assert!(g.obj(c).tapped);
        assert!(g.combat.as_ref().is_some_and(|k| k.attackers.contains(&c)));
        assert!(g.keywords(c).has(Keywords::LIFELINK));
        assert_eq!(g.def_of(c).colors, WHITE);
        assert_eq!((g.power(c), g.toughness(c)), (1, 1));
    }
}

#[test]
fn dust_bowl_sacrifices_a_land_to_destroy_a_nonbasic() {
    let mut g = game2();
    let bowl = put(&mut g, 0, "Dust Bowl");
    let tunnel = put(&mut g, 1, "Ice Tunnel");
    let plains = named(&g, 0, "Plains")[0];
    act(&mut g, Action::ActivateWith(bowl, 0, plains));
    to_target(&mut g);
    let t = object_targets(&g);
    assert!(t.contains(&tunnel));
    assert!(t
        .iter()
        .all(|&x| g.def_of(x).name != "Forest" && g.def_of(x).name != "Plains"));
    act(&mut g, Action::Target(obj(tunnel)));
    settle(&mut g);
    assert!(in_graveyard(&g, tunnel));
    assert!(in_graveyard(&g, plains));
}

#[test]
fn laid_to_rest_draws_for_humans_and_gains_for_countered_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Laid to Rest");
    let adept = put(&mut g, 0, "Graceful Adept");
    let before = hand_len(&g, 0);
    let life = g.players[0].life;
    cast(&mut g, "Fell", pick(vec![obj(adept)]));
    assert_eq!(hand_len(&g, 0), before + 1, "a Human died");
    assert_eq!(g.players[0].life, life);

    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 1;
    let before = hand_len(&g, 0);
    cast(&mut g, "Fell", pick(vec![obj(bears)]));
    assert_eq!(
        g.players[0].life,
        life + 2,
        "a creature with a +1/+1 counter died"
    );
    assert_eq!(hand_len(&g, 0), before, "not a Human");

    let plain = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, "Fell", pick(vec![obj(plain)]));
    assert_eq!(g.players[0].life, life + 2);
}

#[test]
fn bushmaster_gives_deathtouch_to_creatures_with_counters() {
    let mut g = game2();
    put(&mut g, 0, "Bushmaster, Coiled Henchman");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[a.0 as usize].counters = 1;
    g.objects[theirs.0 as usize].counters = 1;
    assert!(g.keywords(a).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(b).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(theirs).has(Keywords::DEATHTOUCH));
}

#[test]
fn rally_at_the_hornburg_makes_soldiers_and_hastes_humans() {
    let mut g = game2();
    let adept = put(&mut g, 0, "Graceful Adept");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[adept.0 as usize].since_turn = g.turn;
    g.objects[bears.0 as usize].since_turn = g.turn;
    cast(&mut g, "Rally at the Hornburg", first);
    let soldiers = tokens(&g, 0, "Human Soldier");
    assert_eq!(soldiers.len(), 2);
    for &s in &soldiers {
        assert_eq!(g.def_of(s).colors, WHITE);
        assert!(g.keywords(s).has(Keywords::HASTE));
        assert!(has_sub(&g, s, "Human") && has_sub(&g, s, "Soldier"));
    }
    assert!(g.keywords(adept).has(Keywords::HASTE));
    assert!(!g.keywords(bears).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(adept).has(Keywords::HASTE), "until end of turn");
}

#[test]
fn thoughtseize_takes_a_nonland_from_a_far_seat_of_4() {
    let mut g = game_n(4);
    let land = hand(&mut g, 2, "Plains");
    let bears = hand(&mut g, 2, "Grizzly Bears");
    let other = hand(&mut g, 1, "Grizzly Bears");
    let life = g.players[0].life;
    cast(&mut g, "Thoughtseize", aim_at(vec![P2]));
    assert!(in_graveyard(&g, bears));
    assert_eq!(g.obj(land).zone, Zone::Hand);
    assert_eq!(g.obj(other).zone, Zone::Hand);
    assert_eq!(g.players[0].life, life - 2);
    assert_eq!(g.players[2].life, 40);
}

#[test]
fn thought_erasure_hits_only_opponents_seat_2_of_4() {
    let mut g = game_n(4);
    let bears = hand(&mut g, 2, "Grizzly Bears");
    let other = hand(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Thought Erasure");
    act(&mut g, Action::Cast(c));
    to_target(&mut g);
    assert!(!g.legal_actions().contains(&Action::Target(P0)), "an opponent");
    run(&mut g, aim_at(vec![P2]));
    assert!(in_graveyard(&g, bears));
    assert_eq!(g.obj(other).zone, Zone::Hand);
}

#[test]
fn ice_tunnel_enters_tapped_for_blue_or_black() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Ice Tunnel");
    act(&mut g, Action::PlayLand(t));
    settle(&mut g);
    assert!(g.obj(t).tapped);
    let m = g.def_of(t).mana.expect("mana");
    assert_eq!(
        m,
        bolt_core::ManaSource::of(&[bolt_core::Color::Blue, bolt_core::Color::Black])
    );
}

#[test]
fn kazandu_nectarpot_gains_on_landfall() {
    let mut g = game2();
    put(&mut g, 0, "Kazandu Nectarpot");
    let life = g.players[0].life;
    let l = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(g.players[0].life, life + 1);
}

#[test]
fn live_or_die_reanimates_or_destroys() {
    let mut g = game2();
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    cast_mode(&mut g, "Live or Die", 0, vec![obj(dead)]);
    assert_eq!(g.obj(dead).zone, Zone::Battlefield);
    assert_eq!(g.obj(dead).controller, 0);
    let angel = put(&mut g, 1, "Serra Angel");
    cast_mode(&mut g, "Live or Die", 1, vec![obj(angel)]);
    assert!(in_graveyard(&g, angel));
}

#[test]
fn graceful_adept_removes_maximum_hand_size() {
    let g = game2();
    assert!(g.defs[cid("Graceful Adept")].no_max_hand_size);
}

#[test]
fn introduction_to_prophecy_scries_and_draws() {
    let mut g = game2();
    let before = hand_len(&g, 0);
    cast(&mut g, "Introduction to Prophecy", first);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn fell_destroys_a_creature() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    cast(&mut g, "Fell", pick(vec![obj(angel)]));
    assert!(in_graveyard(&g, angel));
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

/// Player 0 attacks seat `p` with `who` (multi-seat combat), then plays to the second main phase.
fn attack_player(g: &mut Game, who: &[ObjId], p: usize) {
    to_attackers(g);
    for &x in who {
        // Two seats: plain Attack (the only defending player).
        let at = Action::AttackPlayer(x, p);
        act(
            g,
            if g.legal_actions().contains(&at) {
                at
            } else {
                Action::Attack(x)
            },
        );
    }
    act(g, Action::FinishAttacks);
    to_main2(g);
}

/// Equips `eq` (its activated ability `n`) to `to`.
fn equip_to(g: &mut Game, eq: ObjId, n: usize, to: ObjId) {
    use_ability(g, eq, n, pick(vec![obj(to)]));
    assert_eq!(g.obj(eq).attached_to.map(|a| a.0), Some(to));
}

fn graveyards(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].graveyard.len()).collect()
}

#[test]
fn sword_of_body_and_mind_makes_a_wolf_and_mills_the_hit_seat_of_4() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let sword = put(&mut g, 0, "Sword of Body and Mind");
    equip_to(&mut g, sword, 0, bears);
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    attack_player(&mut g, &[bears], 2);
    let wolves = tokens(&g, 0, "Wolf");
    assert_eq!(wolves.len(), 1);
    assert_eq!(g.def_of(wolves[0]).colors, [false, false, false, false, true]);
    assert_eq!((g.power(wolves[0]), g.toughness(wolves[0])), (2, 2));
    assert_eq!(g.players[2].library.len(), libs[2] - 10);
    assert_eq!(g.players[1].library.len(), libs[1]);
    assert_eq!(g.players[3].library.len(), libs[3]);
    assert_eq!(g.players[2].life, 36);
}

#[test]
fn forebears_blade_moves_to_another_creature_when_its_bearer_dies() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let blade = put(&mut g, 0, "Forebear's Blade");
    equip_to(&mut g, blade, 0, a);
    assert_eq!(g.power(a), 5);
    assert!(g.keywords(a).has(Keywords::VIGILANCE) && g.keywords(a).has(Keywords::TRAMPLE));
    cast(&mut g, "Fell", aim_at(vec![obj(a), obj(b)]));
    assert!(in_graveyard(&g, a));
    assert_eq!(g.obj(blade).attached_to.map(|x| x.0), Some(b));
    assert_eq!(g.power(b), 5);
}

#[test]
fn draconic_muralists_finds_a_dragon_when_it_dies() {
    let mut g = game2();
    let m = put(&mut g, 0, "Draconic Muralists");
    let dragon = g.add_card(0, cid("Shivan Dragon"), Zone::Library);
    cast(&mut g, "Fell", aim_at(vec![obj(m)]));
    assert_eq!(g.obj(dragon).zone, Zone::Hand);
}

#[test]
fn zephyr_boots_gives_flying_and_loots_on_hits() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let boots = put(&mut g, 0, "Zephyr Boots");
    equip_to(&mut g, boots, 0, bears);
    assert!(g.keywords(bears).has(Keywords::FLYING));
    hand(&mut g, 0, "Plains");
    let before = hand_len(&g, 0);
    let gy = g.players[0].graveyard.len();
    attack_player(&mut g, &[bears], 1);
    assert_eq!(hand_len(&g, 0), before, "drew one, discarded one");
    assert_eq!(g.players[0].graveyard.len(), gy + 1);
}

#[test]
fn dead_weight_shrinks_or_kills() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    cast(&mut g, "Dead Weight", aim_at(vec![obj(angel)]));
    assert_eq!((g.power(angel), g.toughness(angel)), (2, 2));
    cast(&mut g, "Dead Weight", aim_at(vec![obj(bears)]));
    assert!(in_graveyard(&g, bears));
}

#[test]
fn whispering_wizard_makes_one_spirit_each_turn() {
    let mut g = game2();
    put(&mut g, 0, "Whispering Wizard");
    cast(&mut g, "Opt", first);
    cast(&mut g, "Opt", first);
    cast(&mut g, "Grizzly Bears", first);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 1, "once each turn");
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
    assert_eq!(g.def_of(spirits[0]).colors, WHITE);
}

#[test]
fn ivora_makes_blood_and_grows_on_discards() {
    let mut g = game2();
    let ivora = cast(&mut g, "Ivora, Insatiable Heir", first);
    assert_eq!(tokens(&g, 0, "Blood").len(), 1, "enters");
    let peace = put(&mut g, 0, "Peace of Mind");
    let card = hand(&mut g, 0, "Plains");
    let life = g.players[0].life;
    act(&mut g, Action::ActivateWith(peace, 0, card));
    settle(&mut g);
    assert!(in_graveyard(&g, card));
    assert_eq!(g.players[0].life, life + 3, "Peace of Mind");
    assert_eq!(g.obj(ivora).counters, 1);
    g.objects[ivora.0 as usize].since_turn = 0;
    attack_player(&mut g, &[ivora], 1);
    assert_eq!(tokens(&g, 0, "Blood").len(), 2, "combat damage to a player");
}

#[test]
fn mephitic_draught_draws_on_entering_and_dying() {
    let mut g = game2();
    let before = hand_len(&g, 0);
    let life = g.players[0].life;
    let m = cast(&mut g, "Mephitic Draught", first);
    assert_eq!(hand_len(&g, 0), before + 1);
    assert_eq!(g.players[0].life, life - 1);
    let hh = put(&mut g, 0, "Hammerhead, Maggia Boss");
    act(&mut g, Action::ActivateWith(hh, 0, m));
    settle(&mut g);
    assert!(in_graveyard(&g, m));
    assert_eq!(hand_len(&g, 0), before + 2);
    assert_eq!(g.players[0].life, life - 2);
    assert_eq!(g.obj(hh).counters, 1, "Hammerhead");
}

#[test]
fn hammerhead_sacrifices_another_creature_for_a_counter() {
    let mut g = game2();
    let hh = put(&mut g, 0, "Hammerhead, Maggia Boss");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(hh, 0, hh)),
        "another"
    );
    act(&mut g, Action::ActivateWith(hh, 0, bears));
    settle(&mut g);
    assert!(in_graveyard(&g, bears));
    assert_eq!(g.power(hh), 3);
}

#[test]
fn syndic_of_tithes_extorts_every_opponent_of_4() {
    let mut g = game_n(4);
    put(&mut g, 0, "Syndic of Tithes");
    cast(&mut g, "Opt", yes_or_first);
    assert_eq!(life(&g), vec![43, 39, 39, 39]);
}

#[test]
fn artful_dodge_makes_unblockable_and_flashes_back() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = cast(&mut g, "Artful Dodge", aim_at(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
    assert!(in_graveyard(&g, c));
    let other = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, aim_at(vec![obj(other)]));
    assert!(g.keywords(other).has(Keywords::UNBLOCKABLE));
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn distinguished_conjurer_gains_and_blinks() {
    let mut g = game2();
    let dc = put(&mut g, 0, "Distinguished Conjurer");
    let life = g.players[0].life;
    let bears = cast(&mut g, "Grizzly Bears", first);
    assert_eq!(g.players[0].life, life + 1);
    use_ability(&mut g, dc, 0, aim_at(vec![obj(bears)]));
    assert_eq!(g.players[0].life, life + 2, "it entered again");
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
    assert!(g.obj(dc).tapped);
}

#[test]
fn slice_from_the_shadows_shrinks_by_x_and_cant_be_countered() {
    let mut g = game2();
    assert!(g.defs[cid("Slice from the Shadows")].uncounterable);
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Slice from the Shadows");
    act(&mut g, Action::CastX(c, 2));
    run(&mut g, aim_at(vec![obj(angel)]));
    assert_eq!((g.power(angel), g.toughness(angel)), (2, 2));
}

#[test]
fn pearl_of_wisdom_costs_less_with_an_otter() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Pearl of Wisdom");
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
    put(&mut g, 0, "Kitsa, Otterball Elite");
    assert!(g.legal_actions().contains(&Action::Cast(c)));
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), before + 1, "cast it, drew two");
}

#[test]
fn kinjallis_caller_discounts_dinosaurs() {
    let mut g = game_with(2, 0);
    for land in ["Mountain", "Forest", "Forest", "Forest"] {
        put(&mut g, 0, land);
    }
    let dino = hand(&mut g, 0, "Regisaur Alpha");
    let bears = hand(&mut g, 0, "Serra Angel");
    assert!(!g.legal_actions().contains(&Action::Cast(dino)));
    put(&mut g, 0, "Kinjalli's Caller");
    assert!(g.legal_actions().contains(&Action::Cast(dino)));
    assert!(
        !g.legal_actions().contains(&Action::Cast(bears)),
        "Dinosaurs only"
    );
}

#[test]
fn oneirophage_grows_on_draws() {
    let mut g = game2();
    let o = put(&mut g, 0, "Oneirophage");
    cast(&mut g, "Tune the Narrative", first);
    assert_eq!(g.obj(o).counters, 1);
}

#[test]
fn fiery_cannonade_spares_pirates() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let pirate = put(&mut g, 1, "Kitesail Larcenist");
    let angel = put(&mut g, 0, "Serra Angel");
    cast(&mut g, "Fiery Cannonade", first);
    assert!(in_graveyard(&g, bears));
    assert_eq!(g.obj(pirate).damage, 0);
    assert_eq!(g.obj(angel).damage, 2);
}

#[test]
fn devil_dinosaur_pumps_and_protects_other_dinosaurs() {
    let mut g = game2();
    let dd = put(&mut g, 0, "Devil Dinosaur");
    let dino = put(&mut g, 0, "Regisaur Alpha");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(dino), 5);
    assert!(g.keywords(dino).has(Keywords::HEXPROOF));
    assert_eq!(g.power(dd), 5);
    assert!(!g.keywords(dd).has(Keywords::HEXPROOF));
    assert!(!g.keywords(bears).has(Keywords::HEXPROOF));
}

#[test]
fn leonin_lightscribe_pumps_the_team_on_instants() {
    let mut g = game2();
    let l = put(&mut g, 0, "Leonin Lightscribe");
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, "Opt", first);
    assert_eq!((g.power(l), g.power(bears), g.toughness(bears)), (3, 3, 3));
    cast(&mut g, "Grizzly Bears", first);
    assert_eq!(g.power(l), 3, "creature spells don't count");
}

#[test]
fn rampage_of_the_valkyries_makes_each_other_player_sacrifice_of_4() {
    let mut g = game_n(4);
    put(&mut g, 0, "Rampage of the Valkyries");
    let angel = put(&mut g, 0, "Serra Angel");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    cast(&mut g, "Fell", aim_at(vec![obj(angel)]));
    for &x in &theirs {
        assert!(in_graveyard(&g, x));
    }
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    let mut g = game2();
    cast(&mut g, "Rampage of the Valkyries", first);
    let t = tokens(&g, 0, "Angel");
    assert_eq!(t.len(), 1);
    assert!(g.keywords(t[0]).has(Keywords::FLYING) && g.keywords(t[0]).has(Keywords::VIGILANCE));
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (4, 4));
    assert_eq!(g.def_of(t[0]).colors, WHITE);
}

#[test]
fn whip_silk_gives_reach_and_returns_to_hand() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let w = cast(&mut g, "Whip Silk", aim_at(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::REACH));
    use_ability(&mut g, w, 0, first);
    assert_eq!(g.obj(w).zone, Zone::Hand);
    assert!(!g.keywords(bears).has(Keywords::REACH));
}

#[test]
fn you_see_a_pair_of_goblins_pumps_or_makes_goblins() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast_mode(&mut g, "You See a Pair of Goblins", 0, vec![]);
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 2));
    cast_mode(&mut g, "You See a Pair of Goblins", 1, vec![]);
    let goblins = tokens(&g, 0, "Goblin");
    assert_eq!(goblins.len(), 2);
    assert_eq!(g.def_of(goblins[0]).colors, [false, false, false, true, false]);
}

#[test]
fn keep_safe_counters_a_spell_aimed_at_your_permanent() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let fell = hand(&mut g, 0, "Fell");
    act(&mut g, Action::Cast(fell));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(obj(bears)));
    }
    let keep = hand(&mut g, 0, "Keep Safe");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Cast(keep));
    run(&mut g, aim_at(vec![obj(fell)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(in_graveyard(&g, fell));
    assert_eq!(hand_len(&g, 0), before, "cast it, drew one");
}

#[test]
fn hall_of_tagsin_makes_a_tapped_powerstone() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hall of Tagsin");
    assert!(g.def_of(h).paid_mana.is_some());
    use_ability(&mut g, h, 0, first);
    let p = tokens(&g, 0, "Powerstone");
    assert_eq!(p.len(), 1);
    assert!(g.obj(p[0]).tapped);
}

#[test]
fn colossification_taps_and_pumps() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    cast(&mut g, "Colossification", aim_at(vec![obj(bears)]));
    assert!(g.obj(bears).tapped);
    assert_eq!((g.power(bears), g.toughness(bears)), (22, 22));
}

#[test]
fn forlorn_flats_pings_a_far_opponent_of_4() {
    let mut g = game_n(4);
    let f = hand(&mut g, 0, "Forlorn Flats");
    act(&mut g, Action::PlayLand(f));
    run(&mut g, aim_at(vec![P2]));
    assert!(g.obj(f).tapped);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn by_force_destroys_x_artifacts() {
    let mut g = game2();
    let a = put(&mut g, 1, "Sol Ring");
    let b = put(&mut g, 1, "Ornithopter");
    let c = put(&mut g, 1, "Memnite");
    let card = hand(&mut g, 0, "By Force");
    act(&mut g, Action::CastX(card, 2));
    run(&mut g, aim_at(vec![obj(a), obj(b)]));
    assert!(in_graveyard(&g, a) && in_graveyard(&g, b));
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn contingency_plan_surveils_five() {
    let mut g = game2();
    let lib = g.players[0].library.len();
    let gy = g.players[0].graveyard.len();
    cast(&mut g, "Contingency Plan", yes_or_first);
    assert_eq!(
        g.players[0].library.len() + g.players[0].graveyard.len(),
        lib + gy + 1
    );
    assert!(
        g.players[0].graveyard.len() > gy + 1,
        "some cards went to the graveyard"
    );
}

#[test]
fn gruul_war_plow_gives_trample_and_animates() {
    let mut g = game2();
    let plow = put(&mut g, 0, "Gruul War Plow");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    use_ability(&mut g, plow, 0, first);
    assert!(g.types_of(plow).creature && g.types_of(plow).artifact);
    assert_eq!((g.power(plow), g.toughness(plow)), (4, 4));
    assert!(g.keywords(plow).has(Keywords::TRAMPLE));
}

#[test]
fn destructive_revelry_hits_the_controller_of_4() {
    let mut g = game_n(4);
    let ring = put(&mut g, 2, "Sol Ring");
    cast(&mut g, "Destructive Revelry", aim_at(vec![obj(ring)]));
    assert!(in_graveyard(&g, ring));
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn sanctify_destroys_and_gains() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    cast(&mut g, "Sanctify", aim_at(vec![obj(ring)]));
    assert!(in_graveyard(&g, ring));
    assert_eq!(g.players[0].life, 43);
}

#[test]
fn dalakos_gives_equipped_creatures_flying_and_haste() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dalakos, Crafter of Wonders");
    assert_eq!(g.def_of(d).mana_amount, 2);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let blade = put(&mut g, 0, "Forebear's Blade");
    equip_to(&mut g, blade, 0, a);
    assert!(g.keywords(a).has(Keywords::FLYING) && g.keywords(a).has(Keywords::HASTE));
    assert!(!g.keywords(b).has(Keywords::FLYING));
}

#[test]
fn miners_guidewing_makes_a_creature_explore() {
    let mut g = game2();
    let m = put(&mut g, 0, "Miner's Guidewing");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    cast(&mut g, "Fell", aim_at(vec![obj(m), obj(bears)]));
    assert!(in_graveyard(&g, m));
    assert_eq!(g.obj(bears).counters, 1, "a nonland card: a +1/+1 counter");
}

#[test]
fn crumbling_vestige_enters_tapped_and_adds_mana() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Crumbling Vestige");
    act(&mut g, Action::PlayLand(v));
    settle(&mut g);
    assert!(g.obj(v).tapped);
    assert_eq!(g.players[0].pool.len(), 1);
}

#[test]
fn filigree_sages_untaps_an_artifact() {
    let mut g = game2();
    let sages = put(&mut g, 0, "Filigree Sages");
    let ring = put(&mut g, 0, "Sol Ring");
    g.objects[ring.0 as usize].tapped = true;
    use_ability(&mut g, sages, 0, aim_at(vec![obj(ring)]));
    assert!(!g.obj(ring).tapped);
}

#[test]
fn boggart_harbinger_puts_a_goblin_on_top() {
    let mut g = game2();
    let goblin = g.add_card(0, cid("Boggart Harbinger"), Zone::Library);
    for _ in 0..3 {
        g.add_card(0, cid("Plains"), Zone::Library);
    }
    cast(&mut g, "Boggart Harbinger", aim_at(vec![]));
    assert_eq!(g.obj(goblin).zone, Zone::Library);
    cast(&mut g, "Tune the Narrative", first);
    assert_eq!(g.obj(goblin).zone, Zone::Hand, "it was on top");
}

#[test]
fn paladin_of_predation_has_toxic_and_evasion() {
    let g = game2();
    let d = &g.defs[cid("Paladin of Predation")];
    assert_eq!(d.toxic, 6);
    assert_eq!(d.not_blocked_by_power_at_most, Some(2));
}

#[test]
fn petrify_stops_attacks_and_activations() {
    let mut g = game2();
    let sages = put(&mut g, 0, "Filigree Sages");
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, "Petrify", aim_at(vec![obj(sages)]));
    assert!(!g.legal_actions().contains(&Action::Activate(sages, 0)));
    to_attackers(&mut g);
    assert!(g.legal_actions().contains(&Action::Attack(bears)));
    assert!(!g.legal_actions().contains(&Action::Attack(sages)));
}

#[test]
fn ob_nixilis_punishes_the_opponent_who_searches_of_4() {
    let mut g = game_n(4);
    let ob = put(&mut g, 0, "Ob Nixilis, Unshackled");
    let wilds = put(&mut g, 2, "Evolving Wilds");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    g.add_card(2, cid("Forest"), Zone::Library);
    turn_of(&mut g, 5, 2);
    act(&mut g, Action::Activate(wilds, 0));
    run(&mut g, first);
    assert!(in_graveyard(&g, bears));
    assert_eq!(g.obj(other).zone, Zone::Battlefield);
    assert_eq!(life(&g), vec![40, 40, 30, 40]);
    assert_eq!(g.obj(ob).counters, 1, "another creature died");
}

#[test]
fn toothy_grows_on_draws_and_cashes_in_when_it_leaves() {
    let mut g = game2();
    let toothy = cast(&mut g, "Toothy, Imaginary Friend", aim_at(vec![P0]));
    cast(&mut g, "Tune the Narrative", first);
    cast(&mut g, "Opt", first);
    assert_eq!(g.obj(toothy).counters, 2);
    let before = hand_len(&g, 0);
    cast(&mut g, "Fell", aim_at(vec![obj(toothy)]));
    assert_eq!(hand_len(&g, 0), before + 2);
}

#[test]
fn jodah_archmage_grants_the_wubrg_cost() {
    let g = game2();
    assert!(g.defs[cid("Jodah, Archmage Eternal")].lp_pb.g5_alt_wubrg);
}

#[test]
fn from_beyond_makes_scions_and_finds_an_eldrazi() {
    let mut g = game2();
    let fb = put(&mut g, 0, "From Beyond");
    assert_eq!(g.def_of(fb).colors, [false; 5]);
    turn_of(&mut g, 5, 0);
    let scions = tokens(&g, 0, "Eldrazi Scion");
    assert_eq!(scions.len(), 1);
    let e = g.add_card(0, cid("Endbringer"), Zone::Library);
    use_ability(&mut g, fb, 0, aim_at(vec![]));
    assert!(in_graveyard(&g, fb));
    assert_eq!(g.obj(e).zone, Zone::Hand);
}

#[test]
fn void_shatter_exiles_the_countered_spell() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let fell = hand(&mut g, 0, "Fell");
    act(&mut g, Action::Cast(fell));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(obj(bears)));
    }
    let vs = hand(&mut g, 0, "Void Shatter");
    assert_eq!(g.def_of(vs).colors, [false; 5]);
    act(&mut g, Action::Cast(vs));
    run(&mut g, aim_at(vec![obj(fell)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(fell).zone, Zone::Exile);
}

#[test]
fn pia_nalaar_hastes_thopters() {
    let mut g = game2();
    put(&mut g, 0, "Pia Nalaar, Consul of Revival");
    let t = put(&mut g, 0, "Ornithopter");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(t).has(Keywords::HASTE));
    assert!(!g.keywords(b).has(Keywords::HASTE));
}

#[test]
fn aragorn_triggers_by_spell_color_seat_2_of_4() {
    let mut g = game_n(4);
    put(&mut g, 0, "Aragorn, the Uniter");
    cast(&mut g, "Peace of Mind", first);
    let soldiers = tokens(&g, 0, "Human Soldier");
    assert_eq!(soldiers.len(), 1, "white");
    assert_eq!(g.def_of(soldiers[0]).colors, WHITE);
    cast(&mut g, "Opt", first);
    cast(&mut g, "Rally at the Hornburg", aim_at(vec![P2]));
    assert_eq!(life(&g), vec![40, 40, 37, 40], "red");
    let target = soldiers[0];
    cast(&mut g, "Grizzly Bears", aim_at(vec![obj(target)]));
    assert_eq!(g.power(target), 5, "green");
}

#[test]
fn voldaren_epicure_pings_every_opponent_of_4() {
    let mut g = game_n(4);
    cast(&mut g, "Voldaren Epicure", first);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
    assert_eq!(tokens(&g, 0, "Blood").len(), 1);
}

#[test]
fn ant_queen_makes_green_insects() {
    let mut g = game2();
    let q = put(&mut g, 0, "Ant Queen");
    use_ability(&mut g, q, 0, first);
    use_ability(&mut g, q, 0, first);
    let ants = tokens(&g, 0, "Insect");
    assert_eq!(ants.len(), 2);
    assert_eq!(g.def_of(ants[0]).colors, [false, false, false, false, true]);
    assert_eq!((g.power(ants[0]), g.toughness(ants[0])), (1, 1));
}

#[test]
fn null_brooch_discards_the_hand_to_counter() {
    let mut g = game2();
    let brooch = put(&mut g, 0, "Null Brooch");
    hand(&mut g, 0, "Plains");
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    act(&mut g, Action::Activate(brooch, 0));
    run(&mut g, aim_at(vec![obj(opt)]));
    assert!(in_graveyard(&g, opt));
    assert_eq!(hand_len(&g, 0), 0);
}

#[test]
fn patchwork_automaton_grows_on_artifact_spells() {
    let mut g = game2();
    let p = put(&mut g, 0, "Patchwork Automaton");
    assert!(g.def_of(p).ward.is_some());
    cast(&mut g, "Sol Ring", first);
    cast(&mut g, "Grizzly Bears", first);
    assert_eq!(g.obj(p).counters, 1);
}

#[test]
fn doomed_traveler_leaves_a_spirit() {
    let mut g = game2();
    let d = put(&mut g, 0, "Doomed Traveler");
    cast(&mut g, "Fell", aim_at(vec![obj(d)]));
    let s = tokens(&g, 0, "Spirit");
    assert_eq!(s.len(), 1);
    assert!(g.keywords(s[0]).has(Keywords::FLYING));
}

#[test]
fn corrupt_drains_by_swamps_seat_2_of_4() {
    let mut g = game_n(4);
    cast(&mut g, "Corrupt", aim_at(vec![P2]));
    assert_eq!(life(&g), vec![45, 40, 35, 40]);
}

#[test]
fn squirrel_mob_counts_other_squirrels() {
    let mut g = game2();
    let a = put(&mut g, 0, "Squirrel Mob");
    assert_eq!(g.power(a), 2);
    let b = put(&mut g, 0, "Squirrel Mob");
    put(&mut g, 1, "Squirrel Mob");
    assert_eq!((g.power(a), g.toughness(a)), (4, 4));
    assert_eq!(g.power(b), 4);
}

#[test]
fn sunspine_lynx_burns_each_player_by_their_nonbasics_of_4() {
    let mut g = game_n(4);
    put(&mut g, 0, "Dust Bowl");
    put(&mut g, 1, "Ice Tunnel");
    put(&mut g, 1, "Unknown Shores");
    put(&mut g, 2, "Ice Tunnel");
    cast(&mut g, "Sunspine Lynx", first);
    assert_eq!(life(&g), vec![39, 38, 39, 40]);
    let ring = put(&mut g, 1, "Sol Ring");
    cast(&mut g, "Sanctify", aim_at(vec![obj(ring)]));
    assert_eq!(g.players[0].life, 39, "players can't gain life");
}

#[test]
fn supreme_will_counters_unless_paid_or_digs() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let fell = hand(&mut g, 0, "Fell");
    act(&mut g, Action::Cast(fell));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(obj(bears)));
    }
    let sw = hand(&mut g, 0, "Supreme Will");
    act(&mut g, Action::CastModal(sw, 0));
    run(&mut g, aim(Some(0), vec![obj(fell)], false));
    assert!(in_graveyard(&g, fell));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);

    let before = hand_len(&g, 0);
    let lib = g.players[0].library.len();
    cast_mode(&mut g, "Supreme Will", 1, vec![]);
    assert_eq!(hand_len(&g, 0), before + 1, "cast it, took one");
    assert_eq!(g.players[0].library.len(), lib - 1);
}

#[test]
fn harbinger_of_night_shrinks_every_creature_each_upkeep() {
    let mut g = game2();
    let h = put(&mut g, 0, "Harbinger of Night");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.power(mine), 1);
    assert_eq!(g.power(theirs), 1);
    assert_eq!(g.toughness(h), 2);
}

#[test]
fn guardian_of_ghirapur_blinks_until_the_end_step() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, "Guardian of Ghirapur", aim_at(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    turn_of(&mut g, 4, 1);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1, "back at the end step");
}

#[test]
fn nomad_stadium_pains_and_cashes_in_at_threshold() {
    let mut g = game2();
    let st = put(&mut g, 0, "Nomad Stadium");
    assert!(g.def_of(st).pain_colored);
    assert!(
        !g.legal_actions().contains(&Action::Activate(st, 0)),
        "no threshold"
    );
    for _ in 0..7 {
        graveyard(&mut g, 0, "Plains");
    }
    let life = g.players[0].life;
    use_ability(&mut g, st, 0, first);
    assert!(in_graveyard(&g, st));
    assert_eq!(g.players[0].life, life + 4);
}

#[test]
fn elturel_survivors_counts_the_defending_players_lands_of_4() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Elturel Survivors");
    put(&mut g, 2, "Plains");
    assert_eq!(g.power(e), 0, "not attacking");
    to_attackers(&mut g);
    act(&mut g, Action::AttackPlayer(e, 2));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, no_or_first);
    assert_eq!(g.power(e), 26, "seat 2's lands");
}

#[test]
fn hajar_protects_legendary_creatures() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hajar, Loyal Bodyguard");
    let bm = put(&mut g, 0, "Bushmaster, Coiled Henchman");
    let bears = put(&mut g, 0, "Grizzly Bears");
    use_ability(&mut g, h, 0, first);
    assert!(in_graveyard(&g, h));
    assert_eq!(g.power(bm), 3);
    assert!(g.keywords(bm).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(g.power(bears), 2);
    assert!(!g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn mjolnir_stuns_and_punishes_tapped_creatures_seat_2_of_4() {
    let mut g = multi(4);
    let bm = put(&mut g, 0, "Bushmaster, Coiled Henchman");
    let m = cast(&mut g, "Mjölnir, Storm Hammer", aim_at(vec![obj(bm)]));
    assert_eq!(g.obj(m).attached_to.map(|a| a.0), Some(bm));
    let a = put(&mut g, 2, "Grizzly Bears");
    let b = put(&mut g, 2, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let c = put(&mut g, 1, "Grizzly Bears");
    g.objects[c.0 as usize].tapped = true;
    to_attackers(&mut g);
    act(&mut g, Action::AttackPlayer(bm, 2));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, aim_at(vec![obj(a)]));
    assert!(g.obj(a).tapped);
    assert_eq!(g.obj(a).stun, 1);
    assert_eq!(life(&g), vec![40, 39, 38, 40]);
}

#[test]
fn abuelo_blinks_another_creature_until_the_end_step() {
    let mut g = game2();
    let a = put(&mut g, 0, "Abuelo, Ancestral Echo");
    assert!(g.def_of(a).ward.is_some());
    let bears = put(&mut g, 0, "Grizzly Bears");
    for _ in 0..3 {
        put(&mut g, 0, "Island");
    }
    use_ability(&mut g, a, 0, aim_at(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    turn_of(&mut g, 4, 1);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn nico_minoru_burns_each_opponent_for_a_free_cast_of_4() {
    let mut g = multi(4);
    let n = put(&mut g, 0, "Nico Minoru, Runaway");
    for _ in 0..3 {
        put(&mut g, 0, "Mountain");
    }
    let fodder = hand(&mut g, 0, "Plains");
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(n, 0, fodder));
    // The free cast is offered as a window: take it.
    advance(&mut g, |g| g.legal_actions().contains(&Action::Cast(bears)));
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "cast for free");
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != c);
    lib.push(c);
    c
}

#[test]
fn lotus_bloom_makes_three_of_one_colour() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lotus Bloom");
    use_ability(&mut g, l, 0, first);
    assert!(in_graveyard(&g, l));
    assert_eq!(g.players[0].pool.len(), 3);
}

#[test]
fn insidious_will_counters_a_spell() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let fell = hand(&mut g, 0, "Fell");
    act(&mut g, Action::Cast(fell));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(obj(bears)));
    }
    let iw = hand(&mut g, 0, "Insidious Will");
    act(&mut g, Action::CastModal(iw, 0));
    run(&mut g, aim(Some(0), vec![obj(fell)], false));
    assert!(in_graveyard(&g, fell));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn corpse_churn_mills_then_may_return_a_creature() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let gy = g.players[0].graveyard.len();
    cast(&mut g, "Corpse Churn", yes_or_first);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(
        g.players[0].graveyard.len(),
        gy + 3,
        "three milled, bears out, the spell in"
    );
}
