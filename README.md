# ItaliaVersalis

A browser strategy game about uniting Italy. This build is a single local admin campaign. Start in Lazio, move troops between neighboring provinces, or win support through diplomacy, propaganda and economic aid. Take control of any of the 20 regions to test both sides.

**New campaigns** start on 1 January 2026 at 08:00, paused. The regional rivalries, population, economics and armed forces are fictional. All 110 provinces can change hands.

## Start playing

**Windows build** — Double-click `ItaliaVersalis.exe` in the project folder. It starts the local server and asks Windows to open [the campaign](http://127.0.0.1:8080/). Keep the console open while playing. If the browser does not open, visit that address. The build runs without a map key, network connection or sign-in.

**From source** — Open PowerShell in this folder and run the following commands. The first command is only needed if the target is missing.

```powershell
rustup target add wasm32-unknown-unknown
cargo run --locked -- --open
```

With a populated Cargo cache, set `$env:CARGO_NET_OFFLINE = "true"` to force offline builds. On non-Windows platforms use `cargo run --locked` and open the local address manually. Only one host can use port 8080 at a time.

**Start with the four modes** Each mode keeps your province selected and changes the map, information, local actions and guide.

| Mode | A first order to try |
| --- | --- |
| 1 · Political | Read the red-to-green opinion map. Choose Relations to negotiate with another government. In a new Lazio campaign, a diplomatic mission to Terni can win the province peacefully. |
| 2 · Economy | Select Roma and choose Food. Check tonight's demand, import goods, transfer supplies between provinces or schedule a route. Preview the effect of taxes on income and opinion. |
| 3 · Happiness | Check the target and its causes. Provide food relief today or fund public fountains for a lasting improvement. |
| 4 · Army | Choose Workers, select three farmers, press minus once, then choose the fishing pond. Switch to Build and select a plot for a radar post. |

In **Army → Italy**, click one of your armies to select it, then click any province to move or attack with exactly those troops. Right-click or drag works too. The best road through local areas appears as you hover. Red legs cross areas closed to you. The march plan offers to ask their owners for passage, or you can march anyway and anger them. Attacks and marches without passage show every diplomatic consequence and ask you to confirm. An attack stops at the border, fights the garrison, then occupies the local areas up to the seat: six hours each, twelve for a regional capital. The plan tells you when the province would fall. You can also enter exact numbers by type and choose a destination. **Army → Province** opens the local map. Click or drag workers between sites, box-select soldiers and post them near defenses. To relocate workers, select a group, adjust its size, switch to Italy, pick a friendly city and confirm. Workers arrive at the town hall.

**Politics and trade** share the same relationships. Your target's friends may shut their markets when you dispatch an attack. Check the Army forecast before committing troops. State visits and trade can restore trust. A trade pact eliminates duty and pays both sides 12 gold daily. Workers, households, public works and armies draw on the same food, timber and stone. If your stores are full, select a good and fund a local project to make room.

Read [GUIDE.md](GUIDE.md) for walkthroughs, admin experiments and build instructions. [HANDOFF.md](HANDOFF.md) tracks the release, verification and remaining work.

## Track a shipment

1. Open **Economy → Goods** and choose **Timber → Dispatch**. Select a partner, review the road or ferry itinerary and confirm the quote. The initial suggestion favors existing partners, pacts and road routes. **Best offer** ranks foreign quotes by net price.
2. Press **Play**. Select the truck on the map or open **Fleet**. The dotted line and arrows run from A (departure) to B (arrival). Click the protected payment to follow the armored truck in the opposite direction. Use **Skip to arrival** to pause at delivery.
3. Switch between **3D** and **2D** to change the projection. Use **Budget** for provincial taxes and investments and **Accounts** for regional income and shortages. **Routes** lists active shipments and seven-dispatch contracts.

## Campaign controls

| Control | Effect |
| --- | --- |
| Upper-left region tile | Command another region in this same save. Use Admin → Reset campaign after switching for a fresh start as that region. |
| Above the map | Compare provinces, review active orders for this mode, find a name or province code, or return home. |
| Click a province | View the selected subject for that province. Foreign provinces offer diplomacy in Political and a choice of attacking army in Army. |
| Click an army | Select it in Army. Then click, right-click or drag onto any province to march or attack with it. Escape deselects. |
| 1–4 and Escape | Change mode. Escape closes a dialog, steps back from a confirmation, clears a selection or returns to the national map. |
| A and Enter | A selects every troop in the selected province. Enter confirms an attack or a march without passage. |
| Drag, wheel, + or − | Move and zoom the map. Home or H returns to your capital. F or the folded map at bottom right fits Italy. |
| Play or Space | Run or pause. At 1× one game hour lasts six real seconds. |
| Date or speed | Select 1×, 5×, 20×, 100×, a custom rate up to 10,000×, or advance time immediately. |
| Double-chevron or N | Jump to the next arrival, completed order or scheduled dispatch. With an empty queue it opens time controls. |
| Admin | Edit a province, change regional funds, configure rules, switch sides, see events or reset the campaign. |
| L and ? | Open the event log or the controls sheet. |

## Development status

- [x] Rust simulation, local HTTP host, WebAssembly client and no-login admin access.
- [x] 20 playable regions, 110 provinces, six island crossings, regional capitals and connected land borders.
- [x] Interactive map with four dedicated modes, event log, province details and selectable regions.
- [x] Animated marches and envoys, cached 3D miniatures, route lines and arrival countdowns.
- [x] Local areas joined by roads, live best-path previews and passage negotiated with each area's owner.
- [x] Timed battles and occupation, battle smoke, morning fog, smog over army industry and celebrations in the happiest towns, with a switch to turn effects off.
- [x] Workers, construction, troop training, regional upgrades, rally points, reinforcements, attack resolution, peaceful campaigns and victory when one side unifies the map.
- [x] Daily taxes, employment, happiness, prosperity, income, garrison upkeep, civilian demand and influence.
- [x] Player-relative approval, directional diplomatic relations, third-party reactions, state visits, embargoes, pacts and foreign and domestic goods exchange.
- [x] Province and region edits, campaign-wide rule changes, clock overrides, automatic saving and reset.
- [x] Campaign tests and Windows browser checks. See [GUIDE.md](GUIDE.md).
- [ ] Independent player accounts, secure sessions and a list of active matches for each account.
- [ ] Multiplayer rooms, concurrent player seats, private information, social diplomacy and online operations.
- [ ] Autonomous opponents, field battles between moving armies, naval combat and persistent alliances.
- [ ] Long-term balancing, accessibility testing, wider browser coverage and high-concurrency load tests.

## How this build works

The native Rust host is authoritative. The Rust client compiles to WebAssembly and produces the interface, map geometry, 3D artwork, input handling, camera and previews. HTML and CSS provide the browser surface. A small JavaScript bridge instantiates WebAssembly, transfers bytes, forwards browser events, updates the DOM and sends HTTP requests. It contains no simulation rules. No npm toolchain is required.

The admin game has one shared perspective. All tabs control the same side. Other regions defend and their economies evolve, but they issue no orders by themselves. Switch sides to create competing orders. The server binds to loopback and accepts administrator commands without credentials. Keep this build local.

Version 5 loads versions 1–4. A version 4 campaign keeps its elapsed days, stores, diplomacy and standing contracts. The calendar now counts from 2026. Saves from versions 1–3 receive initial diplomatic ties and start without contracts. When upgrading from version 1, existing soldiers become level-one infantry, including units in transit. Each province receives a town hall and local workers. Regional capitals start with a barracks and motor pool. The host keeps the first pre-upgrade save for each version, for example `saves/admin-v4.backup.json`. Stop older servers before starting this version.

The host saves to `saves/admin.json` after accepted commands and approximately every two real seconds during play. Pause before closing the console with Ctrl+C. Closing a tab leaves a running server active. Restarting loads the save paused, with no offline progression. To back up a campaign, stop the server and copy the save. Reset replaces this campaign and its rules.

## Map and artwork credits

- Italian administrative boundaries © ISTAT, 1 January 2026 edition via [geojson-italy](https://github.com/guglielmo/geojson-italy), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). [Province TopoJSON](https://github.com/guglielmo/geojson-italy/blob/main/topojson/limits_IT_provinces.topo.json) stored locally in `data/italy.topo.json`, upstream blob `c77852f99245c03a5dbf15a83e51ecc7bc733fce`. The client reprojects, colors and labels boundaries. Shared arcs determine adjacency.
- Surrounding land from [Natural Earth 1:50m](https://github.com/nvkelso/natural-earth-vector/blob/master/geojson/ne_50m_land.geojson), public domain. The local extract clips and rounds the geometry, replacing the Italian coast with the ISTAT shapes. Seat coordinates and sea crossings are approximate game anchors. Relief is procedural and illustrative.
- Cinzel and DM Sans from [Google Fonts](https://github.com/google/fonts), licensed under the SIL Open Font License. See [Cinzel-OFL.txt](web/Cinzel-OFL.txt) and [DM-Sans-OFL.txt](web/DM-Sans-OFL.txt).
- A Rust software renderer generates modern city skylines, logistics depots, military units and production facilities from meshes. Each type of freight truck, armored vehicle and cargo ferry has twelve projected travel headings. The map uses an angled orthographic view or a flat plan view. Distances are illustrative and roads follow the game’s provincial connections.

#   i t a l i a v e r s e 
 
 
