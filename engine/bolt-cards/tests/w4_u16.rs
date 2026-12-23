//! Cards push 4, lane U16. Scripts in src/scripts/w4_u16.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// The active player attacks with each `(creature, seat)` (no blocks), to the second main phase.
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    g.multi_combat = true;
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attackers {
        act(g, Action::AttackPlayer(c, q));
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

/// Casts a Siege from hand, choosing mode `m` as it enters.
fn siege_in_mode(g: &mut Game, name: &str, m: u8) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, |g| {
        assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(1)], "two modes");
        Action::Mode(m)
    });
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(g.obj(c).chosen_mode, Some(m));
    c
}

#[test]
fn palace_siege_khans_returns_only_your_creature_card_at_your_upkeep() {
    let mut g = game2();
    siege_in_mode(&mut g, "Palace Siege", 0);
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let other = graveyard(&mut g, 0, "Serra Angel");
    let land = graveyard(&mut g, 0, "Forest");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    // Not at the opponent's upkeep.
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!((g.turn, g.active, g.step), (5, 0, Step::Upkeep));
    let mut offered = object_targets(&g);
    offered.sort();
    let mut want = vec![bears, other];
    want.sort();
    assert_eq!(offered, want, "your creature cards only");
    act(&mut g, Action::Target(Target::Object(other)));
    settle(&mut g);
    assert_eq!(g.obj(other).zone, Zone::Hand);
    for x in [bears, land, theirs] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    assert_eq!(life(&g), [40, 40], "no Dragons drain");
}

#[test]
fn palace_siege_dragons_drains_each_opponent_and_you_gain_two() {
    let mut g = multi(4);
    siege_in_mode(&mut g, "Palace Siege", 1);
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 6, 3);
    assert_eq!(life(&g), [40, 40, 40, 40], "only at your upkeep");
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g), [42, 38, 38, 38], "you gain 2, not 2 for each opponent");
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "no Khans return");
}

#[test]
fn curse_of_vitality_gains_for_you_and_the_attacking_opponent_only() {
    let mut g = multi(4);
    let curse = hand(&mut g, 0, "Curse of Vitality");
    cast_with(&mut g, curse, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(curse).enchanted_player, Some(2));
    // You attack the enchanted player with two creatures: one trigger, and only you gain.
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(a, 2), (b, 2)]);
    assert_eq!(life(&g), [42, 40, 36, 40]);
    // An opponent attacks them: you gain 2 and so does that opponent.
    let c = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    attack(&mut g, &[(c, 2)]);
    assert_eq!(life(&g), [44, 42, 34, 40]);
    // The enchanted player attacks, and then someone else is attacked: nothing.
    let d = put(&mut g, 2, "Grizzly Bears");
    turn_of(&mut g, 5, 2);
    attack(&mut g, &[(d, 3)]);
    assert_eq!(life(&g), [44, 42, 34, 38]);
}

#[test]
fn co_option_adjutant_draws_for_each_artifact_creature_that_connects() {
    let mut g = multi(4);
    let borg = put(&mut g, 0, "Co-Option Adjutant");
    let memnite = put(&mut g, 0, "Memnite");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let hands: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    attack(&mut g, &[(borg, 2), (memnite, 2), (bears, 2)]);
    assert_eq!(life(&g), [40, 40, 34, 40]);
    assert_eq!(
        g.players[0].hand.len(),
        hands[0] + 2,
        "one for each artifact creature, not the Bears"
    );
    for p in 1..4 {
        assert_eq!(g.players[p].hand.len(), hands[p], "seat {p}");
    }
    // An opponent's artifact creature draws nobody a card.
    let theirs = put(&mut g, 1, "Memnite");
    turn_of(&mut g, 4, 1);
    let hands: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    attack(&mut g, &[(theirs, 2)]);
    assert_eq!(life(&g)[2], 33);
    for p in 0..4 {
        assert_eq!(g.players[p].hand.len(), hands[p], "seat {p}");
    }
}

