//! Cards push 4, lane U15. Scripts in src/scripts/w4_u15.rs. Helpers from handoff/push4/test_helpers.rs.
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

/// Seat 0 attacks seat `q` with `attacker` (no blocks), stopping once the damage trigger asks or the
/// second main phase comes.
fn attack_player(g: &mut Game, attacker: ObjId, q: usize) {
    g.multi_combat = true;
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::AttackPlayer(attacker, q));
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        g.step == Step::Main2 || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    });
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

#[test]
fn every_lane_w4_u15_card_is_supported() {
    for name in bolt_cards::scripts::W4_U15_SCRIPTED {
        supported(name);
    }
    // Elsewhere:
    // Kaza, Roil Chaser: already scripted on core-d
    // Raging Battle Mouse: already scripted on core-f
    // Priest of the Crossing: already scripted on core-a
    // Sidequest: Raise a Chocobo // Black Chocobo: already scripted on s12
    // Chaos Channeler: already scripted on core-g
    // Battle of Wolf 359: already scripted on core-a
    // Arcane Endeavor: already scripted on core-g
    // Whirlpool Whelm: already scripted on core-g
    // Parked:
    // Acclaimed Contender: [needs:other] a look-at-top pick for "a Knight, Aura, Equipment, or legendary artifact card": Pick::SubtypesAny has the subtypes but no legendary artifact
    // Tainted Indulgence: [needs:branch] "discard a card unless there are five or more mana values among cards in your graveyard": that count exists only for flash (flash_if_graveyard_mana_values), not as a Condition
    // Ultimate Magic: Meteor: [needs:branch][needs:multiplayer] "if this spell was cast from exile, for each opponent, choose an artifact or land that player controls. Destroy the chosen permanents": no untargeted choice per opponent with a cast-from-exile condition
    // Drana, Kalastria Bloodchief: [needs:count] "gets -0/-X until end of turn and Drana gets +X/+0": no effect for -0/-X on a slot or +X/+0 on the source with X from the activation
    // Liesa, Shroud of Dusk: [needs:cost] "Rather than pay {2} for each previous time you've cast this spell from the command zone this game, pay 2 life that many times": no commander tax paid in life
    // Garna, the Bloodflame: [needs:other] "return to your hand all creature cards in your graveyard that were put there from anywhere this turn": only a target filter (put_there_this_turn) exists, no mass return
    // Heiko Yamazaki, the General: [needs:keyword-trigger][needs:zone-cast] "whenever a Samurai or Warrior you control attacks alone" trigger for either of two subtypes, and "you may cast target artifact card from your graveyard this turn"
    // Zimone, All-Questioning: [needs:count][needs:token=legendary 0/0 GU Fractal named Primo, the Indivisible] "if a land entered under your control this turn and you control a prime number of lands", then that many +1/+1 counters on the token
    // Teyo, Geometric Tactician: [needs:multiplayer][needs:token=0/4 W Wall with defender and flying] "choose left or right. Until your next turn, each player may attack only the nearest opponent in the last chosen direction": only a static version chosen as it enters exists (attack_nearest_only)
    // Zimone's Hypothesis: [needs:branch] "you may put a +1/+1 counter on a creature" (untargeted), then "choose odd or even. Return each creature with power of the chosen quality to its owner's hand"
    // Shifting Ceratops: [needs:choice] "gains your choice of reach, trample, or haste until end of turn", chosen on resolution: no effect asks which keyword to grant
    // Investigator's Journal: [needs:counters] enters with suspect counters "equal to the greatest number of creatures a player controls": no such amount for enters-with kind counters
    // Winota, Joiner of Forces: [needs:keyword-trigger] "whenever a non-Human creature you control attacks" (once per attacker), then a look at six that puts a Human onto the battlefield tapped and attacking with indestructible until end of turn
    // Component Pouch: [needs:random] "Roll a d20" with a 1-9 / 10-20 result table (one or two component counters); also "add two mana of different colors" for a removed counter
    // Cavalry Pegasus: [needs:other] "each attacking Human gains flying until end of turn": LpOEffect::GrantYourAttackersEot has no subtype
    // Empty the Laboratory: [needs:count] "Sacrifice X Zombies, then reveal until you reveal a number of Zombie creature cards equal to the number sacrificed": no sacrifice of X by subtype on resolution, no reveal until N cards of a type
    // Aspiring Champion: [needs:branch] "sacrifice it. If you do, reveal until a creature card, onto the battlefield, shuffle the rest in. If that creature is a Demon, it deals damage equal to its power to each opponent"
    // Galion, Elvenking's Butler: [needs:count] "its base power and toughness become equal to Galion's power and toughness until end of turn": BasePtEot takes fixed numbers only
    // Battle at the Helvault: [needs:token=legendary 8/8 W Angel named Avacyn with flying, vigilance, indestructible] ready once that token is grown (each exile links to the Saga on its own, and per_player gives one slot per player)
    // Protection Racket: [needs:choice][needs:multiplayer] for each opponent in turn order: reveal your top card, "that player may pay life equal to that card's mana value. If they do, exile that card. Otherwise, put it into your hand"
    // Frenzied Fugue: [needs:other] "gain control of enchanted permanent until end of turn. Untap that permanent. It gains haste": GainControlUntilEot takes a target slot, nothing acts on the attached permanent
    // Monica Rambeau // Photon, Living Light: [needs:counters] "put a +1/+1 counter on each OTHER creature you control": CountersAll includes the source, the "other" version needs a subtype
    // Singer of Swift Rivers: [needs:counters][needs:other] "put a shield counter on another target creature" (only Shield Broker's, tied to control), and "you may cast Merfolk spells as though they had flash" (flash_subtype_and_artifacts adds artifacts)
    // Timothar, Baron of Bats: [needs:keyword-trigger][needs:token=1/1 B Bat with flying] "another nontoken Vampire you control dies, you may pay {1} and exile it", with the token gaining "sacrifice it and return the exiled card to the battlefield tapped"
    // Reign of the Pit: [needs:count][needs:token=X/X B Demon with flying] X is "the total power of the creatures sacrificed this way" by each player
    // Vodalian Wave-Knight: [needs:counters] "a +1/+1 counter on each other Merfolk and/or Knight you control": CountersOnOtherYourSubtype takes one subtype, and two of them would count a Merfolk Knight twice
    // Boreas Charger: [needs:choice][needs:count] "choose an opponent who controls more lands than you. Search for a number of Plains cards equal to the difference", one onto the battlefield tapped, the rest to hand; also When::LeavesBattlefield goes to the owner (known trap)
    // Razorlash Transmogrant: [needs:cost] "this ability costs {4} less to activate if an opponent controls four or more nonbasic lands": no such conditional reduction on an activated ability
    // Anowon, the Ruin Thief: [needs:branch][needs:count] "one or more Rogues deal combat damage to a player, that player mills a card for each 1 damage dealt; if the player mills at least one creature card this way, you draw a card": no mill for "that player" by the amount, no milled-a-creature condition
    // Nyxborn Behemoth: [needs:cost] "costs {X} less, where X is the total mana value of noncreature enchantments you control", and "Sacrifice another enchantment" as an activation cost
    // Guard Gomazoa: [needs:other] "Prevent all COMBAT damage that would be dealt to this creature": only all damage to itself (prevent_all_damage_to_self) exists
    // Guardian of New Benalia: [needs:keyword-trigger] enlist (tap a nonattacking creature as it attacks, add its power), and "whenever this creature enlists a creature"
    // Ravenous Rotbelly: [needs:choice] "you may sacrifice up to three Zombies. When you sacrifice one or more Zombies this way, each opponent sacrifices that many creatures of their choice"
    // Kalemne, Disciple of Iroas: [needs:keyword-trigger][needs:count] "whenever you cast a creature spell with mana value 5 or greater", and +1/+1 for each experience counter you have (no Scale reads them)
    // Merfolk Cave-Diver: [needs:keyword-trigger] "whenever a creature you control explores": no explore trigger
    // Phthisis: [needs:count] "its controller loses life equal to its power plus its toughness" (suspend exists)
    // Chancellor of the Annex: [needs:other] "you may reveal this card from your opening hand. If you do, when each opponent casts their first spell of the game, counter that spell unless that player pays {1}": no opening-hand reveal with a delayed trigger
    // Supplementation Node: [needs:other] "Artifact creatures you control have 'Whenever this creature deals combat damage to a player, put a +1/+1 counter on it'": When::YourArtifactCreatureDealsCombatDamageToPlayer doesn't say which creature
    // Illuna, Apex of Wishes: [needs:other] mutate, and "whenever this creature mutates, exile until a nonland permanent card, onto the battlefield or into your hand"
    // Fire-Belly Changeling: [needs:other] "Activate no more than twice each turn": Activated has only once_each_turn
    // Author of Shadows: [needs:zone-cast] "exile all opponents' graveyards. Choose a nonland card exiled this way. You may cast that card for as long as it remains exiled", with mana of any color
    // Declaration in Stone: [needs:other][needs:count] "exile target creature and all other creatures its controller controls with the same name. That player investigates for each nontoken creature exiled this way"
    // Sever the Bloodline: [needs:other] "exile target creature and all other creatures with the same name as that creature" (flashback exists)
    // Learn from the Past: [needs:other] "target player shuffles their graveyard into their library": only the source's owner (OwnerShufflesGraveyardIntoLibrary) or a chosen few (ShuffleUpToFromGraveyard)
    // Skullbriar, the Walking Grave: [needs:counters] "counters remain on Skullbriar as it moves to any zone other than a player's hand or library"
    // Chamber of Manipulation: [needs:cost] enchanted land has "{T}, Discard a card: ...": an ability granted to the attached permanent (granted_to_attached) never asks for a discard cost
    // Day of the Dragons: [needs:other][needs:token=5/5 R Dragon with flying] "exile all creatures you control. Then create that many tokens", and on leaving "sacrifice all Dragons you control. Then return the exiled cards under your control"
    // Daxos the Returned: [needs:token=WB Spirit enchantment creature with "This token's power and toughness are each equal to the number of experience counters you have."] the token, and a power/toughness that reads experience counters
    // Infested Thrinax: [needs:keyword-trigger][needs:count] "until end of turn, whenever a nontoken creature you control dies, create a number of Saprolings equal to that creature's power": no such delayed trigger carrying the dead creature's power (saproling_1_1_green exists)
    // Predict: [needs:branch] "choose a card name, then target player mills a card. If a card with the chosen name was milled this way, you draw two cards. Otherwise, you draw a card"
    // Mezzio Mugger: [needs:zone-cast] "exile the top card of each player's library. You may play those cards this turn, and you may spend mana as though it were mana of any color" (blitz exists)
    // Titania's Chosen: [needs:keyword-trigger] "whenever a player casts a green spell": YouCastColor exists, no opponent-casts-a-color trigger
    // Siege Behemoth: [needs:other] "as long as this creature is attacking, for each creature you control, you may have that creature assign its combat damage as though it weren't blocked": only for non-Humans, all the time (nonhuman_assign_as_unblocked)
    // Command Chair: [needs:count] "{T}: Add X mana of any one color, where X is the greatest mana value among commanders you control"
    // Sydri, Galvanic Genius: [needs:other] "target noncreature artifact becomes an artifact creature with power and toughness each equal to its mana value until end of turn": ArtifactBecomesCreatureMv lasts until your next turn
    // Chronomantic Escape: [needs:other] "until your next turn, creatures can't attack you" (no cost to get around it), and a resolving spell that exiles itself "with three time counters on it"
    // Okiba Reckoner Raid // Nezumi Road Captain: [needs:other] "return it to the battlefield transformed under YOUR control": ExileSelfReturn returns it under its owner's, wrong for a stolen Saga
    // Magus of the Balance: [needs:choice] "each player chooses a number of lands they control equal to the number controlled by the player who controls the fewest, then sacrifices the rest. Players discard cards and sacrifice creatures the same way"
    // Ajani Unyielding: [needs:other] "reveal the top three cards. Put all nonland permanent cards revealed this way into your hand and the rest on the bottom in any order"; the -9 also needs five loyalty counters on each other planeswalker
    // Esper Origins // Summon: Esper Maduin: [needs:choice][needs:zone-cast][needs:counters] "Surveil 2" (the cards kept on top aren't put in the player's order); "if this spell was cast from a graveyard, exile it, then put it onto the battlefield transformed under its owner's control with a finality counter": ExileSelfReturn only works on a permanent, no effect does this for a resolving flashback spell; and chapter I, "reveal the top card of your library. If it's a permanent card, put it into your hand"
}

