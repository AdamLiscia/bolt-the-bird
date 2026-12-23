//! Cards push 4, lane PC4: Commander precon cards. Scripts in src/scripts/w4_pc4.rs.
//! Helpers copied from handoff/push4/test_helpers.rs.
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

/// Cards of this lane that need no script here: keywords only, or scripted on another lane.
const SUPPORTED: &[&str] = &[
    "Vampire Nighthawk",
    "Wall of Denial",
    // Troll of Khazad-dum: already scripted in week_wb.rs
    "Troll of Khazad-d\u{fb}m",
];

#[test]
fn every_lane_w4_pc4_card_is_supported() {
    let cmd = set("CMD").unwrap();
    for name in bolt_cards::scripts::W4_PC4_SCRIPTED.iter().chain(SUPPORTED) {
        let c = cmd
            .index_of(name)
            .unwrap_or_else(|| panic!("{name} is not in the CMD pool"));
        assert!(cmd.supported[c], "{name}");
    }
    // Ready once an engine lane is merged (claims kept). Read in those branches, not run.
    // Arvad the Cursed: [needs:other] ready once merged: lane p2 (static +2/+2 given to "other legendary creatures you control")
    // Karametra's Favor: [needs:other] ready once merged: lane p2 (a mana ability given to the enchanted creature)
    // Harmonic Sliver: [needs:keyword-trigger] ready once merged: lane p2 (an enters trigger given to all Slivers, each its own source)
    // Taunting Sliver: [needs:keyword-trigger] ready once merged: lane p2 (an enters trigger given to your Slivers); needs a 4-seat test
    // Regal Sliver: [needs:branch][needs:keyword-trigger] ready once merged: lanes p2 and B ("if you're the monarch. Otherwise, ...")
    // Aragorn, King of Gondor: [needs:branch] ready once merged: lanes B ("if you're the monarch") and restrict ("creatures can't block this turn")
    // Glint Raker: [needs:count][needs:choice] ready once merged: lanes A (greatest mana value among your artifacts) and p4 (reveal that many, an artifact card to hand, the rest to the graveyard)
    // Staggering Insight: [needs:keyword-trigger] ready once merged: lane asl (the enchanted creature's own combat damage trigger)
    // Keskit, the Flesh Sculptor: [needs:cost] ready once merged: lanes actcost ("sacrifice three other artifacts and/or creatures") and p4 (two of three to hand)
    // Crippling Fear: [needs:choice] ready once merged: lane mass (choose a creature type, -3/-3 to creatures not of it)
    // Knights' Charge: [needs:other] ready once merged: lane mass (return all Knight creature cards)
    // Thundermaw Hellkite: [needs:other] ready once merged: lane mass (1 damage to each of the opponents' fliers, then tap those)
    // Defenders of Humanity: [needs:count2] ready once merged: lane bugs (X as last-known information, CR 608.2h: CreateTokensSourceX reads 0 once the enchantment has left)
    //
    // Parked (claims released).
    // Aryel, Knight of Windgrace: [needs:cost] "Tap X untapped Knights you control" as an activation cost, the player picking them, X also the target's greatest power
    // Knight of the Last Breath: [needs:cost] "Sacrifice another nontoken creature": lane actcost's W4cActcostWhat has no nontoken test
    // Spark Reaper: [needs:cost] "Sacrifice a creature or planeswalker" to activate: lane actcost's W4cActcostWhat has no planeswalker
    // Ion Storm: [needs:cost][needs:counters] "Remove a +1/+1 counter or a charge counter from a permanent you control" to activate: lane H's cost takes a counter of any kind
    // Scourge of Nel Toth: [needs:cost][needs:zone-cast] cast from the graveyard "by paying {B}{B} and sacrificing two creatures rather than paying its mana cost"
    // Hierophant Bio-Titan: [needs:cost] remove any number of +1/+1 counters from among creatures you control as it's cast, {2} less for each
    // Blood for the Blood God!: [needs:cost] a Reduction: "costs {1} less to cast for each creature that died this turn"
    // Dragonkin Berserker: [needs:cost] boast ("only if this creature attacked this turn and only once each turn"), and boast abilities costing {1} less for each Dragon you control
    // Titan Hunter: [needs:branch] an intervening Condition "if no creatures died this turn" (CreatureDiedThisTurn has no negation as a trigger condition)
    // Tallyman of Nurgle: ready with merged lane A, not claimed here (lane cond has it): "If seven or more creatures died this turn, instead"
    // Lictor: [needs:branch] "if a creature entered the battlefield under an opponent's control this turn", also when it has left since: lane H's CreaturesEnteredUnderYouThisTurn counts only yours
    // Akoum Hellkite: [needs:branch] "If that land is a Mountain": lane B's SlotHasSubtype on a `triggering` slot gives 1 instead of 2 once the land has left (it must read the land as it last existed)
    // Thrilling Encore: [needs:other] all creature cards in all graveyards "put there from the battlefield this turn" onto the battlefield under your control: lane mass's Reanimate has no such test
    // Wreck Hunter: [needs:count] tapped Powerstones for each nonland card in the target player's graveyard "put there from the battlefield this turn": lane A's counts have no such test
    // Dark Apostle: [needs:other] "The next noncreature spell you cast this turn has cascade": lane p2 has it only for the next instant and the next sorcery
    // Sloppity Bilepiper: [needs:other] "The next creature spell you cast this turn has cascade": as Dark Apostle
    // Arcane Lighthouse: [needs:other] opponents' creatures lose hexproof and shroud until end of turn "and can't have hexproof or shroud"
    // Exterminatus: [needs:other] opponents' nonland permanents lose only indestructible until end of turn (Shadowspear's effect also takes hexproof, and from lands), then destroy all nonland permanents
    // Chant of Vitu-Ghazi: [needs:other] prevent all damage by creatures this turn, "You gain life equal to the damage prevented this way"
    // Hindervines: [needs:other] prevent all combat damage this turn "by creatures with no +1/+1 counters on them"
    // Cryptek: [needs:other] "When that creature dies this turn, return it to the battlefield tapped under your control": DelayedWhenSlotDiesThisTurn doesn't pass the creature to its trigger
    // Resurrection Orb: [needs:other] return the equipped creature that died (LpFEquippedDies' `extra`, only if it's still that card) under its owner's control at the beginning of the next end step
    // Lothlorien Blade: [needs:other][needs:multiplayer] EquippedAttacks passes neither the creature nor its defending player (for "target creature defending player controls"), and the damage needs its last known power
    // Path of the Pyromancer: [needs:other] will of the planeswalkers: vote for planeswalk or chaos, planar deck; also {R} for each card discarded
    // Path of the Schemer: [needs:other] will of the planeswalkers: vote for planeswalk or chaos, planar deck; also the reanimated card is an artifact too
    // Ravener: [needs:multiplayer] "target creature attacks target opponent this turn if able": lane restrict's Goal::Player takes a fixed seat, not a target slot
    // Seeker of Slaanesh: [needs:other] "Each opponent must attack with at least one creature each combat if able": a rule on the player, not on each creature
    // Dearly Departed: [needs:other] a replacement effect that works from the graveyard: your Humans enter with an additional +1/+1 counter
    // Canoptek Tomb Sentinel: [needs:keyword-trigger] "When this creature enters from a graveyard": lane enters' test can't be limited to the source
    // Ghost Ark: [needs:other] "Whenever this Vehicle becomes crewed" has no trigger (lane p910 has it); the unearth {3} grant is in lane E now
    // Calix, Destiny's Hand: [needs:other] "Exile target creature or enchantment you don't control until target enchantment you control leaves the battlefield": ExileUntilSourceLeaves tied to a target
    // Jaya's Phoenix: [needs:copy] "copy the next loyalty ability you activate this turn when you activate it"
    // Narset of the Ancient Way: [needs:other] mana only for noncreature spells, and "When you discard a nonland card this way" damage equal to that card's mana value
    // Lost to Legend: [needs:other] put the target into its owner's library fourth from the top
    // Excise the Imperfect: [needs:count] the exiled permanent's last controller incubates X, X its mana value: incubate is only for you, and ControllerOf after Exile gives the owner
    // Venerated Loxodon: [needs:counters] a +1/+1 counter on each creature that convoked it (lane F's remembered convokers only connive)
    // Enduring Scalelord: [needs:counters] "Whenever one or more +1/+1 counters are put on another creature you control": PlusCountersOnYourCreature includes itself, and a `triggering` filter doesn't stop the trigger
    // For the Ancestors: [needs:choice] choose a creature type on resolution, then take any number of cards of it from the top six (lane p4's SourceChosenType reads only the permanent's type)
    // Archivist of Gondor: [needs:keyword-trigger] "your commander deals combat damage to a player, if there is no monarch", and "At the beginning of the monarch's end step"
    // Harmonious Archon: [needs:other] base power and toughness 3/3 for all non-Archon creatures: no such group scope (the Human token exists now)
    // Struggle // Survive: [needs:other][needs:count] "Each player shuffles their graveyard into their library" (graveyards only); lane A has the lands count for Struggle
    // Chaos Mutation: [needs:multiplayer][needs:other] any number of target creatures controlled by different players; each one's controller reveals until a creature card and puts it onto the battlefield
    // Lobelia, Defender of Bag End: ready with merged lane E, not claimed here (lane zonecast2 has it): exile each opponent's top card face down, later play one card exiled with it free
    // Saint Traft and Rem Karolus: [needs:branch][needs:keyword-trigger][needs:token=1/1 R Human] a different token on the first, second and third resolution this turn, and "Whenever you cast a spell that has convoke"
    // The First Tyrannic War: [needs:counters] the creature put from your hand enters with +1/+1 counters equal to your lands "If its mana cost contains {X}"
    // Everquill Phoenix: [needs:other] mutate (engine lane mutate has it)
    //
    // Parked in round 3 (claims released).
    // Forger's Foundry: [needs:zonecast2] "When you spend this mana to cast an instant or sorcery spell with mana value 3 or less, you may exile that spell instead of putting it into its owner's graveyard as it resolves"
    // Hostage Taker: [needs:zonecast2] "You may cast that card for as long as it remains exiled": ExileUntilSourceLeaves gives no permission and PlayExiledWithSource doesn't read its link; ExileSlot after it would exile the card even when Hostage Taker has already left
    // Nashi, Moon Sage's Scion: [needs:zonecast2] "you may play one of those cards. If you cast a spell this way, pay life equal to its mana value rather than paying its mana cost"
    // Silent-Blade Oni: [needs:zonecast2] "look at that player's hand. You may cast a spell from among those cards without paying its mana cost"
    // Stolen Goods: [needs:zonecast2] "exile a nonland card. Until end of turn, you may cast that card": ExileUntil gives no permission that lasts, and W3cECards has no nonland
    // Arcade Gannon: [needs:zonecast2] "Once during each of your turns, you may cast an artifact or Human spell from your graveyard with mana value less than or equal to the number of quest counters"
    // Wreck and Rebuild: [needs:zonecast2] a modal spell with "Flashback {3}{R}{G}": CastFlashback carries no mode (with the bugs lane)
    // Thief of Sanity: [needs:zonecast2] "exile one of them face down": left parked for the face-down leak
    // Hazezon, Shaper of Sand: [needs:restrict2] "Desertwalk"
    // Agility Bobblehead: [needs:restrict2] "can't be blocked this turn except by creatures with haste", and "Up to X target creatures" with X counted on activation
    // MacCready, Lamplight Mayor: [needs:restrict2] "it gains skulk until end of turn"
    // Nick Valentine, Private Eye: [needs:restrict2] "can't be blocked except by artifact creatures"
    // Plasma Caster: [needs:restrict2] "target creature that's blocking equipped creature"
    // Mari, the Killing Quill: [needs:counters2] "exile it with a hit counter on it", and the granted "remove a hit counter from a card that player owns in exile"
    // Bloatfly Swarm: [needs:prevent] "prevent that damage, remove that many +1/+1 counters from it, then give each player a rad counter for each +1/+1 counter removed this way"
    // Mutational Advantage: [needs:prevent] "Prevent all damage that would be dealt to those permanents this turn", for permanents with counters on them
    // Plasm Capture: [needs:delay] "At the beginning of your next first main phase, add X mana in any combination of colors"
    // Nuka-Nuke Launcher: [needs:delay] "until the end of defending player's next turn, that player gets two rad counters whenever they cast a spell"
    // Queen Marchesa: [needs:cond] "if an opponent is the monarch"; also the token, "1/1 black Assassin creature token with deathtouch and haste"
    // Nerd Rage: [needs:cond] "if you have ten or more cards in hand", and "You have no maximum hand size" given to the enchanted creature
    // Vengeful Regrowth: [needs:tokens] "4/2 green Plant Warrior creature tokens with reach"
    // We Ride at Dawn: [needs:tokens] "1/1 red Mercenary creature token"; also "Legendary creature spells you cast have convoke"
    // Bottle-Cap Blast: [needs:count2] "If excess damage was dealt to a permanent this way, create that many tapped Treasure tokens"
    // Curie, Emergent Intelligence: [needs:count2] "draw cards equal to its base power"; also "becomes a copy of the exiled creature, except it has" that trigger
    // Entrapment Maneuver: [needs:count2] "X is that creature's toughness", of the creature the target player chose to sacrifice
    // Fraying Sanity: [needs:count2] "the number of cards put into their graveyard from anywhere this turn"
    // Junk Jet: [needs:count2] "Double equipped creature's power": lane A's counts stop at 0, so a negative power isn't doubled
    // Legate Lanius, Caesar's Ace: [needs:count2] "a tenth of the creatures they control of their choice, rounded up"
    // Cathedral Acolyte: [needs:scope] "Each creature you control with a counter on it has ward {1}"
    // Preston Garvey, Minuteman: [needs:scope] "untap each enchanted permanent you control"
    // Hancock, Ghoulish Mayor: [needs:scope] "Each other creature you control that's a Zombie or Mutant": a scope takes one subtype, and two of them pump a Zombie Mutant twice
    // Cait, Cage Brawler: [needs:group] "if you discarded the card with the greatest mana value among those cards or tied for greatest"
    // Cass, Hand of Vengeance: [needs:dietrig] "return any number of Aura cards that were attached to it"
    // Gunner Conscript: [needs:dietrig] "When this creature dies, if it was enchanted", and "if it was equipped"
    // Jason Bright, Glowing Prophet: [needs:dietrig] "if its power was different from its base power"
    // Glowing One: [needs:acttrig] "Whenever a player mills a nonland card": the mill trigger is one for the whole batch
    // Infesting Radroach: [needs:casttrig] "Whenever an opponent mills a nonland card, if this creature is in your graveyard"
    // Idolized: [needs:atktrig] "Whenever this creature attacks alone", given to the enchanted creature
    // Power Fist: [needs:atktrig] "put that many +1/+1 counters on it": EquippedDealsCombatDamageToPlayer has the amount but not the creature, so the counters go wrong if the Equipment moves or leaves in response
    // Duchess, Wayward Tavernkeep: [needs:actcost2] "Remove a quest counter from a permanent you control"; also "put a quest counter on it" for the creature that dealt the damage
    // Grim Reaper's Sprint: [needs:reduce] "This spell costs {3} less to cast if a creature died this turn"
    // Mariposa Military Base: [needs:reduce] "This ability costs {1} less to activate for each rad counter you have"; also "You may have this land enter tapped. If you do, you get two rad counters"
    // Heliod's Intervention: [needs:castcost] "Destroy X target artifacts and/or enchantments" as a mode: ChooseCastX offers an X above the number of legal targets, and the rollback then withdraws the whole mode for the step
    // Brotherhood Outcast: [needs:hold] "Return target Aura or Equipment card": Reanimate leaves the Aura attached to nothing (gap 5 in engine_gaps.md)
    // C.A.M.P.: [needs:fortify] "Fortify {3}", and "Whenever fortified land is tapped for mana" with the mana's color
    // James, Wandering Dad // Follow Him: [needs:mana-use] "Spend this mana only to activate abilities"
    // Mr. House, President and CEO: [needs:dice] "Whenever you roll a 4 or higher"; also "for each mana from Treasures spent to activate this ability"
    // Tower Winder: [needs:search] "search your library and/or graveyard for a card named Command Tower"
    // Mistmeadow Skulk: [needs:protection] "protection from mana value 3 or greater"
    // Rose, Cutthroat Raider: [needs:phase-trigger] "At end of combat on your turn, if you attacked this turn"
    // The Mending of Dominaria: [needs:mass-return] "Return all land cards from your graveyard to the battlefield" untapped: only the tapped version exists
}

