//! Cards push 4, lane PC5: Commander precon cards. Scripts in src/scripts/w4_pc5.rs. Helpers from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::rng::Rng;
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
fn every_lane_w4_pc5_card_is_supported() {
    // Parked, one line per card:
    // Nethroi, Apex of Death: [needs:other] mutate (engine lane mutate has it)
    // The Flesh Is Weak: [needs:other] "Creatures you control with +1/+1 counters on them are artifacts in addition to their other types": no static gives a card type to a group; and no static for "Nonartifact creatures get -1/-1" (every player's)
    // The Horus Heresy: [needs:multiplayer][needs:choice] I: no control "for as long as this Saga remains on the battlefield" of up to one target for each opponent; III: "each player chooses a creature", any creature, then all chosen are destroyed together. II works with lane A (not_owned)
    // The Red Terror: [needs:keyword-trigger] "Whenever a red source you control deals damage to one or more permanents and/or players": no trigger on any damage by a source of a color
    // Triumph of Saint Katherine: [needs:other] "exile it and the top six cards of your library in a face-down pile. If you do, shuffle that pile and put it back on top of your library": no such effect (miracle exists)
    // Zoanthrope: [needs:count] "When this creature enters, it deals X damage to any target": an enters trigger's X is always 0 (engine_gaps.md item 4), and no lane reads the source's X; ravenous exists
    // Radiant Flames: [needs:count] converge: no damage to each creature by the number of colors of mana spent
    // Rienne, Angel of Rebirth: [needs:other][needs:keyword-trigger] no static for "Other multicolored creatures you control" (lane p5's tests have single colors only), and no "another multicolored creature you control dies" trigger
    // Shanid, Sleepers' Scourge: [needs:other][needs:keyword-trigger] "Other legendary creatures you control have menace" (lane p5 has it); no trigger for "Whenever you play a legendary land"
    // Zaxara, the Exemplary: [needs:keyword-trigger][needs:count] lane C has the trigger (W3cWhen::YouCast with has_x), but nothing reads that spell's X or puts +1/+1 counters on the token just created
    // Archpriest of Iona: [needs:branch] no Condition "if you have a full party" for the beginning of combat trigger; the power works with lane A (cda, W3cACount::Party)
    // Bygone Bishop: [needs:keyword-trigger] no trigger for "Whenever you cast a creature spell with mana value 3 or less"
    // Dauthi Horror: [needs:other] "can't be blocked by white creatures": not_blocked_by takes a subtype, and lane restrict's blockers have no color (shadow exists)
    // Greater Gargadon: [needs:cost][needs:counters] "Sacrifice an artifact, creature, or land: Remove a time counter from this card. Activate only if this card is suspended": no ability activated from exile
    // Green Slime: [needs:other] no target "activated or triggered ability from an artifact or enchantment source", and no destroying that permanent once its ability is countered
    // Grell Philosopher: [needs:other] "each Horror you control gains all activated abilities of target artifact an opponent controls until end of turn", with blue mana spent as any color for them
    // Nihilith: [needs:keyword-trigger][needs:counters] "Whenever a card is put into an opponent's graveyard from anywhere, if this card is suspended, you may remove a time counter": no trigger works from exile while suspended
    // Order of Whiteclay: [needs:cost] {Q} in its own ability's cost: untap_attached is only for a granted ability
    // Pursued Whale: [needs:token=1/1 red Pirate with "This token can't block" and "Creatures you control attack each combat if able."] also a static for "Creatures you control attack each combat if able" (lane restrict has MustAttack for yours); the {3} tax exists (targeted_tax)
    // Venture Forth: [needs:counters] "Exile Venture Forth with three time counters on it": no resolving spell suspends itself; and no "exile cards until a land card, put that card onto the battlefield" untapped
    // Wandering Fumarole: [needs:other] "Switch this creature's power and toughness until end of turn": no such effect
    // Aven Mimeomancer: [needs:counters] "base power and toughness 3/1 and has flying for as long as it has a feather counter on it": nothing lasts as long as a counter does
    // False Floor: [needs:other] "Creatures enter tapped" for every player (only opponents' creatures has a static), and "Exile all untapped creatures"
    // Family's Favor: [needs:keyword-trigger] "remove a shield counter from it. If you do, draw a card": the granted combat damage trigger (GrantCombatDamageTrigger) has the enchantment as its source and doesn't say which creature dealt the damage; lanes K and H put and remove shield counters
    // Inkfathom Witch: [needs:other] "Each unblocked creature has base power and toughness 4/1 until end of turn": no unblocked group, no base power and toughness for a group
    // Kros, Defense Contractor: [needs:keyword-trigger][needs:counters] no trigger for "Whenever you put one or more counters on a creature you don't control"; goad exists
    // Mitotic Slime: [needs:token=2/2 green Ooze with "When this token dies, create two 1/1 green Ooze creature tokens."][needs:token=1/1 green Ooze] ooze_2_2_green has no abilities
    // Phabine, Boss's Confidant: [needs:other][needs:multiplayer][needs:token=1/1 green and white Citizen] parley at the beginning of combat, a token for each land and +1/+1 for each nonland card (only Selvala's parley exists)
    // Riveteers Confluence: [needs:choice] "You may put a land card from your hand or graveyard onto the battlefield tapped": lane G's Choose has graveyard pools only
    // Sinister Concierge: [needs:counters] "exile it and put three time counters on it. If you do, exile up to one target creature and put three time counters on it", both with suspend: lane H suspends the source only
    // Smuggler's Buggy: [needs:zone-cast] "you may cast the exiled card without paying its mana cost. If you do, return this Vehicle to its owner's hand": lane E's CastNow has no "if you do" but a counter (W3cEThen)
    // The Beamtown Bullies: [needs:multiplayer][needs:other] "Target opponent whose turn it is puts target nonlegendary creature card from your graveyard onto the battlefield under their control": no such target, no reanimation under another player's control with haste, goad and exile at the next end step
    // Turf War: [needs:counters][needs:multiplayer][needs:choice] contested counters on a target land of each player, and "that creature's controller gains control of one of those lands of their choice and untaps it"
    // Xander's Pact: [needs:zone-cast] cast from among the cards exiled from each opponent's library, "pay life equal to that spell's mana value rather than pay its mana cost" (casualty exists)
    // Zndrsplt's Judgment: [needs:choice][needs:multiplayer] "For each player, choose friend or foe", then each friend copies and each foe returns a creature of their choice
    // One with the Kami: [needs:keyword-trigger][needs:count] no trigger for "enchanted creature or another modified creature you control dies" with that creature's power as X
    // Shifting Shadow: [needs:other] "Reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield and attach Shifting Shadow to it", in a granted upkeep trigger
    // Swift Reconfiguration: [needs:other] "Enchanted permanent is a Vehicle artifact with crew 5 and it loses all other card types": no Aura changes card types that way or gives crew
    // Tanuki Transplanter: [needs:count] "Whenever this creature or equipped creature attacks, add an amount of {G} equal to its power", kept until end of turn as steps and phases end
    // Custodi Squire: [needs:other][needs:multiplayer] will of the council: a vote among cards in your graveyard
    // Geist of Saint Traft: [needs:other] no token "tapped and attacking" what you choose with "Exile that token at end of combat": lane C does both for token copies only
    // Midnight Arsonist: [needs:count][needs:other] "up to X target artifacts without mana abilities", X the Vampires you control: no such filter (lane targets has counted targets)
    // Curse of Clinging Webs: [needs:keyword-trigger] no trigger for "Whenever a nontoken creature enchanted player controls dies" (lane C's W3cWhich has yours or an opponent's); the token exists now (spider_1_2_green_reach)
    // Curse of Unbinding: [needs:other] "that player reveals cards from the top of their library until they reveal a creature card. Put that card onto the battlefield under your control", the rest into their graveyard: lane p4 looks at your own library only
    // Dawnhart Wardens: [needs:branch] coven: no Condition "if you control three or more creatures with different powers" for a trigger (lane A counts them: Distinct(Power))
    // Ghouls' Night Out: [needs:choice][needs:multiplayer] a creature card from each graveyard, returned as "black Zombies in addition to their other colors and types" with decayed: lane p3 has the choices, not the changes
    // Kessig Cagebreakers: [needs:multiplayer][needs:choice] with three or more players you choose what each attacking Wolf attacks; and no count of creature cards in your graveyard for tapped and attacking tokens
    // Kurbis, Harvest Celebrant: [needs:counters][needs:other] enters with +1/+1 counters "equal to the amount of mana spent to cast it", and "Prevent all damage that would be dealt this turn to another target creature with a +1/+1 counter on it"
    // Prowling Geistcatcher: [needs:keyword-trigger] no trigger for "Whenever you sacrifice another creature"; lanes C and G can exile it with the source and return the cards
    // Stitcher Geralf: [needs:multiplayer][needs:choice][needs:token=X/X blue Zombie] "Exile up to two creature cards put into graveyards this way", X their total power
    // Fiend of the Shadows: [needs:zone-cast][needs:choice] "that player exiles a card from their hand. You may play that card for as long as it remains exiled"
    // Nihiloor: [needs:multiplayer][needs:choice] "for each opponent, tap up to one untapped creature you control. When you do, gain control of target creature that player controls" of at most that power; and no trigger for attacking with a creature an opponent owns
    // Wayta, Trainer Prodigy: [needs:actcost2][needs:trigdouble] "costs {2} less to activate if it targets two creatures you control"; and no doubler for "If a creature you control being dealt damage causes a triggered ability ... to trigger"
    // Zara, Renegade Recruiter: [needs:atktrig] "look at defending player's hand. You may put a creature card from it onto the battlefield under your control tapped and attacking that player or a planeswalker they control", returned to its owner's hand at the next end step
    // Ace's Baseball Bat: [needs:restrict2] "must be blocked by a Dalek if able" (the two equip costs exist)
    // An Unearthly Child: [needs:reveal] "until you reveal a Doctor card, a card with doctor's companion, or a Vehicle card": lane p4's look has the subtypes, not "with doctor's companion"
    // Ashad, the Lone Cyberman: [needs:castcost] "The first nonlegendary artifact spell you cast each turn has casualty 2"
    // Banish to Another Universe: [needs:reduce] "Affinity for historic permanents": W3cDPermanents has no historic; the exile exists
    // Barbara Wright: [needs:saga] "Sagas you control have read ahead"
    // Become the Pilot: [needs:restrict2][needs:targets] "can't be blocked unless it's attacking its owner or a permanent its owner controls"; "Enchant noncommander creature"
    // Bill Potts: [needs:casttrig] "Whenever you cast an instant or sorcery spell that targets only Bill Potts or activate an ability that targets only Bill Potts" (lane P copies either)
    // Clara Oswald: [needs:pregame] "If Clara Oswald is your commander, choose a color before the game begins"; the Doctor trigger doubler is lane ctype's
    // Cyber Conversion: [needs:facedown] "Turn target creature face down. It's a 2/2 Cyberman artifact creature"
    // Cyberman Patrol: [needs:scope] "Artifact creatures you control have afflict 3": afflict is a trigger on its own card only
    // Cybership: [needs:facedown] "put the top two cards of that player's library onto the battlefield face down under your control. They're 2/2 Cyberman artifact creatures"
    // Dan Lewis: [needs:scope] "Noncreature, non-Equipment artifacts you control are Equipment in addition to their other types and have \"Equipped creature gets +1/+0\" and equip {1}" (lane p2 has it for tokens of one subtype)
    // Day of the Moon: [needs:group] "Choose a creature card name, then goad all creatures with a name chosen for this enchantment"
    // Death in Heaven: [needs:facedown] "Put all creature cards exiled with this enchantment onto the battlefield face down under your control"
    // Doomsday Confluence: [needs:modal] "Choose X. You may choose the same mode more than once"
    // Ensnared by the Mara: [needs:group] "Each opponent faces a villainous choice" (lane p3's is for one player), with an exile until a nonland card or the top four cards' total mana value as damage
    // Everybody Lives!: [needs:prevent] "Players can't lose life this turn and players can't lose the game or win the game this turn"
    // Gallifrey Falls // No More: [needs:delay] "If a creature dealt damage this way would die this turn, exile it instead": ExileIfDiesThisTurn takes a target slot, not every creature a sweep damaged (fuse exists)
    // Gallifrey Stands: [needs:group] "return all Doctor cards from your graveyard to your hand"; "you may put a Doctor creature card from your hand onto the battlefield. Then if you control thirteen or more Doctors, you win the game"
    // Genesis of the Daleks: [needs:count2] "loses life equal to the total power of Daleks that died this turn"; the villainous choice itself is lane p3's
    // Great Intelligence's Plan: [needs:zonecast2] "you may cast a spell from your hand without paying its mana cost": the free-cast window doesn't offer the Adventure, Omen or split half of a card; the villainous choice works (lane B, or p3)
    // Hunted by The Family: [needs:group] "For each of them, that creature's controller faces a villainous choice": lane B asks slot by slot in the order the targets were chosen; players who face it together go in turn order (CR 101.4). Both results exist (BecomeCreatureForm, a token copy)
    // Ian Chesterton: [needs:castcost] "Each Saga spell you cast has replicate. The replicate cost is equal to its mana cost"
    // Jenny, Generated Anomaly: [needs:explore] "Whenever Jenny deals combat damage to a player, it explores": Effect::Explore needs the creature in a target slot, and the source isn't in one
    // K-9, Mark I: [needs:scope] "As long as K-9 is untapped, other legendary creatures you control have ward {1}": lane p5's P5Static has the group and the ward, not the condition
    // Karvanista, Loyal Lupari // Lupari Shield: [needs:scope] "Humans you control gain indestructible until your next turn": that duration exists for all your creatures only
    // Last Night Together: [needs:restrict2] "Only the chosen creatures can attack during that combat phase" (lane phases has the additional combat after a main phase)
    // Missy: [needs:facedown][needs:group] "return it to the battlefield under your control face down and tapped. It's a 2/2 Cyberman artifact creature"; "each opponent faces a villainous choice"
    // Nyssa of Traken: [needs:atktrig] "sacrifice any number of artifacts. When you sacrifice one or more artifacts this way, tap up to that many target creatures and draw that many cards"
    // Peri Brown: [needs:castcost] "The first historic spell you cast each turn has convoke"
    // Rassilon, the War President: [needs:castcost] "Each noncreature spell you cast from exile has conspire" (lane E has the exiled card)
    // Return the Past: [needs:zonecast2] "During your turn, each instant and sorcery card in your graveyard has flashback": W3cEWhile has no "during your turn"; the rest is lane E's
    // River Song's Diary: [needs:zonecast2] "Whenever a player casts an instant or sorcery spell from their hand, exile it instead of putting it into a graveyard as it resolves"
    // Run for Your Life: [needs:restrict2] escape is still a park by the brief; "can't be blocked this turn except by creatures with haste" is lane restrict's
    // Strax, Sontaran Nurse: [needs:dmgtrig] "Whenever Strax deals damage to a creature": DealsDamageToOneOrMoreCreatures triggers once for two creatures damaged together, and this triggers for each
    // The Curse of Fenric: [needs:become][needs:token=3/3 green Mutant with deathtouch] "Target nontoken creature becomes a 6/6 legendary Horror creature named Fenric and loses all abilities"; also no target by that name
    // The Dalek Emperor: [needs:group] "each opponent faces a villainous choice" (lane p3's is for one player); affinity for Daleks, the haste and the token exist
    // The Day of the Doctor: [needs:zonecast2] "Exile cards from the top of your library until you exile a legendary card. You may play that card for as long as this Saga remains on the battlefield"; IV chooses up to three Doctors without targeting
    // The Eleventh Hour: [needs:token=1/1 white Human with "Doctor spells you cast cost {1} less to cast."] I works, and lane C can make the copy in III
    // The First Doctor: [needs:casttrig] "Whenever you cast a spell with cascade"; and "search your library and/or graveyard for a card named TARDIS" to your hand (Named searches the library only)
    // The Five Doctors: [needs:search] "Search your library and/or graveyard for up to five Doctor cards" to your hand, or onto the battlefield if kicked
    // The Flood of Mars: [needs:counters2][needs:type] "put a flood counter on" another permanent (kind_counters doesn't say which kind); "it becomes an Island in addition to its other types" for good
    // The Foretold Soldier: [needs:facedown] foretell, and "exile it face down. It becomes foretold": parked until the face-down leak is fixed
    // The Master, Gallifrey's End: [needs:group] "choose an opponent with the most life among your opponents", who then faces the villainous choice: no choice among players with the most life
    // The Master, Multiplied: [needs:scope] "Triggered abilities you control can't cause you to sacrifice or exile creature tokens you control"; the legend rule exception must be for creature tokens only
    // The Ninth Doctor: [needs:phases] "Whenever The Ninth Doctor becomes untapped during your untap step, you get an additional upkeep step after this step"
    // The Pandorica: [needs:hold] "it phases out. It can't phase in for as long as The Pandorica remains tapped" (lane phases has "until the source leaves" only)
    // The Rani: [needs:token=Mark of the Rani, red Aura with enchant creature and "Enchanted creature gets +2/+2 and is goaded."][needs:atktrig] and no trigger for "Whenever a goaded creature deals combat damage to one of your opponents"
    // The Seventh Doctor: [needs:guess] "Defending player guesses whether that card's mana value is greater than the number of artifacts you control"
    // The Toymaker's Trap: [needs:guess] "secretly choose a number between 1 and 5 that hasn't been chosen. If you do, an opponent guesses which number you chose"
    // The War Games: [needs:hold] "The tokens are goaded for as long as this Saga remains on the battlefield"
    // Thijarian Witness: [needs:dietrig] "Whenever another creature dies, if it was attacking or blocking alone, exile it and investigate"
    // This Is How It Ends: [needs:group] "Target creature's owner shuffles it into their library, then faces a villainous choice", the second being "they shuffle another creature they own into their library": no choice among creatures a player owns
    // Waiting for an engine lane (still claimed):
    // Ace, Fearless Rebel: [needs:atktrig] ready once merged: lane c2 (MaySacrificeArtifact); then the counter and the fight as a reflexive trigger
    // The Sound of Drums: [needs:prevent] ready once merged: lane dmgmod (the attached creature's combat damage, times two)
    // Time Lord Regeneration: [needs:reveal] ready once merged: lane p4 (reveal until a creature card with the subtype, onto the battlefield). The loader stores "Time Lord" as "Time" and "Lord": check for "Lord" until that's fixed
    // Triarch Praetorian: [needs:keyword-trigger] ready once merged: lane enters ("enters from a graveyard"; its test must be kept to this creature alone)
    // Artificer Class: [needs:cost][needs:copy][needs:other] ready once merged: lane p4 (reveal until an artifact card); lanes D and C cover the discount and the token copy
    // Clan Crafter: [needs:other] ready once merged: lane p2 (an activated ability for commander creatures you own)
    // Harper Recruiter: [needs:choice] ready once merged: lane p4 (one card for each of four subtypes)
    // Sly Instigator: [needs:other] ready once merged: lane p4 (can't be blocked until your next turn, one creature)
    // Warmonger Hellkite: [needs:other] ready once merged: lane restrict (all creatures attack each combat if able)
    // Arterial Alchemy: [needs:other][needs:count] ready once merged: lane p2 (Blood tokens are Equipment with an ability and equip)
    // Angel of Glory's Rise: [needs:other] ready once merged: lane mass (exile all Zombies; return all Human creature cards)
    // Consuming Vapors: [needs:choice] ready once merged: lane p3 (target player sacrifices a creature, you gain its toughness)
    for name in bolt_cards::scripts::W4_PC5_SCRIPTED {
        supported(name);
    }
    // Supported without a script: keywords only, and no text at all.
    for name in ["Venomthrope", "Fusion Elemental"] {
        supported(name);
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

#[test]
fn eater_of_hope_regenerates_for_another_creature() {
    let mut g = game2();
    let e = put(&mut g, 0, "Eater of Hope");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(e, 0, e)), "another creature");
    assert!(!can(&g, Action::ActivateWith(e, 0, theirs)), "one you control");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let keep = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(e, 0, bear));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard, "sacrificed as a cost");
    settle(&mut g);
    assert_eq!(g.obj(keep).zone, Zone::Battlefield);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).zone, Zone::Battlefield, "regenerated");
    assert!(g.obj(e).tapped);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).zone, Zone::Graveyard, "one shield only");
}

