//! Cards push 3, Standard lane S15. Scripts in src/scripts/w3_s15.rs. Helpers copied from
//! tests/w2_l8.rs.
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether any of `id`'s activated abilities can be activated now.
fn any_activation(g: &Game, id: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == id))
}

/// Passes to seat 0's declaration of attackers.
fn to_attack(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
}

/// Seat 0 attacks with `attackers` (two players).
fn declare(g: &mut Game, attackers: &[ObjId]) {
    to_attack(g);
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Seat 0 attacks with each creature at the seat named with it (more than two players).
fn declare_at(g: &mut Game, attackers: &[(ObjId, usize)]) {
    to_attack(g);
    for &(a, q) in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
}

/// Through combat to the second main phase, no blocks, `f` answering the rest.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Chooses `t` and resolves only the spell or ability on top of the stack.
fn run_one(g: &mut Game, t: Target) {
    act(g, Action::Target(t));
    let n = g.items.len();
    while g.items.len() >= n {
        act(g, Action::PassPriority);
    }
}

#[test]
fn every_lane_w3_s15_card_is_supported() {
    // Already supported without a script: Squirrelanoids (keywords only).
    supported("Squirrelanoids");
    // Parked, one line per card:
    // Inkshape Demonstrator: [needs:keyword-trigger] repartee trigger: no "whenever you cast an instant or sorcery spell that targets a creature".
    // Forum Necroscribe: [needs:keyword-trigger] repartee trigger: no "whenever you cast an instant or sorcery spell that targets a creature".
    // Melancholic Poet: [needs:keyword-trigger] repartee trigger: no "whenever you cast an instant or sorcery spell that targets a creature".
    // Inkling Mascot: [needs:keyword-trigger] repartee trigger: no "whenever you cast an instant or sorcery spell that targets a creature".
    // Magmablood Archaic: [needs:count] converge count: no counters or pump by the colors of mana spent to cast a spell.
    // Snarl Song: [needs:count] converge count: no counters on each created token and life by the colors of mana spent.
    // Thunderdrum Soloist: [needs:branch] opus "instead" branch: no cast trigger whose damage changes if five or more mana was spent.
    // Emeritus of Woe // Demonic Tutor: [needs:count] creatures-died count condition: only "a creature died this turn", not two or more.
    // Joined Researchers // Secret Rendezvous: [needs:branch] cards-in-hand comparison condition: no "if an opponent has more cards in hand than you".
    // Aziza, Mage Tower Captain: [needs:copy][needs:cost] optional tap-creatures payment on a trigger: no "you may tap three untapped creatures. If you do" before a spell copy.
    // Nita, Forum Conciliator: [needs:zone-cast][needs:other] cast-a-spell-you-don't-own trigger; and casting a target card from an opponent's graveyard this turn with an exile replacement.
    // Petrified Hamlet: [needs:choice] a land card name choice: with that name's activated abilities stopped except mana abilities, and "{T}: Add {C}" granted to those lands.
    // Orysa, Tide Choreographer: [needs:cost] total-toughness cost reduction: no Reduction reads your creatures' total toughness.
    // Run Behind: [needs:cost] cost reduction by target: no Reduction for "if it targets an attacking creature".
    // Wilt in the Heat: [needs:cost] cost reduction for cards that left your graveyard: the turn's record is only an activation condition.
    // Old-Growth Educator: [needs:branch] a condition checked only on resolution of a trigger: Ability.condition is an intervening if, and this one isn't.
    // Eager Glyphmage: [needs:token=1/1 WB Inkling, flying] the shared Inkling is 2/1.
    // Heated Argument: [needs:other] fixed damage to a target's controller: only damage scaled by a subtype, or tied to destroying the target.
    // Burrog Barrage: [needs:branch] a conditional pump before the rest of a spell: StopUnlessCondition would skip the damage too.
    // Tenured Concocter: [needs:branch] a "you gained life this turn" static condition: it exists only for triggers and spells.
    // Mondo Gecko: [needs:choice] a color choice with hexproof from that color: no "becomes the color of your choice and gains hexproof from that color".
    // North Wind Avatar: [needs:other] cards from outside the game: no sideboard in the engine.
    // Turtles Forever: [needs:other] cards from outside the game: no sideboard in the engine; and no search for exactly four with an opponent choosing two.
    // Party Dude: [needs:keyword-trigger] "one or more of your opponents are attacked" trigger; and ArtifactToOpponentsGraveyardFromBattlefield goes by owner, not controller.
    // Splinter, Radical Rat: [needs:other] a trigger doubler for a subtype: none for "a Ninja creature you control".
    // Lord Dregg, Insect Invader: [needs:keyword-trigger][needs:token=1/1 B Insect Warrior, flying] the disappear condition: "a permanent left the battlefield under your control this turn" only makes Rat King's token and counter; and the token Insect Warrior, black, creature, 1/1, flying.
    // Novel Nunchaku: [needs:other] the attached creature to fight a target: FightBetween takes two target slots.
    // Karai, Future of the Foot: [needs:cost] sneak on a permanent spell: sneak covers instants and sorceries only.
    // Foot Ninjas: [needs:cost] sneak on a permanent spell: sneak covers instants and sorceries only.
    // Uneasy Alliance: [needs:other][needs:token=1/1 B Ninja] "exile enchanted creature" after the Aura is sacrificed as a cost: ExileEnchanted needs the Aura on the battlefield; and the token Ninja, black, creature, 1/1.
    // Path to Redemption: [needs:other] "exile enchanted creature" after the Aura is sacrificed as a cost: ExileEnchanted needs the Aura on the battlefield.
    // Mutant Chain Reaction: [needs:token=Mutagen, colorless artifact, "{1}, {T}, Sacrifice this token: Put a +1/+1 counter on target creature. Activate only as a sorcery."] the Mutagen token.
    // Meek Attack: [needs:other] a creature card from hand by total power and toughness: no such limit on putting a card onto the battlefield.
    // Grub, Storied Matriarch // Grub, Notorious Auntie: [needs:copy][needs:counters] a token copy of the blighted creature: nothing carries the creature blighted by "you may blight 1" to the copy.
    // Selfless Safewright: [needs:choice] choose a creature type, then a grant until end of turn: ChooseTypeThen has only Kindred Charge's and Orcrist's results.
    // Swat Away: [needs:other] top or bottom of library for a slot that may be a spell or a creature: Tuck and TuckSpell each take one kind.
    // Gutsplitter Gang: [needs:branch][needs:counters] a "may blight, else" branch: MayBlightThen only runs the "if you do".
    // Pummeler for Hire: [needs:count] life equal to the greatest power among a subtype: only draws and pumps read the greatest power.
    // Hovel Hurler: [needs:counters][needs:choice] counter-kind choice: the engine picks which kind of counter "Remove a counter" takes.
    // Sozin's Comet: [needs:keyword-trigger] firebending mana: nothing adds mana that lasts until end of combat (an attack trigger's AddMana empties with the step).
    // Azula, Cunning Usurper: [needs:keyword-trigger][needs:zone-cast] firebending mana: nothing adds mana that lasts until end of combat; and casting cards exiled by a target opponent.
    // Jeong Jeong, the Deserter: [needs:keyword-trigger][needs:copy] firebending mana: nothing adds mana that lasts until end of combat; and copying your next Lesson spell this turn.
    // Zuko, Exiled Prince: [needs:keyword-trigger] firebending mana: nothing adds mana that lasts until end of combat.
    // Sun Warriors: [needs:keyword-trigger] firebending mana: nothing adds mana that lasts until end of combat.
    // Suki, Courageous Rescuer: [needs:keyword-trigger] "another permanent you control leaves the battlefield" trigger: limited to your turn and once each turn.
    // Day of Black Sun: [needs:other] "each creature with mana value X or less loses all abilities, then destroy those": the mass destroy can't take abilities first.
    // Zhao, the Moon Slayer: [needs:counters] a counter-gated "nonbasic lands are Mountains": Blood Moon's flag has no condition.
    // Katara, Water Tribe's Hope: [needs:cost] waterbend in an activation cost: only ward's cost can be paid by tapping artifacts and creatures.
    // Katara, Bending Prodigy: [needs:cost] waterbend in an activation cost: only ward's cost can be paid by tapping artifacts and creatures.
    // Hama, the Bloodbender: [needs:cost][needs:zone-cast] waterbend in a spell's cost: only ward's cost can be paid by tapping artifacts and creatures; and casting the exiled card while you control Hama.
    // Secret Tunnel: [needs:other] two targets that share a creature type: lp_pd_pair has no such relation.
    // Joo Dee, One of Many: [needs:choice] "sacrifice an artifact or creature" as an effect: only the "you may" form exists.
    // Unlucky Cabbage Merchant: [needs:branch] "if you search your library this way": nothing puts the source on the bottom of the library only after the search is made.
    // Dai Li Indoctrination: [needs:choice] a hand choice limited to nonland permanent cards: ChooseDiscard offers every nonland card.
    // Earth Rumble Wrestlers: [needs:branch] a "you control a land creature or a land entered this turn" static condition.
    // Gwenom, Remorseless: [needs:zone-cast][needs:cost] playing from the top of your library until end of turn, paying life for the mana cost.
    // Arachne, Psionic Weaver: [needs:cost][needs:choice] web-slinging on the card itself; and a card type chosen after looking at an opponent's hand.
    // Hydro-Man, Fluid Felon: [needs:other] a creature that becomes a land until your next turn.
    // Parker Luck: [needs:other] two target players who each lose life by the other's revealed card.
    // Cheering Crowd: [needs:choice][needs:counters] a trigger on each player's first main phase in which that player chooses.
    // The Spot, Living Portal: [needs:other] exile linked to the source from the battlefield and a graveyard, returned to hands after it goes to the library's bottom.
    // Rocket-Powered Goblin Glider: [needs:zone-cast][needs:branch] an "if it was cast from your graveyard" condition for an enters trigger.
    // Alien Symbiosis: [needs:zone-cast] casting from the graveyard by discarding any card: retrace takes a land card only.
    // Invasion Tactics: [needs:multiplayer] needs 4-player fix: Allies that hit two players in one combat damage step draw one card, not one for each player.
    for name in bolt_cards::scripts::W3_S15_SCRIPTED {
        supported(name);
    }
}

#[test]
fn birnin_zana_plaza_enters_tapped_and_gains_one() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Birnin Zana Plaza");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(life(&g), vec![41, 40]);
    let m = g.def_of(l).mana.expect("a mana ability");
    assert_eq!(m.colors, [true, false, false, false, true], "green or white");
}