fn hn(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

/// A token of the CMD pool for `p`.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let defs = set("CMD").unwrap().defs.clone();
    let def = (0..defs.len()).find(|&i| defs[i].token && defs[i].name == name);
    let id = g.add_card(
        p,
        def.unwrap_or_else(|| panic!("no {name} token")),
        Zone::Battlefield,
    );
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// `pick`, for one object.
fn at(x: ObjId) -> impl FnMut(&Game) -> Action {
    pick(vec![Target::Object(x)])
}

/// Takes the first card offered.
fn first_card(g: &Game) -> Action {
    let l = g.legal_actions();
    let card = l.iter().copied().find(|a| matches!(a, Action::Pick(_)));
    card.unwrap_or(l[0])
}

#[test]
fn realm_seekers_counts_every_hand_and_fetches_lands() {
    let mut g = game_n(4);
    for (p, n) in [(1, 1), (2, 3), (3, 2)] {
        for _ in 0..n {
            hand(&mut g, p, "Shock");
        }
    }
    let seekers = hand(&mut g, 0, "Realm Seekers");
    let total = (0..4).map(|p| hn(&g, p)).sum::<usize>() as i32 - 1;
    assert!(hn(&g, 2) >= 3 && total >= 6);
    cast_with(&mut g, seekers, first);
    assert_eq!(pt(&g, seekers), (total, total));

    let mine = hn(&g, 0);
    act(&mut g, Action::Activate(seekers, 0));
    assert_eq!(pt(&g, seekers), (total - 1, total - 1), "a counter is the cost");
    run(&mut g, first_card);
    assert_eq!(hn(&g, 0), mine + 1);
    let got = *g.players[0].hand.last().unwrap();
    assert!(g.def_of(got).types.land);
    assert_eq!(
        pt(&g, seekers),
        (total - 1, total - 1),
        "counted once, as it entered"
    );
}

#[test]
fn field_tested_frying_pan_grows_the_equipped_creature_by_the_life_gained() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let pan = hand(&mut g, 0, "Field-Tested Frying Pan");
    cast_with(&mut g, pan, first);
    let (food, halfling) = (tokens(&g, 0, "Food"), tokens(&g, 0, "Halfling"));
    assert_eq!((food.len(), halfling.len()), (1, 1));
    let h = halfling[0];
    assert_eq!(pt(&g, h), (1, 1));
    assert_eq!(g.obj(pan).attached_to.map(|a| a.0), Some(h));

    // The Food's 3 life.
    act(&mut g, Action::Activate(food[0], 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 40]);
    assert_eq!((pt(&g, h), pt(&g, bears)), ((4, 4), (2, 2)));

    // On the Bears, with another Food; the Halfling keeps what it got this turn.
    let more = token(&mut g, 0, "Food");
    act(&mut g, Action::Activate(pan, 0));
    run(&mut g, at(bears));
    act(&mut g, Action::Activate(more, 0));
    settle(&mut g);
    assert_eq!((pt(&g, h), pt(&g, bears)), ((4, 4), (5, 5)));
    turn_of(&mut g, 4, 1);
    assert_eq!((pt(&g, h), pt(&g, bears)), ((1, 1), (2, 2)), "until end of turn");
}

