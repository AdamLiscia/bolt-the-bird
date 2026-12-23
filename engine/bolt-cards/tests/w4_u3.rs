//! Cards push 4, lane U3. Scripts in src/scripts/w4_u3.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn has(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

/// From seat 0's first main phase: declares `attacks` (two players: `Attack`; more, under
/// multi_combat: `AttackPlayer`) and finishes.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &(c, q) in attacks {
        if g.n_players() == 2 {
            act(g, Action::Attack(c));
        } else {
            act(g, Action::AttackPlayer(c, q));
        }
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn aegis_angel_keeps_another_permanent_indestructible_while_you_control_it() {
    let mut g = game_with(2, 7);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = hand(&mut g, 0, "Aegis Angel");
    act(&mut g, Action::Cast(angel));
    let mut seen = false;
    run(&mut g, |g| {
        let t = object_targets(g);
        if t.is_empty() {
            return first(g);
        }
        seen = true;
        assert!(t.contains(&bears) && !t.contains(&angel), "another permanent");
        Action::Target(obj(bears))
    });
    assert!(seen);
    assert!(has(&g, angel, Keywords::FLYING));
    assert!(has(&g, bears, Keywords::INDESTRUCTIBLE) && !has(&g, angel, Keywords::INDESTRUCTIBLE));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(bears)]));
    assert_eq!(
        g.obj(bears).zone,
        Zone::Battlefield,
        "lethal damage doesn't destroy it"
    );
    turn_of(&mut g, 4, 1);
    assert!(has(&g, bears, Keywords::INDESTRUCTIBLE), "not only this turn");
    turn_of(&mut g, 5, 0);
    for _ in 0..2 {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Object(angel)]));
    }
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert!(!has(&g, bears, Keywords::INDESTRUCTIBLE), "gone with the Angel");
}

#[test]
fn misleading_signpost_moves_an_attack_in_a_four_player_game() {
    for reselect in [true, false] {
        let mut g = multi(4);
        let lions = put(&mut g, 0, "Savannah Lions");
        let post = hand(&mut g, 1, "Misleading Signpost");
        attack(&mut g, &[(lions, 1)]);
        advance(&mut g, |g| g.pending == Pending::Priority(1));
        assert_eq!(g.step, Step::DeclareAttackers);
        act(&mut g, Action::Cast(post));
        let mut asked = false;
        run(&mut g, |g| {
            let l = g.legal_actions();
            if matches!(g.decision, Some(Decision::LpPaReselectAttack { attacker }) if attacker == lions) {
                asked = true;
                assert!(!l.contains(&Action::ChoosePlayer(0)), "not its controller");
                assert!((1..4).all(|q| l.contains(&Action::ChoosePlayer(q))));
                return if reselect {
                    Action::ChoosePlayer(2)
                } else {
                    Action::No
                };
            }
            pick(vec![Target::Object(lions)])(g)
        });
        assert!(asked);
        let hit = if reselect { 2 } else { 1 };
        assert_eq!(g.defending_player(lions), hit);
        let mut want = life(&g);
        want[hit] -= g.power(lions);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(life(&g), want);
    }
}

#[test]
fn misleading_signpost_does_nothing_outside_declare_attackers_and_taps_for_blue() {
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Island");
    }
    put(&mut g, 0, "Savannah Lions");
    let post = hand(&mut g, 0, "Misleading Signpost");
    act(&mut g, Action::Cast(post));
    run(&mut g, |g| {
        panic!(
            "nothing to choose in a main phase: {:?} {:?}",
            g.pending, g.decision
        )
    });
    assert_eq!(g.obj(post).zone, Zone::Battlefield);
    // The only untapped mana source now.
    let red = hand(&mut g, 0, "Lightning Bolt");
    let blue = hand(&mut g, 0, "Opt");
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(blue)) && !l.contains(&Action::Cast(red)));
}

#[test]
fn hunters_prowess_draws_the_damage_dealt_to_one_player_this_turn_only() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Savannah Lions");
    let prowess = hand(&mut g, 0, "Hunter's Prowess");
    cast_with(&mut g, prowess, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 5));
    assert!(has(&g, bears, Keywords::TRAMPLE) && !has(&g, other, Keywords::TRAMPLE));
    let hands: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    let before = life(&g);
    let bite = g.power(other);
    attack(&mut g, &[(bears, 2), (other, 1)]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(
        life(&g),
        vec![before[0], before[1] - bite, before[2] - 5, before[3]]
    );
    let after: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    assert_eq!(
        after,
        vec![hands[0] + 5, hands[1], hands[2], hands[3]],
        "only the granted creature's 5"
    );
    turn_of(&mut g, 7, 0);
    assert_eq!(g.power(bears), 2);
    let cards = g.players[0].hand.len();
    attack(&mut g, &[(bears, 2)]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[0].hand.len(), cards, "the ability ended with that turn");
}