#[test]
fn wisdom_of_ages_returns_instants_and_sorceries_and_lifts_the_hand_limit() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let div = graveyard(&mut g, 0, "Divination");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Lightning Bolt");
    let w = hand(&mut g, 0, "Wisdom of Ages");
    cast_with(&mut g, w, first);
    for c in [bolt, div] {
        assert_eq!(g.obj(c).zone, Zone::Hand);
    }
    for c in [bear, theirs] {
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(w).zone, Zone::Exile);
    for _ in 0..4 {
        hand(&mut g, 0, "Plains");
    }
    let n = hand_len(&g, 0);
    assert!(n > 7);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(hand_len(&g, 0), n, "no discard at cleanup");
}

#[test]
fn divergent_equation_returns_up_to_x_instants_and_sorceries() {
    let mut g = game2();
    let spells: Vec<ObjId> = ["Lightning Bolt", "Divination", "Shock"]
        .iter()
        .map(|n| graveyard(&mut g, 0, n))
        .collect();
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Shock");
    let d = hand(&mut g, 0, "Divergent Equation");
    act(&mut g, Action::CastX(d, 2));
    let offered = object_targets(&g);
    assert!(spells.iter().all(|s| offered.contains(s)));
    assert!(!offered.contains(&bear) && !offered.contains(&theirs));
    act(&mut g, Action::Target(Target::Object(spells[0])));
    act(&mut g, Action::Target(Target::Object(spells[1])));
    assert!(object_targets(&g).is_empty(), "X is 2");
    let tapped = g.permanents(0).filter(|&l| g.obj(l).tapped).count();
    assert_eq!(
        tapped,
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            0
        } else {
            5
        }
    );
    settle(&mut g);
    assert_eq!(
        g.permanents(0).filter(|&l| g.obj(l).tapped).count(),
        5,
        "2 + 2 + 1 mana"
    );
    assert_eq!(g.obj(spells[0]).zone, Zone::Hand);
    assert_eq!(g.obj(spells[1]).zone, Zone::Hand);
    assert_eq!(g.obj(spells[2]).zone, Zone::Graveyard);
    assert_eq!(g.obj(d).zone, Zone::Exile);
}

