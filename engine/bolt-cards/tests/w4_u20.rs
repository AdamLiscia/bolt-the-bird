//! Cards push 4, lane U20. Scripts in src/scripts/w4_u20.rs. Helpers from handoff/push4/test_helpers.rs.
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
fn every_lane_w4_u20_card_is_supported() {
    for name in bolt_cards::scripts::W4_U20_SCRIPTED {
        supported(name);
    }
    // Owned by other lanes.
    // Gempalm Polluter: already scripted on core-a
    // Myojin of Blooming Dawn: already scripted on core-h
    // Epochrasite: already scripted on core-h
    // Eye of the Storm: already scripted on core-c
    // Broodmate Tyrant: already scripted on core-f
    // Sidequest: Hunt the Mark // Yiazmat, Ultimate Mark: already scripted on p1
    // Restless Bloodseeker // Bloodsoaked Reveler: already scripted on u13
    // Sidequest: Card Collection // Magicked Card: already scripted on u17
    // Hildibrand Manderville // Gentleman's Rise: already scripted on u19
    // Nezumi Graverobber // Nighteyes the Desecrator: already scripted on u18
    // Tempt with Immortality: already scripted on p3
    // Parked: what each card needs from bolt-core.
    // Primordial Mist: [needs:zone-cast][needs:cost] "you may manifest the top card of your library" as a plain effect (only cloak, manifest dread and Reality Shift's exist), and an activation cost "Exile a face-down permanent you control face up" that remembers the card, then "You may play that card this turn"
    // Vanishing: [needs:other] "Enchanted creature phases out": PhaseOut and PhaseOutSlot take only target slots or all your permanents; needs one for the permanent the source is attached to
    // Brokkos, Apex of Forever: [needs:keyword-trigger][needs:zone-cast] mutate, and "You may cast this card from your graveyard using its mutate ability"
    // Furious Rise: [needs:zone-cast] "You may play that card until you exile another card with this enchantment": a play permission on a card exiled with the source that ends when the source exiles its next card
    // Devourer of Destiny: [needs:other] "You may reveal this card from your opening hand. If you do, at the beginning of your first upkeep, look at the top four ... You may put one of those cards back on top ... Exile the rest": an opening-hand reveal with a delayed trigger (only the begin-on-the-battlefield ones exist), and a LookRest that exiles the rest
    // Omo, Queen of Vesuva: [needs:counters] everything counters: "Each land with an everything counter on it is every land type in addition to its other types. Each nonland creature with an everything counter on it is every creature type"
    // Audacious Reshapers: [needs:count] "Reveal cards ... until you reveal an artifact card. Put that card onto the battlefield ... deals damage to you equal to the number of cards revealed this way": RevealUntilOntoBattlefield finds only a creature or land and doesn't remember how many cards it revealed
    // Ancient Excavation: [needs:count] "then discard a card for each card drawn this way": DrawPerCardInHand doesn't store the number drawn, and no discard takes a stored amount
    // Acererak the Archlich: [needs:branch][needs:multiplayer] "if you haven't completed Tomb of Annihilation" (Condition::CompletedDungeon asks about any dungeon), and "for each opponent, you create a 2/2 black Zombie creature token unless that player sacrifices a creature of their choice"
    // Kaalia, Zenith Seeker: [needs:choice] "look at the top six cards ... You may reveal an Angel card, a Demon card, and/or a Dragon card from among them and put them into your hand": up to one card for each of several subtypes from one look (LookAtTop takes one)
    // Glissa's Retriever: [needs:count] "return up to X target cards from your graveyard to your hand, where X is the number of opponents who have three or more poison counters": a reflexive trigger whose number of targets is that count, after "exile it"
    // Jace Reawakened: [needs:zone-cast][needs:copy] "You can't cast Jace Reawakened during your first, second, or third turns of the game", "exile a nonland card with mana value 3 or less from your hand. If you do, it becomes plotted" as an effect, and "Until end of turn, whenever you cast a spell, copy it"
    // Kaito Shizuki: [needs:branch][needs:token=1/1 blue Ninja with "This token can't be blocked."] "if Kaito entered this turn, he phases out" (a Condition for the source having entered this turn, and phasing out the source), and an emblem whose trigger searches for "a blue or black creature card"
    // Druid's Familiar: [needs:other] "As long as this creature is paired with another creature, each of those creatures gets +2/+2": a static Scope for the source and its soulbond partner
    // Traxos, Scourge Eternal: [needs:other] "Whenever you cast an artifact or creature spell": one When for either type (YouCastArtifact plus YouCastCreature would trigger twice on an artifact creature)
    // Glitch Interpreter: [needs:branch] "if you control no face-down permanents, return this creature to its owner's hand and manifest dread": that Condition and a plain manifest dread; also "Whenever one or more colorless creatures you control deal combat damage to a player"
    // Jared Carthalion: [needs:token=3/3 Kavu that's all colors with trample][needs:count] "put a number of +1/+1 counters on it equal to the number of colors it is", and "If that card was all colors, draw a card and create two Treasure tokens"
    // Stolen Goods: [needs:zone-cast] "Target opponent exiles cards from the top of their library until they exile a nonland card. Until end of turn, you may cast that card without paying its mana cost": only every-opponent versions that cast at once exist; needs one target player and a free cast that lasts until end of turn
    // Ox Drover: [needs:token=2/4 white Ox] only the token is missing (target opponent creates it)
    // Daxos of Meletis: [needs:count][needs:other] "can't be blocked by creatures with power 3 or greater" on the source itself (not_blocked_by_power_at_most is the reverse), and "You gain life equal to that card's mana value" for the card ExileThatPlayersTopCastThisTurnAnyColor exiled
    // Curse of the Restless Dead: [needs:multiplayer] "Whenever a land enchanted player controls enters": a When tied to the player the Aura enchants (LandOpponentControlsEnters would trigger for every opponent)
    // Kheru Spellsnatcher: [needs:zone-cast] "exile it instead ... You may cast that card without paying its mana cost for as long as it remains exiled": a counter effect that exiles with a lasting free cast (CounterExile gives no permission)
    // Lavalanche: [needs:multiplayer] "X damage to target player or planeswalker and each creature that player or that planeswalker's controller controls": X damage to every creature the targeted player (or the target's controller) controls
    // Wakanda Forever!: [needs:counters][needs:choice] "Reveal the top six ... You may put a permanent card from among them onto the battlefield with an indestructible counter on it. You may put a permanent card from among them into your hand": two picks from one look with different destinations, the first with a keyword counter
    // Dream Cache: [needs:choice] "put two cards from your hand both on top of your library or both on the bottom": DrawThenPutBack only puts them on top
    // Eliminate the Competition: [needs:cost] "As an additional cost to cast this spell, sacrifice X creatures": only sacrificing X artifacts (LpPaSacrificeArtifactX) sets X
    // Noxious Assault: [needs:keyword-trigger] "Whenever a creature blocks this turn, its controller gets a poison counter": the delayed OpponentCreatureBlocks trigger skips your own blockers and doesn't carry the blocker or its controller
    // Chaotic Transformation: [needs:other] "its controller reveals cards from the top of their library until they reveal a card that shares a card type with it, puts that card onto the battlefield": reveal until a shared card type, once per exiled permanent, for its controller; the five target filters can also overlap ("target artifact" and "target creature")
    // Avacyn's Judgment: [needs:madness] madness {X}{R} with "If this spell's madness cost was paid, it deals X damage divided as you choose ... instead"
    // Dusk Mangler: [needs:cost] "As an additional cost to cast this spell, sacrifice a creature, discard a card, or pay 4 life": a three-way ExtraCost
    // Innocuous Researcher: [needs:count][needs:other] parley "For each nonland card revealed this way, you investigate" (only Selvala's parley exists), and "you may untap all lands you control. If you do, you can't cast spells until your next turn"
    // Avalanche of Sector 7: [needs:count][needs:keyword-trigger] power "equal to the number of artifacts your opponents control", and "Whenever an opponent activates an ability of an artifact they control ... 1 damage to that player"
    // Seven of Nine, Tertiary Adjunct: [needs:keyword-trigger] "discard a card. When you discard a nonland card this way": MayDiscardReflexiveIfNonland makes the discard optional; needs the mandatory one
    // Selesnya Evangel: [needs:token=saproling_1_1_green] ready once merged
    // Barbflare Gremlin: [needs:other] "Whenever a player taps a land for mana, if this creature is tapped, that player adds one mana of any type that land produced. Then that land deals 1 damage to that player": the extra mana only while the source is tapped, with damage from the land
    // Harsh Mercy: [needs:choice] "Each player chooses a creature type. Destroy all creatures that aren't of a type chosen this way. They can't be regenerated": Patriarch's Bidding's choices only return cards; needs them to end in a destroy
    // Tatyova, Steward of Tides: [needs:other] "becomes a 3/3 Elemental creature with haste. It's still a land" with no duration: SlotBecomesCreatureForGood takes no keywords, and AwakenLandHaste is a 0/0 with counters
    // Growing Dread: [needs:keyword-trigger] "Whenever you turn a permanent face up, put a +1/+1 counter on it" (TurnedFaceUp is the source only), and a plain manifest dread
    // Don't Move: [needs:keyword-trigger] "Until your next turn, whenever a creature becomes tapped, destroy it": a delayed trigger for any creature becoming tapped that lasts until your next turn
    // Korozda Guildmage: [needs:cost][needs:token=saproling_1_1_green] "Sacrifice a nontoken creature": the sacrifice_creature cost takes tokens too (X from its toughness exists)
    // Wreck and Rebuild: [needs:zone-cast] a modal spell with flashback: CastFlashback carries no mode, so from the graveyard it would resolve with no mode chosen
    // Spinal Embrace: [needs:branch] "At the beginning of the next end step, sacrifice it. If you do, you gain life equal to its toughness": a delayed sacrifice of the targeted creature that then gains life equal to its toughness
    // Careful Cultivation: [needs:token=1/1 green Human Monk with "{T}: Add {G}."][needs:branch] "As long as enchanted permanent is a creature, it gets +1/+3 and has reach and '{T}: Add {G}{G}.'": a StaticCondition for the attached permanent being a creature, and a granted mana ability under it
    // Scepter of Celebration: [needs:token=1/1 green and white Citizen] only the token is missing (the shared Citizen is colourless)
    // Szadek, Lord of Secrets: [needs:counters] "If Szadek would deal combat damage to a player, instead put that many +1/+1 counters on Szadek and that player mills that many cards": that replacement effect
    // Deny the Witch: [needs:count] "Its controller loses life equal to the number of creatures you control", after countering a spell or ability
    // Breath of the Sleepless: [needs:other] "You may cast Spirit spells as though they had flash": flash for one spell subtype alone (flash_subtype_and_artifacts also covers artifacts); the cast trigger is YouCastCreature with NotYourTurn
    // Clay Golem: [needs:random][needs:cost] "{6}, Roll a d8: Monstrosity X, where X is the result": a die roll as an activation cost that sets X
    // Anhelo, the Painter: [needs:copy] "The first instant or sorcery spell you cast each turn has casualty 2": instants_sorceries_casualty gives it to every one
    // Unholy Indenture: [needs:counters] "return that card to the battlefield under your control with a +1/+1 counter on it": ReturnExtraUnderYourControl has no counter, and one added afterwards isn't there as it enters
    // Ambassador K'Ehleyr: [needs:count] parley "For each nonland card revealed this way, put a +1/+1 counter on Ambassador K'Ehleyr", at the beginning of combat (only Selvala's parley exists)
    // Thunderstaff: [needs:other] "As long as this artifact is untapped, if a creature would deal combat damage to you, prevent 1 of that damage": a static that prevents 1 from each creature's combat damage
    // Exotic Pets: [needs:token=1/1 blue Fish with "This token can't be blocked."][needs:counters] "for each kind of counter among creatures you control, put a counter of that kind on either of those tokens"
    // Rashmi and Ragavan: [needs:zone-cast] "you may cast the exiled card without paying its mana cost if it's a spell with mana value less than the number of artifacts you control. If you don't cast it this way, you may cast it this turn": a conditional free cast that falls back to a cast this turn
    // Curse of Inertia: [needs:multiplayer][needs:choice] "that attacking player may tap or untap target permanent of their choice": a trigger whose target and "may" belong to the attacking player, not the Curse's controller
    // Magus Lucea Kane: [needs:copy] "When you next cast a spell with {X} in its mana cost or activate an ability with {X} in its activation cost this turn, copy that spell or ability"
    // Cloudform: [needs:other] "it becomes an Aura with enchant creature. Manifest the top card of your library and attach this enchantment to it": a plain manifest that attaches the source, and an enchantment that becomes an Aura
}

