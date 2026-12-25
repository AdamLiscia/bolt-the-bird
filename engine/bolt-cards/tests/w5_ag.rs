//! Cards push 5, lane AG. Scripts in src/scripts/w5_ag.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Answers with the first of `want` that's legal now (else the first legal action).
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        *want.iter().find(|a| l.contains(a)).unwrap_or(&l[0])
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

/// The action that isn't a target: stops choosing "up to" targets.
fn stop(g: &Game) -> Action {
    *g.legal_actions()
        .iter()
        .find(|a| !matches!(a, Action::Target(_)))
        .expect("may stop choosing targets")
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Casts mode `m` of `card`, answering with `f`, and resolves everything.
fn cast_mode(g: &mut Game, card: ObjId, m: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastModal(card, m));
    run(g, f);
}

/// Player 0 draws a card and gains 3 life (Vigorbloom Charm).
fn gain_three(g: &mut Game) {
    let charm = hand(g, 0, "Vigorbloom Charm");
    cast_mode(g, charm, 1, first);
}

/// Player 0 attacks player `q` with `who` this turn; the attack triggers are answered with `f`.
fn attack(g: &mut Game, who: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in who {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// Goes on until `done`, with no attacks or blocks, answering every choice with `f`.
fn go(g: &mut Game, mut f: impl FnMut(&Game) -> Action, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.step, g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn quiet(g: &Game) -> bool {
    g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
}

fn to_main2(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    go(g, f, |g| g.step == Step::Main2 && quiet(g));
}

/// To the end step of this turn, its triggers resolved with `f`.
fn end_step(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    go(g, &mut f, |g| g.step == Step::End);
    run(g, f);
}

fn to_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
}

fn colors(g: &Game, id: ObjId) -> [bool; 5] {
    g.def_of(id).colors
}

fn is_surveil(g: &Game) -> bool {
    format!("{:?}", g.decision).contains("Surveil")
}

fn is_scry(g: &Game) -> bool {
    format!("{:?}", g.decision).contains("Scry")
}

fn can_cast(g: &Game, card: ObjId) -> bool {
    can(g, Action::Cast(card))
}

#[test]
fn every_lane_w5_ag_card_is_supported() {
    // Parked, one line per card:
    // Needlethorn Drake: already supported (keywords only)
    // Razortooth Rats: already supported (keywords only)
    // Sinister Possession: [needs:other] an Aura's "whenever enchanted creature attacks or blocks" with "its controller" (the enchanted creature's controller) losing life
    // Elfhame Druid: [needs:other] restricted mana — {G}{G} spendable only on kicked spells
    // Capital Punishment: [needs:multiplayer][needs:choice] council's dilemma vote, then a sacrifice or discard per vote
    // Treetop Sentries: [needs:branch] "you may forage. If you do" in a triggered ability (forage exists only as an activation cost)
    // Cosmotronic Wave: [needs:other] "creatures your opponents control can't block this turn" (no mass can't-block act)
    // Doctor Spectrum: [needs:counters] +1/+1 counter on each OTHER Hero you control (CountersOnYourSubtype includes the source, a Hero)
    // Knight of the Holy Nimbus: [needs:other] flanking, a regeneration replacement, and an ability only opponents may activate
    // Blizzard Strix: [needs:branch] intervening "if you control another snow permanent"
    // Veteran Warleader: [needs:cost][needs:choice] tapping another untapped Ally the player picks, and the choice of first strike, vigilance or trample
    // Sivriss, Nightmare Speaker: [needs:multiplayer][needs:branch] for each opponent, mill then return unless that player pays 3 life; sacrifice-creature-or-artifact cost
    // Soul Transfer: [needs:branch] both modes if you control an artifact and an enchantment as you cast it
    // Draconic Destiny: [needs:other] grants "{1}: +1/+0" and the Dragon type to the enchanted creature
    // Voltaic Whip: [needs:keyword-trigger] equipped creature has "whenever this creature attacks alone" (a granted attacks-alone trigger)
    // Fixer, Techno Terror: [needs:branch] activation condition "an artifact entered the battlefield under your control this turn"
    // The Tale of Tamiyo: [needs:branch][needs:copy] repeat-mill while two milled cards share a type; chapter IV copies and casts
    // Ghostly Wings: [needs:other] "Discard a card: Return enchanted creature to its owner's hand" (no bounce-the-attached-creature effect)
    // Warmonger's Chariot: [needs:other] equipped creature can attack as though it didn't have defender
    // Winter's Rest: [needs:branch] doesn't-untap only "as long as you control another snow permanent"
    // Bushy Bodyguard: [needs:branch][needs:copy] optional forage on entering, with offspring
    // Phyrexian Negator: [needs:count][needs:choice] sacrifice that many permanents of its controller's choice when dealt damage
    // Resolute Archangel: [needs:branch] life total becomes your starting life total if it's lower
    // Abattoir Ghoul: [needs:count] gain life equal to the dying creature's toughness
    // Queen's Bay Paladin: [needs:counters] reanimate a Vampire with a finality counter and lose life equal to its mana value
    // Invocation of Saint Traft: [needs:other] Aura grants an attack trigger making a tapped-and-attacking 4/4 white Angel with flying, exiled at end of combat
    // Price of Loyalty: [needs:branch] +2/+0 only if mana from a Treasure was spent
    // Sky Hussar: [needs:cost] forecast cost "tap two untapped white and/or blue creatures you control" chosen by the player
    // Pyroclastic Hellion: [needs:branch] may return a land you control; when you do, 2 damage to each opponent
    // Oracle of Tragedy: [needs:other] shuffle up to four TARGET cards with mana value 3 or greater (ShuffleUpToFromGraveyard is untargeted and unfiltered)
    // Devourer of Memory: [needs:keyword-trigger] "whenever one or more cards are put into your graveyard from your library"
    // Akal Pakal, First Among Equals: [needs:branch] each end step, "if an artifact entered the battlefield under your control this turn"
    // Daredevil, Fearless Fighter: [needs:other] trigger on a source you control dealing damage to you; exile-top damage by mana value
    // Unpredictable Cyclone: [needs:zone-cast] cycling-draw replacement with exile-until-shares-a-type free cast
    // Argivian Find: [needs:other] graveyard filter "artifact or enchantment card" (artifact_cards and enchantment_cards combine as AND)
    // Master of Winds: [needs:choice] base P/T becomes 4/1 or 1/4 at your choice, on "instant, sorcery, or Wizard spell" as one trigger
    // Pharika, God of Affliction: [needs:token=1/1 black and green Snake enchantment creature with deathtouch] created by the exiled card's owner
    // Invasion of Segovia // Caetus, Sea Tyrant of Segovia: [needs:token=1/1 blue Kraken creature with trample] and the back face's granted convoke
    // Flamebreak: [needs:other] "creatures dealt damage this way can't be regenerated this turn"
    // Bridge from Below: [needs:other] triggers while this card is in your graveyard (nontoken creature to your graveyard; creature to an opponent's graveyard exiles it)
    // Conspiracy Unraveler: [needs:cost] collect evidence 10 as an alternative cost for every spell you cast
    // Groundswell: [needs:branch] landfall rider: +4/+4 instead if a land entered under your control this turn
    // Stormwild Capridor: [needs:counters] prevent noncombat damage and put a +1/+1 counter per damage prevented
    // Liliana's Influence: [needs:other] search library and/or graveyard for a named card
    // Shifting Sky: [needs:other] all nonland permanents are the chosen color
    // Energy Flux: [needs:other] grants every artifact "sacrifice unless you pay {2}" at its controller's upkeep
    // Descent of the Dragons: [needs:count] any number of targets, and a 4/4 red Dragon with flying for each creature actually destroyed, for its controller
    // Helm of Possession: [needs:other] may choose not to untap; control for as long as you control it and it remains tapped
    // Necrotic Plague: [needs:choice][needs:multiplayer] the dead creature's controller chooses an opponent's creature; the Aura returns attached to it
    // Glint Weaver: [needs:count] gain life equal to the greatest toughness among creatures you control
    // Do or Die: [needs:choice] you separate a player's creatures into two piles; that player picks the pile destroyed
    // He Who Hungers: [needs:other] soulshift 4, and a reveal-hand discard of your choice
    // Bionic Blow: [needs:choice] "up to one other target creature" may be the first target (no pairing forbids it)
    // Monastery Raid: [needs:cost][needs:zone-cast] freerunning {X}{R}, play the exiled cards until the end of your next turn
    // Upriser Renegade: [needs:count] +2/+0 for each other modified creature you control
    // Tunnel Vision: [needs:other] choose a card name, reveal until it
    // Plague Engineer: [needs:other] -1/-1 for creatures of the chosen type your opponents control (no such scope)
    // Soulgorger Orgg: [needs:count] lose all but 1 life, gain the life lost back when it leaves
    // Nagao, Bound by Honor: [needs:keyword-trigger] bushido 1
    // Cosmic Epiphany: [needs:count] draw cards equal to the instant and sorcery cards in your graveyard
    // Gift of Fangs: [needs:branch] +2/+2 if it's a Vampire, otherwise -2/-2
    // Unyielding Gatekeeper: [needs:branch] turned-face-up exile: back tapped if you controlled it, otherwise its controller makes a Detective
    // Mirkwood Channeler: [needs:count] +X/+X on a target Elf, X the Forests you control
    // Varchild's War-Riders: [needs:cost][needs:token=1/1 red Survivor creature] cumulative upkeep that has an opponent create Survivors; rampage 1
    // Matsu-Tribe Sniper: [needs:other] "whenever this creature deals damage to a creature, tap that creature and it doesn't untap"
    // Cynette, Jelly Drover: [needs:token=1/1 blue Jellyfish creature with flying]
    // Spring-Loaded Sawblades // Bladewheel Chariot: [needs:other] craft with artifact
    // Assassin's Ink: [needs:cost] {1} less if you control an artifact and {1} less if you control an enchantment
    // Yarok's Fenlurker: [needs:multiplayer][needs:other] each opponent exiles a card of their choice from their hand
    // Brainwash: [needs:cost] enchanted creature can't attack unless its controller pays {3}
    // Fountain Watch: [needs:other] artifacts and enchantments you control have shroud (no such scope)
    // Hunt for Specimens: [needs:other] learn
    // Traproot Kami: [needs:count] toughness equal to the number of Forests on the battlefield
    // Invert // Invent: [needs:other] switch power and toughness; Invent searches for an instant and/or a sorcery
    // Crazed Firecat: [needs:random] flip coins until you lose a flip
    // Deceive the Messenger: [needs:choice] amass Orcs (the engine picks the Army)
    // Shinen of Life's Roar: [needs:other] all creatures able to block it do so; channel (not cycling)
    // Baton of Morale: [needs:other] banding
    // Glissa, Herald of Predation: [needs:other] incubate 2 twice / transform all Incubators / Phyrexians gain first strike and deathtouch modes
    // Hound Tamer // Untamed Pup: [needs:other] daybound
    // Flurry of Horns: [needs:token=2/3 red Minotaur creature with haste]
    // Corpses of the Lost: [needs:token=2/2 black Skeleton Pirate creature][needs:branch] descended end-step return for 1 life
    // Briar Hydra: [needs:count] domain X +1/+1 counters
    // Hallowed Respite: [needs:branch] a +1/+1 counter if it entered under your control, otherwise tap it
    // Hawkeye, Bowslinger: [needs:keyword-trigger] "whenever you cast a spell that targets a creature" (any spell)
    // Turntimber Basilisk: [needs:other] target creature blocks this creature this turn if able
    // Second Chance: [needs:branch] upkeep "if you have 5 or less life"
    // Helm of Chatzuk: [needs:other] banding
    // Base Camp: [needs:other] restricted mana for Cleric, Rogue, Warrior or Wizard spells and abilities
    // Cave-In: [needs:cost] exile a red card from your hand as an alternative cost
    // Unchecked Growth: [needs:branch] trample only if it's a Spirit
    // Sophina, Spearsage Deserter: [needs:count] investigate once for each nontoken attacking creature
    // Gridlock: [needs:other] X targets
    // Bonecache Overseer: [needs:branch] activation condition: three cards left your graveyard or you sacrificed a Food this turn
    // Mirror Mockery: [needs:copy] token copy of the enchanted attacker, exiled at end of combat
    // Shapers' Sanctuary: [needs:other] YourCreatureTargetedByOpponent also fires for creature spells
    // Fortune's Favor: [needs:choice] the opponent separates the piles and you choose (Piles is the other way round)
    // Alhammarret, High Arbiter: [needs:other] opponents reveal hands; name a card they can't cast
    // Vesuvan Doppelganger: [needs:copy] copy except colour, upkeep re-copy
    // Heartfire: [needs:cost] sacrifice a creature or planeswalker as an additional cost
    // Sheltering Ancient: [needs:cost][needs:multiplayer] cumulative upkeep putting a +1/+1 counter on an opponent's creature
    // Bladed Bracers: [needs:branch] vigilance only while it's a Human or an Angel
    // Parallax Wave: [needs:counters] fading; remove a fade counter: exile until it leaves
    // Rites of Refusal: [needs:cost][needs:count] discard any number, {3} per card discarded
    // Duskfang Mentor: [needs:counters] +1/+1 counter on each creature you control with lifelink
    // Nethergoyf: [needs:count][needs:choice] card types among cards in your graveyard; escape's exile choice
    // Trickery Charm: [needs:other] becomes the creature type of your choice; look at the top four and reorder
    // Mind Shatter: [needs:count] discard X cards at random
    // Ezrim, Agency Chief: [needs:choice] gains your choice of vigilance, lifelink or hexproof
    // Searing Blaze: [needs:branch] landfall damage, and the creature must be controlled by the targeted player
    // Dream Chisel: [needs:cost] face-down creature spells cost {1} less
    // Overwhelming Encounter: [needs:random] roll a d20
    // Enchanted Evening: [needs:other] all permanents are enchantments
    // Greenhouse // Rickety Gazebo: [needs:other] Room; mill four then return up to two permanent cards from among them
    // Mightstone's Animation: [needs:other] enchanted artifact becomes a 4/4 creature
    // Vexing Devil: [needs:multiplayer] "any opponent may" (OpponentMay asks one opponent)
    // Breaking of the Fellowship: [needs:choice] two creatures of one opponent that must differ (no pairing), and the Ring tempts you
    // Cloudchaser Kestrel: [needs:other] target permanent becomes white until end of turn
    // Siegehorn Ceratops: [needs:other] one enrage trigger for simultaneous combat damage
    // Eternal of Harsh Truths: [needs:keyword-trigger] attacks-and-isn't-blocked when attacking a planeswalker
    // Gravitic Punch: [needs:other] damage-equal-to-power fizzles if the creature is an illegal target
    for name in bolt_cards::scripts::W5_AG_SCRIPTED {
        supported(name);
    }
}

#[test]
fn ancient_grudge_destroys_an_artifact_and_flashes_back() {
    let mut g = game2();
    let a = put(&mut g, 1, "Sol Ring");
    let b = put(&mut g, 1, "Sol Ring");
    let grudge = hand(&mut g, 0, "Ancient Grudge");
    cast_with(&mut g, grudge, want(vec![at(a)]));
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!(zone(&g, grudge), Zone::Graveyard);
    act(&mut g, Action::CastFlashback(grudge));
    run(&mut g, want(vec![at(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(zone(&g, grudge), Zone::Exile);
}

#[test]
fn magma_jet_deals_two_and_scries_two() {
    let mut g = game2();
    let jet = hand(&mut g, 0, "Magma Jet");
    let mut scried = false;
    cast_with(&mut g, jet, |g| {
        scried |= is_scry(g);
        want(vec![face(1)])(g)
    });
    assert!(scried);
    assert_eq!(life(&g), vec![40, 38]);
}

#[test]
fn siege_rhino_drains_each_opponent_for_three() {
    let mut g = multi(4);
    let rhino = hand(&mut g, 0, "Siege Rhino");
    cast_with(&mut g, rhino, first);
    assert_eq!(life(&g), vec![43, 37, 37, 37]);
}

#[test]
fn potion_of_healing_draws_then_sacrifices_for_three_life() {
    let mut g = game2();
    let potion = hand(&mut g, 0, "Potion of Healing");
    let h = hand_len(&g, 0);
    cast_with(&mut g, potion, first);
    assert_eq!(hand_len(&g, 0), h);
    act(&mut g, Action::Activate(potion, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 43);
    assert_eq!(zone(&g, potion), Zone::Graveyard);
}

#[test]
fn natural_end_destroys_and_gains_three() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let end = hand(&mut g, 0, "Natural End");
    cast_with(&mut g, end, want(vec![at(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(life(&g)[0], 43);
}

#[test]
fn massive_might_pumps_and_grants_trample() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let might = hand(&mut g, 0, "Massive Might");
    cast_with(&mut g, might, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (4, 4));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn flamewave_invoker_hits_a_far_player_for_five() {
    let mut g = multi(4);
    let invoker = put(&mut g, 0, "Flamewave Invoker");
    act(&mut g, Action::Activate(invoker, 0));
    run(&mut g, want(vec![face(2)]));
    assert_eq!(life(&g), vec![40, 40, 35, 40]);
}

#[test]
fn corpse_hauler_returns_a_creature_card() {
    let mut g = game2();
    let hauler = put(&mut g, 0, "Corpse Hauler");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(hauler, 0));
    run(&mut g, want(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(zone(&g, hauler), Zone::Graveyard);
}

#[test]
fn vulshok_battlegear_gives_three_three() {
    let mut g = game2();
    let gear = put(&mut g, 0, "Vulshok Battlegear");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(gear, 0));
    run(&mut g, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (5, 5));
}

#[test]
fn mana_prism_filters_one_mana() {
    for (lands, ok) in [(&["Mana Prism"][..], false), (&["Mana Prism", "Plains"], true)] {
        let mut g = game_with(2, 0);
        for l in lands {
            put(&mut g, 0, l);
        }
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        assert_eq!(can_cast(&g, bolt), ok, "{lands:?}");
    }
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Mana Prism");
    let ring = hand(&mut g, 0, "Sol Ring");
    assert!(can_cast(&g, ring), "{{C}}");
}

#[test]
fn mindmoil_replaces_the_hand_on_each_spell() {
    let mut g = game2();
    put(&mut g, 0, "Mindmoil");
    let shock = hand(&mut g, 0, "Shock");
    let kept: Vec<ObjId> = (0..2).map(|_| hand(&mut g, 0, "Shock")).collect();
    let h = hand_len(&g, 0);
    cast_with(&mut g, shock, want(vec![face(1)]));
    assert_eq!(hand_len(&g, 0), h - 1);
    for k in kept {
        assert_eq!(zone(&g, k), Zone::Library);
    }
}

#[test]
fn saber_ants_may_make_insects_for_the_damage() {
    let mut g = game2();
    let ants = put(&mut g, 0, "Saber Ants");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![at(ants), Action::Yes]));
    let insects = tokens(&g, 0, "Insect");
    assert_eq!(insects.len(), 2);
    assert_eq!(colors(&g, insects[0]), [false, false, false, false, true]);
    assert_eq!(pt(&g, insects[0]), (1, 1));
}

#[test]
fn farfinder_may_fetch_a_basic_to_hand() {
    let mut g = game2();
    let fox = hand(&mut g, 0, "Farfinder");
    let h = hand_len(&g, 0);
    cast_with(&mut g, fox, yes_or_first);
    assert_eq!(hand_len(&g, 0), h);
    let mut g = game2();
    let fox = hand(&mut g, 0, "Farfinder");
    let h = hand_len(&g, 0);
    cast_with(&mut g, fox, no_or_first);
    assert_eq!(hand_len(&g, 0), h - 1);
}

#[test]
fn march_of_the_returned_returns_two_creature_cards() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Serra Angel");
    let march = hand(&mut g, 0, "March of the Returned");
    cast_with(&mut g, march, want(vec![at(a), at(b)]));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Hand));
}

#[test]
fn knight_of_dusks_shadow_stops_opponents_gaining_life() {
    let mut g = game2();
    let knight = put(&mut g, 0, "Knight of Dusk's Shadow");
    act(&mut g, Action::Activate(knight, 0));
    settle(&mut g);
    assert_eq!(pt(&g, knight), (3, 3));
    let potion = put(&mut g, 1, "Potion of Healing");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::Activate(potion, 0));
    settle(&mut g);
    assert_eq!(life(&g)[1], 40);
    // 4 seats: seat 2 can't gain life, and seat 0 still can.
    let mut g = multi(4);
    put(&mut g, 0, "Knight of Dusk's Shadow");
    gain_three(&mut g);
    assert_eq!(life(&g)[0], 43, "you still gain");
    let potion = put(&mut g, 2, "Potion of Healing");
    turn_of(&mut g, 5, 2);
    act(&mut g, Action::Activate(potion, 0));
    settle(&mut g);
    assert_eq!(life(&g)[2], 40);
}

#[test]
fn inescapable_blaze_is_uncounterable_and_deals_six() {
    let mut g = game2();
    let blaze = hand(&mut g, 0, "Inescapable Blaze");
    assert!(g.def_of(blaze).uncounterable);
    cast_with(&mut g, blaze, want(vec![face(1)]));
    assert_eq!(life(&g), vec![40, 34]);
}

#[test]
fn howling_banshee_drains_every_player() {
    let mut g = multi(4);
    let banshee = hand(&mut g, 0, "Howling Banshee");
    cast_with(&mut g, banshee, first);
    assert_eq!(life(&g), vec![37, 37, 37, 37]);
}

#[test]
fn cinder_hellion_hits_a_far_opponent() {
    let mut g = multi(4);
    let hellion = hand(&mut g, 0, "Cinder Hellion");
    cast_with(&mut g, hellion, |g| {
        assert!(!can(g, face(0)), "an opponent");
        want(vec![Action::Mode(0), face(2)])(g)
    });
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn wee_dragonauts_grows_on_instants_and_sorceries() {
    let mut g = game2();
    let d = put(&mut g, 0, "Wee Dragonauts");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![face(1)]));
    assert_eq!(pt(&g, d), (3, 3));
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(pt(&g, d), (3, 3), "not a creature spell");
}

#[test]
fn kill_shot_needs_an_attacking_creature() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let shot = hand(&mut g, 0, "Kill Shot");
    assert!(!can_cast(&g, shot), "no attacker");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    cast_with(&mut g, shot, want(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

#[test]
fn voyages_end_bounces_and_scries() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let v = hand(&mut g, 0, "Voyage's End");
    let mut scried = false;
    cast_with(&mut g, v, |g| {
        scried |= is_scry(g);
        want(vec![at(bears)])(g)
    });
    assert!(scried);
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn chaos_maw_hits_every_other_creature_for_three() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let maw = hand(&mut g, 0, "Chaos Maw");
    cast_with(&mut g, maw, first);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(g.obj(angel).damage, 3);
    assert_eq!(zone(&g, maw), Zone::Battlefield);
    assert_eq!(g.obj(maw).damage, 0);
}

#[test]
fn panicked_altisaur_pings_each_opponent() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Panicked Altisaur");
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

#[test]
fn onyx_goblet_drains_a_far_player() {
    let mut g = multi(4);
    let goblet = put(&mut g, 0, "Onyx Goblet");
    act(&mut g, Action::Activate(goblet, 0));
    run(&mut g, want(vec![face(2)]));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn thallid_soothsayer_sacrifices_for_a_card() {
    let mut g = game2();
    let t = put(&mut g, 0, "Thallid Soothsayer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    let sac = Action::ActivateWith(t, 0, bears);
    let a = if can(&g, sac) { sac } else { Action::Activate(t, 0) };
    act(&mut g, a);
    run(&mut g, want(vec![at(bears), Action::Pick(bears)]));
    assert_eq!(hand_len(&g, 0), h + 1);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

#[test]
fn elturgard_ranger_makes_a_green_wolf() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Elturgard Ranger");
    cast_with(&mut g, r, first);
    let w = tokens(&g, 0, "Wolf");
    assert_eq!(w.len(), 1);
    assert_eq!(pt(&g, w[0]), (2, 2));
    assert_eq!(colors(&g, w[0]), [false, false, false, false, true]);
}

#[test]
fn bookwurm_gains_draws_and_goes_third_from_top() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Bookwurm");
    let h = hand_len(&g, 0);
    cast_with(&mut g, w, first);
    assert_eq!((life(&g)[0], hand_len(&g, 0)), (43, h));
    let mut g = game2();
    let w = graveyard(&mut g, 0, "Bookwurm");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(zone(&g, w), Zone::Library);
    let lib = &g.players[0].library;
    assert_eq!(lib[lib.len() - 3], w, "third from the top");
}

#[test]
fn boros_elite_grows_with_battalion() {
    let mut g = game2();
    let elite = put(&mut g, 0, "Boros Elite");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[elite, a, b], 1, first);
    assert_eq!(pt(&g, elite), (3, 3));
    let mut g = game2();
    let elite = put(&mut g, 0, "Boros Elite");
    let a = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[elite, a], 1, first);
    assert_eq!(pt(&g, elite), (1, 1));
}

#[test]
fn white_dragon_taps_and_freezes() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let dragon = hand(&mut g, 0, "White Dragon");
    cast_with(&mut g, dragon, want(vec![at(bears)]));
    assert!(g.obj(bears).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(bears).tapped, "doesn't untap");
}

#[test]
fn windbrisk_raptor_gives_attackers_lifelink() {
    let mut g = game2();
    put(&mut g, 0, "Windbrisk Raptor");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(bears).has(Keywords::LIFELINK));
    attack(&mut g, &[bears], 1, first);
    assert!(g.keywords(bears).has(Keywords::LIFELINK));
}

#[test]
fn ironroot_warlord_counts_creatures_and_makes_soldiers() {
    let mut g = game2();
    let w = put(&mut g, 0, "Ironroot Warlord");
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, w), (2, 5));
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 1);
    assert_eq!(colors(&g, s[0]), [true, false, false, false, false]);
    assert_eq!(pt(&g, w), (3, 5));
}