#[test]
fn charging_strifeknight_discards_a_chosen_card_to_draw() {
    let mut g = game2();
    let k = put(&mut g, 0, "Charging Strifeknight");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    let l = g.legal_actions();
    assert!(l.contains(&Action::ActivateWith(k, 0, bolt)) && l.contains(&Action::ActivateWith(k, 0, bear)));
    act(&mut g, Action::ActivateWith(k, 0, bear));
    settle(&mut g);
    assert!(g.obj(k).tapped);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn essenceknit_scholar_makes_a_pest_and_draws_only_after_a_death_of_yours() {
    for mine in [true, false] {
        let mut g = game2();
        let s = hand(&mut g, 0, "Essenceknit Scholar");
        cast_with(&mut g, s, first);
        let pest = tokens(&g, 0, "Pest");
        assert_eq!(pest.len(), 1);
        assert_eq!((g.power(pest[0]), g.toughness(pest[0])), (1, 1));
        assert_eq!(g.colors_of(pest[0]), [false, false, true, false, true]);
        let bear = put(&mut g, if mine { 0 } else { 1 }, "Grizzly Bears");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Object(bear)]));
        assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        let n = hand_len(&g, 0);
        advance(&mut g, |g| g.step == Step::End);
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), n + mine as usize);
    }
}

#[test]
fn essenceknit_scholars_pest_gains_life_when_it_attacks() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Essenceknit Scholar");
    cast_with(&mut g, s, first);
    let pest = tokens(&g, 0, "Pest")[0];
    g.objects[pest.0 as usize].since_turn = 0;
    declare(&mut g, &[pest]);
    settle(&mut g);
    assert_eq!(g.players[0].life, 41);
}

#[test]
fn silverquill_charm_adds_counters_or_exiles_a_small_creature() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Fire Elemental");
    let c = hand(&mut g, 0, "Silverquill Charm");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(big)]));
    assert_eq!((g.power(big), g.toughness(big)), (7, 6));
    let c = hand(&mut g, 0, "Silverquill Charm");
    act(&mut g, Action::CastModal(c, 1));
    assert_eq!(object_targets(&g), vec![bear], "power 2 or less");
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Exile);
}

#[test]
fn silverquill_charm_drains_each_of_three_opponents() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Silverquill Charm");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 37, 37, 37]);
}

#[test]
fn vibrant_outburst_damages_and_taps_even_the_same_creature() {
    let mut g = game2();
    let wurm = put(&mut g, 1, "Fire Elemental");
    let v = hand(&mut g, 0, "Vibrant Outburst");
    act(&mut g, Action::Cast(v));
    act(&mut g, Action::Target(Target::Object(wurm)));
    assert_eq!(object_targets(&g), vec![wurm], "another target word");
    act(&mut g, Action::Target(Target::Object(wurm)));
    settle(&mut g);
    assert!(g.obj(wurm).tapped);
    assert_eq!(g.obj(wurm).damage, 3);
    // No second target.
    let bear = put(&mut g, 1, "Grizzly Bears");
    let v = hand(&mut g, 0, "Vibrant Outburst");
    act(&mut g, Action::Cast(v));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.players[1].life, 37);
    assert!(!g.obj(bear).tapped);
}

