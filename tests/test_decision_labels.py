"""Decision labels (service_view._decision_label): what a human player reads for each answer. No engine needed:
the decision dicts are written by hand, the shape the engine's observation gives them."""

import pytest

import bolt.service_view as sv

CARDS = {0: "Darkbore Pathway // Slitherbore Pathway", 1: "Thriving Heath", 2: "Secluded Courtyard", 3: "Thran Portal"}


@pytest.fixture(autouse=True)
def names(monkeypatch):
    monkeypatch.setattr(sv, "name", lambda i: CARDS[i])


def label(dec, kind, value):
    return sv._decision_label(dec, kind, value, "")


def test_a_pathway_names_the_face_it_enters_as():
    dec = {"kind": "ChooseLandFace", "card": [7, 0]}
    assert label(dec, "Mode", 0) == "Play it as Darkbore Pathway"
    assert label(dec, "Mode", 1) == "Play it as Slitherbore Pathway"


def test_a_color_choice_names_the_color():
    dec = {"kind": "ChooseColor", "card": [7, 1]}
    assert label(dec, "Mode", 4) == "Thriving Heath: choose Green"


def test_a_creature_type_choice_names_the_type():
    dec = {"kind": "ChooseCreatureType", "card": [7, 2], "options": ["Elf", "Goblin"]}
    assert label(dec, "Mode", 1) == "Secluded Courtyard: choose Goblin"


def test_lane_d3_decisions_read_as_their_moves():
    # Tooth and Nail, Dream Stalker, Oriq Loremage: Pick a card; Ponder: Yes or No.
    assert sv._decision_label({"kind": "CreaturesFromHandUpTo", "left": 2}, "Pick", 0, "Ashen Rider") == (
        "Put onto the battlefield: Ashen Rider"
    )
    assert label({"kind": "CreaturesFromHandUpTo", "left": 1}, "No", 0) == "Done choosing"
    assert sv._decision_label({"kind": "ReturnOwnPermanent", "nonland": True}, "Pick", 0, "Sol Ring") == (
        "Return Sol Ring"
    )
    dec = {"kind": "SearchToGraveyardCounter", "source": [7, 1]}
    assert sv._decision_label(dec, "Pick", 0, "Counterspell") == "Put into your graveyard: Counterspell"
    assert label(dec, "No", 0) == "Find nothing"
    assert label({"kind": "MayShuffle"}, "Yes", 0) == "Shuffle your library"
    assert label({"kind": "MayShuffle"}, "No", 0) == "Don't shuffle"


def test_lane_d3_batch_5_decisions_read_as_their_moves():
    pick = lambda d, n: sv._decision_label(d, "Pick", 0, n)  # noqa: E731
    assert pick({"kind": "KeepNonlandOfType", "ty": 0}, "Sol Ring") == "Keep Sol Ring"
    assert pick({"kind": "HandToBottom", "n": 3}, "Opt") == "Put on the bottom: Opt"
    assert pick({"kind": "SacrificeAnyNumber", "n": 0}, "Sol Ring") == "Sacrifice Sol Ring"
    assert label({"kind": "SacrificeAnyNumber", "n": 1}, "No", 0) == "Done sacrificing"
    assert pick({"kind": "SacrificeCreatureOrPlaneswalkerEach"}, "Grizzly Bears") == "Sacrifice Grizzly Bears"
    assert pick({"kind": "ReturnAnotherPermanentCard"}, "Sol Ring") == "Return to your hand: Sol Ring"
    assert label({"kind": "ReturnAnotherPermanentCard"}, "No", 0) == "Return nothing"
    assert pick({"kind": "BasicsTappedUpTo", "left": 2}, "Forest") == "Put onto the battlefield tapped: Forest"
    assert label({"kind": "BasicsTappedUpTo", "left": 2}, "No", 0) == "Find nothing"
    assert pick({"kind": "SignalTheClans"}, "Merfolk Looter") == "Reveal Merfolk Looter"
    assert label({"kind": "SignalTheClans"}, "No", 0) == "Done revealing"
    assert pick({"kind": "BraidsSacrifice"}, "Sol Ring") == "Sacrifice Sol Ring"
    assert label({"kind": "BraidsSacrifice"}, "No", 0) == "Don't sacrifice"
    assert label({"kind": "BraidsOpponent"}, "No", 0) == "Don't sacrifice (lose 2 life)"
    assert label({"kind": "TargetToSource"}, "Mode", 0) == "Change target 1 to this creature"
    assert label({"kind": "TaintedPact"}, "Yes", 0) == "Put it into your hand"
    assert label({"kind": "TaintedPact"}, "No", 0) == "Exile the next card"
    assert label({"kind": "ProtectionColor"}, "Mode", 3) == "Protection from red"
    assert label({"kind": "ProtectionColorOrColorless"}, "Mode", 0) == "Protection from white"
    assert label({"kind": "ProtectionColorOrColorless"}, "Mode", 5) == "Protection from colorless"
    assert label({"kind": "MayPayCopyAttachedElseToken", "cost": "{1}{G}"}, "No", 0) == (
        "Don't pay (create a 1/1 Insect)"
    )
    assert label({"kind": "ChooseCardType"}, "Mode", 3) == "It: protection from instants"
    assert pick({"kind": "ConniveDiscard", "left": 2}, "Plains") == "Discard (connive): Plains"
    vow = pick({"kind": "VowCreature", "caster": 0, "kept": [], "last": False}, "Llanowar Elves")
    assert vow == "Put a vow counter on (sacrifice the rest): Llanowar Elves"
    assert pick({"kind": "DiscardOrLoseLife", "left": 6, "life": 3}, "Opt") == "Discard Opt"
    assert label({"kind": "DiscardOrLoseLife", "left": 6, "life": 3}, "No", 0) == "Don't discard (lose 3 life)"
    assert label({"kind": "DiscardOrLoseLife"}, "No", 0) == "Don't discard (lose the life)"
    assert pick({"kind": "LoseUnless", "life": 2, "sacrifice": True}, "Forest") == "Sacrifice Forest"
    assert pick({"kind": "LoseUnless", "life": 2, "sacrifice": False}, "Opt") == "Discard Opt"
    assert label({"kind": "LoseUnless", "life": 2, "sacrifice": True}, "No", 0) == "Don't sacrifice (lose 2 life)"
    assert pick({"kind": "SacrificeOfType", "ty": 0}, "Sol Ring") == "Sacrifice Sol Ring"
    assert pick({"kind": "RevealedCreatureOnto"}, "Serra Angel") == "Put onto the battlefield: Serra Angel"
    assert pick({"kind": "SacrificeAnotherPermanent", "keep": 4}, "Sol Ring") == "Sacrifice Sol Ring"
    assert label({"kind": "MayPayLife", "life": 2}, "Yes", 0) == "Pay 2 life"
    assert label({"kind": "MayPayLife", "life": 2}, "No", 0) == "Don't pay"
    assert label({"kind": "MayPayManaAndLife", "cost": "{1}", "life": 3}, "Yes", 0) == "Pay {1} and 3 life"
    assert label({"kind": "MayPayManaAndLife", "cost": "{1}", "life": 3}, "No", 0) == "Don't pay"
    assert pick({"kind": "TakeMilledCard", "cards": []}, "Opt") == "Put into your hand: Opt"
    assert pick({"kind": "ReturnSharingType", "with": 3}, "Sol Ring") == "Return to its owner's hand: Sol Ring"
    assert label({"kind": "ReturnSharingType", "with": 3}, "No", 0) == "Return nothing"
    assert pick({"kind": "ExileOwnPermanent", "left": 1}, "Sol Ring") == "Exile Sol Ring"
    assert pick({"kind": "IterationPick", "cards": [], "to_hand": True}, "Opt") == "Put into your hand: Opt"
    assert pick({"kind": "IterationPick", "cards": [], "to_hand": False}, "Opt") == "Put on the bottom: Opt"
    cast_later = "You may cast this turn (then exile it): Opt"
    assert pick({"kind": "CastFromGraveyardThisTurn", "cards": []}, "Opt") == cast_later
    assert pick({"kind": "TakeTwoBottomRest", "cards": [], "left": 2}, "Opt") == "Put into your hand: Opt"
    torment = {"kind": "SacrificeDiscardOrLoseLife", "left": 2, "life": 3}
    assert pick(torment, "Opt") == "Sacrifice (or discard, from your hand): Opt"
    assert label(torment, "No", 0) == "Don't sacrifice or discard (lose 3 life)"
    brass = {"kind": "ReanimateTotalManaValue", "left": 9}
    assert pick(brass, "Serra Angel") == "Put onto the battlefield under your control: Serra Angel"
    assert label(brass, "No", 0) == "Done choosing"
    marauder = {"kind": "SacrificeNontokenCreatureEach", "next": 1}
    assert pick(marauder, "Serra Angel") == "Sacrifice Serra Angel"


def test_lonis_puts_a_revealed_card_under_your_control():
    dec = {"kind": "PutFromOpponentsTop", "cards": []}
    got = sv._decision_label(dec, "Pick", 0, "Sol Ring")
    assert got == "Put onto the battlefield under your control: Sol Ring"
    assert label(dec, "No", 0) == "Put none onto the battlefield"


def test_nahiris_resolve_exiles_until_your_next_upkeep():
    dec = {"kind": "ExileUntilYourNextUpkeep"}
    got = sv._decision_label(dec, "Pick", 0, "Sol Ring")
    assert got == "Exile until your next upkeep: Sol Ring"
    assert label(dec, "No", 0) == "Done exiling"