#[test]
fn ondu_champion_rallies_trample() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ondu Champion");
    cast_with(&mut g, c, first);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn moonveil_dragon_pumps_the_team() {
    let mut g = game2();
    let dragon = put(&mut g, 0, "Moonveil Dragon");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(dragon, 0));
    settle(&mut g);
    assert_eq!(
        (pt(&g, bears), pt(&g, dragon), pt(&g, theirs)),
        ((3, 2), (6, 5), (2, 2))
    );
}

#[test]
fn steadfast_unicorn_only_on_your_turn() {
    let mut g = game2();
    let u = put(&mut g, 0, "Steadfast Unicorn");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(u, 0));
    settle(&mut g);
    assert_eq!(pt(&g, bears), (3, 3));
    assert!(g.keywords(bears).has(Keywords::VIGILANCE));
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(!can(&g, Action::Activate(u, 0)), "not your turn");
}

#[test]
fn ninja_of_the_new_moon_has_ninjutsu() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ninja = hand(&mut g, 0, "Ninja of the New Moon");
    attack(&mut g, &[bears], 1, first);
    let swap = Action::ActivateWith(ninja, 0, bears);
    advance(&mut g, |g| can(g, swap));
    act(&mut g, swap);
    to_main2(&mut g, first);
    assert_eq!(
        (zone(&g, bears), zone(&g, ninja)),
        (Zone::Hand, Zone::Battlefield)
    );
    assert_eq!(life(&g)[1], 34);
}