#[test]
fn stone_docent_gains_and_surveils_from_the_graveyard_at_sorcery_speed() {
    let mut g = game2();
    let d = graveyard(&mut g, 0, "Stone Docent");
    act(&mut g, Action::Activate(d, 0));
    assert_eq!(g.obj(d).zone, Zone::Exile);
    let mut surveiled = false;
    run(&mut g, |g| {
        surveiled |= matches!(g.decision, Some(Decision::Surveil { .. }));
        first(g)
    });
    assert!(surveiled);
    assert_eq!(g.players[0].life, 42);
    let d2 = graveyard(&mut g, 0, "Stone Docent");
    assert!(can(&g, Action::Activate(d2, 0)));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(!can(&g, Action::Activate(d2, 0)), "a spell is on the stack");
}

#[test]
fn armaggon_destroys_up_to_three() {
    let mut g = game2();
    let bears: Vec<ObjId> = (0..4).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    let a = hand(&mut g, 0, "Armaggon, Future Shark");
    act(&mut g, Action::Cast(a));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(can(&g, Action::No), "up to three");
    for &b in &bears[..3] {
        assert!(can(&g, Action::Target(Target::Object(b))));
        act(&mut g, Action::Target(Target::Object(b)));
    }
    settle(&mut g);
    for &b in &bears[..3] {
        assert_eq!(g.obj(b).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(bears[3]).zone, Zone::Battlefield);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
}

#[test]
fn improvised_arsenal_copies_itself_and_counts_artifacts() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 0, "Improvised Arsenal");
    put(&mut g, 1, "Mind Stone");
    act(&mut g, Action::Activate(a, 1));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(
        (g.power(bear), g.toughness(bear)),
        (3, 2),
        "one artifact of yours"
    );
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    let copy = tokens(&g, 0, "Improvised Arsenal");
    assert_eq!(copy.len(), 1);
    assert_eq!(g.power(bear), 4, "two artifacts, one attached");
    act(&mut g, Action::Activate(copy[0], 1));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.power(bear), 6, "two for each");
}

#[test]
fn featherbrained_filcher_leaves_a_food_however_it_leaves() {
    for zone in [Zone::Graveyard, Zone::Exile, Zone::Hand] {
        let mut g = game2();
        let f = put(&mut g, 0, "Featherbrained Filcher");
        g.move_card(f, zone);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Food").len(), 1);
    }
}

#[test]
fn donatello_grows_for_your_artifacts_only() {
    let mut g = game2();
    let d = put(&mut g, 0, "Donatello, Way with Machines");
    let m = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, m, first);
    assert_eq!((g.power(d), g.toughness(d)), (2, 3));
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.power(d), 2, "not an artifact");
    turn_of(&mut g, 4, 1);
    let m = hand(&mut g, 1, "Mind Stone");
    cast_with(&mut g, m, first);
    assert_eq!(g.power(d), 2, "an opponent's");
}

#[test]
fn hard_won_jitte_gives_double_strike_to_the_equipped_creature() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let j = put(&mut g, 0, "Hard-Won Jitte");
    act(&mut g, Action::Activate(j, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(other).has(Keywords::DOUBLE_STRIKE));
    declare(&mut g, &[bear, other]);
    to_main2(&mut g, first);
    assert_eq!(g.players[1].life, 34, "2 + 2 + 2");
}

#[test]
fn action_news_crew_channels_for_counters_and_a_card() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Action News Crew");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!((g.power(a), g.power(b)), (3, 2));
    assert_eq!(hand_len(&g, 0), n, "one discarded, one drawn");
    let c = put(&mut g, 0, "Action News Crew");
    assert!(!can(&g, Action::Activate(c, 0)), "only from hand");
}

#[test]
fn utrom_scientists_tap_and_stun_up_to_one_creature() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let u = hand(&mut g, 0, "Utrom Scientists");
    cast_with(&mut g, u, pick(vec![Target::Object(bear)]));
    assert!(g.obj(bear).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(bear).tapped, "the stun counter went instead");
    turn_of(&mut g, 6, 1);
    assert!(!g.obj(bear).tapped);
    // "Up to one".
    turn_of(&mut g, 7, 0);
    let u = hand(&mut g, 0, "Utrom Scientists");
    cast_with(&mut g, u, no_or_first);
    assert!(!g.obj(bear).tapped);
}