/// Attacks player 1 with `attackers`; the attack trigger is on the stack.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        act(g, Action::Attack(x));
    }
    act(g, Action::FinishAttacks);
}

/// Passes until the free cast is offered.
fn to_free_cast(g: &mut Game) {
    while !g.items.is_empty() && !matches!(g.pending, Pending::FreeCast(_)) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::FreeCast(0));
}

#[test]
fn epistolary_librarian_casts_up_to_the_number_of_attackers_free() {
    let mut g = game2();
    let librarian = put(&mut g, 0, "Epistolary Librarian");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves"); // stays home
    let two = hand(&mut g, 0, "Night's Whisper");
    let three = hand(&mut g, 0, "Divination");
    declare(&mut g, &[librarian, bears]);
    to_free_cast(&mut g);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(two)) && !l.contains(&Action::Cast(three)));
    assert!(l.contains(&Action::PassPriority), "you may");
    let n = hn(&g, 0);
    act(&mut g, Action::Cast(two));
    settle(&mut g);
    assert_eq!((hn(&g, 0), g.obj(two).zone), (n - 1 + 2, Zone::Graveyard));
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.def_of(x).types.land).collect();
    assert!(lands.iter().all(|&x| !g.obj(x).tapped), "free");
}

#[test]
fn epistolary_librarian_with_no_attacker_left_casts_only_mana_value_zero() {
    let mut g = game2();
    let librarian = put(&mut g, 0, "Epistolary Librarian");
    let zero = hand(&mut g, 0, "Memnite");
    let one = hand(&mut g, 0, "Shock");
    let unsummon = hand(&mut g, 0, "Unsummon");
    declare(&mut g, &[librarian]);
    act(&mut g, Action::Cast(unsummon));
    act(&mut g, Action::Target(Target::Object(librarian)));
    to_free_cast(&mut g);
    assert_eq!(g.obj(librarian).zone, Zone::Hand);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(zero)) && !l.contains(&Action::Cast(one)));
    act(&mut g, Action::Cast(zero));
    settle(&mut g);
    assert_eq!(g.obj(zero).zone, Zone::Battlefield);
}

