# ItaliaVersalis • Politics and trade

## Current work

The campaign and camp now have a live WebGL 2 renderer. Save version 7, simulation commands, routing, road costs and ferry links are unchanged. The WebAssembly client in `src/client/map.rs` projects every seat and area under one orthographic camera. The SVG layer supplies interactive targets, text, orders and passage information. `src/client/models.rs` sends the original triangles to the browser and renders fallback icons from the same shapes.

`web/scene.js` renders meshes, shadows, surface markings and particles. `web/terrain.js` draws a camera-sized grid and samples `web/landscape.png` for illustrative elevation, province IDs and coast distance. Rebuild that file with `cargo run --release --bin terrain -- --landscape` after changing the projection, geography, province order or roads. The grass, villages and groves are decorative. The Economy resource models identify the selected good. The campaign colors and balances still come from Rust.

Run `node tests/map_view.mjs` after building the release WebAssembly library. It checks the exported triangles, province and ferry counts, camera anchor, projections and mode switching without opening a campaign. The game itself has no Node dependency. Use a separate working directory and port when testing the portable binary. The flat map and interactive SVG fallback remain available without a GPU.

The project root contains the active Rust host, WebAssembly client, web assets, saves and Windows release. Use the root source tree. For playtests, copy the portable build to a separate directory and use a separate port. A different port alone does not isolate a save.

## Version 7

Conquest is no longer instant. `Game::march_route` in `src/siege.rs` cuts an attack's road at the first local area of its target, and `valid_attack` in `src/shipping.rs` checks that shape on the host. When the column arrives, `invade` opens a `Siege` with the road from that area to the seat, from `World::invasion`. While the garrison holds, the siege fights for `fight_minutes` and the existing `battle` decides the result at its end. Then each area along the road takes `World::occupation`: six hours, or twelve for the seat of a regional capital. "Capital" means the seat area of a province whose city is a regional capital. `contest` restarts the battle when defenders reach a province under occupation, a second column of the same government merges into the siege, and the province changes owner only when the seat falls. `next_event` includes sieges, so Skip to next event stops at every stage. `siege_estimate` gives the plan its fall time from the same functions. Version 6 marches in flight arrive at the seat and besiege only that area.

The map effects live in `src/client/effects.rs` and draw from game state only, so they stay deterministic and need no save data. The models are new meshes in the existing software renderer in `src/client/models.rs`: sailing yacht, motor cruiser, party balloons, hot-air balloon, factory with chimneys and a cooling tower, and soft sprites for smoke, ash, smog, fog and fire, blurred by `Model::soften`. No WebGL or three.js is involved: the client is Rust compiled to WebAssembly drawing SVG, and baking meshes into textures keeps one renderer and no JavaScript dependency. Animated layers go into a separate `#weather` SVG over the atlas so the browser repaints only that layer. Its markup changes only when the effects change, because `web/bridge.js` skips unchanged markup and a rewrite would restart every animation. Thresholds are constants at the top of `effects.rs`: festive from 85 happiness, jubilant from 92, a factory from 4 summed building levels and smog from 8. The CSS variables `--k`, `--u` and `--fx` on `#map` keep the sprites at a readable screen size at every zoom.

On 21 December 2026 all 63 Rust tests passed, including nine new siege tests: undefended areas and capital seats, a battle that matches its forecast, a lost battle, relief stopping an occupation, a joined column, a province taken meanwhile, reload and a version 6 march, and corrupt sieges. Formatting and native and WASM Clippy checks passed. In an isolated campaign copy, checked fireworks, balloons, a hot-air balloon, yachts, the factory and smog in Roma, fog at dawn, battle smoke at Caserta, occupation at Terni, the siege markers in Political and Army, the orders list, the province panel and the attack plan with its fall time, for a winning and a losing force.

## Version 6

Every province splits into three to six local areas. `src/areas.rs` builds them when the world loads, so saves only store province data. It seeds farthest-point sites inside the province outline, relaxes them and clips Voronoi cells with half-planes. No trigonometry is used, so the WebAssembly client and the host compute identical areas, roads and kilometres. Roads join areas whose cells share an edge inside the province. Each shared province border is sampled every 24 map units to join the nearest areas on both sides. The six ferries join the central areas of their ports.