#[test]
fn null_group_has_first_strike_on_your_turn_and_loots_on_attack() {
    for take in [true, false] {
        let mut g = game2();
        let n = put(&mut g, 0, "Null Group Biological Assets");
        assert!(g.keywords(n).has(Keywords::FIRST_STRIKE));
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let h = hand_len(&g, 0);
        let lib = g.players[0].library.len();
        declare(&mut g, &[n]);
        run(&mut g, |g| {
            let l = g.legal_actions();
            let discard = Action::Discard(bolt);
            if take && l.contains(&discard) {
                discard
            } else if take {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(hand_len(&g, 0), h);
        assert_eq!(g.players[0].library.len(), lib - take as usize);
        assert_eq!(g.obj(bolt).zone, if take { Zone::Graveyard } else { Zone::Hand });
        turn_of(&mut g, 4, 1);
        assert!(!g.keywords(n).has(Keywords::FIRST_STRIKE));
    }
}

#[test]
fn omni_cheese_pizza_draws_then_makes_mana_or_life() {
    let mut g = game2();
    let n = hand_len(&g, 0);
    let p = hand(&mut g, 0, "Omni-Cheese Pizza");
    cast_with(&mut g, p, first);
    assert_eq!(hand_len(&g, 0), n + 1);
    act(&mut g, Action::Activate(p, 1));
    settle(&mut g);
    assert_eq!(g.obj(p).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 43);
    let p = put(&mut g, 0, "Omni-Cheese Pizza");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(g.obj(p).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 43);
    assert_eq!(g.players[0].pool.len(), 1, "one mana");
}

#[test]
fn forecasting_fortune_teller_makes_a_clue_that_draws() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Forecasting Fortune Teller");
    cast_with(&mut g, f, first);
    let clue = tokens(&g, 0, "Clue");
    assert_eq!(clue.len(), 1);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(clue[0], 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert!(tokens(&g, 0, "Clue").is_empty());
}

#[test]
fn rowdy_snowballers_tap_and_stun_an_opponents_creature() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let r = hand(&mut g, 0, "Rowdy Snowballers");
    act(&mut g, Action::Cast(r));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(object_targets(&g), vec![theirs]);
    act(&mut g, Action::Target(Target::Object(theirs)));
    settle(&mut g);
    assert!(g.obj(theirs).tapped && !g.obj(mine).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(theirs).tapped, "stunned");
    turn_of(&mut g, 6, 1);
    assert!(!g.obj(theirs).tapped);
}

#[test]
fn boar_q_pine_grows_for_noncreature_spells() {
    let mut g = game2();
    let b = put(&mut g, 0, "Boar-q-pine");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert_eq!(g.power(b), 2);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
}

#[test]
fn mongoose_lizard_pings_and_mountaincycles() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Mongoose Lizard");
    cast_with(&mut g, l, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 39]);
    let mountain = g.add_card(0, cid("Mountain"), Zone::Library);
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    let l = hand(&mut g, 0, "Mongoose Lizard");
    act(&mut g, Action::Activate(l, 0));
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    run(&mut g, |g| {
        assert!(!can(g, Action::Pick(forest)));
        if can(g, Action::Pick(mountain)) {
            Action::Pick(mountain)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(mountain).zone, Zone::Hand);
}

#[test]
fn pillar_launch_pumps_gives_reach_and_untaps() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    let p = hand(&mut g, 0, "Pillar Launch");
    cast_with(&mut g, p, pick(vec![Target::Object(bear)]));
    assert!(!g.obj(bear).tapped);
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 4));
    assert!(g.keywords(bear).has(Keywords::REACH));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(bear), 2);
    assert!(!g.keywords(bear).has(Keywords::REACH));
}

#[test]
fn kyoshi_battle_fan_arrives_on_an_ally_and_can_move() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Kyoshi Battle Fan");
    cast_with(&mut g, f, first);
    let ally = tokens(&g, 0, "Ally");
    assert_eq!(ally.len(), 1);
    assert_eq!((g.power(ally[0]), g.toughness(ally[0])), (2, 1));
    assert_eq!(g.obj(f).attached_to.map(|a| a.0), Some(ally[0]));
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!((g.power(ally[0]), g.power(bear)), (1, 3));
}

#[test]
fn kirol_copies_your_triggered_ability_once_each_turn() {
    let mut g = game2();
    let k = g.add_card(0, cid("Kirol, Attentive First-Year"), Zone::Battlefield);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let more: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let l = hand(&mut g, 0, "Mongoose Lizard");
    assert!(!any_activation(&g, k), "no triggered ability on the stack");
    act(&mut g, Action::Cast(l));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(
        can(&g, Action::ActivateWith(k, 0, k)),
        "Kirol may tap itself, even just arrived"
    );
    act(&mut g, Action::ActivateWith(k, 0, k));
    assert!(can(&g, Action::Pick(bear)));
    act(&mut g, Action::Pick(bear));
    let t = object_targets(&g);
    assert!(
        !t.is_empty() && t.iter().all(|&x| x == l),
        "the Lizard's trigger only"
    );
    act(&mut g, Action::Target(Target::Object(l)));
    assert!(g.obj(k).tapped && g.obj(bear).tapped);
    assert!(more.iter().all(|&m| !g.obj(m).tapped));
    assert!(!any_activation(&g, k), "once each turn");
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].life, 38, "the trigger and its copy");
}

#[test]
fn evershrikes_gift_comes_back_for_two_minus_counters() {
    let mut g = game2();
    let wurm = put(&mut g, 0, "Fire Elemental");
    let theirs = put(&mut g, 1, "Fire Elemental");
    let e = hand(&mut g, 0, "Evershrike's Gift");
    cast_with(&mut g, e, pick(vec![Target::Object(wurm)]));
    assert_eq!((g.power(wurm), g.toughness(wurm)), (6, 4));
    assert!(g.keywords(wurm).has(Keywords::FLYING));
    assert!(!any_activation(&g, e), "not from the battlefield");
    g.move_card(e, Zone::Graveyard);
    settle(&mut g);
    assert!(can(&g, Action::ActivateWith(e, 0, wurm)));
    assert!(
        !can(&g, Action::ActivateWith(e, 0, theirs)),
        "a creature you control"
    );
    act(&mut g, Action::ActivateWith(e, 0, wurm));
    settle(&mut g);
    assert_eq!(g.obj(e).zone, Zone::Hand);
    assert_eq!((g.power(wurm), g.toughness(wurm)), (3, 2));
    g.move_card(e, Zone::Graveyard);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(!any_activation(&g, e), "sorcery timing");
}

#[test]
fn wanderbrine_trapper_taps_another_creature_to_tap_theirs() {
    let mut g = game2();
    let t = put(&mut g, 0, "Wanderbrine Trapper");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(!any_activation(&g, t), "no other creature to tap");
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    assert!(!can(&g, Action::ActivateWith(t, 0, t)));
    act(&mut g, Action::ActivateWith(t, 0, bear));
    assert_eq!(object_targets(&g), vec![theirs]);
    run(&mut g, pick(vec![Target::Object(theirs)]));
    for c in [t, theirs, bear] {
        assert!(g.obj(c).tapped);
    }
}