def test_bruna_and_light_paws_attach_auras():
    dec = {"kind": "AttachAura"}
    assert sv._decision_label(dec, "Pick", 0, "Rancor") == "Attach Rancor"
    assert label(dec, "No", 0) == "Done attaching Auras"
    glimpse = {"kind": "AuraEntersAttachedTo"}
    assert sv._decision_label(glimpse, "Pick", 0, "Hungry Ghoul") == "Attach the Aura to Hungry Ghoul"
    ds9 = {"kind": "ExiledAuraEntersAttachedTo"}
    assert sv._decision_label(ds9, "Pick", 0, "Hungry Ghoul") == "Attach the Aura to Hungry Ghoul"
    retether = {"kind": "GraveyardAuraEntersAttachedTo"}  # Retether, Open the Vaults (lane T)
    assert sv._decision_label(retether, "Pick", 0, "Hungry Ghoul") == "Attach the Aura to Hungry Ghoul"
    bribery = {"kind": "SearchOpponentLibraryCreature"}  # Bribery (lane K)
    assert (
        sv._decision_label(bribery, "Pick", 0, "Shivan Dragon")
        == "Put onto the battlefield under your control: Shivan Dragon"
    )
    assert sv._decision_label(bribery, "No", 0, None) == "Find nothing"
    breach = {"kind": "LpPGraveyardPick"}  # Breach the Multiverse, Extract from Darkness (lane P)
    assert (
        sv._decision_label(breach, "Pick", 0, "Shivan Dragon")
        == "Put onto the battlefield under your control: Shivan Dragon"
    )
    stampede = {"kind": "WildOrFreeVote"}  # Selvala's Stampede (lane K)
    assert sv._decision_label(stampede, "Yes", 0, None) == "Vote wild (a creature from the library)"
    assert sv._decision_label(stampede, "No", 0, None) == "Vote free (a permanent from hand)"
    appreciation = {"kind": "LpHAppreciationSearch"}  # Ecological Appreciation (lane H)
    assert sv._decision_label(appreciation, "Pick", 0, "Grizzly Bears") == "Find (a different name): Grizzly Bears"
    assert sv._decision_label(appreciation, "No", 0, None) == "Done searching"
    chooses = {"kind": "LpHAppreciationOpponentChooses"}
    assert sv._decision_label(chooses, "Pick", 0, "Grizzly Bears") == "Shuffle into their library: Grizzly Bears"
    genesis = {"kind": "LpHGenesisPick"}  # Genesis Hydra (lane H)
    assert sv._decision_label(genesis, "Pick", 0, "Sol Ring") == "Put onto the battlefield: Sol Ring"
    assert sv._decision_label(genesis, "No", 0, None) == "Put nothing onto the battlefield"
    rescuer = {"kind": "LpHRescuerPick"}  # Moorland Rescuer (lane H)
    assert sv._decision_label(rescuer, "Pick", 0, "Grizzly Bears") == "Return to the battlefield: Grizzly Bears"
    assert sv._decision_label(rescuer, "No", 0, None) == "Done choosing"
    plumb = {"kind": "LpWSacrificeMoreCreatures"}  # Plumb the Forbidden (lane W)
    assert sv._decision_label(plumb, "Pick", 0, "Grizzly Bears") == "Also sacrifice (one more copy): Grizzly Bears"
    assert sv._decision_label(plumb, "Yes", 0, None) == "Done sacrificing: cast it"
    march = {"kind": "ExileBlueCardsForCost"}  # March of Swirling Mist (lane C)
    assert sv._decision_label(march, "Pick", 0, "Opt") == "Exile for {2} less: Opt"
    assert sv._decision_label(march, "No", 0, None) == "Done exiling blue cards"
    gix = {"kind": "LpRCountersLifelinkUpToOne"}  # Gix's Command (lane R)
    assert sv._decision_label(gix, "Pick", 0, "Grizzly Bears") == "Two +1/+1 counters and lifelink on Grizzly Bears"
    assert sv._decision_label(gix, "No", 0, None) == "No creature"
    gix_cards = {"kind": "LpRReturnCreatureCardsUpTo", "left": 1}
    assert sv._decision_label(gix_cards, "Pick", 0, "Grizzly Bears") == "Return to your hand: Grizzly Bears"
    assert sv._decision_label(gix_cards, "No", 0, None) == "Done returning"
    lord = {"kind": "LpRPutExiledCreature"}  # Lord of the Void (lane R)
    assert (
        sv._decision_label(lord, "Pick", 0, "Shivan Dragon")
        == "Put onto the battlefield under your control: Shivan Dragon"
    )
    lake = {"kind": "LpRSacrificeSwamp"}  # Lake of the Dead (lane R)
    assert sv._decision_label(lake, "Pick", 0, "Swamp") == "Sacrifice (for Lake of the Dead): Swamp"
    realms = {"kind": "LpGRealmsSearch"}  # Realms Uncharted (lane G)
    assert sv._decision_label(realms, "Pick", 0, "Forest") == "Find (a different name): Forest"
    assert sv._decision_label(realms, "No", 0, None) == "Done searching"
    realms_bin = {"kind": "LpGRealmsOpponentChooses"}
    assert sv._decision_label(realms_bin, "Pick", 0, "Forest") == "Put into their graveyard: Forest"
    akiri = {"kind": "LpFUnattach"}  # Akiri, Fearless Voyager (lane F)
    assert (
        sv._decision_label(akiri, "Pick", 0, "Buster Sword")
        == "Unattach (tap its creature, indestructible): Buster Sword"
    )
    assert sv._decision_label(akiri, "No", 0, None) == "Don't unattach"
    ardenn = {"kind": "LpFAttachAnyNumber"}  # Ardenn, Intrepid Archaeologist (lane F)
    assert sv._decision_label(ardenn, "Pick", 0, "Buster Sword") == "Attach Buster Sword"
    assert sv._decision_label(ardenn, "No", 0, None) == "Done attaching"
    inventory = {"kind": "LpFAttachEach"}  # Inventory Management (lane F)
    assert sv._decision_label(inventory, "Pick", 0, "Grizzly Bears") == "Attach it to Grizzly Bears"
    assert sv._decision_label(inventory, "No", 0, None) == "Don't attach it"
    sfm = {"kind": "LpFEquipmentFromHand"}  # Stoneforge Mystic (lane F)
    assert sv._decision_label(sfm, "Pick", 0, "Buster Sword") == "Put onto the battlefield: Buster Sword"
    assert sv._decision_label(sfm, "No", 0, None) == "Put nothing onto the battlefield"
    bolster = {"kind": "LpUBolster"}  # Dromoka, the Eternal (lane U)
    assert sv._decision_label(bolster, "Pick", 0, "Llanowar Elves") == "Bolster (put the counters on): Llanowar Elves"
    scion = {"kind": "LpUScionSearch"}  # Scion of the Ur-Dragon (lane U)
    assert (
        sv._decision_label(scion, "Pick", 0, "Shivan Dragon") == "Put into your graveyard (and copy it): Shivan Dragon"
    )
    assert sv._decision_label(scion, "No", 0, None) == "Find nothing"
    chasm = {"kind": "LpGPayLifeUpkeep", "life": 4}  # Glacial Chasm (lane G)
    assert sv._decision_label(chasm, "Yes", 0, None) == "Pay the upkeep: 4 life"
    assert sv._decision_label(chasm, "No", 0, None).startswith("Don't pay (sacrifice")
    vohar = {"kind": "DiscardThenIfInstantOrSorcery"}
    assert sv._decision_label(vohar, "Pick", 0, "Opt") == "Discard Opt"
    breath = {"kind": "MoveAuraTo"}
    assert sv._decision_label(breath, "Pick", 0, "Hungry Ghoul") == "Attach the Aura to Hungry Ghoul"
    kaalia = {"kind": "CreatureFromHandAttacking"}
    assert sv._decision_label(kaalia, "Pick", 0, "Shivan Dragon") == "Put onto the battlefield attacking: Shivan Dragon"


def test_rakdos_patron_of_chaos_sacrifice_two_or_they_draw():
    dec = {"kind": "PatronOfChaosSacrifice"}
    assert sv._decision_label(dec, "Pick", 0, "Sol Ring") == "Sacrifice (one of two): Sol Ring"
    assert label(dec, "No", 0) == "Don't sacrifice (they draw two cards)"


def test_deep_cavern_bat_exile_from_hand_until_it_leaves():
    dec = {"kind": "ExileFromHandUntilSourceLeaves"}
    assert sv._decision_label(dec, "Pick", 0, "Sol Ring") == "Exile until it leaves: Sol Ring"
    assert label(dec, "No", 0) == "Exile nothing"


def test_rona_may_put_the_exiled_land_onto_the_battlefield():
    dec = {"kind": "MayPutExiledLandOntoBattlefield"}
    assert label(dec, "Yes", 0) == "Put the land onto the battlefield"
    assert label(dec, "No", 0) == "Leave it in exile"


def test_venturing_names_the_dungeon_or_room():
    dec = {"kind": "ChooseDungeon", "options": ["Lost Mine of Phandelver", "Dungeon of the Mad Mage"]}
    assert label(dec, "Mode", 1) == "Venture into Dungeon of the Mad Mage"
    dec = {"kind": "ChooseRoom", "options": ["Goblin Lair", "Mine Tunnels"]}
    assert label(dec, "Mode", 0) == "Venture into the room Goblin Lair"


def test_white_plume_adventurer_untaps_a_creature_by_name():
    dec = {"kind": "UntapOwnCreature"}
    assert sv._decision_label(dec, "Pick", 0, "Llanowar Elves") == "Untap Llanowar Elves"


def test_the_ring_tempting_you_names_the_ring_bearer():
    dec = {"kind": "ChooseRingBearer"}
    label = sv._decision_label(dec, "Pick", 0, "Llanowar Elves")
    assert label == "Choose as your Ring-bearer: Llanowar Elves"


def test_a_split_or_omen_second_half_is_cast_by_its_name():
    assert sv._label("CastOmen", ["Fire // Ice"], (), 0, (0, 0, 0)) == "Cast Ice"
    assert sv._label("CastOmen", ["Sol Ring"], (), 0, (0, 0, 0)) == "Cast Sol Ring's Omen"
    # A prepared permanent's spell (prepare, game/prepare.rs): the action names the permanent.
    studious = "Studious First-Year // Rampant Growth"
    assert sv._label("CastOmen", [studious], (), 0, (0, 0, 0)) == "Cast Rampant Growth"
    tergrid = "Tergrid, God of Fright // Tergrid's Lantern"
    assert sv._label("CastModal", [tergrid], (1,), 0, (0, 1, 0)) == "Cast Tergrid's Lantern"