#[test]
fn locthwain_lancer_drains_each_opponent_for_your_nontoken_knights() {
    let mut g = game_with(4, 20); // five Murders
    let lancer = put(&mut g, 0, "Locthwain Lancer");
    let knight = put(&mut g, 0, "Knight of the White Orchid");
    let theirs = put(&mut g, 2, "Knight of the White Orchid");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let made = token(&mut g, 0, "Knight");
    // (what dies, whether it triggers)
    let mut lost = 0;
    for (x, triggers) in [
        (theirs, false),
        (bears, false),
        (made, false),
        (knight, true),
        (lancer, true),
    ] {
        let kill = hand(&mut g, 0, "Murder");
        let n = hn(&g, 0);
        cast_with(&mut g, kill, at(x));
        assert_ne!(g.obj(x).zone, Zone::Battlefield);
        lost += i32::from(triggers);
        assert_eq!(life(&g), vec![40, 40 - lost, 40 - lost, 40 - lost]);
        assert_eq!(hn(&g, 0), n - 1 + usize::from(triggers));
    }
}

#[test]
fn temporal_cleansing_lets_the_owner_place_the_permanent() {
    for second in [true, false] {
        let mut g = game_n(4);
        let ring = put(&mut g, 2, "Sol Ring");
        let island = named(&g, 2, "Island")[0];
        let c = hand(&mut g, 0, "Temporal Cleansing");
        act(&mut g, Action::Cast(c));
        let offered = object_targets(&g);
        assert!(offered.contains(&ring) && !offered.contains(&island));
        let mut asked = Vec::new();
        run(&mut g, |g| {
            let l = g.legal_actions();
            if let (Pending::Decide(p), true) = (g.pending, l.contains(&Action::Yes)) {
                asked.push(p);
                return if second { Action::Yes } else { Action::No };
            }
            let ring = Action::Target(Target::Object(ring));
            if l.contains(&ring) {
                ring
            } else {
                l[0]
            }
        });
        assert_eq!(asked, vec![2], "its owner chooses");
        let lib = &g.players[2].library;
        assert_eq!(lib[if second { lib.len() - 2 } else { 0 }], ring);
    }
}