#[test]
fn devils_playground_makes_four_pinging_devils() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Devils' Playground");
    cast_with(&mut g, p, first);
    let devils = tokens(&g, 0, "Devil");
    assert_eq!(devils.len(), 4);
    assert_eq!(colors(&g, devils[0]), [false, false, false, true, false]);
}

#[test]
fn glitterfang_returns_at_each_end_step() {
    let mut g = game2();
    let f = put(&mut g, 0, "Glitterfang");
    end_step(&mut g, first);
    assert_eq!(zone(&g, f), Zone::Hand);
    let mut g = game2();
    let f = put(&mut g, 1, "Glitterfang");
    end_step(&mut g, first);
    assert_eq!(zone(&g, f), Zone::Hand, "any end step");
}

/// Player `q` blocks `attacker` with `blocker`, then the game goes to player 0's second main phase.
fn block_and_finish(g: &mut Game, blocker: ObjId, attacker: ObjId) {
    advance(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(g, Action::Block { blocker, attacker });
    act(g, Action::FinishBlocks);
    to_main2(g, first);
}

#[test]
fn leering_emblem_pumps_on_each_spell() {
    let mut g = game2();
    let emblem = put(&mut g, 0, "Leering Emblem");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(emblem, 0));
    run(&mut g, want(vec![at(bears)]));
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![face(1)]));
    assert_eq!(pt(&g, bears), (4, 4));
}

