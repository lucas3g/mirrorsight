//! Ponta a ponta: texto real do jogo → parser → avaliação com a base de conhecimento embutida.

use mirrorsight_domain::evaluation::mods::ModStatus;
use mirrorsight_domain::evaluation::{compare_items, evaluate_item, BuildProfile, Confidence, GameKnowledge, Verdict};
use mirrorsight_domain::item::Item;
use mirrorsight_domain::ports::ItemParser;
use mirrorsight_domain::GameVersion;
use mirrorsight_gamedata::EmbeddedKnowledge;
use mirrorsight_parser::ClipboardItemParser;

fn parse_text(text: &str) -> Item {
    ClipboardItemParser::default().parse(GameVersion::Poe1, text).unwrap_or_else(|e| panic!("{e}"))
}

fn fixture(name: &str) -> Item {
    let path = format!("{}/../parser/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    parse_text(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
}

#[test]
fn unique_advanced_copy_uses_game_ranges() {
    let k = EmbeddedKnowledge::poe1();
    let item = fixture("poe1_unique_belt_advanced.txt");
    let q = evaluate_item(&item, k);
    let found = q.unique.as_ref().expect("único");
    assert!(found.found, "{found:?}");
    assert_eq!(found.variable_mods, 5, "{:#?}", q.mods);
    // "When you Kill a Rare monster…" pode nem casar com um stat da trade (fica em unknown_lines).
    assert!(found.fixed_mods <= 1);
    assert!(q.mods.iter().all(|m| !m.range_mismatch), "{:#?}", q.mods);
    let str_mod = q.mods.iter().find(|m| m.text.contains("Strength")).expect("força");
    assert_eq!(str_mod.status, ModStatus::Exact);
    assert_eq!((str_mod.min, str_mod.max), (Some(40.0), Some(55.0)));
    assert_eq!(q.confidence, Confidence::High);
    assert!(q.score.is_some_and(|s| s > 40.0 && s < 100.0), "{:?}", q.score);
}

#[test]
fn unique_plain_copy_gets_ranges_from_database() {
    let k = EmbeddedKnowledge::poe1();
    let item = fixture("poe1_unique_helmet.txt");
    let q = evaluate_item(&item, k);
    assert!(q.unique.as_ref().is_some_and(|u| u.found), "{:?}", q.unique);
    let res = q.mods.iter().find(|m| m.text.contains("Elemental Resistances")).expect("res");
    // Goldrim: +(30-40)% to all Elemental Resistances no snapshot atual.
    assert_eq!(res.status, ModStatus::FromDatabase, "{res:#?}");
    assert!(res.quality.is_some());
}

#[test]
fn rare_advanced_copy_has_tiers_and_crafting() {
    let k = EmbeddedKnowledge::poe1();
    let item = fixture("poe1_rare_gloves_advanced.txt");
    let q = evaluate_item(&item, k);
    let crafting = q.crafting.as_ref().expect("crafting");
    assert_eq!(crafting.crafted, 1);
    assert!(item.flags.fractured);
    assert!(q.mods.iter().filter(|m| m.tier.is_some()).count() >= 5);
    assert!(q.score.is_some());
}

#[test]
fn rare_upgrade_against_itself_is_equivalent() {
    let k = EmbeddedKnowledge::poe1();
    let item = fixture("poe1_rare_gloves_advanced.txt");
    let profile = BuildProfile::generic(k.rules());
    assert_eq!(compare_items(&item, &item, &profile, k).verdict, Verdict::Equivalent);
}

// ------------------------------------------------------------------ PoE2

fn poe2(text: &str) -> Item {
    ClipboardItemParser::default().parse(GameVersion::Poe2, text).unwrap_or_else(|e| panic!("{e}"))
}

const STAFF: &str = "Item Class: Quarterstaves\nRarity: Rare\nBlight Bane\nStriking Quarterstaff\n--------\n\
    Physical Damage: 100-160\nCritical Hit Chance: 10.00%\nAttacks per Second: 1.40\n--------\nItem Level: 79\n--------\n";

#[test]
fn poe2_rare_gets_tiers_and_a_score() {
    let item = poe2(&format!("{STAFF}+28 to Dexterity\n20% increased Attack Speed\n18% increased Physical Damage (rune)\n"));
    let q = evaluate_item(&item, EmbeddedKnowledge::poe2());
    let by = |text: &str| q.mods.iter().find(|m| m.text.contains(text)).unwrap_or_else(|| panic!("{text}: {:#?}", q.mods));
    for text in ["Dexterity", "Attack Speed"] {
        let m = by(text);
        assert_eq!(m.status, ModStatus::FromDatabase, "{m:#?}");
        assert!(m.tier.is_some() && m.tier_count.is_some_and(|c| c > 3), "{m:#?}");
    }
    // A runa é trocável: aparece, mas não entra na nota.
    assert_eq!(by("Physical Damage").quality, None);
    assert!(q.score.is_some());
}

#[test]
fn poe2_better_and_worse_listings() {
    let k = EmbeddedKnowledge::poe2();
    let build = BuildProfile::generic(k.rules());
    let mine = poe2(&format!("{STAFF}20% increased Attack Speed\n+20 to Dexterity\n"));
    let better = poe2(&format!("{STAFF}25% increased Attack Speed\n+30 to Dexterity\n"));
    assert_eq!(compare_items(&mine, &better, &build, k).verdict, Verdict::Better);
    assert_eq!(compare_items(&better, &mine, &build, k).verdict, Verdict::Worse);
    assert_eq!(compare_items(&mine, &mine, &build, k).verdict, Verdict::Equivalent);
}

#[test]
fn poe2_unique_is_rated_by_its_own_ranges() {
    let item = poe2(
        "Item Class: Quarterstaves\nRarity: Unique\nThe Blood Thorn\nWrapped Quarterstaff\n--------\nItem Level: 20\n--------\n\
         Adds 10 to 17 Physical Damage\n+12 to Strength\n",
    );
    let q = evaluate_item(&item, EmbeddedKnowledge::poe2());
    assert!(q.unique.as_ref().is_some_and(|u| u.found && u.variable_mods == 2), "{q:#?}");
    assert!(q.score.is_some_and(|s| s > 0.0 && s < 100.0));
}

#[test]
fn poe2_corruption_enchant_is_rated_by_the_corrupted_range() {
    let text = "Item Class: Gloves\nRarity: Rare\nDoom Grip\nStocky Mitts\n--------\nItem Level: 70\n--------\n\
        20% increased Armour (enchant)\n--------\n+80 to maximum Life\n--------\nCorrupted\n";
    let q = evaluate_item(&poe2(text), EmbeddedKnowledge::poe2());
    let enchant = q.mods.iter().find(|m| m.text.contains("Armour")).expect("encantamento");
    assert_eq!((enchant.min, enchant.max), (Some(15.0), Some(25.0)), "{enchant:#?}");
}
