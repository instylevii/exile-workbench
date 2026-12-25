# Third-party code and data

The app also ships the licences of all its Rust and npm libraries: **Settings** -> **Open Source Licences**.

## Path of Exile 2

Item and modifier data in `src-tauri/core/data/` is (c) Grinding Gear Games. It isn't covered by this project's MIT licence.

## poe.ninja

Prices, in the app and in the data folder, come from [poe.ninja](https://poe.ninja/poe2/economy) through its [public API](https://poe.ninja/docs/api). GitHub collects them once an hour for everyone.

## Path of Building Community (PoE2)

`src-tauri/core/src/pob.rs` and `weapon.rs` use the catalyst table, roll rules and weapon damage rules, and the files in `src-tauri/core/data/` are made from the item data, of [Path of Building Community (PoE2)](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2).

```text
Copyright (c) 2016 David Gowor

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