#[test]
fn squawkroasters_power_counts_colors_among_your_permanents() {
    let mut g = game2();
    let s = put(&mut g, 0, "Squawkroaster");
    assert_eq!((g.power(s), g.toughness(s)), (1, 4), "itself is red");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(s), 2, "red and green");
    put(&mut g, 1, "Merfolk Looter");
    assert_eq!(g.power(s), 2, "an opponent's");
    put(&mut g, 0, "Merfolk Looter");
    assert_eq!((g.power(s), g.toughness(s)), (3, 4));
}

#[test]
fn gallant_fowlknight_pumps_all_and_gives_kithkin_first_strike() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let kith = put(&mut g, 0, "Mistmeadow Council");
    let theirs = put(&mut g, 1, "Mistmeadow Council");
    let f = hand(&mut g, 0, "Gallant Fowlknight");
    cast_with(&mut g, f, first);
    assert_eq!(
        (g.power(bear), g.power(kith), g.power(f), g.power(theirs)),
        (3, 5, 4, 4)
    );
    let fs = |g: &Game, c| g.keywords(c).has(Keywords::FIRST_STRIKE);
    assert!(fs(&g, kith) && fs(&g, f));
    assert!(!fs(&g, bear) && !fs(&g, theirs));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(bear), 2);
    assert!(!fs(&g, kith));
}

#[test]
fn tributary_vaulter_pumps_another_merfolk_when_it_becomes_tapped() {
    let mut g = game2();
    let v = put(&mut g, 0, "Tributary Vaulter");
    let looter = put(&mut g, 0, "Merfolk Looter");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Merfolk Looter");
    declare(&mut g, &[v]);
    assert_eq!(object_targets(&g), vec![looter]);
    act(&mut g, Action::Target(Target::Object(looter)));
    settle(&mut g);
    assert_eq!((g.power(looter), g.toughness(looter)), (3, 1));
    assert_eq!(g.power(v), 1);
}

#[test]
fn wanderwine_distracter_shrinks_an_opponents_creature() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wanderwine Distracter");
    put(&mut g, 0, "Grizzly Bears");
    let wurm = put(&mut g, 1, "Fire Elemental");
    declare(&mut g, &[w]);
    assert_eq!(object_targets(&g), vec![wurm]);
    act(&mut g, Action::Target(Target::Object(wurm)));
    settle(&mut g);
    assert_eq!((g.power(wurm), g.toughness(wurm)), (2, 4));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(wurm), 5);
}

#[test]
fn scarblades_malice_leaves_an_elf_if_the_creature_dies_this_turn() {
    for this_turn in [true, false] {
        let mut g = game2();
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let m = hand(&mut g, 0, "Scarblade's Malice");
        act(&mut g, Action::Cast(m));
        assert_eq!(object_targets(&g), vec![bear]);
        run(&mut g, pick(vec![Target::Object(bear)]));
        assert!(g
            .keywords(bear)
            .has(Keywords::DEATHTOUCH.with(Keywords::LIFELINK)));
        g.move_card(theirs, Zone::Graveyard);
        settle(&mut g);
        assert!(tokens(&g, 0, "Elf").is_empty(), "another creature");
        if !this_turn {
            turn_of(&mut g, 4, 1);
            assert!(!g.keywords(bear).has(Keywords::LIFELINK));
        }
        g.move_card(bear, Zone::Graveyard);
        settle(&mut g);
        let elf = tokens(&g, 0, "Elf");
        assert_eq!(elf.len(), this_turn as usize);
        for e in elf {
            assert_eq!((g.power(e), g.toughness(e)), (2, 2));
            assert_eq!(g.colors_of(e), [false, false, true, false, true]);
        }
    }
}

#[test]
fn flamekin_gildweaver_makes_a_treasure() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Flamekin Gildweaver");
    cast_with(&mut g, f, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert!(tokens(&g, 1, "Treasure").is_empty());
}

#[test]
fn mistmeadow_council_costs_one_less_with_a_kithkin_and_draws() {
    for (seat, spent) in [(Some(0), 4), (Some(1), 5), (None, 5)] {
        let mut g = game2();
        if let Some(p) = seat {
            put(&mut g, p, "Gallant Fowlknight");
        }
        let n = hand_len(&g, 0);
        let m = hand(&mut g, 0, "Mistmeadow Council");
        cast_with(&mut g, m, first);
        assert_eq!(g.permanents(0).filter(|&l| g.obj(l).tapped).count(), spent);
        assert_eq!(hand_len(&g, 0), n + 1);
    }
}

#[test]
fn gangly_stompling_is_every_creature_type() {
    let mut g = game2();
    let s = put(&mut g, 0, "Gangly Stompling");
    assert!(g.keywords(s).has(Keywords::TRAMPLE));
    assert!(g.has_subtype(s, "Giant") && g.has_subtype(s, "Kithkin"));
    let c = hand(&mut g, 0, "Mistmeadow Council");
    cast_with(&mut g, c, first);
    let tapped = g.permanents(0).filter(|&l| g.obj(l).tapped).count();
    assert_eq!(tapped, 4, "you control a Kithkin");
}

