// Items as the game copies them.
export const boots = `Item Class: Boots
Rarity: Rare
Carrion Span
Flexile Sabatons
--------
Quality: +20% (augmented)
Armour: 180 (augmented)
Evasion Rating: 163 (augmented)
--------
Sockets: S S 
--------
Item Level: 82
--------
+18% to Fire Resistance (rune)
--------
+148 to maximum Life (fractured)
30% increased Movement Speed
+39% to Cold Resistance
+50 to Armour
--------
Corrupted`;

export const ring = `Item Class: Rings
Rarity: Rare
Test Loop
Sapphire Ring
--------
Item Level: 75
--------
+25% to Cold Resistance (implicit)
--------
+92 to maximum Life
+32% to Fire Resistance`;

export const currency = `Item Class: Stackable Currency
Rarity: Currency
Chaos Orb
--------
Stack Size: 10/20
--------
Removes a random modifier and augments a Rare item with a new random modifier`;

export const build = `<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
<Build level="82" className="Duelist" ascendClassName="Master at Arms">
  <PlayerStat stat="FireResist" value="75"/><PlayerStat stat="FireResistOverCap" value="4"/>
</Build>
<Items activeItemSet="1">
<Item id="1">
Rarity: RARE
Loath Clasp
Lunar Amulet
Implicits: 0
{suffix}{range:0.75}+(26-30)% to Cold Resistance
</Item>
<ItemSet id="1"><Slot name="Amulet" itemId="1"/></ItemSet>
</Items>
</PathOfBuilding2>`;

export const normalBelt = `Item Class: Belts
Rarity: Normal
Heavy Belt
--------
Item Level: 80
--------
25% increased Stun Threshold (implicit)`;
