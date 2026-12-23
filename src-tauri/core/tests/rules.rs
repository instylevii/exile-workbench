use workbench_core::{parse_item, report, Kind, Report, Resistances, Verdict};

const CHARACTER: &str = "| Fire res | Capped |\n| Cold res | 75% (100%) |\n| Lightning res | 80% |\n| **Chaos res** | **4% ⚠** |";
const BASE: [&str; 3] = [
    "+25% to Cold Resistance",
    "+4% to Chaos Resistance",
    "+5 to Strength and Dexterity",
];

fn ring(mods: &[&str]) -> String {
    format!(
        "Item Class: Rings\r\nRarity: Rare\r\nTest Loop\r\nSapphire Ring\r\n--------\r\nRequirements:\r\nLevel: 40\r\n--------\r\nItem Level: 75\r\n--------\r\n{}",
        mods.join("\r\n")
    )
}

fn equipped_ring() -> String {
    ring(&[
        "+25% to Cold Resistance (implicit)",
        "--------",
        "+38(30-40) to maximum Life",
        "+4% to Chaos Resistance",
        "+10% to all Elemental Resistances",
        "{ Prefix Modifier \"x\" }",
        "+5 to Strength and Dexterity",
    ])
}

fn check(text: &str) -> Report {
    let resistances = Resistances::from_markdown(CHARACTER);
    report(text, &resistances, |slot| match slot {
        "ring-1" => Some(parse_item(&equipped_ring()).unwrap()),
        _ => None,
    })
    .unwrap()
}

fn with_base(extra: &[&str]) -> Report {
    check(&ring(&[&BASE[..], extra].concat()))
}

#[test]
fn parses_modifiers() {
    let item = parse_item(&equipped_ring()).unwrap();
    assert_eq!(item.stat("Cold res"), Some(35.0));
    assert_eq!(item.stat("Life"), Some(38.0));
    assert_eq!(item.stat("Dexterity"), Some(5.0));
    assert!(item.other.is_empty(), "{:?}", item.other);
}

#[test]
fn ignores_text_that_is_not_an_item() {
    assert!(parse_item("hello").is_none());
}

#[test]
fn reads_files_saved_with_a_byte_order_mark() {
    assert!(parse_item(&format!("\u{feff}{}", equipped_ring())).is_some());
}

#[test]
fn nothing_saved_for_slot() {
    let r = report(&equipped_ring(), &Resistances::default(), |_| None).unwrap();
    assert_eq!(r.verdict, Verdict::NothingToCompare);
}

#[test]
fn same_item_is_no_change() {
    assert_eq!(check(&equipped_ring()).verdict, Verdict::NoChange);
}

#[test]
fn losing_chaos_resistance_is_risky() {
    let r = check(&ring(&[
        "+80 to maximum Life",
        "+10% to all Elemental Resistances",
        "+5 to Strength and Dexterity",
    ]));
    assert_eq!(r.verdict, Verdict::Risky);
    let changes: Vec<_> = r.comparisons[0]
        .changes
        .iter()
        .map(|c| (c.stat.as_str(), c.amount.as_str(), c.note.as_str(), c.kind))
        .collect();
    assert_eq!(
        changes[..2],
        [
            ("Chaos Resistance", "-4%", "4% → 0%", Kind::Warn),
            ("Cold Resistance", "-25%", "100% → 75%, capped", Kind::Muted),
        ]
    );
}

#[test]
fn a_risky_item_says_why() {
    let totals =
        "| Fire res | 79% |\n| Cold res | Capped |\n| Lightning res | 111% |\n| Chaos res | 19% |";
    let old = ring(&[
        "+50% to Fire Resistance",
        "+7% to Cold Resistance",
        "+42% to Lightning Resistance",
        "+19% to Chaos Resistance",
    ]);
    let reasons = |totals: &str| {
        let new = ring(&["+40 to maximum Life"]);
        let resistances = Resistances::from_markdown(totals);
        let r = report(&new, &resistances, |slot| {
            (slot == "ring-1").then(|| parse_item(&old).unwrap())
        })
        .unwrap();
        // The loss has its own row, so there is no second warning.
        assert!(r.lines.is_empty());
        r.comparisons[0].reasons.clone()
    };
    assert_eq!(
        reasons(totals),
        [
            "Lowers Chaos Resistance to 0%",
            "Uncaps Fire and Lightning Resistance",
            "May uncap Cold Resistance"
        ]
    );
    // It wasn't capped before.
    assert!(reasons(&totals.replace("79%", "60%")).contains(&"Lowers Fire Resistance".to_string()));
}