`src/shipping.rs` runs Dijkstra over area roads. Closed areas carry a large toll on the first pass. If the best route still needs one, a second pass with a fixed detour cost per closed area suggests the corridor to negotiate. `src/passage.rs` decides which areas are open. Troops may use their own areas and the attack target. Cargo may use the buyer's and partner's areas. Anything else needs an unexpired grant from the area's current owner, with no embargo or mutual hostility. Requests, grants, the midnight expiry, revocation and the day-long cooldown after a refusal live there too. Orders store the trip they were dispatched with and the map draws marches along it.

A march may still cross closed areas when the player confirms trespass, the `trespass` flag of `Command::March`. `Game::provocations` in `src/diplomacy.rs` lists every opinion that changes at dispatch from one snapshot: the victim, its friends and rivals, then each trespassed owner at `trespass(old)`, keeping the stronger change for anyone listed twice. `aggression` applies that list, so the planner, the confirmation and the result always agree. Cargo never trespasses.

The client shows the route while troops are dragged, in the march plan and in the goods exchange. At every width these dialogs dock over the inspector so the route stays visible. Attacks and trespass go through a confirmation step that `App::confirming` tracks. Enter sends and Escape steps back. While a plan is open a map click changes the target. Orders are army-first: `App::source` is always the army the player clicked, `plan_from` in `src/client/field.rs` plans with a whole army, and `origins()` now serves only civilian missions. The client publishes the selected army as `data-armed` on the body so `web/bridge.js` can request a hover preview. `web/bridge.js` forwards the single-key shortcuts listed in the Controls sheet and ignores them while typing. `src/client/roads.rs` draws the route and closed areas and builds the route cards and passage requests.

On 20 December 2026 all 53 Rust tests passed, including six new passage tests and a check that every province forms one connected road network with border crossings. Formatting and native and WASM Clippy checks passed. In an isolated copy of the version 5 campaign, the save migrated and kept a version 5 backup. Exercised live drag previews, docked march plans, a refusal from Campania with its cooldown, a grant from Sardegna through the province panel, a dispatched march drawn along the road, cargo routes through partner areas and a blocked cargo route with requests, plus the phone layout.

Later on 20 December 2026 the HUD was trimmed and the march plan gained trespass and confirmation. All 54 Rust tests passed, including a trespass test that compares the previewed conflicts with the opinions after dispatch. Formatting and native and WASM Clippy checks passed. In an isolated campaign copy, exercised the drag preview to a distant province, retargeting by map click, the confirmation with Enter and Escape, the Win preset when no winning force exists, the Controls sheet, the other three modes and layouts at 800, 1024 and 375 pixels wide.

## Version 5

The campaign calendar now starts in 2026. Older campaigns retain their elapsed minutes. Version 4 diplomacy, prices on existing contracts and inventory are preserved. Save files gain in-transit cargo and a shipment ID counter. Existing enum keys for modernized army units and buildings stay unchanged for compatibility.

The simulation in `src/shipping.rs` computes a time-weighted route over province adjacency and the six ferry links. A launch reserves storage and treasury capacity, removes cargo and debits the buyer. At delivery it credits goods to the destination and protected proceeds to the original seller. Changes in ownership and trade restrictions affect future dispatches. Only eligible arrivals generate goodwill. Recheck reservations whenever adding sources of stock or gold.

In Economy, Goods, Fleet and Budget share the inspector. `src/client/fleet.rs` handles route framing, tracking, leg direction and the inspector. `src/client/models.rs` builds meshes and projects each vehicle at twelve headings into cached SVG image definitions. The browser interpolates rendered positions between server updates. The regions, cities, routes and picking use the same camera pitch. Rebuild the release WASM first and the portable binary second, as described in GUIDE.md.

On 20 December 2026 all 46 Rust tests passed, including contract timing, arrival, migration, protected payments, storage reservations and route pricing. Formatting and native and WASM Clippy checks passed. Tested the Windows portable build in WebKit using a separate save directory. Verified v4 migration, v5 transit after restart, direct vehicle selection, reverse route labels, ferry travel, narrow layout, cancellation after midnight, receipts, budgets, switching regions and Army commands. The game map uses stylized links between seats, with no street-level routing or free orbit camera.

## Version 4

The Political map evaluates each province against the current command region. Government opinion is directional. Index the observer first and the subject second. Attack consequences apply at dispatch. Orders remember the defender so the same attack does not trigger a second penalty on arrival. The Army forecast uses the same reaction list. The scenario's friends and rivals are fictional.

