use workbench_core::{parse_build, report, Baseline, Resistance, Resistances, Verdict};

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
    let r = report(copied, &build.resistances, |slot| {
        build
            .item(slot)
            .map_or(Baseline::Empty, |i| Baseline::Item(i.clone()))
    })
    .unwrap();
    assert_eq!(r.verdict, Verdict::NoChange, "{:?}", r.lines);
}

#[test]
fn a_weapon_without_known_damage_is_never_an_upgrade() {
    let sword = "Item Class: One Hand Swords\nRarity: Magic\nTest Sword\n--------\nPhysical Damage: 100-200\nAttacks per Second: 1.50\n--------\nItem Level: 70";
    let r = report(sword, &Resistances::default(), |_| {
        Baseline::Unavailable("copy your weapon first".into())
    })
    .unwrap();
    assert_eq!(r.verdict, Verdict::NothingToCompare);
    assert!(r.lines.iter().any(|l| l.text == "copy your weapon first"));
}

#[test]
fn rejects_other_files() {
    assert!(parse_build("<PathOfBuilding/>").is_err());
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