#[test]
fn eater_of_hope_destroys_for_two_others_the_player_picks() {
    let mut g = game2();
    let e = put(&mut g, 0, "Eater of Hope");
    let a = put(&mut g, 0, "Grizzly Bears");
    let prey = put(&mut g, 1, "Serra Angel");
    let safe = put(&mut g, 1, "Grizzly Bears");
    assert!(!can(&g, Action::Activate(e, 1)), "one other creature is too few");
    let keep = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Memnite");
    act(&mut g, Action::Activate(e, 1));
    for x in [a, b] {
        assert!(
            matches!(
                g.decision,
                Some(Decision::SacrificeCreaturesForCost { need: 2, .. })
            ),
            "{:?}",
            g.decision
        );
        assert!(!can(&g, Action::Pick(e)), "other creatures");
        assert!(!can(&g, Action::Pick(prey)), "ones you control");
        act(&mut g, Action::Pick(x));
        assert!(!can(&g, Action::Pick(x)), "not twice");
    }
    run(&mut g, pick(vec![Target::Object(prey)]));
    for x in [a, b, prey] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    for x in [e, keep, safe] {
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
    }
}

/// Seat 0's `c` attacks seat `q` alone; no blocks, then on to the second main phase.
fn hit(g: &mut Game, c: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

#[test]
fn thunderwolf_cavalry_grows_each_other_creature_of_yours() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Thunderwolf Cavalry");
    let mine = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Memnite")];
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    hit(&mut g, t, 2);
    assert_eq!(life(&g), [40, 40, 36, 40]);
    for x in mine {
        assert_eq!(g.obj(x).counters, 1);
    }
    for x in [t, ring, theirs] {
        assert_eq!(g.obj(x).counters, 0, "each other creature you control");
    }
}