def test_an_unknown_decision_keeps_the_generic_label():
    assert label({"kind": "SomethingNew"}, "Mode", 0) is None


def test_a_pact_says_not_paying_loses_the_game():
    dec = {"kind": "PayOrLoseGame", "cost": "{3}{U}{U}"}
    assert label(dec, "Yes", 0) == "Pay {3}{U}{U}"
    assert label(dec, "No", 0) == "Don't pay (you lose the game)"
    sourced = {**dec, "source": [5, 1]}
    assert label(sourced, "Yes", 0) == "Pay {3}{U}{U} (Thriving Heath)"


def test_rootcast_and_frugivore_decisions_read_as_their_moves():
    rootcast = {"kind": "SacrificeNontokenArtifact"}
    assert sv._decision_label(rootcast, "Pick", 0, "Sol Ring") == "Sacrifice Sol Ring"
    frugivore = {"kind": "ExileThreeForFood", "food": 0, "chosen": []}
    assert sv._decision_label(frugivore, "Pick", 0, "Plains") == "Exile (three for a Food): Plains"
    assert label(frugivore, "No", 0) == "Don't exile (no more Food)"


def test_sylvan_library_decisions_read_as_their_moves():
    assert label({"kind": "SylvanDraw"}, "Yes", 0) == "Draw two additional cards"
    assert label({"kind": "SylvanDraw"}, "No", 0) == "Don't draw"
    pick = {"kind": "SylvanPick", "left": 2, "chosen": []}
    assert sv._decision_label(pick, "Pick", 0, "Sol Ring") == "Choose (pay 4 life or put it back): Sol Ring"
    pay = {"kind": "SylvanPayOrTop", "left": 2, "chosen": []}
    assert label(pay, "Yes", 0) == "Pay 4 life to keep it"
    assert label(pay, "No", 0) == "Put it on top of your library"


def test_well_of_lost_dreams_pays_x_to_draw_x():
    dec = {"kind": "PayXDrawX", "max": 3}
    assert label(dec, "Amount", 0) == "Don't pay"
    assert label(dec, "Amount", 1) == "Pay {1}: draw 1 card"
    assert label(dec, "Amount", 3) == "Pay {3}: draw 3 cards"
    sourced = {**dec, "source": [5, 1]}
    assert label(sourced, "Amount", 2) == "Pay {2}: draw 2 cards (Thriving Heath)"


def test_riot_names_the_creature_and_the_choice():
    dec = {"kind": "Riot", "card": [7, 1]}
    assert label(dec, "Mode", 0) == "Thriving Heath: riot, a +1/+1 counter"
    assert label(dec, "Mode", 1) == "Thriving Heath: riot, haste"


def test_composer_of_spring_puts_a_land_or_creature_tapped():
    dec = {"kind": "LandOrCreatureFromHandTapped", "creature": True}
    assert sv._decision_label(dec, "Pick", 0, "Forest") == "Put onto the battlefield tapped: Forest"


def test_a_kick_count_names_the_spell_and_the_kicks():
    dec = {"kind": "ChooseKickCount", "card": [7, 1], "max": 3}
    assert label(dec, "Amount", 2) == "Kick Thriving Heath 2 times"
    assert label(dec, "Amount", 1) == "Kick Thriving Heath once"
    assert label({"kind": "ChooseKickCount"}, "Amount", 0) == "Kick 0 times"


def test_fabricate_offers_counters_or_servos():
    dec = {"kind": "Fabricate", "x": 3, "source": [5, 2]}
    assert label(dec, "Yes", 0) == "Secluded Courtyard: put 3 +1/+1 counters on it"
    assert label(dec, "No", 0) == "Secluded Courtyard: create 3 1/1 Servo tokens"


def test_crewing_with_several_creatures_reads_as_its_moves():
    dec = {"kind": "CrewTap"}
    assert sv._decision_label(dec, "Pick", 0, "Savannah Lions") == "Also tap (to crew or saddle): Savannah Lions"
    assert label(dec, "Yes", 0) == "Tap the chosen creatures"
    assert label(dec, "No", 0) == "Don't tap them"


def test_palantir_asks_the_opponent_to_let_you_draw_or_mill():
    dec = {"kind": "LetDrawOrMill", "x": 2}
    assert label(dec, "Yes", 0) == "Let them draw a card"
    assert label(dec, "No", 0) == "Make them mill 2 (you lose life equal to the total mana value)"


def test_dredge_reads_as_returning_a_card_or_drawing():
    dec = {"kind": "Dredge"}
    assert sv._decision_label(dec, "Pick", 0, "Forest") == "Dredge instead of drawing: Forest"
    assert label(dec, "No", 0) == "Draw a card"


def test_out_of_the_tombs_returns_a_creature_instead_of_drawing():
    dec = {"kind": "ReturnCreatureInsteadOfDraw"}
    assert (
        sv._decision_label(dec, "Pick", 0, "Grizzly Bears")
        == "Return to the battlefield instead of drawing: Grizzly Bears"
    )


def test_sheoldred_each_opponent_sacrifices_a_nontoken_creature_or_planeswalker():
    dec = {"kind": "SacrificeNontokenCreatureOrPlaneswalker"}
    assert sv._decision_label(dec, "Pick", 0, "Hungry Ghoul") == "Sacrifice Hungry Ghoul"


def test_karadors_graveyard_cast_is_named():
    karador = sv._label("CastFromGraveyardAs", ["Llanowar Elves"], (5,), 0, (0, 5, -1))
    assert karador == "Cast Llanowar Elves from your graveyard (Karador)"
    muldrotha = sv._label("CastFromGraveyardAs", ["Llanowar Elves"], (1,), 0, (0, 1, -1))
    assert muldrotha == "Cast Llanowar Elves from your graveyard (option 2)"
    yawgmoth = sv._label("CastFromGraveyardAs", ["Llanowar Elves"], (6,), 0, (0, 6, -1))
    assert yawgmoth == "Cast Llanowar Elves from your graveyard (Yawgmoth's Will)"
    dissident = sv._label("CastFromGraveyardAs", ["Llanowar Elves"], (7,), 0, (0, 7, -1))
    assert dissident == "Cast Llanowar Elves from exile (Dawnhand Dissident, removing three counters)"
    katilda = "Katilda, Dawnhart Martyr // Katilda's Rising Dawn"  # disturb (lane DK)
    disturb = sv._label("CastFromGraveyardAs", [katilda], (8,), 0, (0, 8, -1))
    assert disturb == "Cast Katilda's Rising Dawn from your graveyard with disturb"


def test_currency_converter_returns_an_exiled_card():
    dec = {"kind": "ExiledWithToGraveyard"}
    assert sv._decision_label(dec, "Pick", 0, "Forest") == "Put into its owner's graveyard: Forest"


def test_emperor_of_bones_puts_an_exiled_creature_onto_the_battlefield():
    dec = {"kind": "ExiledWithToBattlefieldFinality"}
    assert (
        sv._decision_label(dec, "Pick", 0, "Serra Angel") == "Put onto the battlefield (finality, haste): Serra Angel"
    )


def test_mirrormind_crown_asks_copies_or_the_tokens():
    dec = {"kind": "MirrormindCopies"}
    assert label(dec, "Yes", 0) == "Make copies of the equipped creature instead"
    assert label(dec, "No", 0) == "Make the tokens"


def test_gemstone_caverns_asks_to_begin_on_the_battlefield_then_exile_a_card():
    dec = {"kind": "GemstoneCaverns", "card": [7, 2], "exile": False}
    assert label(dec, "Yes", 0) == "Begin the game with Secluded Courtyard on the battlefield (a luck counter)"
    assert label(dec, "No", 0) == "Keep Secluded Courtyard in your hand"
    exile = {"kind": "GemstoneCaverns", "card": [7, 2], "exile": True}
    assert sv._decision_label(exile, "Pick", 0, "Forest") == "Exile from your hand: Forest"


def test_the_gitrog_asks_for_a_rider_and_how_many_lands():
    rider = {"kind": "SacrificeSaddler", "mount": [3, 1]}
    assert sv._decision_label(rider, "Pick", 0, "Llanowar Elves") == "Sacrifice (it saddled the Mount): Llanowar Elves"
    assert label(rider, "No", 0) == "Don't sacrifice"
    count = {"kind": "GitrogLandCount", "max": 2}
    assert label(count, "Amount", 0) == "Put no lands onto the battlefield"
    assert label(count, "Amount", 2) == "Put 2 lands from your hand onto the battlefield tapped"
    pick = {"kind": "GitrogLandPick", "left": 1}
    assert sv._decision_label(pick, "Pick", 0, "Forest") == "Put onto the battlefield tapped: Forest"


def test_pippin_protection_from_a_card_type():
    assert label({"kind": "ProtectionCardType"}, "Mode", 1) == "Protection from creatures"
    assert label({"kind": "ProtectionCardType"}, "Mode", 6) == "Protection from sorceries"


def test_rose_room_treasurer_pays_x_for_x_damage():
    dec = {"kind": "PayXDamage", "max": 4}
    assert label(dec, "Amount", 0) == "Don't pay"
    assert label(dec, "Amount", 3) == "Pay {3}: 3 damage"


def test_malcolm_discards_and_may_cast_it_free():
    dec = {"kind": "DiscardMayCastFree", "free": True}
    assert sv._decision_label(dec, "Pick", 0, "Opt") == "Discard (you may cast it free) Opt"
    dec = {"kind": "DiscardMayCastFree", "free": False}
    assert sv._decision_label(dec, "Pick", 0, "Opt") == "Discard Opt"


def test_proliferate_chooses_permanents_and_players():
    dec = {"kind": "Proliferate", "picked": [], "players": [False, False], "rounds": 1}
    assert sv._decision_label(dec, "Pick", 0, "Llanowar Elves") == "Proliferate: Llanowar Elves"
    assert label(dec, "Mode", 1) == "Proliferate: player 2"
    assert label(dec, "Yes", 0) == "Done choosing (proliferate)"