#[test]
fn restless_spire_has_first_strike_only_on_your_turn_and_scries() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Restless Spire");
    act(&mut g, Action::PlayLand(h));
    assert!(g.obj(h).tapped, "enters tapped");
    let spire = put(&mut g, 0, "Restless Spire");
    assert!(!g.types_of(spire).creature && !has(&g, spire, Keywords::FIRST_STRIKE));
    act(&mut g, Action::Activate(spire, 0));
    settle(&mut g);
    assert!(g.types_of(spire).creature && g.types_of(spire).land && g.has_subtype(spire, "Elemental"));
    assert_eq!((g.power(spire), g.toughness(spire)), (2, 1));
    assert_eq!(g.colors_of(spire), [false, true, false, true, false]);
    assert!(has(&g, spire, Keywords::FIRST_STRIKE), "your turn");
    attack(&mut g, &[(spire, 1)]);
    let mut scried = false;
    run(&mut g, |g| {
        scried |= matches!(g.pending, Pending::Decide(0));
        first(g)
    });
    assert!(scried, "attacks: scry 1");
    // The opponent's turn: it can become a creature, without first strike.
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(spire).creature && !has(&g, spire, Keywords::FIRST_STRIKE));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    act(&mut g, Action::Activate(spire, 0));
    settle(&mut g);
    assert!(g.types_of(spire).creature);
    assert_eq!((g.power(spire), g.toughness(spire)), (2, 1));
    assert!(!has(&g, spire, Keywords::FIRST_STRIKE), "not your turn");
}

#[test]
fn rampaging_ferocidon_pings_only_the_entering_creatures_controller() {
    let mut g = multi(4);
    // Players can't gain life: Soul Warden's trigger for each creature below does nothing.
    put(&mut g, 1, "Soul Warden");
    {
        let mut plain = game2();
        put(&mut plain, 1, "Soul Warden");
        let before = life(&plain);
        let lions = hand(&mut plain, 0, "Savannah Lions");
        cast_with(&mut plain, lions, first);
        assert_eq!(life(&plain), vec![before[0], before[1] + 1]);
    }
    let start = life(&g);
    let dino = hand(&mut g, 0, "Rampaging Ferocidon");
    cast_with(&mut g, dino, first);
    assert!(has(&g, dino, Keywords::MENACE));
    assert_eq!(life(&g), start, "another creature");
    let mine = hand(&mut g, 0, "Savannah Lions");
    cast_with(&mut g, mine, first);
    assert_eq!(life(&g), vec![start[0] - 1, start[1], start[2], start[3]]);
    turn_of(&mut g, 5, 2);
    let theirs = hand(&mut g, 2, "Savannah Lions");
    cast_with(&mut g, theirs, first);
    assert_eq!(life(&g), vec![start[0] - 1, start[1], start[2] - 1, start[3]]);
}