#[test]
fn power_conduit_moves_any_counter_to_one_of_two_kinds() {
    for mode in [0, 1] {
        let mut g = game2();
        let p = put(&mut g, 0, "Power Conduit");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let foe = put(&mut g, 1, "Grizzly Bears");
        g.objects[foe.0 as usize].stun = 1;
        assert!(
            !can(&g, Action::ActivateWith(p, mode, bear)),
            "no counter to remove"
        );
        g.objects[bear.0 as usize].stun = 1;
        assert!(
            !can(&g, Action::ActivateWith(p, mode, foe)),
            "a permanent you control"
        );
        let (target, other) = if mode == 0 {
            (put(&mut g, 1, "Sol Ring"), bear)
        } else {
            (foe, p)
        };
        act(&mut g, Action::ActivateWith(p, mode, bear));
        assert_eq!(g.obj(bear).stun, 0, "removed as a cost");
        let mut offered = vec![];
        run(&mut g, |g| {
            offered.extend(object_targets(g));
            pick(vec![Target::Object(target)])(g)
        });
        assert!(offered.contains(&target));
        assert!(!offered.contains(&other), "an artifact, or a creature");
        assert!(g.obj(p).tapped);
        let got = (g.obj(target).kind_counters, g.obj(target).counters);
        assert_eq!(got, if mode == 0 { (1, 0) } else { (0, 1) });
    }
}