def test_tekuthal_picks_each_counter_to_remove():
    dec = {"kind": "RemoveCountersFromOthers", "left": 3}
    assert sv._decision_label(dec, "Pick", 0, "Sol Ring") == "Remove a counter from Sol Ring"
    assert label(dec, "No", 0) == "Don't activate it"


def test_ichormoon_gauntlet_chooses_a_counter_kind():
    dec = {"kind": "ChooseCounterKind", "kinds": [0, 2]}
    assert label(dec, "Mode", 0) == "Another +1/+1 counter"
    assert label(dec, "Mode", 2) == "Another stun counter"


def test_hand_to_battlefield_and_exile_from_hand_picks():
    sentry = {"kind": "CreatureFromHandAttackingMaxMv", "max": 2}
    assert (
        sv._decision_label(sentry, "Pick", 0, "Llanowar Elves") == "Put onto the battlefield attacking: Llanowar Elves"
    )
    kodama = {"kind": "PermanentFromHandMaxMv", "max": 3}
    assert sv._decision_label(kodama, "Pick", 0, "Sol Ring") == "Put onto the battlefield: Sol Ring"
    brood = {"kind": "PermanentFromHandMvAtMost", "max": 5}
    assert sv._decision_label(brood, "Pick", 0, "Sol Ring") == "Put onto the battlefield: Sol Ring"
    ashiok = {"kind": "ExileCardFromHand"}
    assert sv._decision_label(ashiok, "Pick", 0, "Opt") == "Exile from your hand: Opt"


def test_demons_disciple_each_player_sacrifices():
    dec = {"kind": "EachSacrificesCreatureOrPlaneswalker", "next": 1}
    assert sv._decision_label(dec, "Pick", 0, "Llanowar Elves") == "Sacrifice Llanowar Elves"


def test_land_sacrifice_and_ad_nauseam_labels():
    sac = {"kind": "SacrificeLands", "left": 1}
    assert sv._decision_label(sac, "Pick", 0, "Forest") == "Sacrifice Forest"
    ad = {"kind": "AdNauseamAgain"}
    assert label(ad, "Yes", 0) == "Reveal another card (Ad Nauseam)"
    assert label(ad, "No", 0) == "Stop (Ad Nauseam)"


def test_flare_of_malice_sacrifices_the_greatest():
    dec = {"kind": "SacrificeGreatestMv"}
    assert sv._decision_label(dec, "Pick", 0, "Sol Ring") == "Sacrifice Sol Ring"


def test_palanis_hatcher_picks_the_egg_to_sacrifice():
    dec = {"kind": "SacrificeOfSubtype", "sub": "Egg"}
    assert sv._decision_label(dec, "Pick", 0, "Dinosaur Egg") == "Sacrifice Dinosaur Egg"


def test_may_sacrifice_a_land_or_an_artifact_or_creature():
    for kind in ("MaySacrificeLand", "MaySacrificeArtifactOrCreature"):
        dec = {"kind": kind}
        assert sv._decision_label(dec, "Pick", 0, "Forest") == "Sacrifice Forest"
        assert label(dec, "No", 0) == "Don't sacrifice"


def test_demonic_consultation_names_a_card():
    dec = {"kind": "NameCardInLibrary"}
    assert sv._decision_label(dec, "Pick", 0, "Thassa's Oracle") == "Name Thassa's Oracle"
    assert label(dec, "No", 0) == "Name a card that isn't in your library"


def test_gluttonous_hellkite_sacrifices_each_creature_by_name():
    dec = {"kind": "EachSacrificesXCreatures", "left": 2, "n": 2}
    assert sv._decision_label(dec, "Pick", 0, "Llanowar Elves") == "Sacrifice Llanowar Elves"


def test_the_moxen_and_lions_eye_diamond_ask_their_choices():
    imprint = {"kind": "ImprintNonartifactNonland", "source": [3, 1]}
    assert sv._decision_label(imprint, "Pick", 0, "Forest") == "Exile (imprint): Forest"
    assert label(imprint, "No", 0) == "Don't exile a card"
    mox = {"kind": "DiscardLandOrGraveyard", "card": [3, 1]}
    assert sv._decision_label(mox, "Pick", 0, "Forest") == "Discard (it stays): Forest"
    assert label(mox, "No", 0) == "Don't discard (Thriving Heath goes to the graveyard)"
    led = {"kind": "ManaOfOneColor", "source": [3, 1], "n": 3}
    assert label(led, "Mode", 3) == "Add 3 red mana"


def test_a_shock_land_names_its_life():
    assert (
        label({"kind": "ShockLand", "card": [3, 1], "life": 3}, "Yes", 0)
        == "Pay 3 life: Thriving Heath enters untapped"
    )
    assert (
        label({"kind": "ShockLand", "card": [3, 1], "life": 2}, "Yes", 0)
        == "Pay 2 life: Thriving Heath enters untapped"
    )
    assert label({"kind": "ShockLand", "card": [3, 1]}, "No", 0) == "Thriving Heath enters tapped"


def test_westvale_abbey_picks_each_creature_to_sacrifice():
    dec = {"kind": "SacrificeCreaturesForCost", "left": 5}
    assert sv._decision_label(dec, "Pick", 0, "Llanowar Elves") == "Sacrifice (for the cost): Llanowar Elves"
    assert label(dec, "No", 0) == "Don't activate it"


def test_braid_of_fire_adds_mana_or_is_sacrificed():
    dec = {"kind": "UpkeepAddManaOrSacrifice", "card": [3, 1], "n": 2}
    assert label(dec, "Yes", 0) == "Add 2 mana (keep Thriving Heath)"
    assert label(dec, "No", 0) == "Sacrifice Thriving Heath"


def test_scuzzback_scrounger_blights_a_creature_or_declines():
    dec = {"kind": "BlightCreature", "n": 1}
    assert sv._decision_label(dec, "Pick", 0, "Llanowar Elves") == "Blight 1 (-1/-1 counters on): Llanowar Elves"
    assert label(dec, "No", 0) == "Don't blight"


def test_end_blaze_epiphany_chooses_an_exiled_card_to_play():
    dec = {"kind": "ChooseExiledToPlay"}
    assert sv._decision_label(dec, "Pick", 0, "Sol Ring") == "You may play until the end of your next turn: Sol Ring"


def test_kindred_summons_names_a_creature_type():
    dec = {"kind": "KindredSummonsType", "options": ["Dragon", "Elf"]}
    assert label(dec, "Mode", 1) == "Kindred Summons: choose Elf"


def test_lithoforming_sacrifices_a_land_to_draw():
    dec = {"kind": "SacrificeLandsDraw", "left": 1, "drawn": 0}
    assert sv._decision_label(dec, "Pick", 0, "Mountain") == "Sacrifice (draw a card) Mountain"


def test_charismatic_conqueror_asks_to_tap_the_permanent_or_give_a_token():
    dec = {"kind": "MayTapElseOpponentToken", "card": [7, 2], "def": 300}
    assert label(dec, "Yes", 0) == "Tap Secluded Courtyard"
    assert label(dec, "No", 0) == "Don't tap Secluded Courtyard (they create a token)"


def test_fecundity_asks_the_dead_creatures_controller_to_draw():
    dec = {"kind": "MayDrawCard", "source": [7, 1]}
    assert label(dec, "Yes", 0) == "Draw a card (Thriving Heath)"
    assert label(dec, "No", 0) == "Don't draw"


def test_talion_chooses_a_number_as_it_enters():
    dec = {"kind": "ChooseNumber", "card": [7, 1], "min": 1, "max": 10}
    assert label(dec, "Amount", 3) == "Thriving Heath: choose 3"


def test_fandaniel_asks_the_opponent_to_sacrifice_or_lose_life():
    dec = {"kind": "SacrificeNontokenCreatureOrLoseLife", "life": 6}
    assert sv._decision_label(dec, "Pick", 0, "Serra Angel") == "Sacrifice Serra Angel"
    assert label(dec, "No", 0) == "Don't sacrifice (lose 6 life)"


def test_reckless_endeavor_picks_the_damage_roll():
    dec = {"kind": "ChooseDamageRoll", "rolls": [3, 9]}
    assert label(dec, "Mode", 1) == "9 damage to each creature, 3 tokens"


def test_herald_of_leshrac_gains_a_land_or_is_sacrificed():
    dec = {"kind": "UpkeepGainLandsOrSacrifice", "source": [3, 1], "chosen": [], "need": 1}
    assert sv._decision_label(dec, "Pick", 0, "Forest") == "Gain control of (cumulative upkeep): Forest"
    assert label(dec, "No", 0) == "Sacrifice Thriving Heath"


def test_nesting_grounds_picks_the_counter_kind_to_move():
    dec = {"kind": "MoveCounterKind", "from": [3, 1], "to": [4, 1], "kinds": [0, 2]}
    assert label(dec, "Mode", 0) == "Move a +1/+1 counter"
    assert label(dec, "Mode", 2) == "Move a stun counter"


def test_devour_picks_each_creature_or_stops():
    dec = {"kind": "Devour", "card": [3, 1], "n": 2}
    assert sv._decision_label(dec, "Pick", 0, "Llanowar Elves") == "Devour (sacrifice): Llanowar Elves"
    assert label(dec, "No", 0) == "Done devouring"


def test_liege_of_the_hollows_asks_how_much_mana():
    dec = {"kind": "PayAnyAmountForTokens", "player": 0, "max": 3, "def": 9, "paid": []}
    assert label(dec, "Amount", 2) == "Pay 2 mana (2 Squirrels)"
    assert label(dec, "Amount", 0) == "Pay nothing"


def test_the_cabbage_merchant_names_each_food_to_tap():
    dec = {"kind": "TapNamedForCost", "source": [3, 1], "n": 0, "chosen": [[4, 1]], "need": 2}
    assert sv._decision_label(dec, "Pick", 0, "Food") == "Tap (for the cost): Food"
    assert label(dec, "No", 0) == "Don't activate it"