#[test]
fn obscura_charm_returns_a_small_multicolored_permanent_card_tapped() {
    let mut g = game2();
    let oracle = graveyard(&mut g, 0, "Coiling Oracle"); // {G}{U}
    graveyard(&mut g, 0, "Grizzly Bears"); // one color
    graveyard(&mut g, 0, "Ruric Thar, the Unbowed"); // two colors, mana value 6
    graveyard(&mut g, 1, "Baleful Strix"); // theirs
    let charm = hand(&mut g, 0, "Obscura Charm");
    act(&mut g, Action::CastModal(charm, 0));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert_eq!(object_targets(&g), vec![oracle]);
    }
    settle(&mut g);
    assert_eq!(g.obj(oracle).zone, Zone::Battlefield);
    assert!(g.obj(oracle).tapped);
    assert_eq!(g.obj(oracle).controller, 0);
}

#[test]
fn obscura_charm_counters_an_instant_and_destroys_a_small_creature() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let charm = hand(&mut g, 0, "Obscura Charm");
    act(&mut g, Action::CastModal(charm, 2));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert_eq!(object_targets(&g), vec![bears], "not mana value 5");
    }
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);

    let mut g = game2();
    let before = life(&g);
    let charm = hand(&mut g, 0, "Obscura Charm");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(charm, 1)),
        "no spell to counter"
    );
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::CastModal(charm, 1));
    settle(&mut g);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    assert_eq!(life(&g), before);
}