#[test]
fn waste_management_exiles_two_cards_of_one_graveyard() {
    let mut g = game_n(4);
    let bear = graveyard(&mut g, 2, "Grizzly Bears");
    let bolt = graveyard(&mut g, 2, "Lightning Bolt");
    let stays = graveyard(&mut g, 2, "Serra Angel");
    let elsewhere = graveyard(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Waste Management");
    act(&mut g, Action::Cast(c));
    assert!(object_targets(&g).contains(&elsewhere));
    act(&mut g, Action::Target(Target::Object(bear)));
    let second = object_targets(&g);
    assert!(second.contains(&bolt) && second.contains(&stays));
    assert!(!second.contains(&elsewhere), "a single graveyard");
    assert!(!second.contains(&bear), "not the same card twice");
    act(&mut g, Action::Target(Target::Object(bolt)));
    settle(&mut g);
    assert_eq!((g.obj(bear).zone, g.obj(bolt).zone), (Zone::Exile, Zone::Exile));
    assert_eq!(
        (g.obj(stays).zone, g.obj(elsewhere).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    let rogues = tokens(&g, 0, "Rogue");
    assert_eq!(rogues.len(), 1, "the creature card only");
    assert_eq!((g.power(rogues[0]), g.toughness(rogues[0])), (2, 2));
    assert_eq!(g.colors_of(rogues[0]), [false, false, true, false, false]);
}

#[test]
fn waste_management_kicked_exiles_a_whole_graveyard() {
    let mut g = game_n(4);
    let gone: Vec<ObjId> = ["Grizzly Bears", "Serra Angel", "Memnite", "Lightning Bolt"]
        .iter()
        .map(|c| graveyard(&mut g, 2, c))
        .collect();
    let stays = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Waste Management");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, |g| {
        assert!(object_targets(g).is_empty(), "a player instead");
        pick(vec![Target::Player(2)])(g)
    });
    for x in gone {
        assert_eq!(g.obj(x).zone, Zone::Exile);
    }
    assert_eq!(g.obj(stays).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Rogue").len(), 3, "one for each creature card");
}

#[test]
fn their_number_is_legion_from_hand_or_graveyard() {
    for from_graveyard in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Sol Ring");
        put(&mut g, 1, "Sol Ring");
        let c = if from_graveyard {
            graveyard(&mut g, 0, "Their Number Is Legion")
        } else {
            hand(&mut g, 0, "Their Number Is Legion")
        };
        act(&mut g, Action::CastX(c, 3));
        settle(&mut g);
        let made = tokens(&g, 0, "Necron Warrior");
        assert_eq!(made.len(), 3);
        for &x in &made {
            assert!(g.obj(x).tapped);
            assert!(g.types_of(x).artifact && g.types_of(x).creature);
            assert_eq!((g.power(x), g.toughness(x)), (2, 2));
        }
        assert_eq!(life(&g), [44, 40], "the three Warriors and your Sol Ring");
        assert_eq!(g.obj(c).zone, Zone::Exile);
        for _ in 0..5 {
            put(&mut g, 0, "Swamp");
        }
        assert!(
            !can(&g, Action::CastX(c, 0)),
            "from your graveyard, not from exile"
        );
    }
}

#[test]
fn herons_grace_champion_helps_other_humans_until_end_of_turn() {
    let mut g = game2();
    let human = put(&mut g, 0, "Priest of Forgotten Gods");
    let shifter = put(&mut g, 0, "Universal Automaton");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Priest of Forgotten Gods");
    let c = hand(&mut g, 0, "Heron's Grace Champion");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(human), g.toughness(human)), (2, 3));
    assert_eq!(
        (g.power(shifter), g.toughness(shifter)),
        (2, 2),
        "every creature type"
    );
    for x in [human, shifter] {
        assert!(g.keywords(x).has(Keywords::LIFELINK));
    }
    for (x, pt) in [(c, (3, 3)), (bear, (2, 2)), (theirs, (1, 2))] {
        assert_eq!((g.power(x), g.toughness(x)), pt);
    }
    assert!(!g.keywords(bear).has(Keywords::LIFELINK));
    assert!(!g.keywords(theirs).has(Keywords::LIFELINK));
    turn_of(&mut g, 4, 1);
    assert_eq!((g.power(human), g.toughness(human)), (1, 2));
    assert!(!g.keywords(human).has(Keywords::LIFELINK));
}