def test_a_cost_paid_with_several_objects_names_each_pick():
    # Nezahal's "Discard three cards", conspire's second creature (lane S16).
    dec = {"kind": "PayWithObjects"}
    assert sv._decision_label(dec, "Pick", 0, "Opt") == "Choose (for the cost): Opt"
    assert label(dec, "No", 0) == "Don't pay it"


def test_waterbend_names_each_tap_and_the_mana_rest():
    # The Unagi of Kyoshi Island's ward—waterbend {4} (pool-grow round 2, lane PC).
    dec = {"kind": "PayWithObjects", "waterbend": True}
    assert sv._decision_label(dec, "Pick", 0, "Memnite") == "Tap (waterbend, pays {1}): Memnite"
    assert label(dec, "Yes", 0) == "Pay the rest with mana"
    assert label(dec, "No", 0) == "Don't pay (it's countered)"


def test_invasion_of_arcavios_searches_the_library_or_graveyard(monkeypatch):
    dec = {"kind": "SearchLibraryOrGraveyardInstantOrSorcery"}
    assert sv._decision_label(dec, "Pick", 0, "Opt") == "Put into your hand: Opt"
    assert label(dec, "No", 0) == "Find nothing"


def test_attacking_a_battle_says_so(monkeypatch):
    monkeypatch.setattr(sv, "BATTLES", {"Invasion of Arcavios // Invocation of the Founders"})
    battle = sv._label(
        "AttackPlaneswalker", ["Serra Angel", "Invasion of Arcavios // Invocation of the Founders"], (), 0, (0, 0, 0)
    )
    assert battle == "Attack the battle Invasion of Arcavios // Invocation of the Founders with Serra Angel"
    walker = sv._label("AttackPlaneswalker", ["Serra Angel", "Chandra, Torch of Defiance"], (), 0, (0, 0, 0))
    assert walker == "Attack Chandra, Torch of Defiance with Serra Angel"


def test_sanars_vivid_exile_and_color():
    dec = {"kind": "VividExile"}
    assert sv._decision_label(dec, "Pick", 0, "Opt") == "Exile (you may cast it this turn): Opt"
    assert label(dec, "No", 0) == "Exile nothing more (shuffle)"
    assert label({"kind": "VividColor"}, "Mode", 3) == "It counts as Red (Sanar)"


def test_zilorthas_unblocked_damage_choice_names_the_attacker():
    dec = {"kind": "AssignAsThoughUnblocked", "card": [5, 1], "first_strike": False}
    assert label(dec, "Yes", 0) == "Thriving Heath assigns its combat damage as though it weren't blocked"
    assert label(dec, "No", 0) == "Thriving Heath deals its combat damage to its blockers"


def test_panglacial_wurm_is_cast_from_inside_the_search():
    dec = {"kind": "Search", "what": "Any", "left": 1}
    assert sv._decision_label(dec, "Cast", 0, "Panglacial Wurm") == "Cast Panglacial Wurm"
    assert sv._decision_label(dec, "Pick", 0, "Sol Ring") == "Take Sol Ring"


def test_mythos_of_snapdax_and_sheoldreds_edict_name_the_permanent():
    keep = {"kind": "KeepNonlandOfTypeFor", "owner": 1, "ty": 1, "kept": [], "last": False}
    assert sv._decision_label(keep, "Pick", 0, "Llanowar Elves") == "Keep Llanowar Elves"
    edict = {"kind": "OpponentSacrificesOfKind"}
    assert sv._decision_label(edict, "Pick", 0, "Llanowar Elves") == "Sacrifice Llanowar Elves"


def test_make_an_example_splits_then_picks_the_pile_to_sacrifice():
    split = {"kind": "CreaturePiles", "card": [7, 2], "a": [], "b": []}
    assert label(split, "Yes", 0) == "Put Secluded Courtyard in pile A"
    assert label(split, "No", 0) == "Put Secluded Courtyard in pile B"
    pick = {"kind": "SacrificePile", "a": [], "b": []}
    assert label(pick, "Yes", 0) == "They sacrifice pile A"
    assert label(pick, "No", 0) == "They sacrifice pile B"


def test_malik_secretly_chooses_a_creature_to_be_sacrificed():
    dec = {"kind": "SecretlyChooseCreature"}
    assert sv._decision_label(dec, "Pick", 0, "Llanowar Elves") == "Secretly choose (to be sacrificed): Llanowar Elves"


def test_paradigm_offers_a_free_copy_each_first_main_phase():
    dec = {"kind": "ParadigmCast", "card": [7, 2]}
    assert label(dec, "Yes", 0) == "Cast a copy of Secluded Courtyard (paradigm, free)"
    assert label(dec, "No", 0) == "Don't cast it"


def test_underworld_breach_picks_the_cards_to_exile_for_escape():
    dec = {"kind": "EscapeExile", "card": [3, 1], "chosen": [], "need": 3}
    assert sv._decision_label(dec, "Pick", 0, "Opt") == "Exile (for its escape cost): Opt"
    assert label(dec, "No", 0) == "Don't cast it"


def test_ashling_rimebound_adds_mana_only_big_spells_can_spend():
    dec = {"kind": "ManaOfOneColorForBigSpells", "source": [3, 1], "n": 2, "min_mv": 4}
    assert label(dec, "Mode", 1) == "Add 2 blue mana (only for spells with mana value 4+)"


def test_counters_removed_for_a_cast_name_the_creature_and_kind():
    dec = {"kind": "RemoveCountersForCast", "card": [3, 1], "options": [[[5, 1], 0], [[6, 1], 1]], "left": 3}
    assert label(dec, "Mode", 0) == "Remove a +1/+1 counter from Thriving Heath (to cast Thriving Heath)"
    assert label(dec, "Mode", 1) == "Remove a -1/-1 counter from Thriving Heath (to cast Thriving Heath)"
    assert label(dec, "No", 0) == "Don't cast it"


def test_cathartic_reunion_picks_the_cards_to_discard():
    dec = {"kind": "DiscardCardsForCost", "card": [3, 1], "chosen": [], "need": 2, "kicked": False}
    assert sv._decision_label(dec, "Pick", 0, "Opt") == "Discard (for its cost): Opt"
    assert label(dec, "No", 0) == "Don't cast it"


def test_a_basic_land_type_choice_names_the_type():
    dec = {"kind": "ChooseBasicLandType", "card": [7, 3]}
    assert label(dec, "Mode", 1) == "Thran Portal: choose Island"


def test_chain_of_vapor_sacrifices_a_land_to_copy():
    dec = {"kind": "SacrificeLandToCopy", "source": [3, 1]}
    assert sv._decision_label(dec, "Pick", 0, "Island") == "Sacrifice (and copy the spell): Island"
    assert label(dec, "No", 0) == "Don't sacrifice (no copy)"


def test_exhume_puts_your_creature_card_onto_the_battlefield():
    dec = {"kind": "ExhumePick", "me": 0, "chosen": [], "left": 2}
    assert sv._decision_label(dec, "Pick", 0, "Savannah Lions") == "Put onto the battlefield: Savannah Lions"


def test_vile_mutilator_sacrifices_a_nontoken_enchantment():
    dec = {"kind": "SacrificeNontokenEnchantment"}
    assert sv._decision_label(dec, "Pick", 0, "Ethereal Armor") == "Sacrifice Ethereal Armor"


def test_single_combat_and_consuming_tide_keep_one():
    tide = {"kind": "KeepOne", "caster": 0, "kept": [], "last": False, "bounce": True}
    assert sv._decision_label(tide, "Pick", 0, "Sol Ring") == "Keep (the rest return to hand): Sol Ring"
    combat = {**tide, "bounce": False}
    assert sv._decision_label(combat, "Pick", 0, "Savannah Lions") == "Keep (sacrifice the rest): Savannah Lions"


def test_gifts_ungiven_search_and_split():
    dec = {"kind": "SearchDifferentNames", "found": [], "max": 4, "exactly": False, "picks": 2}
    assert sv._decision_label(dec, "Pick", 0, "Opt") == "Find (a different name): Opt"
    assert label(dec, "No", 0) == "Done searching"
    split = {"kind": "SplitFoundCards", "owner": 0, "cards": [], "chosen": [], "left": 2, "to_hand": False}
    assert sv._decision_label(split, "Pick", 0, "Opt") == "Put into their graveyard: Opt"
    assert sv._decision_label({**split, "to_hand": True}, "Pick", 0, "Opt") == "Put into their hand: Opt"


def test_saskia_names_the_chosen_player(monkeypatch):
    monkeypatch.setattr(sv, "name", lambda i: "Saskia the Unyielding")
    dec = {"kind": "ChooseEnterMode", "card": [7, 3]}
    assert label(dec, "Mode", 0) == "Saskia: choose your opponent"
    assert label(dec, "Mode", 1) == "Saskia: choose yourself"


def test_kynaios_and_tiro_put_a_land_or_draw():
    dec = {"kind": "LandFromHandElseDraw"}
    assert sv._decision_label(dec, "Pick", 0, "Forest") == "Put onto the battlefield (or draw): Forest"
    assert label(dec, "No", 0) == "Don't put a land: draw a card"


def test_scorched_ruins_and_explore_the_vastlands_name_their_picks():
    ruins = {"kind": "SacrificeTwoUntappedLands", "card": [3, 1], "first": None}
    assert sv._decision_label(ruins, "Pick", 0, "Forest") == "Sacrifice (for Scorched Ruins): Forest"
    explore = {"kind": "ExploreVastlands", "cards": [], "land": False, "spell": False, "next": None}
    assert sv._decision_label(explore, "Pick", 0, "Opt") == "Reveal and put into your hand: Opt"
    assert label(explore, "No", 0) == "Take nothing more (the rest go to the bottom)"


def test_azra_oddsmaker_chooses_a_creature(monkeypatch):
    monkeypatch.setattr(sv, "name", lambda i: "Azra Oddsmaker")
    dec = {"kind": "ChooseCreatureForTrigger", "source": [7, 3], "trigger": 1}
    assert sv._decision_label(dec, "Pick", 0, "Sylvan Caryatid") == "Azra Oddsmaker: choose Sylvan Caryatid"