#[test]
fn spawnsire_of_ulamog_makes_two_spawn_and_twenty_mana_finds_nothing_outside_the_game() {
    let mut g = game2();
    let spawnsire = put(&mut g, 0, "Spawnsire of Ulamog");
    act(&mut g, Action::Activate(spawnsire, 0));
    settle(&mut g);
    let spawn = tokens(&g, 0, "Eldrazi Spawn");
    assert_eq!(spawn.len(), 2);
    for &x in &spawn {
        assert_eq!((g.power(x), g.toughness(x)), (0, 1));
        assert_eq!(g.colors_of(x), [false; 5]);
    }
    assert_eq!(
        g.permanents(0).filter(|&x| g.obj(x).tapped).count(),
        4,
        "{{4}} was paid"
    );

    // {20}: legal, paid for, and there's nothing outside the game to cast.
    let mut g = game2();
    let spawnsire = put(&mut g, 0, "Spawnsire of Ulamog");
    let card = hand(&mut g, 0, "Artisan of Kozilek");
    let before = g.permanents(0).count();
    act(&mut g, Action::Activate(spawnsire, 1));
    settle(&mut g);
    assert_eq!(
        g.permanents(0).filter(|&x| g.obj(x).tapped).count(),
        20,
        "{{20}} was paid"
    );
    assert_eq!(g.permanents(0).count(), before);
    assert_eq!(
        g.obj(card).zone,
        Zone::Hand,
        "a card in hand isn't outside the game"
    );
}

#[test]
fn spawnsire_of_ulamog_annihilates_the_defending_player_only() {
    let mut g = multi(4);
    let spawnsire = put(&mut g, 0, "Spawnsire of Ulamog");
    let before: Vec<usize> = (0..4).map(|p| g.permanents(p).count()).collect();
    attack(&mut g, &[(spawnsire, 2)]);
    let after: Vec<usize> = (0..4).map(|p| g.permanents(p).count()).collect();
    assert_eq!(after, [before[0], before[1], before[2] - 1, before[3]]);
    assert_eq!(life(&g), [40, 40, 33, 40]);
}