The economy uses the camp's fifths of a unit for storage and whole units for quotes. Both treasuries and both stores settle together. Each pair can earn goodwill once daily. Contracts lock in the initial quote and repeat on the next six midnights. Each midnight processes camp work and local projects, income including pact dividends, scheduled deliveries, provincial demand and social changes, then arrivals. See GUIDE.md for examples and the source map.

On 20 December 2026 all 40 Rust tests passed. Native and WebAssembly Clippy and Rust formatting checks passed. An isolated copy of the version 3 campaign loaded with full warehouses. The backup matched the original byte for byte. Exercised spending stock, importing, switching perspectives, visits, signing a pact, closing and reopening markets, scheduled shipments, cancellation, domestic transfers, foreign sales, attack forecasts and peaceful accession in headless Windows WebKit. Restarted a version 4 campaign with a route in progress and advanced to the next delivery. Rechecked worker dragging, construction, troop training, defensive posting, reinforcement and capture. The desktop and narrow browser checks used simulated input.

## Version 3 checklist

- [x] Inspect the existing version 2 simulation, unit models, map, camp, save and client controls.
- [x] Implement worker parties, map resources, transit, capacity, takeover handling, and local troop positions.
- [x] Add independent actions and projections for Political, Economy and Happiness.
- [x] Rebuild navigation, map overlays, responsive inspector and mode-specific help.
- [x] Connect Army selection, drag orders, mouse and touch alternatives, resource sites, construction, recruitment and upgrades.
- [x] Test persistence, campaign replay, input validation, native and WebAssembly builds.
- [x] Playtest desktop and phone layouts, update player documentation, rebuild and verify the portable executable.

## Design decisions

Use one selected province and preserve the camera as players change subjects. Political handles borders and diplomacy. Economy handles taxes, jobs, investment and forecasts. Happiness handles wellbeing, local pressures and relief. Army handles soldiers, workers, resources, construction, training and movement. Keep time, command region and administration common. The campaign map remains the strategic view. An Army province view provides room to work with units and sites. Keep existing troop routes and the daily economy intact.

## Verification

On 19 December 2026 the full native suite passed (29 tests including seven new field tests). Rust format and Clippy on native and WebAssembly targets passed. The portable build was run on its own ports. A version 2 campaign copy was loaded, backed up byte for byte, advanced, saved and restarted paused with 110 provinces. The original save was unchanged. WebKit exercised diplomacy, tax, market, relief, fountains, splitting workers, drag assignment, transfers, building and upgrading a tower, training cavalry, box selection, defensive posting, reinforcement and capturing L'Aquila. Checked layouts from 320 to 1440 pixels wide. Also exercised the province search, filtered order lists, speed controls, keyboard mode selection, unit research and entering a precise troop count in the phone layout. Tests used a headless Windows WebKit browser, including simulated pointer inputs. Physical touchscreen behaviour and other browsers remain unverified.

## Implementation notes

Version 3 adds civilian travel, job reassignment, a local defensive detachment and civic projects in src/field.rs. Assignments within a province are immediate. Transfers to other friendly towns take time and arrive idle. There are three fishing spots per settlement. src/client/ui.rs renders four dashboards. src/client/field.rs handles local and map input, and src/client/barracks.rs manages the army inspector. web/bridge.js forwards pointer and keyboard events. The server now accepts --port for isolated local tests. Use an isolated working directory as well.

## Continuing the project

Run instructions, release commands and the source map are in GUIDE.md. The project root contains the source and build. Exclude saves and target from distribution. The test scripts and captured screens under target/qa are local scratch files. The portable binary embeds the WebAssembly and web assets. Rebuild the library first, then the native binary, and relaunch the host to see UI changes.

Current boundaries and possible next work

- One local campaign with administrator controls. Each browser tab shares the active region. AI commanders, networked multiplayer and player accounts are outside this release.
- The province map is a local tactical layout. The Italy map uses province borders, generated local areas, generated roads and predefined sea links. Roads are straight links between area centers, not a real street network. AI governments answer passage requests by opinion alone and never ask for passage themselves. Attacks fight one battle with the whole garrison, then occupy without further combat unless defenders return. One posted detachment can be positioned per province. Local job changes take effect immediately, while worker transfers travel between town halls.
- If expanding combat, decide how multiple independent formations should share the garrison and fort cover. Keep the existing deterministic arrival tests and add tests for the chosen policy before replacing the one-post rule.
- Check physical touch devices, browser zoom, small landscape screens and accessibility with a screen reader. Test older saves with the actual dataset order intact.