def test_twilight_diviner_copies_one_from_a_graveyard():
    dec = {"kind": "CopyOneFromGraveyardBatch", "cards": [[4, 1], [5, 1]]}
    assert sv._decision_label(dec, "Pick", 0, "Savannah Lions") == "Create a token copy of Savannah Lions"


def test_liliana_of_the_dark_realms_minus_three_chooses_on_resolution():
    dec = {"kind": "PumpOrShrink", "card": [7, 1], "n": 6}
    assert label(dec, "Mode", 0) == "Thriving Heath gets +6/+6 until end of turn"
    assert label(dec, "Mode", 1) == "Thriving Heath gets \u22126/\u22126 until end of turn"


def test_liliana_emblem_swamp_mana_label():
    assert sv._label("TapForMana", ["Swamp"], (), 0, (3, 6, -1)) == "Tap Swamp for {B}{B}{B}{B}"
    assert sv._label("TapForMana", ["Swamp"], (), 0, (3, 2, -1)) == "Tap Swamp for {B}"


def test_treachery_untaps_lands_the_player_picks():
    dec = {"kind": "UntapLandsUpTo", "left": 5}
    assert sv._decision_label(dec, "Pick", 0, "Island") == "Untap Island"
    assert sv._decision_label(dec, "No", 0, "") == "Untap no more lands"


def test_bloodline_bidding_names_the_type():
    dec = {"kind": "ReanimateAllOfType", "options": ["Dragon", "Elf"]}
    assert label(dec, "Mode", 1) == "Return all Elf creature cards from your graveyard"


def test_spry_and_mighty_chooses_two_creatures():
    dec = {"kind": "ChooseTwoCreatures", "first": None}
    assert sv._decision_label(dec, "Pick", 0, "Llanowar Elves") == "Choose (Spry and Mighty): Llanowar Elves"


def test_abdel_adrian_exiles_permanents_the_player_picks():
    dec = {"kind": "ExileYoursUntilLeaves", "picked": []}
    assert sv._decision_label(dec, "Pick", 0, "Sol Ring") == "Exile (until it leaves the battlefield): Sol Ring"
    assert sv._decision_label(dec, "No", 0, "") == "Exile no more permanents"


def test_skrelvs_color_choice_reads_as_hexproof_and_evasion(monkeypatch):
    # Skrelv, Defector Mite reuses ProtectionColor (no new decision kind); its source names what it's for.
    monkeypatch.setattr(sv, "name", lambda i: {9: "Skrelv, Defector Mite"}.get(i, CARDS.get(i, "")))
    dec = {"kind": "ProtectionColor", "source": [5, 9]}
    assert label(dec, "Mode", 2) == "Hexproof from black, unblockable by black"
    assert label({"kind": "ProtectionColor"}, "Mode", 2) == "Protection from black"


def test_karoo_and_emeria_shepherd_lane_a(monkeypatch):
    monkeypatch.setattr(sv, "name", lambda i: {4: "Karoo", 5: "Serra Angel"}.get(i, CARDS.get(i, "")))
    karoo = {"kind": "LpAReturnUntappedOrSacrifice", "source": [9, 4], "sub": "Plains"}
    assert sv._decision_label(karoo, "Pick", 0, "Plains") == "Return Plains to your hand"
    assert sv._decision_label(karoo, "No", 0, "") == "Sacrifice Karoo instead"
    shepherd = {"kind": "LpAShepherdToBattlefield", "card": [7, 5]}
    assert label(shepherd, "Yes", 0) == "Put Serra Angel onto the battlefield"
    assert label(shepherd, "No", 0) == "Put Serra Angel into your hand"


def test_dawnbreak_reclaimer_lane_a():
    theirs = {"kind": "LpAReclaimerTheirs", "controller": 0}
    assert sv._decision_label(theirs, "Pick", 0, "Shivan Dragon") == "Choose (Dawnbreak Reclaimer): Shivan Dragon"
    yours = {"kind": "LpAReclaimerYours", "controller": 0, "theirs": None}
    assert sv._decision_label(yours, "Pick", 0, "Grizzly Bears") == "Choose (Dawnbreak Reclaimer): Grizzly Bears"
    back = {"kind": "LpAReclaimerReturn", "cards": []}
    assert label(back, "Yes", 0) == "Return the chosen cards to the battlefield"
    assert label(back, "No", 0) == "Don't return them"


def test_goad_deck_lane_o():
    ant = {"kind": "LpOPutTwoCounters", "controller": 0, "voter": 1, "next": None, "goad": True}
    assert sv._decision_label(ant, "Pick", 0, "Grizzly Bears") == "Put two +1/+1 counters on Grizzly Bears"
    assert sv._decision_label(ant, "No", 0, "") == "Don't put counters on a creature"
    gideon = {"kind": "LpOChoosePermanentForDamage"}
    assert (
        sv._decision_label(gideon, "Pick", 0, "Grizzly Bears")
        == "Deal this turn's damage to you and yours to Grizzly Bears"
    )
    dilemma = {"kind": "LpOSilenceOrSnitch", "caster": 0, "card": [3, 1]}
    assert label(dilemma, "Yes", 0) == "Choose silence (4 damage)"
    assert label(dilemma, "No", 0) == "Choose snitch (8 damage)"


def test_pact_of_the_serpent_names_the_type():
    pact = {"kind": "LpVPactCreatureType", "options": ["Elf", "Vampire"]}  # Pact of the Serpent (lane V)
    assert label(pact, "Mode", 1) == "Pact of the Serpent: choose Vampire"
    assert label(pact, "Mode", 0) == "Pact of the Serpent: choose Elf"


def test_lane_ec_pips_as_life_amounts():
    krrik = {"kind": "LpEcPipsAsLife", "phyrexian": False, "options": [0, 1, 2]}
    assert sv._decision_label(krrik, "Amount", 0, None) == "Pay every {B} pip with mana"
    assert sv._decision_label(krrik, "Amount", 1, None) == "Pay 2 life for 1 {B} pip"
    assert sv._decision_label(krrik, "Amount", 2, None) == "Pay 4 life for 2 {B} pips"
    phy = {"kind": "LpEcPipsAsLife", "phyrexian": True, "options": [0, 1]}
    assert sv._decision_label(phy, "Amount", 1, None) == "Pay 2 life for 1 Phyrexian pip"


def test_norns_annex_phyrexian_attack_tax_lane_tax(monkeypatch):
    monkeypatch.setattr(sv, "name", lambda i: {5: "Serra Angel"}.get(i, CARDS.get(i, "")))
    pip = {"kind": "LpTaxPhyrexianPip", "attacker": [7, 5], "generic": 0, "pips": 1, "left": 1, "life": 0}
    assert label(pip, "Yes", 0) == "Pay 2 life for {W/P} to attack with Serra Angel"
    assert label(pip, "No", 0) == "Pay {W} for {W/P} to attack with Serra Angel"


def test_yuffie_attach_lane_cl():
    yuffie = {"kind": "LpClAttachEquipment", "to": [7, 2]}  # Yuffie, Materia Hunter (lane CL)
    assert sv._decision_label(yuffie, "Pick", 0, "Buster Sword") == "Attach to Yuffie: Buster Sword"
    assert sv._decision_label(yuffie, "No", 0, None) == "Don't attach an Equipment"


def test_jinnie_fay_keeps_or_replaces_the_tokens():
    dec = {"kind": "LpJnTokensInstead", "n": 2}  # Jinnie Fay, Jetmir's Second (lane JN)
    assert label(dec, "Mode", 0) == "Keep the 2 tokens"
    assert label(dec, "Mode", 1) == "Create 2 2/2 green Cat tokens with haste instead"
    assert label(dec, "Mode", 2) == "Create 2 3/1 green Dog tokens with vigilance instead"
    one = {"kind": "LpJnTokensInstead", "n": 1}
    assert label(one, "Mode", 1) == "Create 1 2/2 green Cat token with haste instead"


def test_feather_lane_ns():
    feather = {"kind": "LpNsFeatherCopies", "feather": [3, 1], "chosen": [[4, 1], [5, 1]]}
    assert sv._decision_label(feather, "Pick", 0, "Grizzly Bears") == "Copy the spell (pay {2}) targeting Grizzly Bears"
    assert label(feather, "Yes", 0) == "Pay {4}: copy the spell for each chosen creature"
    assert label(feather, "No", 0) == "Don't copy the spell"


def test_miracle_lane_ns(monkeypatch):
    monkeypatch.setattr(sv, "name", lambda i: {5: "Entreat the Angels"}.get(i, CARDS.get(i, "")))
    miracle = {"kind": "LpNsMiracleReveal", "card": [7, 5]}
    assert label(miracle, "Yes", 0) == "Reveal Entreat the Angels (miracle)"
    assert label(miracle, "No", 0) == "Keep Entreat the Angels hidden"


def test_metalworker_and_battlesphere_lane_gu():
    reveal = {"kind": "LpGuRevealArtifacts", "source": [3, 1], "chosen": [[4, 1]]}  # Metalworker
    assert sv._decision_label(reveal, "Pick", 0, "Sol Ring") == "Reveal (adds {C}{C}): Sol Ring"
    assert label(reveal, "Yes", 0) == "Reveal the chosen cards"
    assert label(reveal, "No", 0) == "Reveal none"
    tap = {"kind": "LpGuTapMyr", "source": [3, 1], "chosen": []}  # Myr Battlesphere
    assert sv._decision_label(tap, "Pick", 0, "Myr") == "Tap (Myr Battlesphere): Myr"
    assert label(tap, "Yes", 0) == "Tap the chosen Myr"
    assert label(tap, "No", 0) == "Don't tap any Myr"


def test_master_transmuter_lane_gu():
    put = {"kind": "LpGuArtifactFromHand"}  # Master Transmuter
    assert sv._decision_label(put, "Pick", 0, "Myr Battlesphere") == "Put onto the battlefield: Myr Battlesphere"
    assert sv._decision_label(put, "No", 0, None) == "Put nothing onto the battlefield"