#[test]
fn tomb_fortress_mills_then_returns_a_creature_card_you_choose() {
    let mut g = game2();
    let tomb = put(&mut g, 0, "Tomb Fortress");
    let old = graveyard(&mut g, 0, "Grizzly Bears");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let theirs = graveyard(&mut g, 1, "Serra Angel");
    let milled = g.add_card(0, cid("Serra Angel"), Zone::Library);
    let library = g.players[0].library.len();
    act(&mut g, Action::Activate(tomb, 0));
    assert_eq!(g.obj(tomb).zone, Zone::Exile, "exiled as a cost");
    let mut asked = 0;
    run(&mut g, |g| {
        asked += 1;
        let l = g.legal_actions();
        assert_eq!(l.len(), 2, "not optional: {l:?}");
        assert!(l.contains(&Action::Pick(old)) && l.contains(&Action::Pick(milled)));
        assert!(!l.contains(&Action::Pick(bolt)) && !l.contains(&Action::Pick(theirs)));
        Action::Pick(milled)
    });
    assert_eq!(asked, 1);
    assert_eq!(g.players[0].library.len(), library - 4);
    assert_eq!(g.obj(milled).zone, Zone::Battlefield);
    assert_eq!(g.obj(old).zone, Zone::Graveyard);
}

#[test]
fn tomb_fortress_enters_tapped_and_works_at_sorcery_speed() {
    let mut g = game2();
    let played = hand(&mut g, 0, "Tomb Fortress");
    act(&mut g, Action::PlayLand(played));
    assert!(g.obj(played).tapped);
    let tomb = put(&mut g, 0, "Tomb Fortress");
    assert!(can(&g, Action::Activate(tomb, 0)));
    while g.step == Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    assert!(!can(&g, Action::Activate(tomb, 0)), "only as a sorcery");
}

