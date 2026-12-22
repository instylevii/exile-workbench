use workbench_core::{parse_build, report, ModifierKind, Rarity, Resistance, Verdict};

const BUILD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
<Build level="82" className="Duelist" ascendClassName="Master at Arms">
  <PlayerStat stat="FireResist" value="75"/><PlayerStat stat="FireResistOverCap" value="4"/>
  <PlayerStat stat="ChaosResist" value="19"/><PlayerStat stat="ChaosResistOverCap" value="0"/>
</Build>
<Items activeItemSet="2">
<Item id="1">
Rarity: RARE
Carrion Span
Flexile Sabatons
Armour: 180
Evasion: 163
Prefix: {range:0.421053}LocalIncreasedLife
Item Level: 82
Implicits: 1
{enchant}{rune}+18% to Fire Resistance
{tags:resource,life}{prefix}{fractured}{range:0.421053}+(140-159) to maximum Life
{tags:speed}{prefix}30% increased Movement Speed
{tags:cold}{suffix}{range:0.75}+(36-40)% to Cold Resistance
{tags:armour}{prefix}+50 to Armour
{variant:2}+99% to Chaos Resistance
{suffix}{range:0.222222}Leeches (9-9.9)% of Physical Damage as Life
Corrupted
<ModRange range="0.5" id="1"/></Item>
<Item id="2">
Rarity: RARE
Loath Clasp
Lunar Amulet
Catalyst: Tul's
CatalystQuality: 11
Implicits: 0
{tags:cold_resistance,cold,resistance}{suffix}{range:0.75}+(26-30)% to Cold Resistance
{tags:lightning,resistance}{suffix}{range:1}+(26-30)% to Lightning Resistance
</Item>
<ItemSet id="1"><Slot name="Boots" itemId="2"/></ItemSet>
<ItemSet id="2"><Slot name="Boots" itemId="1"/><Slot name="Amulet" itemId="2"/><Slot name="Ring 1" itemId="0"/><Slot name="Weapon 1 Swap" itemId="1"/></ItemSet>
</Items>
</PathOfBuilding2>"#;

#[test]
fn reads_character_and_totals_before_the_cap() {
    let build = parse_build(BUILD).unwrap();
    assert_eq!(
        (build.level.as_str(), build.class.as_str()),
        ("82", "Master at Arms")
    );
    assert_eq!(build.resistances.fire, Resistance::Total(79.0));
    assert_eq!(build.resistances.chaos, Resistance::Total(19.0));
    assert_eq!(build.resistances.cold, Resistance::Unknown);
}

#[test]
fn reads_the_active_item_set() {
    let build = parse_build(BUILD).unwrap();
    let slots: Vec<_> = build.gear.iter().map(|(slot, _)| *slot).collect();
    assert_eq!(slots, ["boots", "amulet"]);
}

#[test]
fn resolves_rolls() {
    let build = parse_build(BUILD).unwrap();
    let boots = build.item("boots").unwrap();
    assert_eq!(boots.name, "Carrion Span, Flexile Sabatons");
    assert_eq!(boots.stat("Life"), Some(148.0));
    assert_eq!(boots.stat("Cold res"), Some(39.0));
    assert_eq!(boots.stat("Fire res"), Some(18.0));
    assert_eq!(boots.stat("Movement speed"), Some(30.0));
    assert_eq!(
        boots.stat("Armour"),
        Some(180.0),
        "local armour counted once"
    );
    assert_eq!(boots.stat("Chaos res"), None, "unselected variant");
    assert_eq!(boots.other, ["Leeches 9.2% of Physical Damage as Life"]);
}

#[test]
fn applies_catalyst_quality_to_matching_modifiers() {
    let build = parse_build(BUILD).unwrap();
    let amulet = build.item("amulet").unwrap();
    assert_eq!(amulet.stat("Cold res"), Some(32.0)); // 29 * 1.11
    assert_eq!(amulet.stat("Lightning res"), Some(30.0));
}

#[test]
fn matches_the_same_item_copied_from_the_game() {
    let copied = "Item Class: Boots\nRarity: Rare\nCarrion Span\nFlexile Sabatons\n--------\nArmour: 180 (augmented)\nEvasion Rating: 163 (augmented)\n--------\nItem Level: 82\n--------\n+18% to Fire Resistance (rune)\n--------\n+148 to maximum Life (fractured)\n30% increased Movement Speed\n+39% to Cold Resistance\n+50 to Armour\nLeeches 9.2% of Physical Damage as Life\n--------\nCorrupted";
    let build = parse_build(BUILD).unwrap();
    let r = report(copied, &build.resistances, |slot| build.item(slot).cloned()).unwrap();
    assert_eq!(r.verdict, Verdict::NoChange, "{:?}", r.comparisons);
}