#[test]
fn drake_umbra_gives_flying_and_umbra_armor() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let umbra = hand(&mut g, 0, "Drake Umbra");
    cast_with(&mut g, umbra, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (5, 5));
    assert!(g.keywords(bears).has(Keywords::FLYING));
    let blade = hand(&mut g, 0, "Doom Blade");
    cast_with(&mut g, blade, want(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(zone(&g, umbra), Zone::Graveyard);
}

#[test]
fn akki_war_paint_pumps_a_creature_and_can_enchant_an_artifact() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let paint = hand(&mut g, 0, "Akki War Paint");
    let mut seen = vec![];
    cast_with(&mut g, paint, |g| {
        seen.extend(object_targets(g));
        want(vec![at(bears)])(g)
    });
    assert!(seen.contains(&ring));
    assert_eq!(pt(&g, bears), (4, 3));
}

#[test]
fn sculpted_perfection_incubates_and_pumps_phyrexians() {
    let mut g = game2();
    let sp = hand(&mut g, 0, "Sculpted Perfection");
    let before: Vec<ObjId> = g.permanents(0).collect();
    cast_with(&mut g, sp, first);
    let incubator: Vec<ObjId> = g
        .permanents(0)
        .filter(|x| !before.contains(x) && g.is_token(*x))
        .collect();
    assert_eq!(incubator.len(), 1);
    let i = incubator[0];
    assert_eq!(g.obj(i).counters, 2);
    act(&mut g, Action::Activate(i, 0));
    settle(&mut g);
    assert!(g.types_of(i).creature);
    assert_eq!(pt(&g, i), (3, 3));
}