#[test]
fn gargoyle_flock_makes_a_gargoyle_if_a_creature_entered() {
    for entered in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Gargoyle Flock");
        if entered {
            let bears = hand(&mut g, 0, "Grizzly Bears");
            cast_with(&mut g, bears, first);
        }
        advance(&mut g, |g| g.step == Step::End);
        settle(&mut g);
        let made = tokens(&g, 0, "Tyranid Gargoyle");
        assert_eq!(made.len(), usize::from(entered));
        for x in made {
            assert_eq!(pt(&g, x), (1, 1));
            assert!(g.keywords(x).has(Keywords::FLYING));
        }
        // Not at the opponent's end step.
        turn_of(&mut g, 5, 0);
        assert_eq!(tokens(&g, 0, "Tyranid Gargoyle").len(), usize::from(entered));
    }
}

#[test]
fn the_binding_of_the_titans_mills_exiles_and_returns() {
    // Chapter II's two cards, and the life they give.
    let cases = [
        (["Grizzly Bears", "Serra Angel"], 2),
        (["Grizzly Bears", "Shock"], 1),
        (["Shock", "Serra Angel"], 1),
        (["Shock", "Divination"], 0),
    ];
    for (names, gained) in cases {
        let mut g = game_n(4);
        let before: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
        let saga = hand(&mut g, 0, "The Binding of the Titans");
        cast_with(&mut g, saga, first);
        for p in 0..4 {
            assert_eq!(g.players[p].graveyard.len(), before[p] + 3, "chapter I, seat {p}");
        }

        let cards = [graveyard(&mut g, 2, names[0]), graveyard(&mut g, 0, names[1])];
        let asked = |g: &Game| matches!(g.pending, Pending::ChooseTarget(0));
        advance(&mut g, |g| g.turn == 7 && asked(g));
        run(&mut g, pick(cards.iter().map(|&c| Target::Object(c)).collect()));
        assert!(cards.iter().all(|&c| g.obj(c).zone == Zone::Exile));
        assert_eq!(life(&g), vec![40 + gained, 40, 40, 40], "{names:?}");

        let mine = graveyard(&mut g, 0, "Llanowar Elves");
        let spell = graveyard(&mut g, 0, "Shock");
        let theirs = graveyard(&mut g, 2, "Llanowar Elves");
        advance(&mut g, |g| g.turn == 11 && asked(g));
        let offered = object_targets(&g);
        assert!(offered.contains(&mine) && !offered.contains(&spell) && !offered.contains(&theirs));
        assert!(offered.iter().any(|&x| g.def_of(x).types.land), "or a land card");
        run(&mut g, at(mine));
        assert_eq!(
            (g.obj(mine).zone, g.obj(saga).zone),
            (Zone::Hand, Zone::Graveyard)
        );
    }
}

#[test]
fn enter_the_god_eternals_does_all_four_things() {
    let mut g = game_n(4);
    let small = put(&mut g, 1, "Memnite");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let yard = |g: &Game| (0..4).map(|p| g.players[p].graveyard.len()).collect::<Vec<_>>();
    let before = yard(&g);
    for (n, x) in [(1, small), (2, big)] {
        let c = hand(&mut g, 0, "Enter the God-Eternals");
        cast_with(&mut g, c, pick(vec![Target::Object(x), Target::Player(2)]));
        // The damage dealt, not the toughness.
        assert_eq!(life(&g), vec![40 + 4 * n as i32, 40, 40, 40]);
        let want = [before[0] + n, before[1] + 1, before[2] + 4 * n, before[3]];
        assert_eq!(yard(&g), want);
        let army = tokens(&g, 0, "Zombie Army");
        assert_eq!(army.len(), 1);
        assert_eq!(pt(&g, army[0]), (4 * n as i32, 4 * n as i32));
        assert!(g.has_subtype(army[0], "Zombie") && g.has_subtype(army[0], "Army"));
    }
    assert_eq!((g.obj(small).zone, g.obj(big).damage), (Zone::Graveyard, 4));
}