#[test]
fn united_front_makes_x_allies_then_counters_on_each_of_yours() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let u = hand(&mut g, 0, "United Front");
    act(&mut g, Action::CastX(u, 3));
    settle(&mut g);
    let allies = tokens(&g, 0, "Ally");
    assert_eq!(allies.len(), 3);
    for a in allies {
        assert_eq!((g.power(a), g.toughness(a)), (2, 2));
        assert_eq!(g.colors_of(a), [true, false, false, false, false]);
    }
    assert_eq!((g.power(bear), g.power(theirs)), (3, 2));
}

#[test]
fn fancy_footwork_untaps_and_pumps_one_or_two_creatures() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    for c in [a, b] {
        g.objects[c.0 as usize].tapped = true;
    }
    let f = hand(&mut g, 0, "Fancy Footwork");
    act(&mut g, Action::Cast(f));
    assert!(!can(&g, Action::No), "at least one");
    act(&mut g, Action::Target(Target::Object(a)));
    assert!(can(&g, Action::No));
    assert_eq!(object_targets(&g), vec![b], "two different creatures");
    act(&mut g, Action::Target(Target::Object(b)));
    settle(&mut g);
    for c in [a, b] {
        assert!(!g.obj(c).tapped);
        assert_eq!((g.power(c), g.toughness(c)), (4, 4));
    }
    let f = hand(&mut g, 0, "Fancy Footwork");
    act(&mut g, Action::Cast(f));
    act(&mut g, Action::Target(Target::Object(a)));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!((g.power(a), g.power(b)), (6, 4));
}

#[test]
fn vengeful_villagers_stun_only_for_a_sacrifice() {
    for sac in [true, false] {
        let mut g = game2();
        let v = put(&mut g, 0, "Vengeful Villagers");
        let stone = put(&mut g, 0, "Mind Stone");
        let bear = put(&mut g, 1, "Grizzly Bears");
        declare(&mut g, &[v]);
        assert_eq!(object_targets(&g), vec![bear]);
        act(&mut g, Action::Target(Target::Object(bear)));
        let mut asked = false;
        run(&mut g, |g| {
            asked = true;
            assert!(g.obj(bear).tapped, "tapped first");
            assert!(can(g, Action::Pick(v)) && can(g, Action::Pick(stone)) && can(g, Action::No));
            if sac {
                Action::Pick(stone)
            } else {
                Action::No
            }
        });
        assert!(asked);
        assert_eq!(
            g.obj(stone).zone,
            if sac { Zone::Graveyard } else { Zone::Battlefield }
        );
        assert!(g.obj(bear).tapped);
        turn_of(&mut g, 4, 1);
        assert_eq!(g.obj(bear).tapped, sac, "a stun counter keeps it tapped");
    }
}

#[test]
fn waterbending_scroll_costs_less_for_each_island() {
    for (islands, spent) in [(0, 6), (2, 4)] {
        let mut g = game_with(2, 0);
        for _ in 0..8 {
            put(&mut g, 0, "Swamp");
        }
        for _ in 0..islands {
            put(&mut g, 0, "Island");
        }
        for _ in 0..3 {
            put(&mut g, 1, "Island");
        }
        let s = put(&mut g, 0, "Waterbending Scroll");
        let n = hand_len(&g, 0);
        act(&mut g, Action::Activate(s, 0));
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), n + 1);
        assert!(g.obj(s).tapped);
        let tapped = g.permanents(0).filter(|&l| g.obj(l).tapped && l != s).count();
        assert_eq!(tapped, spent);
    }
}

#[test]
fn zukos_conviction_returns_to_hand_or_when_kicked_to_the_battlefield_tapped() {
    for kicked in [false, true] {
        let mut g = game2();
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, 0, "Shock");
        graveyard(&mut g, 1, "Grizzly Bears");
        let z = hand(&mut g, 0, "Zuko's Conviction");
        act(
            &mut g,
            if kicked {
                Action::CastKicked(z)
            } else {
                Action::Cast(z)
            },
        );
        assert_eq!(object_targets(&g), vec![bear]);
        run(&mut g, pick(vec![Target::Object(bear)]));
        assert_eq!(
            g.obj(bear).zone,
            if kicked { Zone::Battlefield } else { Zone::Hand }
        );
        assert_eq!(g.obj(bear).tapped, kicked);
    }
}

#[test]
fn zukos_exile_gives_the_controller_a_clue() {
    for name in ["Grizzly Bears", "Mind Stone", "Glorious Anthem"] {
        let mut g = game2();
        let x = put(&mut g, 1, name);
        let z = hand(&mut g, 0, "Zuko's Exile");
        act(&mut g, Action::Cast(z));
        assert_eq!(object_targets(&g), vec![x], "no lands");
        run(&mut g, pick(vec![Target::Object(x)]));
        assert_eq!(g.obj(x).zone, Zone::Exile);
        assert_eq!((tokens(&g, 0, "Clue").len(), tokens(&g, 1, "Clue").len()), (0, 1));
    }
}

#[test]
fn rumble_arena_scries_and_filters_mana() {
    let mut g = game_with(2, 0);
    let l = hand(&mut g, 0, "Rumble Arena");
    act(&mut g, Action::PlayLand(l));
    let mut scried = false;
    run(&mut g, |g| {
        scried |= matches!(g.decision, Some(Decision::Scry { .. }));
        first(g)
    });
    assert!(scried);
    assert!(!g.obj(l).tapped);
    assert!(g.keywords(l).has(Keywords::VIGILANCE));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    assert!(!can(&g, Action::Cast(bolt)), "only {{C}} on its own");
    put(&mut g, 0, "Plains");
    assert!(can(&g, Action::Cast(bolt)), "{{1}} filtered into red");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].life, 37);
}

