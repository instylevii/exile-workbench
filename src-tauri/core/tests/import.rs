//! Imported builds: codes, links, weapon damage and items equipped afterwards.

use base64::engine::general_purpose::URL_SAFE;
use base64::Engine;
use miniz_oxide::deflate::compress_to_vec_zlib;
use workbench_core::{
    decode_code, link_address, parse_build, parse_item, report, Item, Resistance, Verdict,
};

const BUILD: &str = r#"<PathOfBuilding2><Build level="82" className="Duelist">
<PlayerStat stat="FireResist" value="75"/><PlayerStat stat="FireResistOverCap" value="4"/></Build>
<Items activeItemSet="1">
<Item id="1">
Rarity: RARE
Test Razor
Greatsword
Quality: 20
Implicits: 2
{enchant}{rune}36% increased Physical Damage
{enchant}{rune}Bonded: 40% increased Physical Damage
{range:0.428571}(50-64)% increased Physical Damage
Adds 14 to 22 Physical Damage
Adds 5 to 9 Fire Damage
Adds 100 to 200 Cold Damage to Attacks
{range:0.5}(20-22)% increased Attack Speed
</Item>
<Item id="2">
Rarity: RARE
Unclear Name
Runeforged Shortbow
Implicits: 0
</Item>
<Item id="3">
Rarity: RARE
Old Loop
Ruby Ring
Implicits: 0
+20% to Fire Resistance
</Item>
<ItemSet id="1"><Slot name="Weapon 1" itemId="1"/><Slot name="Weapon 2" itemId="2"/><Slot name="Ring 1" itemId="3"/></ItemSet>
</Items></PathOfBuilding2>"#;

#[test]
fn estimates_weapon_damage() {
    let build = parse_build(BUILD).unwrap();
    let sword = build.item("weapon-1").unwrap();
    // Greatsword: 81-190, 1.0 attacks per second.
    // Physical: (95-212) * 1.92 * 1.2 = 219-488. Fire: 5-9. Speed: 1.21.
    assert_eq!(sword.stat("DPS"), Some(436.2)); // (353.5 + 7) * 1.21
    assert!(sword.estimated);
    let bow = build.item("weapon-2").unwrap();
    assert_eq!(bow.stat("DPS"), None, "two weapons share this name");
}

#[test]
fn close_estimates_are_not_called() {
    let build = parse_build(BUILD).unwrap();
    let verdict = |damage: u32| {
        let sword = format!("Item Class: Two Hand Swords\nRarity: Normal\nGreatsword\n--------\nPhysical Damage: {damage}-{damage}\nAttacks per Second: 1.00\n--------\nItem Level: 70");
        let equipped = |slot: &str| match slot {
            "weapon-1" => Some(Item {
                other: vec![],
                ..build.item(slot).unwrap().clone()
            }),
            _ => None,
        };
        report(&sword, &build.resistances, equipped)
            .unwrap()
            .verdict
    };
    assert_eq!(verdict(445), Verdict::NoChange);
    assert_eq!(verdict(500), Verdict::Upgrade);
    assert_eq!(verdict(400), Verdict::Skip);
}

#[test]
fn a_weapon_without_known_damage_is_never_an_upgrade() {
    let build = parse_build(BUILD).unwrap();
    let bow = "Item Class: Bows\nRarity: Magic\nTest Bow\n--------\nPhysical Damage: 100-200\nAttacks per Second: 1.50\n--------\nItem Level: 70";
    let r = report(bow, &build.resistances, |_| build.item("weapon-2").cloned()).unwrap();
    assert_eq!(r.verdict, Verdict::NothingToCompare);
    assert!(r.comparisons[0]
        .changes
        .iter()
        .any(|c| c.note.contains("isn't known")));
}

#[test]
fn equipping_an_item_updates_the_build() {
    let mut build = parse_build(BUILD).unwrap();
    let ring = "Item Class: Rings\nRarity: Rare\nNew Loop\nRuby Ring\n--------\nItem Level: 70\n--------\n+30% to Fire Resistance\n+9% to Chaos Resistance";
    build.equip("ring-1", parse_item(ring).unwrap());
    assert_eq!(build.item("ring-1").unwrap().name, "New Loop, Ruby Ring");
    assert_eq!(build.resistances.fire, Resistance::Total(89.0));
    assert_eq!(build.resistances.chaos, Resistance::Unknown);
    build.equip("ring-2", parse_item(ring).unwrap()); // was empty
    assert_eq!(build.resistances.fire, Resistance::Total(119.0));
}

#[test]
fn reads_build_codes() {
    let code = URL_SAFE.encode(compress_to_vec_zlib(BUILD.as_bytes(), 9));
    let no_padding = format!(" {}\n", code.trim_end_matches('='));
    let standard = code.replace('-', "+").replace('_', "/");
    for text in [&code, &no_padding, &standard] {
        assert_eq!(decode_code(text).unwrap(), BUILD);
    }
    for text in [&code[..code.len() / 2], "hello", ""] {
        assert!(decode_code(text).is_err(), "{text}");
    }
}

#[test]
fn refuses_codes_that_unpack_to_something_huge() {
    let code = URL_SAFE.encode(compress_to_vec_zlib(&vec![b' '; 30 * 1024 * 1024], 9));
    assert!(decode_code(&code).is_err());
}

#[test]
fn recognises_build_links() {
    let pobbin = |id: &str| Some(("pobb.in", format!("https://pobb.in/{id}/raw")));
    assert_eq!(link_address("https://pobb.in/aB3_-x"), pobbin("aB3_-x"));
    assert_eq!(link_address(" pobb.in/abc/ "), pobbin("abc"));
    assert_eq!(
        link_address("https://pobb.in/u/some-one/abc"),
        pobbin("u/some-one/abc")
    );
    for link in [
        "https://poe.ninja/poe2/pob/1a2b",
        "poe.ninja/poe2/pob/1a2b/",
        "https://poe2.ninja/pob/1a2b",
    ] {
        let raw = "https://poe.ninja/poe2/pob/raw/1a2b".to_string();
        assert_eq!(link_address(link), Some(("poe.ninja", raw)), "{link}");
    }
    for other in [
        "https://example.com/pobb.in/abc",
        "https://pobb.in.example.com/abc",
        "https://pobb.in/",
        "https://pobb.in/a/../b",
        "https://poe.ninja/pob/1a2b", // Path of Exile 1
        "https://poe.ninja/poe2/pob/",
        "https://poe.ninja/poe2/pob/a/../b",
        "https://poe.ninja.example.com/poe2/pob/1a2b",
        "https://maxroll.gg/poe2/pob/1a2b",
        "eNabc",
    ] {
        assert_eq!(link_address(other), None, "{other}");
    }
}