#[test]
fn every_lane_w4_u16_card_is_supported() {
    for name in bolt_cards::scripts::W4_U16_SCRIPTED {
        supported(name);
    }
    // Aven Gagglemaster: already scripted on core-a
    // Monica Rambeau // Photon, Living Light: already scripted on u15
    // Carrion Grub: already scripted on core-a
    // Bone Devourer: already scripted on core-a
    // Hexavus: already scripted on core-h
    // Welcome to . . . // Jurassic Park: already scripted on u13
    // Tariel, Reckoner of Souls: already scripted on core-g
    // Highcliff Felidar: already scripted on p3
    // Angelic Sleuth: already scripted on core-h
    // Osgood, Operation Double: already scripted on core-c
    // Zygon Infiltrator: already scripted on core-c
    // Planet Killer: already scripted on core-a
    // The Wise Mothman: [needs:count] "put a +1/+1 counter on each of up to X target creatures, where X is the number of nonland cards milled this way": Filter::up_to_x reads the item's x, and the milled trigger only carries its amount. The rad half exists
    // Spellbook Vendor: [needs:token=Sorcerer Role, colorless Enchantment — Aura Role token, "Enchanted creature gets +1/+1 and has 'Whenever this creature attacks, scry 1.'"] the token only: paying {1}, the reflexive trigger and CreateRoleAttached exist
    // Forger's Foundry: [needs:other][needs:zone-cast] mana that remembers the spell it paid for ("When you spend this mana to cast an instant or sorcery spell with mana value 3 or less, you may exile that spell"), then casting any number of the cards exiled with this artifact free
    // Zanarkand, Ancient Metropolis // Lasting Fayth: [needs:count] Lasting Fayth's "Create a 1/1 colorless Hero creature token. Put a +1/+1 counter on it for each land you control": TokenWithCounters takes only a fixed number. Playing a land from exile after its Adventure half is also untested
    // Infernal Offering: [needs:choice] "Choose an opponent. You and that player each sacrifice a creature. Each player who sacrificed a creature this way draws two cards", then a second chosen opponent and two untargeted creature returns, each picked by its player
    // Sylvan Offering: [needs:choice][needs:token=X/X green Treefolk creature token] a non-target "Choose an opponent. You and that player each create" X tokens, chosen twice
    // Fear of Burning Alive: [needs:branch] a trigger Condition for delirium ("if there are four or more card types among cards in your graveyard"; only StaticCondition has it), and "deals that amount of damage to target creature that player controls" for the noncombat-damage trigger
    // Bloatfly Swarm: [needs:counters] damage replacement "while it has a +1/+1 counter on it, prevent that damage, remove that many +1/+1 counters from it, then give each player a rad counter for each +1/+1 counter removed this way"
    // Suffer the Past: [needs:count] "Exile X target cards from target player's graveyard": no graveyard filter limited to the targeted player's graveyard; then "For each card exiled this way, that player loses 1 life and you gain 1 life"
    // Nakia, Wakandan Operative: [needs:keyword-trigger] "Whenever your commander enters": the only trigger is enters or attacks (LpAYourCommanderEntersOrAttacks)
    // Netherborn Altar: [needs:count] "you lose 3 life for each soul counter on this artifact" as one loss: YouLoseLifePerKindCounter has no multiplier, and three losses would trigger life-loss abilities three times. The counter cost and the commander to hand exist
    // Durnan of the Yawning Portal: [needs:zone-cast][needs:cost] exile one creature card from the top four, castable for as long as it stays exiled, and undaunted on that spell ("costs {1} less to cast for each opponent")
    // Aura Gnarlid: [needs:count] "gets +1/+1 for each Aura on the battlefield": no such Scale (only Auras attached to something, or other enchantments). The blocking half exists
    // Clawing Torment: [needs:keyword-trigger] "Enchanted permanent has 'At the beginning of your upkeep, you lose 1 life.'": a granted upkeep trigger for the enchanted permanent's controller, noncreature artifacts included. The -1/-1 and can't-block half exists
    // Disorienting Choice: [needs:choice] for each opponent choose up to one artifact or enchantment, each controller "may exile it", then "search your library for up to that many land cards", counting those still on the battlefield
    // Curie, Emergent Intelligence: [needs:count][needs:copy] "draw cards equal to its base power", and becoming a copy of the exiled creature except it keeps that trigger
    // Extract Power: [needs:zone-cast] exile each player's top card face down, seen by you, playable (lands too) without paying "for as long as they remain exiled"
    // Oracle's Vault: [needs:zone-cast] "Exile the top card of your library. Until end of turn, you may play that card without paying its mana cost": the existing effect (ShuffleExileTopPlayFreeThisTurn) shuffles first. The brick counters and first ability exist
    // Strict Proctor: [needs:other] "Whenever a permanent entering causes a triggered ability to trigger, counter that ability unless its controller pays {2}": a trigger on triggers that counters that exact ability
    // Relic Vial: [needs:keyword-trigger] "As long as you control a Cleric, this artifact has 'Whenever a creature you control dies, ...'": a conditional trigger is checked again on resolution and after the death, so it's lost when the last Cleric is the creature that died. Needs a condition checked just before the event only
    // The Motherlode, Excavator: [needs:count][needs:cost] {E} equal to the nonbasic lands the target opponent controls (DamageSlotPerNonbasicLands is the damage version), an optional "pay {E}{E}{E}{E}. When you do", and "creatures that player controls without flying can't block this turn" for one player
    // Guiltfeeder: [needs:count] "defending player loses 1 life for each card in their graveyard"; also AttacksAndIsntBlocked doesn't fire when it attacks a planeswalker, and this text does
    // Monstrous Onslaught: [needs:count] "X damage divided as you choose among any number of target creatures, where X is the greatest power among creatures you control as you cast this spell": Ability::divide is a fixed number, lands or {X}
    // Multiclass Baldric: [needs:branch] a full-party static condition with "prevent all damage that would be dealt to equipped creature". The four keyword lines could use LpPbControlSubtype
    // Aphotic Wisps: [needs:other] "Target creature becomes black ... until end of turn": no effect sets one fixed colour (only all colours, or colours of your choice)
    // Vault 87: Forced Evolution: [needs:count] III "Draw cards equal to the greatest power among Mutants you control": no greatest power among a subtype. I and II have effects (GainControlWhileSource, SlotBecomesSubtypes)
    // Vault 112: Sadistic Simulation: [needs:cost][needs:zone-cast] III "Pay any amount of {E}", then "shuffle your library, then exile that many cards from the top. You may play one of those cards without paying its mana cost"
    // Mirkwood Trapper: [needs:choice][needs:keyword-trigger] "Whenever a player attacks, if they aren't attacking you, that player chooses an attacking creature. It gets +2/+0", and a once-per-attack "Whenever a player attacks you" that targets
    // Novijen, Heart of Progress: [needs:count] "Put a +1/+1 counter on each creature that entered this turn": the only such effect is limited to green creatures
    // Cacophony Unleashed: [needs:other] "destroy all nonenchantment creatures" (only nonartifact exists), and "becomes a legendary 6/6 Nightmare God creature" until end of turn with the legendary supertype
    // Herald of Hoofbeats: [needs:other] the horsemanship keyword (can't be blocked except by creatures with horsemanship)
    // Duchess, Wayward Tavernkeep: [needs:counters][needs:cost][needs:token=junk] a quest counter on the creature that dealt the damage, and "Remove a quest counter from a permanent you control" as a cost with that permanent chosen
    // Borg Incursion: [needs:choice] "artifact creatures you control gain protection from the color of your choice until end of turn": ProtectionChosenColorEot takes one creature, not a group. The Borg tokens exist
    // The Eleventh Hour: [needs:copy][needs:token=1/1 white Human creature token with "Doctor spells you cast cost {1} less to cast."] III "a token that's a copy of target creature, except it's a legendary Alien named Prisoner Zero" (name, supertype and type changed)
    // Valiant Changeling: [needs:cost] "costs {1} less to cast for each creature type among creatures you control", at most {5}
    // Immovable Rod: [needs:choice] "You may choose not to untap this artifact during your untap step", and "For as long as this artifact remains tapped, another target permanent loses all abilities and can't attack or block"
    // Vivien's Stampede: [needs:keyword-trigger][needs:count] melee until end of turn for a group, and a delayed "At the beginning of the next main phase this turn, draw a card for each player who was dealt combat damage this turn"
    // Assimilate the Wounded: [needs:other] assimilate from a graveyard: onto the battlefield under your control with a +1/+1 counter, as a Borg artifact creature that loses all other creature types
    // Echoing Truth: [needs:other] "Return target nonland permanent and all other permanents with the same name as that permanent to their owners' hands": the same-name sweep only destroys (DestroyWithSameName)
    // Exquisite Archangel: [needs:other] "If you would lose the game, instead exile this creature and your life total becomes equal to your starting life total": lose_replacement always sets life to 1
    // Ward of Bones: [needs:branch] "Each opponent who controls more creatures than you can't cast creature spells", the same for artifacts and enchantments, and "Each opponent who controls more lands than you can't play lands"
    // Aeon Chronicler: [needs:cost][needs:counters] "Suspend X—{X}{3}{U}. X can't be 0" (SuspendSource is a fixed number), and "Whenever a time counter is removed from this card while it's exiled, draw a card"
    // Serene Sleuth: [needs:count] "investigate for each goaded creature you control. Then each creature you control is no longer goaded": no count of goaded creatures and no effect that ends goad
    // Survival Cache: [needs:branch] "Then if you have more life than an opponent, draw a card": no such Condition. The life gain and rebound exist
    // Transwarp Hub: [needs:choice] "mill five cards. You may put up to two artifact cards from among them into your hand": the up-to-N version takes only creature and/or land cards. Station and its ability exist
    // Storm of Forms: [needs:copy][needs:count] "When you cast this spell, copy it for each kind of counter among permanents you control. You may choose new targets for the copies"
    // Vislor Turlough: [needs:choice] "you may have an opponent gain control of it. If you do, it's goaded for as long as they control it": a non-target opponent choice and a goad with that duration. The end step half exists
    // Obosh, the Preypiercer: [needs:other] damage replacement "If a source you control with an odd mana value would deal damage to a permanent or player, it deals double that damage"
    // Moira and Teshar: [needs:choice] "return target nonland permanent card" may be an Aura, and Reanimate/ReanimateUnearthed put it onto the battlefield attached to nothing without asking what it enchants (CR 303.4f). All else exists (LpPcYouCastHistoric, ReanimateUnearthed)
    // The Best of Both Worlds: [needs:other] I assimilate target creature (gain control, +1/+1 counter, a Borg artifact creature that loses all other creature types), and III exiling and returning "the Borg assimilated with this Saga"
    // Pest Control: [needs:other] "Destroy all nonland permanents with mana value 1 or less": DestroyEachMvAtMostX { nonland: true } reads only the spell's X. A fixed number would do. Cycling exists
    // Gorex, the Tombshell: [needs:cost][needs:random] "you may exile any number of creature cards from your graveyard. This spell costs {2} less to cast for each card exiled this way", and "choose a card at random exiled with Gorex"
    // Worf, Defiant Commander: [needs:count][needs:zone-cast][needs:multiplayer] "exile the top X cards of your library, where X is the number of opponents you attacked this turn. Until the end of your next turn, you may play those cards": that window closes too early at 3 or more seats
    // Aquamoeba: [needs:other] "Switch this creature's power and toughness until end of turn". The discard cost exists
    // Guardian Archon: [needs:other] a secretly chosen opponent, revealed as a cost, and "You and target permanent you control each gain protection from the chosen player until end of turn"
    // Koloth, Tribble Hunter: [needs:other] "All Tribbles ... are goaded": no static that goads every creature of a subtype. The Tribble tokens and +1/+0 exist
    // Blood Tyrant: [needs:count][needs:keyword-trigger] "Put a +1/+1 counter on this creature for each 1 life lost this way" over all players, and the trigger "Whenever a player loses the game"
}