#[test]
fn disruptive_student_taxes_a_spell() {
    let mut g = game2();
    let student = put(&mut g, 0, "Disruptive Student");
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = want(vec![face(1)])(&g);
        act(&mut g, a);
    }
    act(&mut g, Action::Activate(student, 0));
    run(&mut g, want(vec![at(shock), Action::No]));
    assert_eq!(life(&g)[1], 40, "countered");
    assert_eq!(zone(&g, shock), Zone::Graveyard);
}

#[test]
fn careening_mine_cart_makes_a_treasure_when_it_attacks() {
    let mut g = game2();
    let cart = put(&mut g, 0, "Careening Mine Cart");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(cart, 0, bears));
    settle(&mut g);
    assert!(g.types_of(cart).creature);
    attack(&mut g, &[cart], 1, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn turntimber_grove_enters_tapped_and_pumps() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let grove = hand(&mut g, 0, "Turntimber Grove");
    act(&mut g, Action::PlayLand(grove));
    run(&mut g, want(vec![at(bears)]));
    assert!(g.obj(grove).tapped);
    assert_eq!(pt(&g, bears), (3, 3));
}

#[test]
fn overwhelmed_apprentice_mills_each_opponent_two_then_scries() {
    let mut g = multi(4);
    let a = hand(&mut g, 0, "Overwhelmed Apprentice");
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    let mut scried = false;
    cast_with(&mut g, a, |g| {
        scried |= is_scry(g);
        first(g)
    });
    assert!(scried);
    let after: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(after, vec![libs[0], libs[1] - 2, libs[2] - 2, libs[3] - 2]);
}

#[test]
fn elvish_archivist_triggers_once_each_turn_for_each_kind() {
    let mut g = game2();
    let a = put(&mut g, 0, "Elvish Archivist");
    for _ in 0..2 {
        let ring = hand(&mut g, 0, "Sol Ring");
        cast_with(&mut g, ring, first);
    }
    assert_eq!(g.obj(a).counters, 2);
    let groves: Vec<ObjId> = (0..2).map(|_| hand(&mut g, 0, "Sterling Grove")).collect();
    let h = hand_len(&g, 0);
    cast_with(&mut g, groves[0], first);
    assert_eq!(hand_len(&g, 0), h, "drew one");
    cast_with(&mut g, groves[1], first);
    assert_eq!(hand_len(&g, 0), h - 1, "once each turn");
}