#[test]
fn elemental_losses_that_may_uncap_are_risky() {
    // Fire is only known as "Capped"; lightning would go from 80% to 70%.
    let life = "+38 to maximum Life";
    assert_eq!(
        with_base(&[
            life,
            "+10% to Cold Resistance",
            "+10% to Lightning Resistance"
        ])
        .verdict,
        Verdict::Risky
    );
    assert_eq!(
        with_base(&[life, "+10% to Cold Resistance", "+10% to Fire Resistance"]).verdict,
        Verdict::Risky
    );
}

#[test]
fn gains_and_losses() {
    let all = "+10% to all Elemental Resistances";
    assert_eq!(
        with_base(&["+60 to maximum Life", all]).verdict,
        Verdict::Upgrade
    );
    assert_eq!(
        with_base(&["+20 to maximum Life", all]).verdict,
        Verdict::Skip
    );
    assert_eq!(
        with_base(&["+20 to maximum Life", all, "+9 to Spirit"]).verdict,
        Verdict::Sidegrade
    );
}

#[test]
fn weapon_dps() {
    let sword = "Item Class: One Hand Swords\nRarity: Magic\nTest Sword\n--------\nPhysical Damage: 100-200 (augmented)\nAttacks per Second: 1.50 (augmented)\n--------\nItem Level: 70";
    let item = parse_item(sword).unwrap();
    assert_eq!(item.stat("DPS"), Some(225.0));
    assert_eq!(item.slots, ["weapon-1", "weapon-2"]);
}

#[test]
fn local_armour_is_not_counted_twice() {
    let chest = "Item Class: Body Armours\nRarity: Rare\nTest\nPlate\n--------\nArmour: 1,200 (augmented)\n--------\nItem Level: 70\n--------\n+100 to Armour";
    assert_eq!(parse_item(chest).unwrap().stat("Armour"), Some(1200.0));
}

#[test]
fn chaos_map_modifier_is_flagged() {
    let map = "Item Class: Waystones\nRarity: Rare\nTest\nWaystone (Tier 10)\n--------\nItem Level: 75\n--------\n10% increased Rarity of Items found\nMonsters deal 20% of Damage as Extra Chaos";
    let r = check(map);
    assert_eq!(r.verdict, Verdict::Risky);
    assert!(r.lines[0].text.contains("Chaos"));
}

#[test]
fn lists_unscored_modifiers_that_would_be_lost() {
    let rarity = "10% increased Rarity of Items found";
    let old = ring(&[rarity, "+38 to maximum Life"]);
    let r = report(
        &equipped_ring(),
        &Resistances::default(),
        |slot| match slot {
            "ring-2" => parse_item(&old),
            _ => None,
        },
    )
    .unwrap();
    assert_eq!(r.comparisons[0].slot, "ring-2");
    assert_eq!(r.comparisons[0].lost, [rarity]);
    assert_eq!(r.mods.len(), 5);
}

#[test]
fn reads_tiers_from_an_advanced_copy() {
    let ring = |mods: &str| {
        let text = format!("Item Class: Rings\nRarity: Rare\nTest Loop\nRuby Ring\n--------\nItem Level: 77\n--------\n{mods}");
        workbench_core::parse_item(&text).unwrap()
    };
    use workbench_core::ModifierKind::*;
    let advanced = ring(
        "{ Implicit Modifier — Fire }\n+30(20-30)% to Fire Resistance (implicit)\n--------\n\
         { Prefix Modifier \"Stalwart\" (Tier: 5) — Life }\n+43(40-59) to maximum Life\n\
         { Suffix Modifier \"of the Prefix\" (Tier: 4) }\n+26(26-30)% to Cold Resistance",
    );
    let found: Vec<_> = advanced
        .mods
        .iter()
        .map(|m| (m.text.as_str(), m.kind, m.tier))
        .collect();
    assert_eq!(
        found,
        [
            ("+30% to Fire Resistance", Implicit, None),
            ("+43 to maximum Life", Prefix, Some(5)),
            ("+26% to Cold Resistance", Suffix, Some(4)),
        ]
    );

    let mut plain =
        ring("+30% to Fire Resistance (implicit)\n--------\n+43 to maximum Life\n+27% to Cold Resistance");
    assert_eq!(plain.mods[0].kind, Implicit);
    plain.mods.iter_mut().for_each(|m| m.tier = None);
    plain.copy_tiers(&advanced);
    assert_eq!(plain.mods[1].tier, Some(5));
    assert_eq!(plain.mods[2].tier, None, "a different roll");
}