#[test]
fn barret_makes_a_rebel_for_each_equipment_and_attaches_one_to_a_rebel() {
    let mut g = game2();
    let barret = put(&mut g, 0, "Barret, Avalanche Leader");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert!(tokens(&g, 0, "Rebel").is_empty(), "not an Equipment");
    let axe = hand(&mut g, 0, "Bonesplitter");
    cast_with(&mut g, axe, first);
    let rebels = tokens(&g, 0, "Rebel");
    assert_eq!(rebels.len(), 1);
    let rebel = rebels[0];
    assert_eq!((g.power(rebel), g.toughness(rebel)), (2, 2));
    assert_eq!(g.def_of(rebel).colors, [false, false, false, true, false]);

    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::BeginCombat);
    let offered = object_targets(&g);
    assert!(offered.contains(&barret) && offered.contains(&rebel) && !offered.contains(&bears));
    act(&mut g, Action::Target(Target::Object(rebel)));
    assert!(
        matches!(g.pending, Pending::ChooseTarget(_)),
        "then the Equipment"
    );
    assert_eq!(object_targets(&g), vec![axe]);
    assert!(g.legal_actions().contains(&Action::No), "up to one");
    act(&mut g, Action::Target(Target::Object(axe)));
    settle(&mut g);
    assert_eq!(g.obj(axe).attached_to.map(|a| a.0), Some(rebel));
    assert_eq!(g.power(rebel), 4);
}