#[test]
fn hobgoblin_captain_gets_first_strike_with_pack_tactics() {
    let mut g = game2();
    let c = put(&mut g, 0, "Hobgoblin Captain");
    let angel = put(&mut g, 0, "Serra Angel");
    attack(&mut g, &[c, angel], 1, first);
    assert!(g.keywords(c).has(Keywords::FIRST_STRIKE));
    let mut g = game2();
    let c = put(&mut g, 0, "Hobgoblin Captain");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[c, bears], 1, first);
    assert!(!g.keywords(c).has(Keywords::FIRST_STRIKE), "power 5");
}

#[test]
fn odrics_outrider_counts_deaths() {
    let mut g = game2();
    let o = put(&mut g, 0, "Odric's Outrider");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![at(bears), at(o)]));
    assert_eq!(g.obj(o).counters, 1);
}

#[test]
fn reckless_rage_hits_theirs_for_four_and_yours_for_two() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Serra Angel");
    let mine = put(&mut g, 0, "Serra Angel");
    let rage = hand(&mut g, 0, "Reckless Rage");
    let mut first_slot = None;
    cast_with(&mut g, rage, |g| {
        if first_slot.is_none() {
            first_slot = Some(object_targets(g));
        }
        want(vec![at(theirs), at(mine)])(g)
    });
    assert!(!first_slot.unwrap().contains(&mine));
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(g.obj(mine).damage, 2);
}

#[test]
fn goblin_lore_draws_four_and_discards_three() {
    let mut g = game2();
    let lore = hand(&mut g, 0, "Goblin Lore");
    let h = hand_len(&g, 0);
    let gy = g.players[0].graveyard.len();
    cast_with(&mut g, lore, first);
    assert_eq!(hand_len(&g, 0), h - 1 + 4 - 3);
    assert_eq!(
        g.players[0].graveyard.len(),
        gy + 4,
        "three discards and the spell"
    );
}

fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// Steps (first legal answers) until `p`'s free-cast window opens.
fn to_free_cast(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::FreeCast(p) {
        guard += 1;
        assert!(guard < 500, "no free cast at {:?} {:?}", g.pending, g.decision);
        step(g);
    }
}

#[test]
fn shinewend_spends_its_counter_on_an_enchantment() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Shinewend");
    cast_with(&mut g, w, first);
    assert_eq!(pt(&g, w), (1, 1));
    let m = put(&mut g, 1, "Mindmoil");
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, want(vec![at(m)]));
    assert_eq!(zone(&g, m), Zone::Graveyard);
    assert_eq!(zone(&g, w), Zone::Graveyard, "a 0/0 now");
}

#[test]
fn plagued_rusalka_sacrifices_to_shrink() {
    let mut g = game2();
    let r = put(&mut g, 0, "Plagued Rusalka");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let sac = Action::ActivateWith(r, 0, bears);
    let a = if can(&g, sac) { sac } else { Action::Activate(r, 0) };
    act(&mut g, a);
    run(&mut g, want(vec![at(theirs), Action::Pick(bears)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(pt(&g, theirs), (1, 1));
}

#[test]
fn brood_monitor_is_colorless_and_makes_three_scions() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Brood Monitor");
    cast_with(&mut g, m, first);
    assert_eq!(colors(&g, m), [false; 5]);
    assert_eq!(tokens(&g, 0, "Eldrazi Scion").len(), 3);
}

#[test]
fn splendor_mare_cycles_for_a_lifelink_counter() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let mare = hand(&mut g, 0, "Splendor Mare");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(mare, 0));
    run(&mut g, want(vec![at(bears)]));
    assert_eq!(hand_len(&g, 0), h);
    assert_eq!(zone(&g, mare), Zone::Graveyard);
    assert!(g.keywords(bears).has(Keywords::LIFELINK));
}

#[test]
fn mu_yanling_makes_unblockable_draws_and_ultimates() {
    let mut g = game2();
    let mu = put(&mut g, 0, "Mu Yanling");
    g.objects[mu.0 as usize].loyalty = 5;
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Loyalty(mu, 0));
    run(&mut g, want(vec![at(bears)]));
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
    assert_eq!(g.obj(mu).loyalty, 7);
    let mut g = game2();
    let mu = put(&mut g, 0, "Mu Yanling");
    g.objects[mu.0 as usize].loyalty = 5;
    let h = hand_len(&g, 0);
    act(&mut g, Action::Loyalty(mu, 1));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 2);
    let mut g = game2();
    let mu = put(&mut g, 0, "Mu Yanling");
    g.objects[mu.0 as usize].loyalty = 10;
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Loyalty(mu, 2));
    settle(&mut g);
    assert!(g.obj(theirs).tapped);
    assert_eq!(g.extra_turns, vec![0]);
    // 4 seats: every opponent's creatures tap, yours don't.
    let mut g = multi(4);
    let mu = put(&mut g, 0, "Mu Yanling");
    g.objects[mu.0 as usize].loyalty = 10;
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    act(&mut g, Action::Loyalty(mu, 2));
    settle(&mut g);
    assert!(theirs.iter().all(|&c| g.obj(c).tapped), "seats 1-3");
    assert!(!g.obj(mine).tapped);
}

#[test]
fn efreet_flamepainter_recasts_a_spell_from_your_graveyard() {
    let mut g = game2();
    let e = put(&mut g, 0, "Efreet Flamepainter");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(e));
    act(&mut g, Action::FinishAttacks);
    to_free_cast(&mut g, 0);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 40 - 1 - 3);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    // 4 seats: it attacks seat 2, and the free Bolt goes at seat 2.
    let mut g = multi(4);
    let e = put(&mut g, 0, "Efreet Flamepainter");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    attack(&mut g, &[e], 2, first);
    to_free_cast(&mut g, 0);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 40 - 1 - 3, 40]);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
}

#[test]
fn hands_of_binding_freezes_and_ciphers() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let h = hand(&mut g, 0, "Hands of Binding");
    cast_with(
        &mut g,
        h,
        want(vec![at(theirs), Action::Yes, Action::Pick(mine), at(mine)]),
    );
    assert!(g.obj(theirs).tapped);
    assert_eq!(zone(&g, h), Zone::Exile, "encoded");
    turn_of(&mut g, 4, 1);
    assert!(g.obj(theirs).tapped, "doesn't untap");
    // 4 seats: the encoded creature hits seat 2, and the copy taps seat 2's creature.
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let first_target = put(&mut g, 1, "Grizzly Bears");
    let far = put(&mut g, 2, "Grizzly Bears");
    let h = hand(&mut g, 0, "Hands of Binding");
    cast_with(
        &mut g,
        h,
        want(vec![at(first_target), Action::Yes, Action::Pick(mine), at(mine)]),
    );
    assert_eq!(zone(&g, h), Zone::Exile, "encoded");
    assert!(!g.obj(far).tapped);
    attack(&mut g, &[mine], 2, first);
    to_free_cast(&mut g, 0);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    let copy = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Cast(_)))
        .expect("the cipher copy may be cast");
    act(&mut g, copy);
    run(&mut g, want(vec![at(far)]));
    assert!(g.obj(far).tapped, "the copy");
}