#[test]
fn every_lane_w4_u3_card_is_supported() {
    // Parked, one line per card:
    // Noxious Gearhulk: scripted on core-w3-a
    // Staff of the Storyteller: [needs:keyword-trigger] "whenever you create one or more creature tokens" (only the any-token batch exists)
    // Terrasymbiosis: scripted on core-w3-h, not pushed yet
    // Occult Epiphany: [needs:count] tokens per card type among the cards discarded this way
    // Stitch Together: [needs:branch] threshold returns the card to the battlefield instead of to hand
    // Scourge of Fleets: scripted on core-w3-a
    // Runaway Steam-Kin: scripted on core-w3-h, not pushed yet
    // Annie Joins Up: [needs:other] trigger doubler for legendary creatures you control
    // Woodland Weavemaster: [needs:other] X mana of any one color, X its power, only for Elf spells and abilities
    // Odric, Lunarch Marshal: [needs:branch] each keyword granted only if a creature you control has it; skulk too
    // Archenemy's Charm: [needs:other] graveyard target filter for creature and/or planeswalker cards
    // Defiling Daemogoth: scripted on core-w3-a
    // Lathiel, the Bounteous Dawn: [needs:counters] distribute up to the life gained this turn among any number of targets
    // Endbringer: [needs:other] target creature can't attack this turn
    // One with the Machine: scripted on core-w3-a
    // Winged Words: scripted on core-w3-d, not pushed yet
    // Diregraf Colossus: scripted on core-w3-a
    // Liliana, Death's Majesty: [needs:other] the reanimated creature also becomes black in addition to its other colors
    // Momentous Fall: scripted on core-w3-a
    // Blight Mound: [needs:other] static for attacking creatures of one subtype; also a 1/1 black and green Pest token that gains 1 life when it dies (t.pest is colorless)
    // Pest Rescuer: [needs:other] "if you don't control a Pest creature token" condition; also a 1/1 black and green Pest token that gains 1 life when it dies (t.pest is colorless)
    // Eldritch Immunity: [needs:other] protection from each color for one target creature
    // Angel of Indemnity: scripted on core-w3-f, not pushed yet
    // Deadly Tempest: scripted on core-w3-a
    // Armorcraft Judge: scripted on core-w3-a
    // Oblivion Sower: [needs:other] put any number of exiled land cards that player owns onto the battlefield
    // Rikku, Resourceful Guardian: [needs:keyword-trigger] "you put one or more counters on a creature" naming that creature; unblockable by your opponents' creatures only
    // Will of the Jeskai: [needs:choice] each player may discard their hand and draw five
    // Syncopate: [needs:branch] counter unless they pay {X}, then exile instead of graveyard
    // Depthshaker Titan: [needs:other] any number of target artifacts become 3/3 creatures; melee granted to your artifact creatures
    // Overseer of the Damned: [needs:keyword-trigger] "nontoken creature an opponent controls dies" (a triggering filter would miss a commander that went to the command zone)
    // Infantry Shield: [needs:count] mobilize X, X the equipped creature's power
    // High Score: [needs:branch] greatest-power check only as the end step trigger resolves (a trigger condition is also checked as it triggers)
    // Eden, Seat of the Sanctum: [needs:branch] optional sacrifice of this land, then a "when you do" trigger
    // Maester Seymour: [needs:count] counters equal to its power on another target; monstrosity by the counters among your creatures
    // Flamerush Rider: scripted on core-w3-c, not pushed yet
    // Venat, Heart of Hydaelyn // Hydaelyn, the Mothercrystal: [needs:other] target gains indestructible until your next turn, and a card if it's legendary
    // Murkfiend Liege: [needs:other] untap only your green and/or blue creatures in other players' untap steps
    // Forgotten Creation: [needs:other] skulk
    // Ishgard, the Holy See // Faith & Grief: [needs:other] graveyard target filter for artifact and/or enchantment cards (Auras too)
    // Liliana's Standard Bearer: scripted on core-w3-a, not pushed yet
    // Gimli's Reckless Might: [needs:branch] formidable condition on an attack trigger
    // Joined Researchers // Secret Rendezvous: [needs:branch] "if an opponent has more cards in hand than you"
    // Desynchronization: [needs:other] return every nonland permanent that isn't historic
    // Hidden Hideout: [needs:other] target filter for a creature with any kind of counter on it
    // Goblin Cratermaker: [needs:other] target filter for a colorless nonland permanent
    // Abstruse Archaic: [needs:copy] target ability from a colorless source
    // Legion Loyalty: [needs:other] all creatures you control have myriad
    // Gleeful Arsonist: [needs:other] damage equal to its power to the player who cast the spell
    // The Indomitable: scripted on core-w3-e
    // Ob Nixilis, Captive Kingpin: [needs:keyword-trigger] opponents each lose exactly 1 life
    // Sorin, Imperious Bloodlord: [needs:other] put a Vampire creature card from your hand onto the battlefield
    // Suki, Courageous Rescuer: [needs:keyword-trigger] another permanent you control leaves on your turn, once each turn
    // Scroll of Fate: [needs:other] manifest a card from your hand
    // Prowess of the Fair: [needs:keyword-trigger] "another nontoken Elf is put into your graveyard from the battlefield" (a triggering filter would miss a commander that went to the command zone)
    // Drana and Linvala: [needs:other] has all activated abilities of opponents' creatures
    // Tor Wauki the Younger: [needs:other] your other sources' noncombat damage plus 1
    // Stolen Strategy: scripted on core-w3-e
    // Nullpriest of Oblivion: scripted on lane-w3-s10 and sweep-w3-y4
    // Overmaster: [needs:other] only the next instant or sorcery spell can't be countered
    // Emeritus of Woe // Demonic Tutor: [needs:count] two or more creatures died this turn
    // Death's Presence: [needs:count] counters equal to the power of the creature that died
    // Krark, the Thumbless: scripted on core-w3-g, not pushed yet
    // Anowon, the Ruin Sage: [needs:choice] each player sacrifices a non-Vampire creature
    // Demonic Junker: [needs:branch] counters if a creature you controlled was destroyed this way
    // Gallifrey Council Chamber: [needs:other] mana only for Time Lord or Alien spells and abilities (two subtypes)
    // Feral Ghoul: [needs:count] rad counters equal to its power
    // Ruinous Intrusion: scripted on core-w3-a, not pushed yet
    // Miara, Thorn of the Glade: [needs:cost] {1} and 1 life as one optional payment
    // Avatar of Slaughter: [needs:other] all creatures attack each combat if able
    // Ominous Harvest: [needs:copy] gravestorm
    // Raubahn, Bull of Ala Mhigo: [needs:cost] ward, pay life equal to its power
    // Pontiff of Blight: [needs:other] other creatures you control have extort
    // Delivery Moogle: [needs:other] search library and/or graveyard for an artifact card with mana value 2 or less
    // Foggy Bottom Swamp: scripted on lane-w3-s10 and sweep-w3-y4
    // Kami of Celebration: [needs:keyword-trigger] a modified creature you control attacks
    // Donatello, Way with Machines: scripted on lane-w3-s15
    // Cream of the Crop: [needs:choice] look at cards equal to the entering creature's power, order the rest on the bottom
    // Unlucky Cabbage Merchant: [needs:branch] "if you search your library this way", this creature goes to the bottom
    // Terminus: [needs:other] put all creatures on the bottom of their owners' libraries
    // Avatar of Woe: scripted on core-w3-d, not pushed yet
    // Witherbloom Command: [needs:choice] returning a land card is mandatory (ReturnPickFromGraveyardToHand and ReturnFromGraveyard let you decline)
    // Eyeblight Massacre: [needs:other] fixed -2/-2 for creatures without a subtype
    // Benevolent Offering: [needs:multiplayer] a chosen opponent creates tokens; a second chosen opponent gains life per creature
    // Elemental Mastery: [needs:other] exile the created tokens at the next end step; also needs a 1/1 red Elemental token with haste
    // Sorin, Lord of Innistrad: [needs:other] +1/+0 emblem, return cards destroyed this way; also needs a 1/1 black Vampire token with lifelink
    // Fractal Harness: [needs:counters] token with X +1/+1 counters, X from casting the Equipment, attached to it
    // Gruff Triplets: [needs:branch] copies only if it isn't a token; counters on each creature with its name
    // Starfield of Nyx: [needs:other] other non-Aura enchantments become creatures with power and toughness their mana value
    // Hancock, Ghoulish Mayor: [needs:count] +X/+X for other Zombies and Mutants, X the counters on it
    // Troyan, Gutsy Explorer: [needs:other] mana only for spells with mana value 5 or more or with {X}
    // Dissipation Field: [needs:keyword-trigger] any permanent deals damage to you (only creatures now)
    // Owlin Spiralmancer: scripted on core-w3-c, not pushed yet
    // Gau, Feral Youth: [needs:branch] "if a card left your graveyard this turn" end step condition
    // Withering Curse: scripted on core-w3-b
    // Aatchik, Emerald Radian: [needs:count] tokens per artifact and/or creature card in your graveyard
    // Auspicious Starrix: [needs:other] mutate
    // Venom's Hunger: scripted on lane-w3-s12
    // Tidus, Yuna's Guardian: [needs:keyword-trigger] one or more creatures with counters deal combat damage to a player, batched
    // Orochi Soul-Reaver: [needs:other] manifest the top card of the damaged player's library
    // Bagel and Schmear: scripted on lane-w3-s10 and sweep-w3-y4
    // Monstrosity of the Lake: [needs:counters] tap all opponents' creatures and put a stun counter on each
    // Oubliette: [needs:other] phase out until this leaves the battlefield, tapped as it returns
    // Luck Bobblehead: scripted on core-w3-g, not pushed yet
    // Drana, the Last Bloodchief: [needs:multiplayer] defending player chooses the creature card in your graveyard
    // Ardbert, Warrior of Darkness: scripted on core-w3-h, not pushed yet
    // Furygale Flocking: [needs:other] tokens that must attack a given opponent this turn; also needs token elemental_3_3_blue_red_flying
    // Panther Habit: [needs:other] prevent damage to the equipped creature and put that many +1/+1 counters on it
    // Time Beetle: [needs:other] skulk and time travel
    // Endless Detour: [needs:other] target spell, nonland permanent or graveyard card; its owner puts it on top or bottom
    // Seven Dwarves: scripted on core-w3-a, not pushed yet
    // The Emperor of Palamecia // The Lord Master of Hell: [needs:branch] transform if it has three or more +1/+1 counters
    // Curator Beastie: [needs:counters] colorless creatures you control enter with two additional +1/+1 counters
    // Mentor of the Meek: [needs:keyword-trigger] another creature with power 2 or less enters under your control (only a once-each-turn one exists; a triggering filter would check again as it resolves)
    for name in bolt_cards::scripts::W4_U3_SCRIPTED {
        supported(name);
    }
}