#[test]
fn gravespawn_sovereign_taps_five_zombies_to_take_a_creature_from_any_graveyard() {
    let mut g = multi(4);
    let dragon = graveyard(&mut g, 2, "Shivan Dragon");
    let ring = graveyard(&mut g, 2, "Sol Ring");
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    // Straight onto the battlefield this turn: no {T}, so summoning sickness doesn't matter.
    let lord = g.add_card(0, cid("Gravespawn Sovereign"), Zone::Battlefield);
    let mut zombies = vec![lord];
    for _ in 0..3 {
        zombies.push(put(&mut g, 0, "Gravecrawler"));
    }
    let bear = put(&mut g, 0, "Eternal Witness");
    let theirs = put(&mut g, 1, "Gravecrawler");
    let offered = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(x, 0, _) if *x == lord))
    };
    assert!(!offered(&g), "four Zombies aren't enough");
    zombies.push(put(&mut g, 0, "Gravecrawler"));
    let spare = put(&mut g, 0, "Gravecrawler");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::ActivateWith(lord, 0, bear)), "not a Zombie");
    assert!(!l.contains(&Action::ActivateWith(lord, 0, theirs)), "not yours");
    act(&mut g, Action::ActivateWith(lord, 0, lord));
    let mut targets = Vec::new();
    let tap = zombies.clone();
    run(&mut g, |g| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            targets = object_targets(g);
            return Action::Target(obj(dragon));
        }
        tap.iter()
            .map(|&z| Action::Pick(z))
            .find(|a| l.contains(a))
            .expect("a Zombie to tap")
    });
    assert!(
        targets.contains(&dragon) && targets.contains(&mine),
        "any graveyard"
    );
    assert!(!targets.contains(&ring), "creature cards only");
    for &z in &zombies {
        assert!(g.obj(z).tapped);
    }
    assert!(!g.obj(spare).tapped && !g.obj(bear).tapped, "the player's five");
    assert_eq!(
        (g.obj(dragon).zone, g.obj(dragon).controller),
        (Zone::Battlefield, 0)
    );
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    assert!(!offered(&g), "one untapped Zombie left");
}

