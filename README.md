# ItaliaVersalis

A browser strategy game about leading one of 20 Italian regions. Win peacefully through diplomacy, trade, culture, prosperity or science, share a coalition victory, claim territory, unite Italy or lead the rankings at the deadline. Play alone against the other governments or open the campaign to friends on your network.

Choose any unclaimed region. New campaigns start on 1 January 2026 at 08:00. All 110 provinces can change hands. The populations, economies and armies are fictional.

Every region starts with **15 level 1 troops** (5 infantry, 5 armor and 5 artillery) and **12 separate workers**. They are spread as evenly as possible across the region. Lazio has 3 troops in each of 5 provinces. Valle d'Aosta has all 15 in one. Each training order adds one unit, and population is shown on a 1–10 scale.

**Existing simulator saves** remain in [the local simulator](http://127.0.0.1:8080/admin). Account campaigns are stored separately. See [the platform guide](doc/player-platform.md) for authentication, Stripe, Linux and PostgreSQL migration.

## Contents

- [Play](#play)
- [Update the game](#update-the-game)
- [How to play](#how-to-play)
- [Victory matrix](doc/victory-matrix.md)
- [Controls](#controls)
- [Saves](#saves)
- [How it is built](#how-it-is-built)
- [Development status](#development-status)
- [Credits](#credits)

## Play

**Windows** — Double-click `ItaliaVersalis.exe` and keep its console open. [Home](http://127.0.0.1:8080/) opens automatically. Create a local account to use [the dashboard](http://127.0.0.1:8080/game). Choose **New game** or join by invite code. Save a recovery code in **Account**. Use **Credits** to try simulated purchases, then open the coin button in the game to spend coins. No keys are needed locally.

**Simulator** — Open [/admin](http://127.0.0.1:8080/admin) on the host computer for the original simulator with its editor, time controls and separate saves. **Menu → Manage campaigns** opens [the local console](http://127.0.0.1:8080/admin/manage). Manage profiles, sessions, sign-in access, recovery, ownership and region assignments there. These tools are local-only and disabled on a configured public host.

If port 8080 is busy, the default local launcher selects a free port. Use the address printed in the console for all pages, including `/admin`. Double-click the launcher again to reopen the running game.

**Account games** start immediately and advance one game minute per real second, even while everyone is offline. A full game day takes 24 minutes. The host processes any elapsed time on the next read or action, including after a restart. Archiving only hides the campaign on your own dashboard.

**Linux** — Run the native `./ItaliaVersalis` host or use the self-building `./ItaliaVersalis-linux.run` bundle. See [Linux setup](doc/player-platform.md#linux) for prerequisites and public hosting.

**From source** — Open PowerShell in this folder. The first command is needed only once.

```powershell
rustup target add wasm32-unknown-unknown
cargo run --locked -- --open
```

With a populated Cargo cache, set `$env:CARGO_NET_OFFLINE = "true"` to build offline. On other platforms run `cargo run --locked` and open the address yourself. Only one copy of the game can use port 8080 at a time.

**Online** — Use `--online` for trusted LAN tests with disposable credentials. Create an invitation game and copy the code from your dashboard. Each player signs in with an account on that host and claims one seat. The clock runs continuously, including while everyone is offline. Use a reverse proxy with HTTPS and `IV_PUBLIC_URL` for public hosting.

## Update the game

`ItaliaVersalis.exe` is built from the source and is not stored in Git, so it does not change when new code arrives. After a pull request is merged, close the game, then run these two commands in PowerShell from this folder:

```powershell
git pull
```

```powershell
powershell -ExecutionPolicy Bypass -File update.ps1
```

[update.ps1](update.ps1) builds the browser client, then the game executable, and copies it over `ItaliaVersalis.exe`. It stops with a message if the game is still running. Your saves are not touched, and older saves upgrade the next time they load. If the browser still shows the old look, press Ctrl+F5.

## How to play

### Winning a campaign

Press **V** or select the gold trophy for the nine victory paths. Each shows your progress and the actions you can take. The [victory matrix](doc/victory-matrix.md) gives exact targets and two peaceful openings. You can win without expanding beyond your starting borders. All paths are active by default. In the simulator, before starting the clock, the host can use **Victory rules** to choose a single objective. Unification always counts.

The first victory stops the clock. The simulator host can keep the result and continue in free play, or start a new campaign. With **World score** active, the highest score wins if no other path wins by 1 January 2027. Older saves get 365 midnights from the upgrade.

### The four modes

Each mode keeps your province selected and changes the map, the information and the actions on offer. Press 1 to 4 to switch.

| Mode | What it is for | A first order to try |
| --- | --- | --- |
| 1 · Political | Opinion of your rule, relations and treaties between governments, peaceful accession | Send a diplomatic mission from Roma to Terni. It can win the province without a fight. |
| 2 · Economy | Wealth, taxes, goods, trade and shipments | Select Roma and choose Food. Check tonight's demand, then import goods or move supplies between your provinces. |
| 3 · Happiness | Wellbeing and its causes | Provide food relief today or fund public fountains for a lasting improvement. |
| 4 · Army | Workers, buildings, training and marches | Choose Workers, select three farmers, press minus once, then choose the fishing pond. Switch to Build and pick a plot for a radar post. |

### Armies and conquest

In **Army → Italy**, click one of your armies, then click any province to move or attack with exactly those troops. Right-click or drag works too. As you hover, the map draws the best road through the local areas. Red legs cross areas whose owners have not given you passage. The march plan offers to ask them, or you can march anyway and anger them. Attacks and marches without passage list every diplomatic consequence and ask you to confirm.

Conquest takes time. An attack stops at the border of its target and fights the garrison, for two hours or more depending on the size of the armies. Then it occupies the local areas on the road to the main town, six hours each and twelve for a regional capital. The province changes hands when its main town falls. Defenders who come back stop the occupation and fight again. The march plan shows when the province would fall, and the map counts down every battle.

**Army → Province** opens the local map. Click or drag workers between sites, box-select soldiers and post them near defenses. To move workers to another town, select a group, adjust its size, switch to Italy, pick a friendly city and confirm.

### The screen

![The campaign screen as Lazio: yields along the top, launch buttons and leader ribbon below them, the lens panel and Play button at the bottom and Roma in the province panel](docs/HUD.png)

The top bar shows your region, gold and daily net, influence and daily gain, provinces, troops, form of government, wars and date. The **Menu** button opens **Government**, **Diplomacy**, **Ledger**, **Routes**, **Army**, **Victory paths**, **Rankings**, **Orders**, **Find** and **Home**. A red badge counts proposals that await your answer.

Open **Players** to see every other active government. Choose a crest to negotiate, or **All** for the complete list. A dot marks an unanswered proposal. The list starts closed.

Use the four map lenses along the bottom. On touchscreens, tap a province to open its controls, change lens inside the panel and use × to return to the map. Pinch to zoom. In Army mode, select troops and hold a destination for about half a second to review orders. A desktop right-click also opens the menu. Move and Attack use the same permission checks as the march planner.

### Government

Open **Government** (G). Pick a form of government, then fill its slots with policy cards. Each form has economic, military, diplomatic and wildcard slots, and a wildcard slot takes any card.

| Form | Slots | Bonus |
| --- | --- | --- |
| Regional council | 1 economic, 1 military, 1 diplomatic | None |
| Merchant republic | 2 economic, 1 diplomatic, 1 wildcard | +5% tax revenue |
| Federation | 1 economic, 1 military, 2 diplomatic | +2 influence a day |
| Military junta | 1 economic, 2 military, 1 wildcard | +5% defense |
| Technocracy | 2 economic, 1 military, 1 diplomatic, 1 wildcard | Needs 8 provinces |

The cards change taxes, upkeep, loans, freight, happiness, mission support, attack, defense and march time. Enacting a reform costs 10 influence for each new card, and a new form costs 60 more. After a change of form the next one waits three days. Cards can change at any time.

### Diplomacy and war

Open **Diplomacy** (D) for wars, allies and every government with its form and its relation to you. Choose a government for its relations, then **Make a deal**. The deal table has two sides, what you give and what you ask: gold now, a daily tribute for ten days, influence and provinces. Add treaties: a peace treaty, a trade pact, open borders, a non-aggression pact or a defensive alliance. Treaties last ten days, except alliances and pacts. A computer government weighs the deal at once and shows its reasons, the way Civilization VI does. A player gets 24 game hours to accept, decline or send a counter-offer.

**Declare war** shows the cause, any allies who will join and possible reactions from computer governments. Attacking also declares war. Alliances, non-aggression pacts and truces can block a declaration. Battles and captures change the war score. Peace starts a five-day truce.

### Treasury

Open **Ledger** (B). It lists every source of income and every expense for tonight: taxes, garrison upkeep, trade pact dividends, tributes and loan interest. A loan brings 500 gold and costs 10 gold of interest each midnight. You may hold three loans plus one for every two provinces. A deficit takes emergency loans at midnight. With no credit left the region goes bankrupt: its debt is written off, but every province loses happiness and wealth. The army pay slider cuts upkeep down to half pay, at the cost of combat strength: 75% at half pay.

### Politics and trade

Foreign governments start neutral in gray. Use **Diplomacy** to set your stance. Players decide for themselves. Visits, deliveries and attacks affect computer opinions. Trade with another player requires a negotiated trade pact. Each pact removes duties and pays both sides 12 gold daily before policy bonuses.

To follow a shipment:

1. Open **Economy → Goods** and choose **Timber → Dispatch**. Select a partner, review the road or ferry route and confirm the quote. **Best offer** ranks foreign quotes by net price.
2. Select the truck on the map or open **Fleet**. The dotted line runs from A (departure) to B (arrival). Click the protected payment to follow the armored truck back. The simulator also lets you skip to arrival.
3. **Budget** sets provincial taxes and investments, **Accounts** shows regional income and shortages, and **Routes** lists active shipments and seven-day contracts.

### Exploring the 3D map

The campaign opens on your capital. Hold **Shift** and drag the map or drag the compass to turn and tilt the camera. Click the compass to face north again. Zoom in to see raised roads, individual fields, woodlands, industrial sites and local districts. The mountain button switches between natural terrain and the current mode's colors. Numbers on the city markers continue to reflect the selected mode.

The 3D view uses WebGL 2 and works offline. On devices without WebGL the interactive atlas stays available. In **Army → Province** the camera stays fixed so you can select squads and place defenses precisely.

### Weather and life on the map

Fog settles over the Po valley and the inland basins around dawn and clears by late morning. The happiest provinces celebrate with party balloons and fireworks, and the very happiest add a hot-air balloon and yachts off the coast. Provinces with many army buildings get a smoking factory, then smog. Battles fill the sky with smoke and flames. The cloud button beside the zoom controls turns all effects off. **3D** and **2D** switch between an angled and a flat view of the map.

[GUIDE.md](GUIDE.md) has step-by-step walkthroughs, the exact rules and admin experiments.

## Controls

| Control | Effect |
| --- | --- |
| Upper-left region button | Choose a free region in the same campaign. Changing regions does not replenish troops or workers. |
| Menu | Government, diplomacy, ledger, routes, army, victory paths, rankings, active orders for this mode, find a province by name or code, or return home. |
| Players | Open a government's relations. The first button lists every government. |
| G, D, B, V and W | Open Government, Diplomacy, Ledger, Victory paths or Rankings. |
| Click a province | Show it in the current mode. Foreign provinces offer diplomacy in Political and a choice of attacking army in Army. |
| Click an army | Select it in Army. Then click, right-click or drag onto any province to march or attack. Escape deselects. |
| 1–4 and Escape | Change mode. Escape closes a dialog, steps back from a confirmation, clears a selection or returns to the map of Italy. |
| A and Enter | A selects every troop in the selected province. Enter confirms an attack or a march without passage. |
| Drag, wheel, + or − | Move and zoom the map. Home or H returns to your capital. F or the folded map at bottom right fits Italy. |
| Cloud button | Turn weather and effects on or off. |
| Compass or Shift + drag | Rotate horizontally and tilt vertically. Middle-button drag works too. |
| Q, E and R | Turn left, turn right or restore north and the default elevation. |
| T or mountain button | Toggle natural terrain colors in 3D. |
| Pinch | Zoom around the midpoint of two fingers on the campaign map. |
| Simulator Play or Space | Run or pause. At 1× one game hour lasts six real seconds. |
| Simulator date or speed | Choose 1×, 5×, 20×, 100×, a custom rate up to 10,000×, or advance time at once. |
| Simulator double-chevron or N | Jump to the next arrival, battle, completed order or scheduled dispatch. With nothing pending it opens the time controls. |
| Admin | Edit a province, change regional funds, set campaign rules, switch sides, read events or reset the campaign. |
| L and ? | Open the event log or the controls sheet. |

## Saves

Account campaigns, membership, sessions and wallet transactions use `saves/italia.sqlite3`. The host saves orders and catches up on elapsed time when a campaign is accessed. Each browser may open several campaigns independently. Each player manages their own archive.

The local simulator keeps `saves/admin.json` and `saves/players.json`. It saves after each command and about every two seconds during play. Pause before closing. Older simulator saves are backed up when migrated. Reset affects only this simulator. Stop the host and copy the complete saves folder for a backup.

## How it is built

The native Rust host owns the simulation and serves the game locally. The Rust WebAssembly client owns the camera, builds the meshes and positions the SVG controls and hit targets. WebGL 2 renders the terrain, models, shadows and particles from those same coordinates. The software renderer supplies the interface icons and fallback map. The browser code contains no game rules and needs no npm toolchain.

The host defaults to loopback. Account games use expiring session cookies and server-side authorization. Only the simulator uses the legacy browser token and admin controls. Unclaimed governments defend their provinces, run their economies and answer deals.

[GUIDE.md](GUIDE.md) covers tests, release builds and a map of the source. [HANDOFF.md](HANDOFF.md) records each release, how it was verified and the remaining work.

## Development status

- [x] Rust simulation, local HTTP host, WebAssembly client and admin access without sign-in.
- [x] 20 playable regions, 110 provinces, six island crossings, regional capitals and connected land borders.
- [x] Interactive map with four modes, event log, province details and selectable regions.
- [x] Orbiting 3D camera, terrain, animated marches and envoys, route lines and arrival countdowns.
- [x] Local areas joined by roads, live best-route previews and passage negotiated with each area's owner.
- [x] Timed battles and occupation, battle smoke, morning fog, smog over army industry and celebrations in the happiest towns.
- [x] Workers, construction, troop training, regional upgrades, rally points, reinforcements and peaceful campaigns.
- [x] Nine victory paths with live progress, shared coalition results, a civilian satellite program and free play.
- [x] Daily taxes, employment, happiness, prosperity, income, garrison upkeep, civilian demand and influence.
- [x] Opinion of your rule, directional relations between governments, third-party reactions, state visits, embargoes, pacts and goods exchange.
- [x] Province and region edits, campaign rules, clock overrides, automatic saving and reset.
- [x] Campaign tests and Windows browser checks. See [GUIDE.md](GUIDE.md).
- [x] Forms of government and policy cards, a ledger with loans, bankruptcy, army pay and tribute, and rankings.
- [x] Declared wars with a casus belli, war score, allies who join, truces, and deals with gold, tribute, provinces and treaties.
- [x] A heads-up display after Civilization VI with a leader ribbon, treaty lens, notifications and an action button.
- [x] Online play on a local network with one seat per region, private proposals and notifications, and a continuous clock.
- [x] Player accounts, recovery, active games, invitations, archiving and private campaign seats.
- [x] Local SQLite, PostgreSQL export, coin history, boosts and simulated or Stripe Checkout purchases.
- [ ] Computer-controlled opponents that declare wars and propose deals, field battles between moving armies and naval combat.
- [ ] Long-term balancing, accessibility testing, wider browser coverage and load tests.

## Credits

- Italian administrative boundaries © ISTAT, 1 January 2026 edition via [geojson-italy](https://github.com/guglielmo/geojson-italy), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). [Province TopoJSON](https://github.com/guglielmo/geojson-italy/blob/main/topojson/limits_IT_provinces.topo.json) stored locally in `data/italy.topo.json`, upstream blob `c77852f99245c03a5dbf15a83e51ecc7bc733fce`. The client reprojects, colors and labels boundaries. Shared arcs determine adjacency.
- Surrounding land from [Natural Earth 1:50m](https://github.com/nvkelso/natural-earth-vector/blob/master/geojson/ne_50m_land.geojson), public domain. The local extract clips and rounds the geometry, replacing the Italian coast with the ISTAT shapes. Seat coordinates and sea crossings are approximate game anchors. Relief is procedural and illustrative.
- Cinzel and DM Sans from [Google Fonts](https://github.com/google/fonts), licensed under the SIL Open Font License. See [Cinzel-OFL.txt](web/Cinzel-OFL.txt) and [DM-Sans-OFL.txt](web/DM-Sans-OFL.txt).
- The game generates its meshes locally. Vehicles face their current road or ferry leg in 3D and use twelve cached headings on the fallback map. Distances are illustrative and roads follow the game's local areas.