#[test]
fn lizard_turns_another_creature_into_a_plain_four_four_for_good() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let l = hand(&mut g, 0, "Lizard, Connors's Curse");
    act(&mut g, Action::Cast(l));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(object_targets(&g), vec![angel], "another creature");
    assert!(can(&g, Action::No), "up to one");
    act(&mut g, Action::Target(Target::Object(angel)));
    settle(&mut g);
    turn_of(&mut g, 4, 1);
    assert_eq!((g.power(angel), g.toughness(angel)), (4, 4));
    assert!(!g.keywords(angel).has(Keywords::FLYING) && !g.keywords(angel).has(Keywords::VIGILANCE));
    assert_eq!(g.colors_of(angel), [false, false, false, false, true]);
    assert!(g.has_subtype(angel, "Lizard") && !g.has_subtype(angel, "Angel"));
    assert_eq!((g.power(l), g.toughness(l)), (5, 5));
    // A creature with other numbers.
    let bear = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 5, 0);
    let l2 = hand(&mut g, 0, "Lizard, Connors's Curse");
    cast_with(&mut g, l2, pick(vec![Target::Object(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 4));
}

#[test]
fn sudden_strike_destroys_only_an_attacker_or_blocker() {
    let mut g = game2();
    let attacker = put(&mut g, 0, "Highborn Vampire");
    let blocker = put(&mut g, 1, "Fire Elemental");
    let idle = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Sudden Strike");
    assert!(!can(&g, Action::Cast(s)), "nothing attacks yet");
    declare(&mut g, &[attacker]);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Block { blocker, attacker });
    act(&mut g, Action::FinishBlocks);
    act(&mut g, Action::Cast(s));
    let t = object_targets(&g);
    assert!(t.contains(&attacker) && t.contains(&blocker) && !t.contains(&idle));
    run_one(&mut g, Target::Object(blocker));
    assert_eq!(g.obj(blocker).zone, Zone::Graveyard);
    assert_eq!(g.obj(attacker).zone, Zone::Battlefield);
}

#[test]
fn raging_goblinoids_mayhem_only_the_turn_they_were_discarded() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Raging Goblinoids");
    let old = graveyard(&mut g, 0, "Raging Goblinoids");
    let k = put(&mut g, 0, "Charging Strifeknight");
    act(&mut g, Action::ActivateWith(k, 0, r));
    settle(&mut g);
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
    assert!(!can(&g, Action::CastAlternative(old)), "not discarded");
    act(&mut g, Action::CastAlternative(r));
    settle(&mut g);
    assert_eq!(g.obj(r).zone, Zone::Battlefield);
    assert_eq!(g.permanents(0).filter(|&l| g.obj(l).tapped && l != k).count(), 3);
    assert!(g.keywords(r).has(Keywords::HASTE));
}

#[test]
fn supportive_parents_tap_two_creatures_for_any_color() {
    let mut g = game2();
    let p = g.add_card(0, cid("Supportive Parents"), Zone::Battlefield);
    assert!(!any_activation(&g, p), "only one creature");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(p, 0, theirs)));
    act(&mut g, Action::ActivateWith(p, 0, p));
    if can(&g, Action::Pick(bear)) {
        act(&mut g, Action::Pick(bear));
    }
    run(&mut g, |g| {
        assert_eq!(g.legal_actions().len(), 5, "{:?}", g.legal_actions());
        g.legal_actions()[3]
    });
    assert!(g.obj(p).tapped && g.obj(bear).tapped);
    assert_eq!(g.players[0].pool.len(), 1);
    assert!(g.players[0].pool[0].colors[3], "red");
}

#[test]
fn champion_of_the_clachan_beholds_a_kithkin_and_returns_it() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Gallant Fowlknight");
    let theirs = put(&mut g, 1, "Gallant Fowlknight");
    let in_hand = hand(&mut g, 0, "Mistmeadow Council");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Champion of the Clachan");
    assert!(!can(&g, Action::Cast(c)), "the behold isn't optional");
    assert!(can(&g, Action::CastWith(c, mine)));
    assert!(!can(&g, Action::CastWith(c, bear)) && !can(&g, Action::CastWith(c, theirs)));
    act(&mut g, Action::CastWith(c, in_hand));
    assert_eq!(g.obj(in_hand).zone, Zone::Exile);
    settle(&mut g);
    assert_eq!((g.power(mine), g.toughness(mine)), (4, 5));
    assert_eq!((g.power(c), g.toughness(c)), (4, 5), "other Kithkin");
    assert_eq!((g.power(bear), g.power(theirs)), (2, 3));
    g.move_card(c, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(g.obj(in_hand).zone, Zone::Hand);
    assert_eq!(g.power(mine), 3);
}

#[test]
fn boldwyr_aggressor_gives_your_other_giants_double_strike() {
    let mut g = game2();
    let giant = put(&mut g, 0, "Pummeler for Hire");
    let theirs = put(&mut g, 1, "Pummeler for Hire");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ds = |g: &Game, c| g.keywords(c).has(Keywords::DOUBLE_STRIKE);
    assert!(!ds(&g, giant));
    let b = put(&mut g, 0, "Boldwyr Aggressor");
    assert!(ds(&g, giant));
    assert!(!ds(&g, theirs) && !ds(&g, bear));
    g.move_card(b, Zone::Graveyard);
    settle(&mut g);
    assert!(!ds(&g, giant), "only while the Aggressor is there");
}
