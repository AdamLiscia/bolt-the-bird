//! Cards push 4, lane PC4: Commander precon cards. Scripts in src/scripts/w4_pc4.rs.

use bolt_cards::set;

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
    // Realm Seekers: [needs:count] ready once merged: lane A (enters with counters for each card in all players' hands)
    // Field-Tested Frying Pan: [needs:count] ready once merged: lane A (the equipped creature gets +X/+X, X the life gained)
    // Glint Raker: [needs:count][needs:choice] ready once merged: lanes A (greatest mana value among your artifacts) and p4 (reveal that many, an artifact card to hand, the rest to the graveyard)
    // Epistolary Librarian: [needs:count] ready once merged: lane H (its counts feed MayCastFromHandFreeMvAtMostX; X = 0 needs its If branch)
    // Defenders of Humanity: [needs:count][needs:token=astartes_warrior_2_2_white_vigilance] ready once merged: lane H ("activate only if you control no creatures") and the token
    // Gargoyle Flock: [needs:count][needs:token=tyranid_gargoyle_1_1_blue_flying] ready once merged: lane addcost or H ("if a creature entered under your control this turn") and the token
    // Locthwain Lancer: [needs:keyword-trigger] ready once merged: lane C (a nontoken Knight you control dies, itself included)
    // Temporal Cleansing: [needs:choice] ready once merged: lane F (the owner puts it second from the top or on the bottom)
    // Staggering Insight: [needs:keyword-trigger] ready once merged: lane asl (the enchanted creature's own combat damage trigger)
    // Keskit, the Flesh Sculptor: [needs:cost] ready once merged: lanes actcost ("sacrifice three other artifacts and/or creatures") and p4 (two of three to hand)
    // Crippling Fear: [needs:choice] ready once merged: lane mass (choose a creature type, -3/-3 to creatures not of it)
    // Knights' Charge: [needs:other] ready once merged: lane mass (return all Knight creature cards)
    // Thundermaw Hellkite: [needs:other] ready once merged: lane mass (1 damage to each of the opponents' fliers, then tap those)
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
    // Tallyman of Nurgle: [needs:branch] "If seven or more creatures died this turn, instead": a condition on the number of creatures that died this turn
    // Lictor: [needs:branch][needs:token=tyranid_warrior_3_3_green_trample] "if a creature entered the battlefield under an opponent's control this turn", also when it has left since (the token is coming)
    // Akoum Hellkite: [needs:branch] "If that land is a Mountain": a condition on the subtype of the land that entered (`extra`), as it last existed if it left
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
    // Ghost Ark: [needs:other] each artifact creature card in your graveyard gains unearth {3} until end of turn (the crewed trigger is in lane p910)
    // Calix, Destiny's Hand: [needs:other] "Exile target creature or enchantment you don't control until target enchantment you control leaves the battlefield": ExileUntilSourceLeaves tied to a target
    // Jaya's Phoenix: [needs:copy] "copy the next loyalty ability you activate this turn when you activate it"
    // Narset of the Ancient Way: [needs:other] mana only for noncreature spells, and "When you discard a nonland card this way" damage equal to that card's mana value
    // Lost to Legend: [needs:other] put the target into its owner's library fourth from the top
    // Excise the Imperfect: [needs:count] the exiled permanent's last controller incubates X, X its mana value: incubate is only for you, and ControllerOf after Exile gives the owner
    // The Binding of the Titans: [needs:count] gain 1 life for each creature card exiled from the target slots (lane A's Exile takes only permanents, or all matching cards)
    // Venerated Loxodon: [needs:counters] a +1/+1 counter on each creature that convoked it (lane F's remembered convokers only connive)
    // Enduring Scalelord: [needs:counters] "Whenever one or more +1/+1 counters are put on another creature you control": PlusCountersOnYourCreature includes itself, and a `triggering` filter doesn't stop the trigger
    // For the Ancestors: [needs:choice] choose a creature type on resolution, then take any number of cards of it from the top six (lane p4's SourceChosenType reads only the permanent's type)
    // Archivist of Gondor: [needs:keyword-trigger] "your commander deals combat damage to a player, if there is no monarch", and "At the beginning of the monarch's end step"
    // Harmonious Archon: [needs:other][needs:token=human_1_1_white] base power and toughness 3/3 for all non-Archon creatures: lane p5 is building a group scope that may cover it (the token is coming)
    // Struggle // Survive: [needs:other][needs:count] "Each player shuffles their graveyard into their library" (graveyards only); lane A has the lands count for Struggle
    // Chaos Mutation: [needs:multiplayer][needs:other] any number of target creatures controlled by different players; each one's controller reveals until a creature card and puts it onto the battlefield
    // Lobelia, Defender of Bag End: [needs:zone-cast][needs:choice] exile each opponent's top card face down seen by you, later play one card exiled with it free (lands too)
    // Saint Traft and Rem Karolus: [needs:branch][needs:keyword-trigger][needs:token=1/1 R Human] a different token on the first, second and third resolution this turn, and "Whenever you cast a spell that has convoke"
    // The First Tyrannic War: [needs:counters] the creature put from your hand enters with +1/+1 counters equal to your lands "If its mana cost contains {X}"
    // Enter the God-Eternals: [needs:choice] amass Zombies 4 (the engine picks the Army), and life equal to the damage dealt
    // Everquill Phoenix: [needs:other] mutate (engine lane mutate has it)
}