/// On to combat: seat 0's `c` attacks seat `q` alone and its attack triggers resolve, answered by `f`.
/// With `random`, the next random number is `random.1` of `random.0`.
fn attack(g: &mut Game, c: ObjId, q: usize, random: Option<(usize, usize)>, f: impl FnMut(&Game) -> Action) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    if let Some((n, want)) = random {
        let seed = (0..1_000_000u64).find(|&s| Rng::new(s).below(n) == want);
        g.w3cg_seed(seed.expect("a seed"));
    }
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    run(g, f);
}

#[test]
fn zegana_draws_only_for_another_creature_with_a_plus_counter() {
    for (case, draws) in [("plus", 1), ("stun", 0), ("theirs", 0), ("none", 0)] {
        let mut g = game2();
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        match case {
            "plus" => g.objects[bear.0 as usize].counters = 1,
            "stun" => g.objects[bear.0 as usize].stun = 1,
            "theirs" => g.objects[theirs.0 as usize].counters = 1,
            _ => {}
        }
        let z = hand(&mut g, 0, "Zegana, Utopian Speaker");
        act(&mut g, Action::Cast(z));
        let before = g.players[0].hand.len();
        settle(&mut g);
        assert_eq!(g.players[0].hand.len() - before, draws, "{case}");
        assert_eq!(g.keywords(bear).has(Keywords::TRAMPLE), case == "plus");
        assert!(!g.keywords(theirs).has(Keywords::TRAMPLE), "yours only");
        assert!(!g.keywords(z).has(Keywords::TRAMPLE));
        act(&mut g, Action::Activate(z, 0));
        settle(&mut g);
        assert_eq!(g.obj(z).counters, 4, "adapt 4");
        assert!(g.keywords(z).has(Keywords::TRAMPLE));
    }
}