#[test]
fn kaseto_makes_a_creature_unblockable_and_grows_only_a_snake() {
    let mut g = game2();
    let kaseto = put(&mut g, 0, "Kaseto, Orochi Archmage");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Serra Angel");
    for (c, pt) in [(bears, (2, 2)), (kaseto, (4, 4))] {
        act(&mut g, Action::Activate(kaseto, 0));
        run(&mut g, pick(vec![Target::Object(c)]));
        assert_eq!((g.power(c), g.toughness(c)), pt);
        assert!(g.keywords(c).has(Keywords::UNBLOCKABLE));
    }
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::Attack(elves));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(1)));
    let can_block = |a| {
        g.legal_actions().contains(&Action::Block {
            blocker: theirs,
            attacker: a,
        })
    };
    assert!(can_block(elves) && !can_block(bears), "only the other attacker");
    turn_of(&mut g, 4, 1);
    assert_eq!(
        (g.power(kaseto), g.toughness(kaseto)),
        (2, 2),
        "until end of turn"
    );
    assert!(!g.keywords(bears).has(Keywords::UNBLOCKABLE), "this turn");
}

#[test]
fn restore_takes_a_land_card_from_any_graveyard() {
    let mut g = game_n(4);
    let theirs = graveyard(&mut g, 2, "Command Tower");
    let mine = graveyard(&mut g, 0, "Forest");
    graveyard(&mut g, 2, "Grizzly Bears");
    let restore = hand(&mut g, 0, "Restore");
    act(&mut g, Action::Cast(restore));
    let mut offered = object_targets(&g);
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, vec![theirs, mine], "land cards only");
    act(&mut g, Action::Target(Target::Object(theirs)));
    settle(&mut g);
    assert_eq!(
        (g.obj(theirs).zone, g.obj(theirs).controller),
        (Zone::Battlefield, 0)
    );
    assert!(!g.obj(theirs).tapped);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
}