#[test]
fn nessian_wanderer_may_take_a_land_from_the_top_three() {
    for take in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Nessian Wanderer");
        let deep = g.add_card(0, cid("Island"), Zone::Library); // fourth from the top
        let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        let land = g.add_card(0, cid("Forest"), Zone::Library);
        let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
        let creature = hand(&mut g, 0, "Eternal Witness");
        cast_with(&mut g, creature, no_or_first);
        assert_eq!(g.obj(land).zone, Zone::Library, "not an enchantment");
        let anthem = hand(&mut g, 0, "Glorious Anthem");
        let mut asked = false;
        cast_with(&mut g, anthem, |g| {
            let l = g.legal_actions();
            asked = true;
            assert!(
                l.contains(&Action::Pick(land)) && l.contains(&Action::No),
                "a may"
            );
            for x in [bear, ring, deep] {
                assert!(!l.contains(&Action::Pick(x)));
            }
            if take {
                Action::Pick(land)
            } else {
                Action::No
            }
        });
        assert!(asked);
        assert_eq!(g.obj(land).zone, if take { Zone::Hand } else { Zone::Library });
        let library = &g.players[0].library; // the top is the end
        assert_eq!(library.last(), Some(&deep), "the looked-at cards left the top");
        let bottom = &library[..if take { 2 } else { 3 }];
        assert!(bottom.contains(&bear) && bottom.contains(&ring));
        assert_eq!(bottom.contains(&land), !take);
    }
}