/// A card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// `run`, with `f` answering free-cast windows too.
fn run_free(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::FreeCast(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Seat 0 attacks seat `q` in a `multi` game; the attack triggers are on the stack.
fn declare_at(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        act(g, Action::AttackPlayer(x, q));
    }
    act(g, Action::FinishAttacks);
}

fn tap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = true;
    }
}

#[test]
fn fallen_shinobi_plays_the_damaged_players_top_two_free_this_turn() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let shinobi = hand(&mut g, 0, "Fallen Shinobi");
    let third = on_top(&mut g, 2, "Shock");
    let forest = on_top(&mut g, 2, "Forest");
    let angel = on_top(&mut g, 2, "Serra Angel");
    let shock = on_top(&mut g, 1, "Shock");
    declare_at(&mut g, &[bears], 2);
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
    act(&mut g, Action::ActivateWith(shinobi, 0, bears));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    assert_eq!(life(&g), vec![40, 40, 35, 40]);
    assert_eq!(
        (g.obj(forest).zone, g.obj(angel).zone),
        (Zone::Exile, Zone::Exile)
    );
    assert_eq!(
        (g.obj(third).zone, g.obj(shock).zone),
        (Zone::Library, Zone::Library)
    );
    tap_lands(&mut g, 0);
    let l = g.legal_actions();
    assert!(l.contains(&Action::PlayLand(forest)), "lands too");
    act(&mut g, Action::Cast(angel));
    settle(&mut g);
    assert_eq!(
        (g.obj(angel).zone, g.obj(angel).controller),
        (Zone::Battlefield, 0)
    );
    turn_of(&mut g, 7, 0);
    assert!(
        !g.legal_actions().contains(&Action::PlayLand(forest)),
        "this turn only"
    );
}

#[test]
fn unholy_heat_deals_six_with_four_card_types_in_your_graveyard() {
    let mut g = game2();
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    g.objects[big.0 as usize].counters = 4; // 10/10
    graveyard(&mut g, 0, "Memnite"); // an artifact and a creature
    graveyard(&mut g, 0, "Shock");
    graveyard(&mut g, 1, "Divination"); // not yours
    let heat = hand(&mut g, 0, "Unholy Heat");
    act(&mut g, Action::Cast(heat));
    let player = Action::Target(Target::Player(1));
    assert!(!g.legal_actions().contains(&player), "no players");
    run(&mut g, at(big));
    assert_eq!(g.obj(big).damage, 2, "three types");
    graveyard(&mut g, 0, "Divination");
    let heat = hand(&mut g, 0, "Unholy Heat");
    cast_with(&mut g, heat, at(big));
    assert_eq!(g.obj(big).damage, 2 + 6, "four types");
}

#[test]
fn battle_of_hoover_dam_returns_a_card_or_grows_a_creature() {
    for mode in [0, 1] {
        let mut g = game_with(2, 10);
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let dam = hand(&mut g, 0, "Battle of Hoover Dam");
        cast_with(&mut g, dam, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(mode)) {
                Action::Mode(mode)
            } else {
                l[0]
            }
        });
        let elves = put(&mut g, 0, "Llanowar Elves");
        let mine = put(&mut g, 0, "Memnite");
        let theirs = put(&mut g, 1, "Memnite");
        // Only a creature of yours, and only with Legion.
        for (x, grown) in [(theirs, 0), (mine, 2 * i32::from(mode))] {
            let kill = hand(&mut g, 0, "Murder");
            cast_with(&mut g, kill, pick(vec![Target::Object(x), Target::Object(elves)]));
            assert_eq!(g.obj(x).zone, Zone::Graveyard);
            assert_eq!(g.obj(elves).counters, grown, "mode {mode}");
        }
        if mode == 1 {
            turn_of(&mut g, 4, 1);
            assert_eq!(g.obj(bears).zone, Zone::Graveyard);
            continue;
        }
        advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
        assert_eq!(g.step, Step::End);
        let offered = object_targets(&g);
        assert!(offered.contains(&bears) && !offered.contains(&angel));
        run(&mut g, at(bears));
        assert_eq!(
            (g.obj(bears).zone, g.obj(bears).finality),
            (Zone::Battlefield, true)
        );
        let kill = hand(&mut g, 0, "Murder");
        cast_with(&mut g, kill, at(bears));
        assert_eq!(g.obj(bears).zone, Zone::Exile, "the finality counter");
    }
}

#[test]
fn butch_deloria_grows_for_rogues_and_snakes_and_makes_more() {
    let mut g = game2();
    let butch = put(&mut g, 0, "Butch DeLoria, Tunnel Snake");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Slither Blade"); // a Snake Rogue, counted once
    put(&mut g, 0, "Mystic Snake");
    put(&mut g, 1, "Invisible Stalker"); // not yours
    act(&mut g, Action::Activate(butch, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&bears) && !offered.contains(&butch), "another");
    run(&mut g, at(bears));
    declare(&mut g, &[butch]);
    settle(&mut g);
    assert_eq!(pt(&g, butch), (5, 5));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, butch), (2, 2));
    assert!(g.keywords(bears).has(Keywords::MENACE), "a counter");
    assert!(g.has_subtype(bears, "Rogue") && g.has_subtype(bears, "Bear"));
}