#[test]
fn portent_of_betrayal_threatens_and_scries() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].tapped = true;
    let p = hand(&mut g, 0, "Portent of Betrayal");
    let mut scried = false;
    cast_with(&mut g, p, |g| {
        scried |= is_scry(g);
        want(vec![at(theirs)])(g)
    });
    assert!(scried);
    assert_eq!(g.obj(theirs).controller, 0);
    assert!(!g.obj(theirs).tapped);
    assert!(g.keywords(theirs).has(Keywords::HASTE));
}

#[test]
fn savior_of_the_small_returns_a_small_creature_if_tapped() {
    let mut g = game2();
    let s = put(&mut g, 0, "Savior of the Small");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[s], 1, first);
    to_main2(&mut g, want(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Hand);
    let mut g = game2();
    put(&mut g, 0, "Savior of the Small");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    to_main2(&mut g, want(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard, "untapped");
}

#[test]
fn salvager_of_ruin_returns_a_permanent_that_died_this_turn() {
    let mut g = game2();
    let s = put(&mut g, 0, "Salvager of Ruin");
    let old = graveyard(&mut g, 0, "Grizzly Bears");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![at(bears)]));
    act(&mut g, Action::Activate(s, 0));
    let mut seen = vec![];
    run(&mut g, |g| {
        seen.extend(object_targets(g));
        want(vec![at(bears)])(g)
    });
    assert!(!seen.contains(&old));
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn skyskipper_duo_flickers_another_creature_until_the_end_step() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let duo = hand(&mut g, 0, "Skyskipper Duo");
    cast_with(&mut g, duo, want(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Exile);
    end_step(&mut g, first);
    assert_eq!(
        g.permanents(0)
            .filter(|&x| g.def_of(x).name == "Grizzly Bears")
            .count(),
        1
    );
}

#[test]
fn bleed_dry_exiles_what_it_kills() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let b = hand(&mut g, 0, "Bleed Dry");
    cast_with(&mut g, b, want(vec![at(angel)]));
    assert_eq!(zone(&g, angel), Zone::Exile);
}