#[test]
fn rejects_other_files() {
    let poe1 = parse_build("<PathOfBuilding/>").unwrap_err();
    assert!(poe1.contains("Path of Exile 1"));
    assert!(parse_build("half a file <").is_err());
}

/// Checks real builds: set POB_BUILDS to a folder, then run `npm test -- -- --ignored --nocapture`.
#[test]
#[ignore]
fn reads_local_builds() {
    let mut folders = vec![std::path::PathBuf::from(
        std::env::var("POB_BUILDS").unwrap(),
    )];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "xml") {
                let build = parse_build(&std::fs::read_to_string(&path).unwrap())
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                for (slot, item) in &build.gear {
                    let affix = |k| matches!(k, ModifierKind::Prefix | ModifierKind::Suffix);
                    for m in item.mods.iter().filter(|m| affix(m.kind)) {
                        match m.tier.zip(m.tiers) {
                            Some((tier, tiers)) => println!("  {slot}: T{tier}/{tiers} {}", m.text),
                            None => println!("  {slot}: NO TIER {} ({})", m.text, item.name),
                        }
                    }
                }
                println!(
                    "{}: level {} {}, {:?}",
                    path.file_name().unwrap().to_string_lossy(),
                    build.level,
                    build.class,
                    build.resistances
                );
                for (slot, item) in &build.gear {
                    println!("  {slot}: {} {:?}", item.name, item.stats);
                    for text in &item.other {
                        assert!(!text.starts_with('{'), "unread flag: {text}");
                    }
                }
            }
        }
    }
}

#[test]
fn works_out_modifier_tiers() {
    let xml = r#"<PathOfBuilding2><Build level="82" className="Duelist"/><Items>
<Item id="1">
Rarity: RARE
Test Guardian
Warlord Cuirass
Prefix: {range:0.421}IncreasedLife11
Prefix: {range:0,1}LocalIncreasedArmourAndLife6
Suffix: {fractured}{range:1}ChaosResist4
Suffix: None
Implicits: 2
{enchant}{rune}+18% to Fire Resistance
{range:1}+(15-25)% of Armour also applies to Elemental Damage
{prefix}{range:0}(39-42)% increased Armour
{prefix}{range:0.421053}+(180-199) to maximum Life
{prefix}{range:1}+(42-49) to maximum Life
{suffix}+18% to Cold Resistance
{suffix}{fractured}{range:1}+(16-19)% to Chaos Resistance
</Item>
<Item id="2">
Rarity: RARE
Test Loop
Ruby Ring
Prefix: {range:0.158}IncreasedLife4
Prefix: {range:0,1}AddedPhysicalDamage2
Implicits: 0
{prefix}Adds 2 to 6 Physical Damage to Attacks
{prefix}{range:0.157895}+(40-59) to maximum Life
{suffix}{range:1}+(26-30)% to Cold Resistance
</Item>
<ItemSet id="1"><Slot name="Body Armour" itemId="1"/><Slot name="Ring 1" itemId="2"/></ItemSet>
</Items></PathOfBuilding2>"#;
    let build = parse_build(xml).unwrap();
    let tiers = |slot: &str| -> Vec<_> {
        let mods = &build.item(slot).unwrap().mods;
        mods.iter()
            .map(|m| (m.text.as_str(), m.kind, m.tier.zip(m.tiers)))
            .collect()
    };
    use ModifierKind::*;
    assert_eq!(
        tiers("body-armour"),
        [
            ("+18% to Fire Resistance", Rune, None),
            (
                "+25% of Armour also applies to Elemental Damage",
                Implicit,
                None
            ),
            ("39% increased Armour", Prefix, Some((1, 6))),
            ("+49 to maximum Life", Prefix, Some((1, 6))),
            ("+188 to maximum Life", Prefix, Some((3, 13))),
            ("+19% to Chaos Resistance", Suffix, Some((3, 6))), // fractured
            ("+18% to Cold Resistance", Suffix, Some((6, 8))),
        ]
    );
    let mods = &build.item("body-armour").unwrap().mods;
    assert_eq!(mods[2].part, mods[3].part, "one modifier with two lines");
    assert_ne!(mods[3].part, mods[4].part);
    let ranged: Vec<_> = mods.iter().map(|m| m.ranged.as_deref()).collect();
    assert_eq!(ranged[0], None, "doesn't roll");
    assert_eq!(ranged[4], Some("+188(180-199) to maximum Life"));
    assert_eq!(
        ranged[6],
        Some("+18(16-20)% to Cold Resistance"),
        "from the tier"
    );

    // Rings can't have the best life tiers, so the same modifier ranks higher on them.
    let ring = tiers("ring-1");
    assert_eq!(ring[0].1, Prefix);
    assert!(ring[0].2.is_some(), "text without its range");
    assert_eq!(ring[1], ("+43 to maximum Life", Prefix, Some((5, 8))));
    assert_eq!(ring[2].2, Some((4, 8)), "from its roll");
}