// The multisets in order: 000 001 002 011 012 022 111 112 122 222.
#[test]
fn cabaretti_confluence_copies_exiles_and_pumps_seat_2s_creatures() {
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let ours: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Cabaretti Confluence");
    assert_eq!(g.def_of(c).modes.len(), 10, "every multiset of three modes");
    act(&mut g, Action::CastModal(c, 4)); // copy, exile, pump
    run(
        &mut g,
        pick(vec![
            Target::Object(mine),
            Target::Object(ring),
            Target::Player(2),
        ]),
    );
    let copies = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(copies.len(), 1);
    assert!(g.keywords(copies[0]).has(Keywords::HASTE));
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    let state = |g: &Game, x: ObjId| {
        (
            g.power(x),
            g.toughness(x),
            g.keywords(x).has(Keywords::FIRST_STRIKE),
        )
    };
    assert_eq!(state(&g, ours[1]), (3, 3, true), "seat 2's");
    for x in [mine, copies[0], ours[0], ours[2]] {
        assert_eq!(state(&g, x), (2, 2, false));
    }
    turn_of(&mut g, 4, 1);
    assert!(
        tokens(&g, 0, "Grizzly Bears").is_empty(),
        "sacrificed at the end step"
    );
    assert_eq!(state(&g, ours[1]), (2, 2, false), "until end of turn");
}

#[test]
fn cabaretti_confluence_may_repeat_a_mode_on_one_target() {
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cabaretti Confluence");
    act(&mut g, Action::CastModal(c, 0)); // three copies of the only creature
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 3);
    let mut g = game_n(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cabaretti Confluence");
    act(&mut g, Action::CastModal(c, 9)); // three pumps for seat 2
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!((g.power(theirs), g.toughness(theirs)), (5, 5));
}