#[test]
fn commander_sofia_daguerre_gives_the_permanents_last_controller_the_junk() {
    let mut g = game_n(4);
    let omnath = put(&mut g, 3, "Omnath, Locus of Mana");
    g.objects[omnath.0 as usize].controller = 2; // stolen from seat 3
    let bears = put(&mut g, 2, "Grizzly Bears");
    let junk = |g: &Game| (0..4).map(|p| tokens(g, p, "Junk").len()).collect::<Vec<_>>();
    let sofia = hand(&mut g, 0, "Commander Sofia Daguerre");
    act(&mut g, Action::Cast(sofia));
    advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
    let offered = object_targets(&g);
    assert!(offered.contains(&omnath) && !offered.contains(&bears));
    assert!(g.legal_actions().contains(&Action::No), "up to one");
    run(&mut g, at(omnath));
    assert_ne!(g.obj(omnath).zone, Zone::Battlefield);
    assert_eq!(junk(&g), vec![0, 0, 1, 0]);

    // With no target, nobody gets one.
    let mut g = game_n(4);
    put(&mut g, 2, "Omnath, Locus of Mana");
    let sofia = hand(&mut g, 0, "Commander Sofia Daguerre");
    cast_with(&mut g, sofia, no_or_first);
    assert_eq!(junk(&g), vec![0; 4]);
}

#[test]
fn craig_boone_lets_the_creatures_controller_take_the_damage() {
    for take in [true, false] {
        let mut g = multi(4);
        let craig = put(&mut g, 0, "Craig Boone, Novac Guard");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let big = put(&mut g, 2, "Colossal Dreadmaw");
        declare_at(&mut g, &[craig, bears], 1);
        let mut asked = Vec::new();
        run(&mut g, |g| {
            let l = g.legal_actions();
            if let (Pending::Decide(p), true) = (g.pending, l.contains(&Action::Yes)) {
                asked.push(p);
                return if take { Action::Yes } else { Action::No };
            }
            let big = Action::Target(Target::Object(big));
            if l.contains(&big) {
                big
            } else {
                l[0]
            }
        });
        assert_eq!(asked, vec![2], "its controller chooses");
        assert_eq!(g.obj(craig).quest, 2);
        // Two damage either way, with lifelink.
        let (player, creature) = if take { (38, 0) } else { (40, 2) };
        assert_eq!(life(&g), vec![42, 40, player, 40]);
        assert_eq!(g.obj(big).damage, creature);
    }
    let mut g = multi(4);
    let craig = put(&mut g, 0, "Craig Boone, Novac Guard");
    declare_at(&mut g, &[craig], 1);
    settle(&mut g);
    assert_eq!(g.obj(craig).quest, 0, "two or more creatures");
}

#[test]
fn liberty_prime_is_sacrificed_unless_two_energy_is_paid() {
    // (energy, the answer, whether it stays, energy left)
    for (energy, pay, stays, left) in [(2, true, true, 0), (3, false, false, 3), (1, true, false, 1)] {
        let mut g = game2();
        let prime = put(&mut g, 0, "Liberty Prime, Recharged");
        g.players[0].energy = energy;
        declare(&mut g, &[prime]);
        run(&mut g, if pay { yes_or_first } else { no_or_first });
        assert_eq!(g.obj(prime).zone == Zone::Battlefield, stays, "{energy} {pay}");
        assert_eq!(g.players[0].energy, left);
    }

    let mut g = game2();
    let prime = put(&mut g, 0, "Liberty Prime, Recharged");
    let memnite = put(&mut g, 0, "Memnite");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let n = hn(&g, 0);
    act(&mut g, Action::ActivateWith(prime, 0, memnite));
    assert!(g.obj(prime).tapped);
    settle(&mut g);
    assert_eq!((g.obj(memnite).zone, hn(&g, 0)), (Zone::Graveyard, n + 1));
    assert_eq!(g.players[0].energy, 2);

    // It blocks, with nothing to pay.
    g.players[0].energy = 0;
    g.objects[prime.0 as usize].tapped = false;
    turn_of(&mut g, 4, 1);
    declare(&mut g, &[bears]);
    advance(&mut g, |g| g.pending == Pending::DeclareBlockers(0));
    let block = Action::Block {
        blocker: prime,
        attacker: bears,
    };
    act(&mut g, block);
    act(&mut g, Action::FinishBlocks);
    settle(&mut g);
    assert_eq!(g.obj(prime).zone, Zone::Graveyard);
}

#[test]
fn mister_gutsy_leaves_a_junk_for_each_counter() {
    let mut g = game2();
    let gutsy = put(&mut g, 0, "Mister Gutsy");
    for (name, counters) in [("Bonesplitter", 1), ("Sol Ring", 1), ("Rancor", 2)] {
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, at(gutsy));
        assert_eq!(g.obj(gutsy).counters, counters, "{name}");
    }
    let kill = hand(&mut g, 0, "Murder");
    cast_with(&mut g, kill, at(gutsy));
    assert_eq!(g.obj(gutsy).zone, Zone::Graveyard);
    assert_eq!((tokens(&g, 0, "Junk").len(), tokens(&g, 1, "Junk").len()), (2, 0));
}