#[test]
fn works_out_tiers_from_rolls_only_when_certain() {
    let tiers = |rarity: &str, base: &str, extra: &str, mods: &str| -> Vec<_> {
        let text = format!("Item Class: Rings\nRarity: {rarity}\nTest\n{base}\n--------\n{extra}\n--------\nItem Level: 77\n--------\n{mods}");
        let item = workbench_core::parse_item(&text).unwrap();
        item.mods.iter().map(|m| m.tier.zip(m.tiers)).collect()
    };
    let life = "+188 to maximum Life";
    let both = "+188 to maximum Life\n39% increased Armour";
    let body = "Warlord Cuirass";
    assert_eq!(tiers("Rare", body, "", life), [Some((3, 13))]);
    // A single modifier can give both of these, so the life could be two added together.
    assert_eq!(tiers("Rare", body, "", both), [None, None]);
    assert_eq!(tiers("Unique", body, "", life), [None]);
    let quality = "Quality (Life Modifiers): +20% (augmented)";
    assert_eq!(
        tiers("Rare", "Ruby Ring", quality, "+43 to maximum Life"),
        [None]
    );
    assert_eq!(
        tiers("Rare", "Ruby Ring", "", "+43 to maximum Life"),
        [Some((5, 8))]
    );
    assert_eq!(
        tiers("Rare", "Ruby Ring", "", "+900 to maximum Life"),
        [None]
    );
}

#[test]
fn lists_an_advanced_copy_in_the_games_order() {
    let text = "Item Class: Body Armours\nRarity: Rare\nTest Guardian\nWarlord Cuirass\n--------\nQuality: +20% (augmented)\nArmour: 1042 (augmented)\n--------\nItem Level: 82\n--------\n{ Suffix Modifier \"of the Penguin\" (Tier: 6) }\n+18(16-20)% to Cold Resistance\n{ Prefix Modifier \"Crocodile's\" (Tier: 1) }\n39(39-42)% increased Armour\n+49(42-49) to maximum Life\n{ Fractured Prefix Modifier \"Duchess'\" }\n+53(51-53) to Spirit\n{ Implicit Modifier }\n+25(15-25)% of Armour also applies to Elemental Damage";
    let item = parse_item(text).unwrap();
    let shown: Vec<_> = item.mods.iter().map(|m| m.ranged.as_deref()).collect();
    assert_eq!(
        shown,
        [
            Some("+25(15-25)% of Armour also applies to Elemental Damage"),
            Some("+53(51-53) to Spirit"),
            Some("39(39-42)% increased Armour"),
            Some("+49(42-49) to maximum Life"),
            Some("+18(16-20)% to Cold Resistance"),
        ]
    );
    assert!(item.mods[1].fractured);
    assert_eq!(item.mods[2].part, item.mods[3].part);
    let first: Vec<_> = item.properties.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(first, ["Item Level", "Quality", "Armour"]);

    let unique = parse_item("Item Class: Helmets\nRarity: Unique\nBlood Price\nFierce Greathelm\n--------\nItem Level: 81\n--------\n{ Unique Modifier }\n+200(180-220) to maximum Life\n{ Unique Modifier }\nBlood Magic — Unscalable Value\n--------\nFlavour").unwrap();
    assert_eq!(unique.mods[0].kind, workbench_core::ModifierKind::Unique);
    assert_eq!(unique.mods[1].text, "Blood Magic");
}