def test_vial_smasher_lane_pb():
    dec = {"kind": "LpPbPlayerOrPlaneswalker", "source": [3, 1], "player": 2, "amount": 4}
    assert sv._decision_label(dec, "Pick", 0, "Ajani Goldmane") == "Deal the damage to Ajani Goldmane"
    assert sv._decision_label(dec, "No", 0, None) == "Deal the damage to the player"


def test_choose_opponent_names_the_player_by_seat():
    """3+ seats (multiplayer lane L2): ChooseOpponent's ChoosePlayer moves name the player (seat + 1) and carry
    `player`; the attack target reads as an attack. Never offered in a 1v1 (one answer)."""
    players = [{}] * 4
    obs = {"players": players, "legal_actions": [("ChoosePlayer", 1, -1, -1), ("ChoosePlayer", 3, -1, -1)],
           "legal_cards": [[-1, -1, -1], [-1, -1, -1]], "decision": {"kind": "ChooseOpponent", "purpose": "AttackTarget"}}  # fmt: skip
    acts = sv.actions(obs, 0)
    assert [(a["label"], a["player"]) for a in acts] == [("Attack player 2", 1), ("Attack player 4", 3)]
    obs["decision"] = {"kind": "ChooseOpponent", "purpose": "TargetOpponent", "source": [5, 1]}
    assert sv.actions(obs, 0)[0]["label"] == "Thriving Heath: choose player 2"
    assert sv._pending("ChooseOpponent", 0, obs["decision"])["purpose"] == "TargetOpponent"
    assert "purpose" not in sv._pending("ChooseTarget", 0, {"kind": "X", "purpose": "y"}), "only ChooseOpponent's"


def test_multiplayer_choose_opponent_names_the_seat():
    # Combat-lite: the active player picks the one opponent to attack (seats are 0-based).
    assert label({"kind": "ChooseOpponent", "purpose": "AttackTarget"}, "ChoosePlayer", 2) == "Attack player 3"
    # An effect's "an opponent of your choice" (a gift, Baleful Mastery), with the source named.
    dec = {"kind": "ChooseOpponent", "purpose": "Opponent", "source": [7, 1]}
    assert label(dec, "ChoosePlayer", 1) == "Thriving Heath: choose player 2"
    assert label({"kind": "ChooseOpponent", "purpose": "Opponent"}, "ChoosePlayer", 0) == "Choose player 1"
    assert sv._label("ChoosePlayer", [], (3,), 0, (3, -1, -1)) == "Choose player 4"


def test_multiplayer_tempting_offer_reads_as_accept_or_decline():
    dec = {"kind": "AcceptTemptingOffer", "source": [7, 1]}
    assert label(dec, "Yes", 0) == "Accept the tempting offer (Thriving Heath)"
    assert label(dec, "No", 0) == "Decline the tempting offer (Thriving Heath)"


def test_multiplayer_attack_player_names_the_seat():
    # multi_combat: AttackPlayer(creature, seat) encodes as (creature id, seat, -1).
    assert sv._label("AttackPlayer", ["Grizzly Bears"], (), 0, (12, 2, -1)) == "Attack player 3 with Grizzly Bears"


def test_multiplayer_myriad_copy_names_the_seat():
    dec = {"kind": "MyriadCopy", "source": [7, 1], "player": 2}
    assert label(dec, "Yes", 0) == "Thriving Heath: myriad copy attacking player 3"
    assert label(dec, "No", 0) == "Thriving Heath: no copy for player 3"


def test_cultural_exchange_picks_then_stops():
    dec = {"kind": "ExchangeCreaturesPick"}
    assert sv._decision_label(dec, "Pick", 0, "Grizzly Bears") == "Exchange control of: Grizzly Bears"
    assert label(dec, "No", 0) == "Done choosing (match as many of theirs)"


def test_portal_mage_reselect_names_the_new_attack():
    # Decision::LpPaReselectAttack (lane PA): the attacker is "card"; ChoosePlayer(seat), Pick(planeswalker), No.
    dec = {"kind": "LpPaReselectAttack", "source": [9, 2], "card": [7, 1]}
    assert label(dec, "ChoosePlayer", 2) == "Thriving Heath: attack player 3 instead"
    assert sv._decision_label(dec, "Pick", 0, "Thran Portal") == "Attack instead: Thran Portal"
    assert label(dec, "No", 0) == "Thriving Heath: keep attacking as it is"


def test_lane_pb_ask():
    fury = {"kind": "LpPbAsk", "why": "FriendOrFoe", "player": 2}  # Khorvath's Fury
    assert label(fury, "Yes", 0) == "Player 3 is a friend"
    assert label(fury, "No", 0) == "Player 3 is a foe"
    vil = {"kind": "LpPbAsk", "why": "VillainousChoice", "player": 1}  # Sycorax Commander
    assert label(vil, "Yes", 0) == "Discard your hand and draw one fewer"
    assert label(vil, "No", 0) == "Take damage equal to your hand size"
    mogis = {"kind": "LpPbAsk", "why": "SacrificeOrDamage", "player": 1}
    assert sv._decision_label(mogis, "Pick", 0, "Llanowar Elves") == "Sacrifice Llanowar Elves"
    assert label(mogis, "No", 0) == "Don't sacrifice (take 2 damage)"


def test_lane_pb_assist():
    dec = {"kind": "LpPbAsk", "why": "AssistWho", "player": 0}  # Game Plan
    assert label(dec, "ChoosePlayer", 2) == "Ask player 3 to help pay (assist)"
    assert label(dec, "No", 0) == "Pay it all yourself (no assist)"


def test_lane_pb_cipher():
    dec = {"kind": "LpPbAsk", "why": "CipherOnto", "player": 0}  # Whispering Madness
    assert sv._decision_label(dec, "Pick", 0, "Llanowar Elves") == "Encode the card on Llanowar Elves"
    assert label(dec, "No", 0) == "Don't encode it (cipher)"


def test_lane_pd_votes():
    dilemma = {"kind": "LpPbAsk", "why": "VoteRedhornOrMoria", "player": 1}  # Travel Through Caradhras
    assert label(dilemma, "Yes", 0) == "Vote Redhorn Pass"
    assert label(dilemma, "No", 0) == "Vote Mines of Moria"
    secret = {"kind": "LpPbAsk", "why": "SecretVotePlayer", "player": 2}  # Círdan the Shipwright
    assert label(secret, "ChoosePlayer", 0) == "Vote for player 1"
    assert label(secret, "ChoosePlayer", 2) == "Vote for player 3"
    assist = {"kind": "LpPbAsk", "why": "AssistWho", "player": 0}
    assert label(assist, "ChoosePlayer", 2) == "Ask player 3 to help pay (assist)"


def test_lane_pc_order_of_succession_left_or_right():
    dec = {"kind": "LpPbAsk", "why": "LeftOrRight", "player": 0}  # Order of Succession
    assert label(dec, "Yes", 0) == "Left (next seat)"
    assert label(dec, "No", 0) == "Right"


def test_lane_pb_gates():
    tap = {"kind": "LpPbAsk", "why": "TapToDraw", "player": 0}  # Guild Summit
    assert sv._decision_label(tap, "Pick", 0, "Izzet Guildgate") == "Tap (draw a card): Izzet Guildgate"
    assert label(tap, "No", 0) == "Done tapping Gates"
    keene = {"kind": "LpPbAsk", "why": "KeeneGate", "player": 0}  # Nine-Fingers Keene
    assert sv._decision_label(keene, "Pick", 0, "Izzet Guildgate") == "Put onto the battlefield: Izzet Guildgate"
    assert label(keene, "No", 0) == "Put no Gate onto the battlefield"


def test_lane_pb_search_library_too():
    dec = {"kind": "LpPbAsk", "why": "SearchLibraryToo", "player": 0}  # Sanctum of All
    assert label(dec, "Yes", 0) == "Search your library and graveyard (then shuffle)"
    assert label(dec, "No", 0) == "Search only your graveyard"


def test_lane_pd_round_6_decisions():
    # Scuttlemutt: Yes or No for each color (x, WUBRG) of the creature ("card").
    dec = {"kind": "LpPdColorsOfChoice", "card": [7, 1], "x": 3}
    assert label(dec, "Yes", 0) == "Thriving Heath becomes Red"
    assert label(dec, "No", 0) == "Thriving Heath isn't Red"
    # Verdant Mastery: stage 0 the opponent's card, 1 which opponent, 2 your own.
    theirs = {"kind": "LpPdVerdantPlace", "stage": 0}
    assert sv._decision_label(theirs, "Pick", 0, "Forest") == (
        "Put onto the battlefield tapped under an opponent's control: Forest"
    )
    who = {"kind": "LpPdVerdantPlace", "stage": 1, "card": [7, 2]}
    assert label(who, "ChoosePlayer", 2) == "Give Secluded Courtyard to player 3"
    mine = {"kind": "LpPdVerdantPlace", "stage": 2}
    assert sv._decision_label(mine, "Pick", 0, "Island") == "Put onto the battlefield tapped under your control: Island"


def test_ruthless_technomancer_picks_each_artifact_to_sacrifice():
    dec = {"kind": "GrowSacrificeArtifactsForCost", "left": 2}
    assert sv._decision_label(dec, "Pick", 0, "Mind Stone") == "Sacrifice (for the cost): Mind Stone"
    assert label(dec, "No", 0) == "Don't activate it"


def test_winter_moon_picks_the_one_nonbasic_land_to_untap():
    dec = {"kind": "GrowUntapOneNonbasic"}
    assert sv._decision_label(dec, "Pick", 0, "Command Tower") == "Untap (the one nonbasic land): Command Tower"


