use workbench_core::{parse_item, report, Baseline, Report, Resistances, Verdict};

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
        "ring-1" => Baseline::Item(parse_item(&equipped_ring()).unwrap()),
        _ => Baseline::Empty,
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
    let r = report(&equipped_ring(), &Resistances::default(), |_| {
        Baseline::Empty
    })
    .unwrap();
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
    let text: Vec<_> = r.lines.iter().map(|l| l.text.as_str()).collect();
    assert!(text.contains(&"⚠ Chaos res: 4% → 0%"), "{text:?}");
    assert!(
        text.contains(&"Cold res: 100% → 75% (still capped)"),
        "{text:?}"
    );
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