#[test]
fn mysterious_stranger_copies_one_of_two_or_more_exiled_cards() {
    for two in [true, false] {
        let mut g = game_n(4);
        graveyard(&mut g, 0, "Grizzly Bears"); // no instant or sorcery card there
        let shock = graveyard(&mut g, 2, "Shock");
        let mut exiled = vec![shock];
        if two {
            exiled.push(graveyard(&mut g, 3, "Lightning Bolt"));
        }
        let stranger = hand(&mut g, 0, "Mysterious Stranger");
        act(&mut g, Action::Cast(stranger));
        advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
        assert!(!g.legal_actions().contains(&Action::No), "one for each graveyard");
        let mut want: Vec<Target> = exiled.iter().map(|&c| Target::Object(c)).collect();
        want.push(Target::Player(1));
        let mut answer = pick(want);
        let mut offered = 0;
        run_free(&mut g, |g| {
            let copy = g
                .legal_actions()
                .into_iter()
                .find(|a| matches!(a, Action::Cast(_)));
            match (g.pending, copy) {
                (Pending::FreeCast(p), Some(a)) => {
                    assert_eq!(p, 0);
                    offered += 1;
                    a
                }
                (Pending::FreeCast(_), None) => Action::PassPriority,
                _ => answer(g),
            }
        });
        assert!(exiled.iter().all(|&c| g.obj(c).zone == Zone::Exile));
        assert_eq!(offered, i32::from(two));
        let l = life(&g);
        assert_eq!((l[0], l[2], l[3]), (40, 40, 40));
        assert!(if two { l[1] == 38 || l[1] == 37 } else { l[1] == 40 }, "{l:?}");
    }
}

#[test]
fn paladin_danse_protects_artifact_creatures_and_humans() {
    let mut g = game2();
    let danse = put(&mut g, 0, "Paladin Danse, Steel Maverick");
    let memnite = put(&mut g, 0, "Memnite");
    let human = put(&mut g, 0, "Invisible Stalker");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Memnite");
    act(&mut g, Action::Activate(danse, 0));
    assert_eq!(g.obj(danse).zone, Zone::Exile, "the cost");
    settle(&mut g);
    let safe =
        |g: &Game| [memnite, human, bears, ring, theirs].map(|x| g.keywords(x).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(safe(&g), [true, true, false, false, false]);
    turn_of(&mut g, 4, 1);
    assert_eq!(safe(&g), [false; 5]);
}

#[test]
fn perception_bobblehead_looks_at_a_card_for_each_bobblehead() {
    let mut g = game2();
    let head = put(&mut g, 0, "Perception Bobblehead");
    put(&mut g, 0, "Luck Bobblehead");
    put(&mut g, 1, "Luck Bobblehead"); // not yours
    let third = on_top(&mut g, 0, "Night's Whisper");
    let five = on_top(&mut g, 0, "Serra Angel");
    let three = on_top(&mut g, 0, "Divination");
    let n = hn(&g, 0);
    act(&mut g, Action::Activate(head, 0));
    to_free_cast(&mut g);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(three)) && l.contains(&Action::PassPriority));
    assert!(!l.contains(&Action::Cast(five)), "mana value 5");
    assert!(!l.contains(&Action::Cast(third)), "only the top two");
    act(&mut g, Action::Cast(three));
    settle(&mut g);
    assert_eq!(g.players[0].library[0], five, "on the bottom");
    assert_eq!((g.obj(three).zone, hn(&g, 0)), (Zone::Graveyard, n + 2));
    assert_eq!(g.obj(third).zone, Zone::Hand, "drawn by the Divination");
}

#[test]
fn recon_craft_theta_brings_an_alien_and_proliferates() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theta = hand(&mut g, 0, "Recon Craft Theta");
    cast_with(&mut g, theta, first);
    let aliens = tokens(&g, 0, "Alien");
    assert_eq!(aliens.len(), 1);
    let alien = aliens[0];
    assert_eq!((pt(&g, alien), g.obj(alien).counters), ((1, 1), 1));
    g.objects[theta.0 as usize].since_turn = 0;
    act(&mut g, Action::ActivateWith(theta, 0, bears));
    settle(&mut g);
    assert!(g.types_of(theta).creature && g.obj(bears).tapped);
    declare(&mut g, &[theta]);
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(alien)) {
            Action::Pick(alien)
        } else {
            Action::Yes // done
        }
    });
    assert_eq!(pt(&g, alien), (2, 2));
}

#[test]
fn roadside_reliquary_draws_for_an_artifact_and_for_an_enchantment() {
    let cases: [(&[&str], usize); 4] = [
        (&[], 0),
        (&["Sol Ring"], 1),
        (&["Glorious Anthem"], 1),
        (&["Sol Ring", "Glorious Anthem"], 2),
    ];
    for (mine, drawn) in cases {
        let mut g = game2();
        let land = put(&mut g, 0, "Roadside Reliquary");
        for name in mine {
            put(&mut g, 0, name);
        }
        put(&mut g, 1, "Sol Ring");
        put(&mut g, 1, "Glorious Anthem");
        let n = hn(&g, 0);
        act(&mut g, Action::Activate(land, 0));
        settle(&mut g);
        assert_eq!(
            (g.obj(land).zone, hn(&g, 0)),
            (Zone::Graveyard, n + drawn),
            "{mine:?}"
        );
    }
}

#[test]
fn robobrain_war_mind_counts_your_hand_and_draws_for_energy() {
    for pay in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Memnite");
        put(&mut g, 0, "Sol Ring"); // not a creature
        put(&mut g, 1, "Memnite");
        let brain = hand(&mut g, 0, "Robobrain War Mind");
        cast_with(&mut g, brain, first);
        let n = hn(&g, 0);
        assert_eq!(pt(&g, brain), (n as i32, 5));
        assert_eq!(g.players[0].energy, 2, "itself and the Memnite");
        g.players[0].energy = 4;
        g.objects[brain.0 as usize].since_turn = 0;
        declare(&mut g, &[brain]);
        run(&mut g, if pay { yes_or_first } else { no_or_first });
        let (energy, drawn) = if pay { (1, 1) } else { (4, 0) };
        assert_eq!((g.players[0].energy, hn(&g, 0)), (energy, n + drawn));
        assert_eq!(g.power(brain), (n + drawn) as i32);
    }
}