def test_season_of_gathering_and_scavengers_talent_choices():
    ask = {"kind": "LpPbAsk", "player": 0}
    season = {**ask, "why": "GrowArtifactOrEnchantment"}
    assert label(season, "Yes", 0) == "Destroy all artifacts"
    assert label(season, "No", 0) == "Destroy all enchantments"
    onto = {**ask, "why": "GrowCounterOnto"}
    assert sv._decision_label(onto, "Pick", 0, "Grizzly Bears") == "Put a +1/+1 counter on Grizzly Bears"
    sac = {**ask, "why": "GrowTalentSacrifice"}
    assert sv._decision_label(sac, "Pick", 0, "Mind Stone") == "Sacrifice (Scavenger's Talent): Mind Stone"
    assert label(sac, "No", 0) == "Don't sacrifice (return nothing)"
    back = {**ask, "why": "GrowTalentReturn"}
    assert sv._decision_label(back, "Pick", 0, "Grizzly Bears") == "Return (with a finality counter): Grizzly Bears"


def test_pool_grow_pd_round_three():
    money = {"kind": "LpPbAsk", "why": "GrPdMoney", "player": 1}  # Master of Ceremonies
    assert label(money, "Yes", 0).startswith("Choose money")
    friends = {"kind": "LpPbAsk", "why": "GrPdFriends", "player": 1}
    assert label(friends, "No", 0).startswith("Choose secrets")
    vote = {"kind": "LpPbAsk", "why": "GrPdEvidence", "player": 0}  # Tivit
    assert label(vote, "Yes", 0) == "Vote evidence (a Clue)"
    assert label(vote, "No", 0) == "Vote bribery (a Treasure)"
    gluntch = {"kind": "LpPbAsk", "why": "GrPdGluntchDraw", "player": 0}
    assert label(gluntch, "ChoosePlayer", 2) == "Player 3 draws a card"
    elspeth = {"kind": "LpPbAsk", "why": "GrPdElspethPick", "player": 0}
    assert label(elspeth, "No", 0) == "Put nothing onto the battlefield"
    pay = {"kind": "LpPbAsk", "why": "GrPdTransmutePay", "player": 0}  # Transmute Artifact
    assert label(pay, "No", 0) == "Don't pay (it goes to the graveyard)"
    k = sv.PARAGON_CAST  # Serra Paragon
    paragon = sv._label("CastFromGraveyardAs", ["Grizzly Bears"], (k,), 0, (0, k, -1))
    assert paragon == "Cast Grizzly Bears from your graveyard (Serra Paragon)"


def test_pool_grow_round_five_picks():
    ask = {"kind": "LpPbAsk", "player": 0, "why": "G5Pick"}
    pick = lambda d, n: sv._decision_label(d, "Pick", 0, n)  # noqa: E731
    assert pick({**ask, "g5": "LibraryToBattlefield"}, "Shivan Dragon") == "Put onto the battlefield: Shivan Dragon"
    assert pick({**ask, "g5": "BounceOne"}, "Shivan Dragon") == "Return to its owner's hand: Shivan Dragon"
    assert pick({**ask, "g5": "IntuitionGive"}, "Opt") == "Give to them (the rest go to the graveyard): Opt"
    assert pick(ask, "Opt") == "Choose: Opt"
    assert label({**ask, "g5": "ShowAndTell"}, "No", 0) == "Done choosing"
    assert label({**ask, "g5": "WarOrPeace"}, "Yes", 0) == "Choose war (+3/+0)"
    assert label({**ask, "g5": "WarOrPeace"}, "No", 0) == "Choose peace (+0/+3)"
    spouts = {**ask, "g5": "TopOrBottom", "card": [7, 0]}
    assert label(spouts, "Yes", 0) == f"Put {CARDS[0]} on top of its owner's library"
    assert label(spouts, "No", 0) == f"Put {CARDS[0]} on the bottom"
    bidding = {**ask, "g5": "ChooseType", "options": ["Bear", "Dragon"]}
    assert label(bidding, "Mode", 1) == "Choose Dragon (Patriarch's Bidding)"


def test_pool_grow_pd_round_eight():
    aura = {"kind": "LpPbAsk", "why": "GrPdAttachAura", "player": 0}  # Ajani's Chosen
    assert label(aura, "Yes", 0) == "Attach the Aura to the Cat"
    keep = {"kind": "LpPbAsk", "why": "GrPdDuneblastKeep", "player": 0}  # Duneblast
    assert label(keep, "No", 0) == "Keep no creature (destroy them all)"
    karn = {"kind": "LpPbAsk", "why": "GrPdKarnExiled", "player": 0}
    assert label(karn, "No", 0) == "Put nothing into your hand"
    viv = {"kind": "LpPbAsk", "why": "GrPdVivienSacrifice", "player": 0}
    assert label(viv, "No", 0) == "Don't sacrifice (no search)"
    milled = {"kind": "LpPbAsk", "why": "GrPdVivienMilled", "player": 0}
    assert label(milled, "No", 0) == "Done (leave the rest in the graveyard)"
    k = sv.TOMB_CAST  # The Tomb of Aclazotz
    assert k != sv.PARAGON_CAST
    tomb = sv._label("CastFromGraveyardAs", ["Grizzly Bears"], (k,), 0, (0, k, -1))
    assert tomb == "Cast Grizzly Bears from your graveyard (The Tomb of Aclazotz, with a finality counter)"


def test_pool_grow_cast_ids_differ():
    # cast_ids.md: KESS 9, PARAGON 10, RIVAZ 11, TOMB 12 (bolt-core game.rs has the same numbers).
    assert (sv.PARAGON_CAST, sv.RIVAZ_CAST, sv.TOMB_CAST) == (10, 11, 12)
    k = sv.RIVAZ_CAST  # Rivaz of the Claw
    rivaz = sv._label("CastFromGraveyardAs", ["Shivan Dragon"], (k,), 0, (0, k, -1))
    assert rivaz == "Cast Shivan Dragon from your graveyard (Rivaz of the Claw)"


def test_pool_grow_pd_round_twelve():
    wave = {"kind": "LpPbAsk", "why": "GrPdKillingWave", "player": 0}  # Killing Wave
    assert label(wave, "Yes", 0) == "Pay the life (keep this creature)"
    assert label(wave, "No", 0) == "Sacrifice this creature"
    lash = {"kind": "LpPbAsk", "why": "GrPdThoughtLash", "player": 0}  # Thought Lash
    assert label(lash, "No", 0) == "Don't pay (sacrifice it, exile your library)"
    court = {"kind": "LpPbAsk", "why": "GrPdCourtDiscard", "player": 1}  # Court of Ambition
    assert label(court, "No", 1) == "Don't discard (lose the life)"
    goyf = {"kind": "LpPbAsk", "why": "GrPdBarrowMill", "player": 0}  # Barrowgoyf
    assert label(goyf, "Yes", 0) == "Mill that many cards"


def test_pool_grow_round_thirteen_picks():
    ask = {"kind": "LpPbAsk", "player": 0, "why": "G13Pick"}
    pick = lambda d, n: sv._decision_label(d, "Pick", 0, n)  # noqa: E731
    assert pick({**ask, "g13": "GraveyardToHand", "x": 7}, "Opt") == "Return to your hand: Opt"
    assert pick({**ask, "g13": "LibraryToBattlefield"}, "Grizzly Bears") == "Put onto the battlefield: Grizzly Bears"
    assert pick({**ask, "g13": "RecruitDiscard"}, "Opt") == "Discard (recruit): Opt"
    assert pick(ask, "Opt") == "Choose: Opt"
    assert label({**ask, "g13": "LibraryToHand"}, "No", 0) == "Done choosing"
    assert label({**ask, "g13": "RecruitDiscard"}, "No", 0) == "Don't discard (no token)"
    assert label({**ask, "g13": "SpelunkingLand"}, "No", 0) == "Put no land onto the battlefield"
    kindred = {**ask, "g13": "ChooseType", "options": ["Bear", "Rat", ""]}
    assert label(kindred, "Mode", 1) == "Choose Rat (Kindred Dominance)"
    assert label(kindred, "Mode", 2) == "Choose a type no creature has (Kindred Dominance)"
    plague = {**ask, "g13": "PayLife", "paid": [0, 0]}
    assert label(plague, "Mode", 3) == "Pay 3 life (Plague of Vermin)"
    assert label(plague, "Mode", 0) == "Pay no life (Plague of Vermin)"


def test_multiplayer_notion_thief_names_the_seat():
    # Decision::MaNotionThief (lane MA): ChoosePlayer(seat) picks whose Notion Thief replaces the draw.
    dec = {"kind": "MaNotionThief", "player": 0}
    assert label(dec, "ChoosePlayer", 2) == "Player 3's Notion Thief draws instead"


def test_multiplayer_myriad_attack_names_the_player_or_planeswalker():
    # Decision::MaMyriadAttack (lane MA): ChoosePlayer(seat) keeps the copy on the player, Pick(w) a planeswalker.
    dec = {"kind": "MaMyriadAttack", "source": [7, 1], "player": 2}
    assert label(dec, "ChoosePlayer", 2) == "Thriving Heath: the myriad copy attacks player 3"
    assert sv._decision_label(dec, "Pick", 0, "Ajani Goldmane") == "The myriad copy attacks Ajani Goldmane"


def test_the_legend_rule_names_the_legend_you_keep():
    keep = {"kind": "LpPbAsk", "player": 0, "why": "W4Legend"}
    assert (
        sv._decision_label(keep, "Pick", 0, "Isshin, Two Heavens as One")
        == "Keep (legend rule): Isshin, Two Heavens as One"
    )


def test_looked_at_piles_say_face_up_and_face_down():
    split = {"kind": "SplitPiles", "card": [7, 1], "a": [], "face_down": True}
    assert label(split, "Yes", 0) == "Put Thriving Heath in the face-up pile"
    assert label(split, "No", 0) == "Put Thriving Heath in the face-down pile"
    choose = {"kind": "ChoosePile", "a": [], "b_count": 2, "face_down": True}
    assert label(choose, "Yes", 0) == "Choose the face-up pile"
    assert label(choose, "No", 0) == "Choose the face-down pile"
    revealed = {"kind": "ChoosePile", "a": [], "b": [], "face_down": False}
    assert label(revealed, "Yes", 0) == "Choose pile A"