#[test]
fn alistair_makes_soldiers_and_may_pay_for_a_pump() {
    for pays in [true, false] {
        let mut g = game2();
        let a = put(&mut g, 0, "Alistair, the Brigadier");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        put(&mut g, 1, "Sol Ring");
        let bear = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bear, first);
        assert!(tokens(&g, 0, "Soldier").is_empty(), "not historic");
        let ring = hand(&mut g, 0, "Sol Ring");
        cast_with(&mut g, ring, first);
        let soldiers = tokens(&g, 0, "Soldier");
        assert_eq!(soldiers.len(), 1);
        let s = soldiers[0];
        assert_eq!((g.power(s), g.toughness(s)), (1, 1));
        assert_eq!(g.colors_of(s), [true, false, false, false, false]);
        attack(&mut g, a, 1, None, |g| {
            assert!(can(g, Action::Yes) && can(g, Action::No));
            if pays {
                Action::Yes
            } else {
                Action::No
            }
        });
        // Alistair and your Sol Ring.
        let x = if pays { 2 } else { 0 };
        for (c, n) in [(a, 3), (bear, 2), (s, 1)] {
            assert_eq!((g.power(c), g.toughness(c)), (n + x, n + x));
        }
        assert_eq!(g.power(theirs), 2, "creatures you control");
        if pays {
            turn_of(&mut g, 4, 1);
            assert_eq!(g.power(bear), 2, "until end of turn");
        }
    }
}

#[test]
fn cult_of_skaro_does_one_of_four_things_at_random() {
    for mode in 0..4 {
        let mut g = multi(4);
        let c = put(&mut g, 0, "Cult of Skaro");
        let memnite = put(&mut g, 0, "Memnite");
        let others = [
            put(&mut g, 0, "Grizzly Bears"),
            put(&mut g, 0, "Sol Ring"),
            put(&mut g, 2, "Memnite"),
        ];
        let cards = g.players[0].hand.len();
        attack(&mut g, c, 2, Some((4, mode)), |g| {
            panic!("nothing to choose: {:?}", g.legal_actions())
        });
        let one = i32::from(mode == 0);
        assert_eq!((g.obj(c).counters, g.obj(memnite).counters), (one, one));
        for x in others {
            assert_eq!(g.obj(x).counters, 0, "each artifact creature you control");
        }
        assert_eq!(g.players[0].hand.len() - cards, if mode == 1 { 2 } else { 0 });
        let daleks = tokens(&g, 0, "Dalek");
        assert_eq!(daleks.len(), usize::from(mode == 2));
        for d in daleks {
            assert_eq!((g.power(d), g.toughness(d)), (3, 3));
            assert_eq!(g.colors_of(d), [false, false, true, false, false]);
            assert!(g.types_of(d).artifact && g.types_of(d).creature);
            assert!(g.keywords(d).has(Keywords::MENACE));
        }
        let left = if mode == 3 { 36 } else { 40 };
        assert_eq!(life(&g), [40, left, left, left]);
    }
}