#[test]
fn deadly_alliance_costs_less_per_party_member() {
    for (student, ok) in [(false, false), (true, true)] {
        let mut g = game_with(2, 0);
        for _ in 0..4 {
            put(&mut g, 0, "Swamp");
        }
        if student {
            put(&mut g, 0, "Disruptive Student");
        }
        let a = hand(&mut g, 0, "Deadly Alliance");
        assert_eq!(can_cast(&g, a), ok);
    }
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let a = hand(&mut g, 0, "Deadly Alliance");
    cast_with(&mut g, a, want(vec![at(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn utrom_monitor_has_affinity_for_artifacts() {
    for (ring, ok) in [(false, false), (true, true)] {
        let mut g = game_with(2, 0);
        for _ in 0..4 {
            put(&mut g, 0, "Island");
        }
        if ring {
            let r = put(&mut g, 0, "Sol Ring");
            g.objects[r.0 as usize].tapped = true;
        }
        let m = hand(&mut g, 0, "Utrom Monitor");
        assert_eq!(can_cast(&g, m), ok);
    }
}

#[test]
fn exquisite_huntmaster_leaves_an_elf_and_has_encore() {
    let mut g = game2();
    let h = put(&mut g, 0, "Exquisite Huntmaster");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![at(h)]));
    let elves = tokens(&g, 0, "Elf Warrior");
    assert_eq!(elves.len(), 1);
    assert_eq!(colors(&g, elves[0]), [false, false, false, false, true]);
    let mut g = multi(4);
    let h = graveyard(&mut g, 0, "Exquisite Huntmaster");
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Exquisite Huntmaster").len(), 3, "one per opponent");
    assert_eq!(zone(&g, h), Zone::Exile);
    // Each encore token must attack a different opponent.
    let made = tokens(&g, 0, "Exquisite Huntmaster");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let mut defenders = vec![];
    for &c in &made {
        let attacks: Vec<Action> = g
            .legal_actions()
            .into_iter()
            .filter(|a| matches!(*a, Action::Attack(x) | Action::AttackPlayer(x, _) | Action::AttackPlaneswalker(x, _) if x == c))
            .collect();
        assert_eq!(attacks.len(), 1, "only the attack on its own opponent");
        assert!(!can(&g, Action::FinishAttacks));
        act(&mut g, attacks[0]);
    }
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    for &c in &made {
        defenders.push(g.defending_player(c));
    }
    defenders.sort();
    assert_eq!(defenders, vec![1, 2, 3]);
}

#[test]
fn cacophony_scamp_sacrifices_to_proliferate_and_pings_on_death() {
    let mut g = game2();
    let scamp = put(&mut g, 0, "Cacophony Scamp");
    attack(&mut g, &[scamp], 1, first);
    to_main2(&mut g, want(vec![Action::Yes, face(1)]));
    assert_eq!(zone(&g, scamp), Zone::Graveyard);
    assert_eq!(life(&g)[1], 38);
    // 4 seats: it hits seat 2, and the death ping goes at seat 2.
    let mut g = multi(4);
    let scamp = put(&mut g, 0, "Cacophony Scamp");
    attack(&mut g, &[scamp], 2, first);
    to_main2(&mut g, want(vec![Action::Yes, face(2)]));
    assert_eq!(zone(&g, scamp), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

fn token_def(name: &str) -> usize {
    let s = set("CMD").unwrap();
    (s.card_count()..s.defs.len())
        .find(|&i| s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

fn food(g: &mut Game, p: usize) -> ObjId {
    g.add_card(p, token_def("Food"), Zone::Battlefield)
}

/// Discards `card` to seat 0's Bitter Triumph aimed at `target`, and stops at the madness window.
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
fn dwarven_warriors_makes_a_small_creature_unblockable() {
    let mut g = game2();
    let w = put(&mut g, 0, "Dwarven Warriors");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(w, 0));
    let mut seen = vec![];
    run(&mut g, |g| {
        seen.extend(object_targets(g));
        want(vec![at(bears)])(g)
    });
    assert!(!seen.contains(&angel));
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
}

#[test]
fn distemper_of_the_blood_pumps_and_has_madness() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bait = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Distemper of the Blood");
    madness_window(&mut g, c, bait);
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (4, 4));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn mushroom_watchdogs_eats_food() {
    let mut g = game2();
    let w = put(&mut g, 0, "Mushroom Watchdogs");
    let f = food(&mut g, 0);
    let a = if can(&g, Action::ActivateWith(w, 0, f)) {
        Action::ActivateWith(w, 0, f)
    } else {
        Action::Activate(w, 0)
    };
    act(&mut g, a);
    settle(&mut g);
    assert_ne!(zone(&g, f), Zone::Battlefield);
    assert_eq!(pt(&g, w), (3, 3));
    assert!(g.keywords(w).has(Keywords::VIGILANCE));
}

#[test]
fn crocanura_evolves() {
    let mut g = game2();
    let c = put(&mut g, 0, "Crocanura");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.obj(c).counters, 1, "2 power beats 1");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.obj(c).counters, 1, "2/2 isn't greater than 2/4");
}

#[test]
fn sigil_of_the_nayan_gods_counts_your_creatures() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    let sigil = hand(&mut g, 0, "Sigil of the Nayan Gods");
    cast_with(&mut g, sigil, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (4, 4));
    let mut g = game2();
    let sigil = hand(&mut g, 0, "Sigil of the Nayan Gods");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(sigil, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h, "cycled");
}

#[test]
fn khalni_gem_returns_two_lands_and_taps_for_two_of_one_color() {
    let mut g = game2();
    let gem = hand(&mut g, 0, "Khalni Gem");
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    cast_with(&mut g, gem, first);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands - 2);
    let mut g = game_with(2, 0);
    let gem = put(&mut g, 0, "Khalni Gem");
    act(&mut g, Action::Activate(gem, 3));
    settle(&mut g);
    let pool = &g.players[0].pool;
    assert_eq!(pool.len(), 2);
    assert!(
        pool.iter()
            .all(|m| m.colors == [false, false, false, true, false]),
        "two red"
    );
}

#[test]
fn wicked_wolf_fights_and_eats_food() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let wolf = hand(&mut g, 0, "Wicked Wolf");
    cast_with(&mut g, wolf, want(vec![at(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(g.obj(wolf).damage, 2);
    let f = food(&mut g, 0);
    let a = if can(&g, Action::ActivateWith(wolf, 0, f)) {
        Action::ActivateWith(wolf, 0, f)
    } else {
        Action::Activate(wolf, 0)
    };
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(g.obj(wolf).counters, 1);
    assert!(g.keywords(wolf).has(Keywords::INDESTRUCTIBLE));
    assert!(g.obj(wolf).tapped);
}

#[test]
fn act_on_impulse_exiles_three_to_play() {
    let mut g = game2();
    let a = hand(&mut g, 0, "Act on Impulse");
    let lib = g.players[0].library.len();
    cast_with(&mut g, a, first);
    assert_eq!(g.players[0].library.len(), lib - 3);
}

#[test]
fn dutiful_attendant_returns_another_creature_card() {
    let mut g = game2();
    let a = put(&mut g, 0, "Dutiful Attendant");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let shock = hand(&mut g, 0, "Shock");
    let mut seen = vec![];
    cast_with(&mut g, shock, |g| {
        // The dies trigger's target, chosen once the Attendant is in the graveyard.
        if g.obj(a).zone == Zone::Graveyard && matches!(g.pending, Pending::ChooseTarget(_)) {
            seen.extend(object_targets(g));
        }
        want(vec![at(a), at(bears)])(g)
    });
    assert!(seen.contains(&bears));
    assert!(!seen.contains(&a), "not itself");
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(zone(&g, a), Zone::Graveyard);
}

fn ability_of(g: &Game, id: ObjId) -> Option<Action> {
    g.legal_actions().into_iter().find(|a| match a {
        Action::Activate(x, _) | Action::ActivateWith(x, _, _) => *x == id,
        _ => false,
    })
}

#[test]
fn djerus_resolve_untaps_and_prevents_all_damage() {
    let mut g = game2();
    let angel = put(&mut g, 0, "Serra Angel");
    g.objects[angel.0 as usize].tapped = true;
    let r = hand(&mut g, 0, "Djeru's Resolve");
    cast_with(&mut g, r, want(vec![at(angel)]));
    assert!(!g.obj(angel).tapped);
    for _ in 0..3 {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, want(vec![at(angel)]));
    }
    assert_eq!(zone(&g, angel), Zone::Battlefield);
    assert_eq!(g.obj(angel).damage, 0);
}

#[test]
fn mirari_may_copy_an_instant_for_three() {
    let mut g = game2();
    put(&mut g, 0, "Mirari");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![face(1), Action::Yes]));
    assert_eq!(life(&g)[1], 36);
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![face(1), Action::No]));
    assert_eq!(life(&g)[1], 34);
}

#[test]
fn acquisition_octopus_draws_as_a_creature_and_as_equipment() {
    let mut g = game2();
    let o = put(&mut g, 0, "Acquisition Octopus");
    let h = hand_len(&g, 0);
    attack(&mut g, &[o], 1, first);
    to_main2(&mut g, first);
    assert_eq!(hand_len(&g, 0), h + 1);
    let mut g = game2();
    let o = put(&mut g, 0, "Acquisition Octopus");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(o, 0));
    run(&mut g, want(vec![at(bears)]));
    assert!(!g.types_of(o).creature, "attached");
    let h = hand_len(&g, 0);
    attack(&mut g, &[bears], 1, first);
    to_main2(&mut g, first);
    assert_eq!(hand_len(&g, 0), h + 1);
    // 4 seats: it hits seat 2 and draws.
    let mut g = multi(4);
    let o = put(&mut g, 0, "Acquisition Octopus");
    let h = hand_len(&g, 0);
    attack(&mut g, &[o], 2, first);
    to_main2(&mut g, first);
    assert_eq!(hand_len(&g, 0), h + 1);
    let l = life(&g);
    assert!(l[2] < 40);
    assert_eq!((l[1], l[3]), (40, 40));
}

#[test]
fn find_the_path_ventures_and_grants_green_green() {
    let mut g = game2();
    let land = put(&mut g, 0, "Mountain");
    let f = hand(&mut g, 0, "Find the Path");
    cast_with(&mut g, f, pick(vec![Target::Object(land)]));
    g.objects[land.0 as usize].tapped = false;
    let a = ability_of(&g, f).expect("the granted mana ability");
    let before = g.players[0].pool.len();
    act(&mut g, a);
    settle(&mut g);
    assert!(g.obj(land).tapped);
    let green = g.players[0].pool[before..]
        .iter()
        .filter(|m| m.colors == [false, false, false, false, true])
        .count();
    assert_eq!(green, 2);
}