#[test]
fn shows_rarity_quality_and_scaled_ranges() {
    let xml = r#"<PathOfBuilding2><Build level="82" className="Duelist"/><Items>
<Item id="1">
Rarity: UNIQUE
Blood Price
Fierce Greathelm
Armour: 593
Item Level: 81
Quality: 20
Implicits: 1
{enchant}{rune}+18% to Fire Resistance
{prefix}{range:0.5}+(180-220) to maximum Life
Extra blood
</Item>
<ItemSet id="1"><Slot name="Helmet" itemId="1"/></ItemSet>
</Items></PathOfBuilding2>"#;
    let build = parse_build(xml).unwrap();
    let helmet = build.item("helmet").unwrap();
    assert_eq!(helmet.rarity, Rarity::Unique);
    let shown: Vec<_> = helmet
        .properties
        .iter()
        .map(|(n, v)| (n.as_str(), v.as_str()))
        .collect();
    assert_eq!(
        shown,
        [("Item Level", "81"), ("Quality", "+20%"), ("Armour", "593")]
    );
    assert_eq!(helmet.stat("Quality"), None, "not scored");
    let mods = &helmet.mods;
    assert_eq!(mods[1].kind, ModifierKind::Unique);
    assert_eq!(mods[1].tier, None);
    assert_eq!(
        mods[1].ranged.as_deref(),
        Some("+200(180-220) to maximum Life")
    );

    let build = parse_build(BUILD).unwrap();
    let amulet = build.item("amulet").unwrap();
    let catalyst = ("Quality (Tul's Catalyst)".to_string(), "+11%".to_string());
    assert!(amulet.properties.contains(&catalyst));
    // 26-30 with 11% quality.
    let cold = amulet.mods.iter().find(|m| m.text.contains("Cold"));
    assert_eq!(
        cold.unwrap().ranged.as_deref(),
        Some("+32(28-33)% to Cold Resistance")
    );
}

#[test]
fn reads_flasks_and_charms() {
    let xml = r#"<PathOfBuilding2><Build level="82" className="Duelist"/><Items>
<Item id="1">
Rarity: MAGIC
Bubbling Ultimate Life Flask of the Plentiful
Suffix: {range:0.286}FlaskExtraCharges3_
Quality: 20
Implicits: 0
{tags:flask}{suffix}{range:0.285714}(39-46)% increased maximum Charges
</Item>
<Item id="2">
Rarity: MAGIC
Dawnlit Thawing Charm of the Doctor
Prefix: {range:0.465}CharmGuardWhileActive2
Implicits: 1
Used when you become Frozen
{tags:charm}{prefix}{range:0.465116}Also grants (85-128) Guard
</Item>
<ItemSet id="1"><Slot name="Flask 1" itemId="1"/><Slot name="Flask 2" itemId="0"/><Slot name="Charm 3" itemId="2"/></ItemSet>
</Items></PathOfBuilding2>"#;
    let build = parse_build(xml).unwrap();
    let slots: Vec<_> = build.gear.iter().map(|(slot, _)| *slot).collect();
    assert_eq!(slots, ["flask-1", "charm-3"]);
    let flask = &build.item("flask-1").unwrap().mods[0];
    assert_eq!(flask.text, "41% increased maximum Charges");
    assert!(flask.tier.is_some());
    let charm = &build.item("charm-3").unwrap().mods;
    assert_eq!(charm[0].kind, ModifierKind::Implicit);
    assert_eq!(charm[1].text, "Also grants 105 Guard");
    assert!(charm[1].tier.is_some());
}

/// Every view of an item gets the same details, wherever it comes from.
#[test]
fn copied_and_imported_items_show_sockets_and_marks() {
    let copied = "Item Class: Boots\nRarity: Rare\nCarrion Span\nFlexile Sabatons\n--------\nArmour: 180\n--------\nSockets: S S \n--------\nItem Level: 82\n--------\n+148 to maximum Life\n--------\nCorrupted";
    let found = report(copied, &Default::default(), |_| None).unwrap();
    assert_eq!(found.marks, ["Corrupted"]);
    let sockets = ("Sockets".to_string(), "2".to_string());
    assert_eq!(found.properties.last(), Some(&sockets));

    let build = BUILD.replace("Item Level: 82", "Item Level: 82\nSockets: S S");
    let build = parse_build(&build).unwrap();
    let boots = build.item("boots").unwrap();
    assert_eq!(boots.extras.marks, ["Corrupted"]);
    assert_eq!(boots.properties.last(), Some(&sockets));
}