#[test]
fn lavaclaw_reaches_gains_its_pump_with_its_creature_form() {
    let mut g = game2();
    let played = hand(&mut g, 0, "Lavaclaw Reaches");
    act(&mut g, Action::PlayLand(played));
    assert!(g.obj(played).tapped);
    let l = put(&mut g, 0, "Lavaclaw Reaches");
    let pump = |x| Action::ActivateX {
        id: l,
        n: 1,
        victim: None,
        x,
    };
    assert!(!can(&g, pump(1)), "not before it's a creature");
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    let t = g.types_of(l);
    assert!(t.creature && t.land && !t.artifact);
    assert!(g.has_subtype(l, "Elemental"));
    assert_eq!(g.colors_of(l), [false, false, true, true, false]);
    assert_eq!((g.power(l), g.toughness(l)), (2, 2));
    act(&mut g, pump(3));
    settle(&mut g);
    assert_eq!((g.power(l), g.toughness(l)), (5, 2));
    act(&mut g, pump(2));
    settle(&mut g);
    assert_eq!((g.power(l), g.toughness(l)), (7, 2));
    turn_of(&mut g, 5, 0);
    assert!(!g.types_of(l).creature && !can(&g, pump(1)), "until end of turn");
}

#[test]
fn madame_vastra_lets_the_target_player_fetch_jenny_flint() {
    let mut g = multi(4);
    let jennys: Vec<ObjId> = (0..4)
        .map(|p| g.add_card(p, cid("Jenny Flint"), Zone::Library))
        .collect();
    let v = hand(&mut g, 0, "Madame Vastra");
    let mut asked = vec![];
    cast_with(&mut g, v, |g| {
        if let Pending::Decide(p) = g.pending {
            asked.push(p);
        }
        let l = g.legal_actions();
        [Action::Target(Target::Player(2)), Action::Pick(jennys[2])]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(asked, [2], "the target player searches");
    for p in 0..4 {
        let zone = if p == 2 { Zone::Hand } else { Zone::Library };
        assert_eq!(g.obj(jennys[p]).zone, zone);
    }
}

#[test]
fn madame_vastra_must_be_blocked_and_leaves_clues() {
    let mut g = multi(4);
    let v = put(&mut g, 0, "Madame Vastra");
    let bear = put(&mut g, 2, "Grizzly Bears");
    attack(&mut g, v, 2, None, first);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::DeclareBlockers(2));
    assert!(!can(&g, Action::FinishBlocks), "must be blocked if able");
    let block = first(&g);
    act(&mut g, block);
    if matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::FinishBlocks);
    }
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    let made = |g: &Game| (tokens(g, 0, "Clue").len(), tokens(g, 0, "Food").len());
    assert_eq!(made(&g), (1, 1));
    let other = put(&mut g, 2, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(other)]));
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
    assert_eq!(made(&g), (1, 1), "she didn't damage that one");
}

#[test]
fn the_night_of_the_doctor_destroys_then_returns_a_legend() {
    for (mode, keyword) in [
        (0, Keywords::FIRST_STRIKE),
        (1, Keywords::VIGILANCE),
        (2, Keywords::LIFELINK),
    ] {
        let mut g = game2();
        let mine = put(&mut g, 0, "Yargle, Glutton of Urborg");
        let theirs = put(&mut g, 1, "Jenny Flint");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let jenny = graveyard(&mut g, 0, "Jenny Flint");
        let saga = hand(&mut g, 0, "The Night of the Doctor");
        cast_with(&mut g, saga, first);
        assert_eq!(g.obj(mine).zone, Zone::Graveyard);
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        assert_eq!((g.turn, g.active), (5, 0));
        let offered = object_targets(&g);
        assert!(offered.contains(&mine) && offered.contains(&jenny));
        assert!(
            !offered.contains(&bear) && !offered.contains(&theirs),
            "a legendary creature card in your graveyard"
        );
        run(&mut g, |g| {
            if matches!(g.pending, Pending::Decide(_)) {
                assert_eq!(g.legal_actions(), [0, 1, 2].map(Action::Mode));
                return Action::Mode(mode);
            }
            pick(vec![Target::Object(mine)])(g)
        });
        assert_eq!(g.obj(mine).zone, Zone::Battlefield);
        for k in [Keywords::FIRST_STRIKE, Keywords::VIGILANCE, Keywords::LIFELINK] {
            assert_eq!(g.keywords(mine).has(k), k == keyword);
        }
        assert_eq!(g.obj(jenny).zone, Zone::Graveyard);
        assert_eq!(g.obj(saga).zone, Zone::Graveyard, "after its last chapter");
    }
}

#[test]
fn the_third_doctor_makes_the_token_you_choose_and_counts_it() {
    for (answers, name) in [
        (vec![Action::Yes], "Clue"),
        (vec![Action::No, Action::Yes], "Food"),
        (vec![Action::No, Action::No], "Treasure"),
    ] {
        let mut g = game2();
        put(&mut g, 0, "Alistair, the Brigadier");
        put(&mut g, 0, "Sol Ring");
        let c = hand(&mut g, 0, "The Third Doctor");
        let mut left = answers.into_iter();
        cast_with(&mut g, c, |_| left.next().expect("no more questions"));
        assert_eq!(left.next(), None);
        for kind in ["Clue", "Food", "Treasure"] {
            assert_eq!(tokens(&g, 0, kind).len(), usize::from(kind == name));
        }
        // Alistair's Soldier (a historic spell) is a creature token, the Sol Ring no token.
        assert_eq!(tokens(&g, 0, "Soldier").len(), 1);
        assert_eq!((g.power(c), g.toughness(c)), (3, 3));
    }
}