#[test]
fn megatons_fate_disarms_or_detonates_for_every_player() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Megaton's Fate");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, |g| {
        assert_eq!(object_targets(g), [ring], "an artifact");
        Action::Target(obj(ring))
    });
    assert_eq!(
        (g.obj(ring).zone, g.obj(bear).zone),
        (Zone::Graveyard, Zone::Battlefield)
    );
    assert_eq!(tokens(&g, 0, "Treasure").len(), 4);
    assert_eq!((g.t8.rad[0].0, g.t8.rad[1].0), (0, 0));

    let mut g = multi(4);
    let ring = put(&mut g, 2, "Sol Ring");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let flier = put(&mut g, 2, "Serra Angel");
    let c = hand(&mut g, 0, "Megaton's Fate");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(
        (g.obj(mine).zone, g.obj(flier).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert!(tokens(&g, 0, "Treasure").is_empty());
    assert_eq!((0..4).map(|p| g.t8.rad[p].0).collect::<Vec<_>>(), [4, 4, 4, 4]);
    assert_eq!(life(&g), [40; 4], "creatures only");
    // Seat 2's rad counters on their own turn: four milled, one of them not a land.
    g.add_card(2, cid("Sol Ring"), Zone::Library);
    let top: Vec<ObjId> = g.players[2]
        .library
        .iter()
        .rev()
        .skip(1)
        .take(4)
        .copied()
        .collect();
    g.add_card(2, cid("Plains"), Zone::Library); // the card drawn for the turn
    let ring = *g.players[2].library.iter().rev().nth(1).expect("the Ring");
    turn_of(&mut g, 5, 2);
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(
        top.iter().filter(|&&x| g.obj(x).zone == Zone::Graveyard).count(),
        3
    );
    assert_eq!((g.players[2].life, g.t8.rad[2].0), (39, 3));
    assert_eq!(g.t8.rad[3].0, 4, "seat 3's turn hasn't come");
}

#[test]
fn mordant_dragon_may_deal_that_much_to_a_creature_of_the_player_it_hit() {
    for deal in [true, false] {
        let mut g = multi(4);
        let dragon = put(&mut g, 0, "Mordant Dragon");
        let near = put(&mut g, 1, "Grizzly Bears");
        let theirs = put(&mut g, 2, "Colossal Dreadmaw"); // 6/6
        let mine = put(&mut g, 0, "Eternal Witness");
        act(&mut g, Action::Activate(dragon, 0));
        settle(&mut g);
        assert_eq!((g.power(dragon), g.toughness(dragon)), (6, 5));
        attack_player(&mut g, dragon, 2);
        assert_eq!(life(&g), [40, 40, 34, 40]);
        let mut offered = Vec::new();
        run(&mut g, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                offered = object_targets(g);
                return Action::Target(obj(theirs));
            }
            if deal {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!(offered, [theirs], "only a creature of the player it hit");
        let zone = if deal { Zone::Graveyard } else { Zone::Battlefield };
        assert_eq!(g.obj(theirs).zone, zone, "six damage, or none");
        for x in [near, mine, dragon] {
            assert_eq!(g.obj(x).zone, Zone::Battlefield);
        }
        turn_of(&mut g, 4, 1);
        assert_eq!(g.power(dragon), 5, "until end of turn");
    }
}

#[test]
fn path_of_the_enigma_draws_four_for_the_target_player() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Path of the Enigma");
    let before: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(
        (0..4).map(|p| before[p] - lib(&g, p)).collect::<Vec<_>>(),
        [0, 0, 4, 0]
    );
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}
