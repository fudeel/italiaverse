# Garibaldi • Politics and trade

## Current work

Save version 10 gives all regions 15 level 1 troops and 12 workers, with population levels from 1 to 10. `src/game.rs` allocates the roster at creation. `Scale::Legacy` preserves the old rules for existing saves. The host and guests select unclaimed regions, and disconnecting leaves the seat reserved. `cargo test --locked --test starting_forces` checks all 20 regions. The packaged test below also checks selection, reservation after restart, switching and reset.

Save version 9 adds [nine victory paths](doc/victory-matrix.md). The host resolves them in `src/victory.rs` after simultaneous events. `src/client/victory.rs` shows the same goals on the trophy screen (**V**). The result survives free play. Older saves receive a fresh score deadline and empty historical counters.

Use `cargo test --locked --test victory` for the campaign scenarios. After building the portable executable, run `node tests/victory_view.mjs` to check the packaged host and Wasm interface in an isolated campaign on a temporary port.

Version 8, below, adds governments, wars, treaties, the treasury, online seats and a new HUD. Before it, the campaign and camp gained a live WebGL 2 renderer, with save version 7, simulation commands, routing, road costs and ferry links unchanged. The WebAssembly client in `src/client/map.rs` projects every seat and area under one orthographic camera. The SVG layer supplies interactive targets, text, orders and passage information. `src/client/models.rs` sends the original triangles to the browser and renders fallback icons from the same shapes.

### Controls and HUD

The HUD and the map controls were rebuilt in December 2026 around one rule: click what you own, then click where it goes. The save version stays at 12. The new `Order.id` has a serde default, and older saves receive ids when they load.

`src/orders.rs` holds the commands for anything already on the road. `Halt` stops a column at the next junction, or undoes the order within `UNDO_MINUTES`. `Redirect` gives a column a new target from the next junction. `Recall` returns envoys and workers. `Gather` calls free troops to one area. `LiftSiege` withdraws besiegers to the nearest owned province.

`src/client/command.rs` decides what a click on the map means for the selected `Source`: a garrison, a station or a column. `plan_from` prepares the order. Open roads dispatch at once, while attacks and trespass show `order_card` and wait for `confirm`. The victim's own land never counts as closed. `App::steering` separates a column that was just sent from one waiting for a new target, so the next click on the map cannot redirect it by accident.

`src/client/hud.rs` draws six main screens, and the rest under **More**. Crests appear only for governments that matter now. `web/bridge.js` sends right clicks and drags as `command:` and keeps `<details>` open across redraws. `tests/orders.rs` covers the commands. `tests/map_gestures.mjs` and `tests/victory_view.mjs` cover the gestures and the card.

### Routes and buildings under the pointer

`data-peek` on a marker names what the pointer rests on: `column:id`, `siege:province`, `crew:from:to`, `army:area` or a building. `web/bridge.js` sends the key once when it changes and keeps the note beside the pointer, off the road it talks about. `App::peek_note` in `src/client/peek.rs` writes the note and `peek_route` in `src/client/roads.rs` draws the road into `#route`, where the preview of an order goes first.

`Building` in `src/client/works.rs` names what can be clicked on the Political and Economy maps: `town`, `farms`, `works`, `deposit` and `site`. The numbers come from the functions the host uses at midnight. The houses, fields and mines of the 3D scene have no SVG marker. `web/scatter.js` gives them a `key`, and `locate` in `web/scene.js` finds the one drawn nearest to the pointer. Without WebGL the labels and the markers of the Economy map open the same cards.

### Line of sight and the Region view

The Map view is now called Region and Relations is called Political. `LENSES` in `src/client/hud.rs` holds the order of the buttons and of keys 1 to 5, beside the number each view keeps in the code: 3 Region, 0 Political, 1 Economy, 2 Happiness, 4 Weather.

`src/sight.rs` decides what a government sees of every local area: nothing, its buildings, or its troops too. `Game::sight` lights its own land, follows the roads outwards from its troops and buildings, and adds what `Game::insight` knows from reputation, coalition partners and spies. `Game::sight_range` is the one place for anything that changes how far something sees. Troops and buildings see one intersection ahead and radar posts two. `troop_sight` and `tower_sight` in `data/research.json` add to that. Ferry legs carry no sight.

`Game::look` is what the host sends to a player. It calls `view` and then removes the columns, sieges, crews, garrisons, buildings and battle reports that player cannot see. `Game::unseen` keeps the number of hidden troops per region, so rankings through `Game::garrisons` stay right. The client computes the same `Sight` after each update in `App::sight`. Use `App::shows(area)` before drawing anything new in the Region view, and `sight.troops(area)` before showing a forecast.

`App::veil` in `src/client/map.rs` writes the dark land into `#veil` and the lit land into `#seen`. The flat map shows `#veil` directly. `web/terrain.js` paints it into a texture on unit 6, and the shaders read it through `dark` and `gloomy` in `web/camera.js`. The scene hides its own houses, fields, lamps, cars and smoke there.

The borders of regions in the Region view use `STYLE.region` in `web/ribbons.js`. `ease` smooths the outline first. The dark casing of every line goes down before the bright cores, after woods and hills and before troops, so nothing covers a border. The other three views keep the borders they had.

`cargo test --locked --test sight` covers the rules and what the host leaves out. On 24 December 2026 all 123 Rust tests, formatting, native and WASM Clippy, and the five Node checks passed. In an isolated campaign the Region view was read at three zoom levels, by day and night, on the flat map and in a phone-sized window. A column from Viterbo to Siena lit the land along its road and left it dark after its defeat. Siena was read at 30%, 92% and 100% support, in the panel, on the map and on the attack card. Political was compared with the previous build.

### Weather, specialists and conquest on foot

`src/weather.rs` gives every province one sky per three hours (`SLOT`). `sky` is a pure function of `Game::climate`, the seat, the values in `data/climate.csv` and the time. It uses sums and products only, so the host and the browser get the same bits. Climate 0 means always clear, and `Game::new` starts there, which keeps rule tests simple. `src/main.rs` and `src/platform/games.rs` call `settle_climate` for new and loaded campaigns. The tables for marches, attacks, ferries and sight sit in `Weather::march`, `strength`, `sailing` and `sight`.

`Game::journey` is the one function for the time of a march. It walks the legs through the weather on the way, and the plan on the card, dispatch and course changes all call it. A battle uses the sky at the minute it begins, so previews call `battle_at`, `siege_estimate_at` and `enough` with the time of arrival. Only the attacker's strength changes. `Game::sight_range` takes the sky above the troops.

`Army` now has five numbers: infantry, armor, artillery, rangers, amphibians. `FOOT` tells soldiers from vehicles and `SCHOOL` names the regional level a branch uses. `Task::Special(slot)` trains the specialists of a building once `BRANCH` in `src/catalog.rs` finds their research. `roll_call` reads the three numbers of older saves, so the save version stays the same.

`Force` keeps soldiers on foot and vehicles apart, because vehicles gain up to `SHOCK` percent against troops on foot, for attackers and garrisons alike. A masked garrison publishes its total and the part of its vehicles, so a player's forecast equals the host's. A siege with `Siege::waiting()` has beaten the garrison without a soldier on foot. It has no end time, `next_event` skips it, and the first infantry or rangers to join start the occupation. `keep_foot` saves one soldier of a mixed army that wins.

The Weather view is `src/client/sky.rs`. `atmosphere` in `src/client/effects.rs` writes one marker per local area into `#showers`, and `shower` in `web/life.js` draws fog, clouds, rain, snow and lightning there. The flat map shows one sprite per province.

Run `cargo test --locked --test weather` for these rules. On 24 December 2026 all 138 Rust tests, formatting, native and WASM Clippy, and the five Node checks passed. In an isolated campaign a force of vehicles from Rieti beat the garrison of L'Aquila and waited, infantry and rangers joined it, and the city fell twelve hours later. A ranger was queued in Roma, an attack on Teramo in the rain showed its delay, and the Weather view was read in 3D, on the flat map and in a phone-sized window. Over a year of twelve climates the sky is clear 57 to 67% of the time.

### Reputation, capital and happiness

`src/reputation.rs` turns `Province::support` into a reputation from 0 to 100 for every government. `conquest_pct` multiplies happiness, reputation and the capital, and `src/siege.rs` stores the result in `Siege::duration_pct` when the attack arrives, so later changes leave a siege alone. `resistance_pct` scales the defense in `battle_at`. `defections` runs after the province day and moves provinces at `Rules::threshold`, which is 100 now. It saves as `joins_at`, so the 75 of older campaigns is ignored. The neutral reputation is 30 because a new campaign starts between 13 and 53 with a mean of 25, which keeps the old balance.

`src/capital.rs` stores one `Seat` per government in `Game::capitals`. Always ask `Game::capital(r)` or `is_capital(i)`. `Place::capital()` is only the historic regional capital, which still sets the starting population, the size of the model and the six victory points. `relocate` picks the largest remaining city when a capital changes hands. `migrate_capitals` fills the list for older saves. The save version stays at 12.

`src/client/happiness.rs` is the only place that changes happiness: taxes (`TaxRegion` sets every province), services, supply programs, jobs, the **Welfare state** card, the capital, and missions abroad. Economy shows the tax rate and links there, and Political links there through `mood_link`. Every button is a `Deed`, which shows its price or the reason it is not available. Numbers are in `data/conquest.json` and at the top of the two rule files. `cargo test --locked --test reputation` covers the rules.

On 24 December 2026 all 147 Rust tests, formatting, native and WASM Clippy, and the five Node checks passed. In isolated campaigns Emilia-Romagna moved its capital to Parma and switched Welfare state on, and Lazio won Terni with two missions and set one tax everywhere. The panel was read at 1024 and 390 pixels wide.

### Government and Research screens

`src/client/cabinet.rs` draws the government of the whole region. `PLANS` holds the four goals, each a form with its cards, best first. A plan only fills `App::reform`, the same draft the tiles change, and `Command::Reform` sends it. `App::desk` is the tile that is open: 0 for the form, then one per slot. `effects` lists every field of `Modifiers` once, for the tags at the top and for the difference in the bar, so a new modifier needs one line there. **Welfare state** belongs to the Happiness view: `fill` keeps it first through every plan and change of form, the policy lists leave it out, and its tile opens that view.

`src/client/research.rs` follows the research screen of Conflict of Nations. Tabs, rows and columns come from `branch`, `track` and `level` in `data/research.json`, and `model` names the picture. `Technology::effects` in `src/catalog.rs` writes the benefits as text, so add a line there with any new effect. `App::lab` is the open tab and `App::study` the selected project, or `unit:n` for a unit upgrade. `training_sites` finds the city that pays for one. The rules and prices of research are unchanged.

On 24 December 2026 all 138 Rust tests, formatting, native and WASM Clippy, and the five Node checks passed. `tests/victory_view.mjs` drafts a plan, takes a policy out and follows a missing requirement. In an isolated campaign as Toscana a plan was applied, Welfare state stayed through a second plan and its tile opened Happiness, projects were paid in part and unlocked, and both screens were read at 1440, 1024 and 390 pixels wide.

### Economy panel, warehouses and trucks

`src/client/warehouse.rs` draws the whole Goods tab: the eight goods with `Game::daily_net`, the warehouse and its trucks, and one desk for Buy, Send, Sell and Store. `App::market_good` is the good on the desk and `App::goods` the good on the map, so the map can show wealth while the desk keeps a good. Each quote looks for a road, so `ASKED` limits how many towns the desk asks on every redraw. The dialog behind **Choose another town** is still `src/client/market.rs`.

`src/warehouse.rs` holds the rules. A warehouse stands only at `World::depot`, the main town, and `Game::holds_town` decides who may build there. `Game::crew` answers how many own trucks take a trade, or 0 for hired ones that cost freight. `Route.trucks` and `Shipment.trucks` keep trucks busy, and `Game::park` frees them. Deliveries between players do not use trucks and still have no freight. `Game::move_warehouses` moves the warehouses of older saves from junctions into the town, with their stock, requests and schedules. `SAVE_VERSION` is unchanged.

Wood from deposits now goes to the stock of the town at midnight (`Game::dig`), so use `Game::tonight` and not `forecast_stock` when deposits matter. `Game::sell_surplus` lets computer governments sell goods 3 to 7. Tests that count listings must leave their sellers out.

Run `cargo test --locked --test warehouse` for these rules. On 24 December 2026, with the reputation, capital, Government and Research work merged in, all 155 Rust tests, formatting, native and WASM Clippy, and the five Node checks passed. In an isolated campaign Roma built a warehouse and a truck, stored food, sent food to Rieti for seven days, bought food from Terni and oil from Toscana, and sold wood to Grosseto. The panel was read on a wide and a phone-sized window.

### Sea lanes and ports

`data/sea.json` holds 39 harbors, 220 crossings and 488 lanes, drawn by `scripts/sea-lanes.mjs`. `src/sea.rs` adds them after the local areas, so the ids of the land in saves never change. `Way::Retired` keeps the old city to city ferries for trips that were under way.

`src/harbor.rs` has the rules. Troops go to sea from a port of their own, an ally or open borders, and land at a hostile city only where no port stands. Troops at an intersection of the province or besieging its city tear a port down. Siege ships (research **Naval gunnery**) shell it from another port. Goods need no port. The ferry cities start with a port, with Latina for Rome, which is 26 km inland. AI governments do not build ports yet. The save version stays at 12.

`src/client/works.rs` draws the port card, `src/client/map.rs` the ports and ships, `web/life.js` the buoys and merchant ships. `Game::sight` shows a harbor to whoever sees its city. A harbor has no cell, so never draw `#a{id}` for an area that fails `World::land`.

Run `cargo test --locked --test harbor` for these rules. On 24 December 2026, with all the other work joined, all 171 Rust tests, formatting, native and WASM Clippy, and the five Node checks passed. In an isolated campaign as Toscana siege ships from Livorno destroyed the port of Genova and came home. Later, besiegers tore the rebuilt port down, a force from Livorno landed in Oristano and took it, and a port was built there. The map was read in 3D, on the flat map and in a phone-sized window.

### Low-poly map

The 3D view was rebuilt in December 2026 as a low-poly world. The simulation, the save version and the SVG layer that carries labels, clicks and drags are unchanged. The flat map and the software-rendered icons remain the fallback.

`src/bin/terrain.rs -- --landscape` bakes `web/landscape.png`, one texel per map unit: elevation in red, province index in green (0 sea, 1 foreign, 2 and up provinces) and signed distance to the shore in blue. It keeps the ground level under roads, rivers from `data/rivers.json`, resource sites and towns, so flat paths and hit targets match the ground at any bearing, and it holds hills back from the south side of towns. Run it again after changing the projection, geography, rivers, province order or roads.

`web/terrain.js` cuts that image into three faceted meshes and picks one by zoom. The color of the provinces is painted into a texture from the same SVG paths, together with the glow along borders and the areas under occupation. `web/ribbons.js` lays roads, rivers, borders, cargo legs and marching routes on the ground. `web/scatter.js` plants woods and farms from a fixed hash and builds streets around each seat from the population Rust publishes in `data-towns`. `web/life.js` holds everything that only moves for show.

Meshes come from Rust: `src/client/models.rs` for units, vehicles and army buildings, `src/client/props.rs` for scenery. A vertex has eight numbers: position, packed color, a joint and the pivot of that joint. The vertex shader in `web/scene.js` moves joints, so legs, wheels, sails, barrels, flags and leaves animate on the GPU. Add a joint in both places. A mesh named `key-far` replaces `key` below 3.3 pixels per map unit.

`web/scene.js` finds what to draw in the SVG. Each `<use href="#m…">` in the labels, movement and scenery groups becomes a figure at the same spot. `data-hue` gives its banner and helmets the color of a region, `data-army` the men, armor, guns, rangers and amphibians of a squad, `data-battle` and `data-foe` a fight, `data-running` a march and `data-azimuth` a heading. Route paths with the classes `march lane` are drawn on the ground. A masked garrison publishes no `data-army`, so the map never shows more than the label does.

The scene lowers shadow size, resolution and frame rate in steps when frames run long. The opening view draws about 620,000 triangles per frame, shadows included, against 1,760,000 before the `-far` meshes.

On 23 December 2026 all 118 Rust tests, formatting, native and WASM Clippy, `tests/map_view.mjs`, `tests/map_gestures.mjs`, `tests/portal.mjs`, `tests/victory_view.mjs` and `tests/launcher.mjs` passed. In an isolated campaign in headless Chrome, checked the four modes, natural colors, rotation, the flat map, a browser without WebGL, day and night, marches from Frosinone, Rieti and Roma to L'Aquila, the battle and the occupation after it. The road and the note under the pointer were read for own columns, sieges and troops at rest, and buildings were clicked in Relations and Economy, also on the flat map without WebGL and in a phone-sized window. That browser renders in software, so the frame rate on a real graphics card is still to be measured.

Run `node tests/map_view.mjs` after building the release WebAssembly library. It checks the exported triangles, province, lane and buoy counts, camera anchor, projections and mode switching without opening a campaign. The game itself has no Node dependency. Use a separate working directory and port when testing the portable binary. The flat map and interactive SVG fallback remain available without a GPU.

The project root contains the active Rust host, WebAssembly client, web assets, saves and Windows release. Use the root source tree. For playtests, copy the portable build to a separate directory and use a separate port. A different port alone does not isolate a save.

### Comuni

Italy's 7,896 comuni, from the ISTAT 2026 TopoJSON in `data/comuni.topo.json`, are a presentation layer. The simulation still plays on the generated local areas, and saves, routes, sieges and sight are unchanged. `World::municipalities` in `src/comuni.rs` gives each comune of a province to the local area whose Voronoi cell covers most of it. The comune of the province city always joins the area of the seat, and an area left empty takes the comune under its center or the nearest one from a neighbour with more than one. Each land area's outline is then traced along the borders of its comuni. Harbour and sea areas keep their generated cells. `every_local_area_is_a_group_of_whole_comuni` checks the grouping, the seats and that every merged outline has the area of its comuni.

The host serves the file at `/api/comuni`. `web/bridge.js` loads it after the map and before the scene starts, so the territory texture, the veil and the hit targets already follow the comune borders. Without the file the client keeps the generated cells. `src/client/towns.rs` publishes one target per comune in `#comuni`, which forwards clicks and drops to its province, and from a scale of 6 pixels per map unit (`TOWNS`) it draws the comune borders inside the visible areas and the names around the view, larger comuni first. The scene lays those borders on the ground as the `comune` ribbon. The closest zoom, `CLOSEST` in `src/client/map.rs`, is now 24 pixels per map unit instead of 11. Pointing at a comune shows its local area, province and owner, but a building of the scene under the pointer still comes first.

To make comuni the playable unit later, the grouping already maps every comune to one area: the remaining work is in the simulation, the save format and the road network.

On 24 December 2026 all 156 Rust tests, formatting, native and WASM Clippy, `tests/map_view.mjs` (which now loads the comuni and zooms over Rome), `tests/map_gestures.mjs`, `tests/portal.mjs`, `tests/victory_view.mjs` and `tests/launcher.mjs` passed. In headless Chrome, as Lazio, checked the comune borders and names at 10 and 21 pixels per map unit in the 3D view, the Political view and the flat map, and the note under the pointer.

### Messages between players

`src/messages.rs` holds the rules. `Command::Message` costs the gold of `message` in `data/prices.json` and is refused while `Game::awaits_reply` says that the sender wrote last. Every pair of players has its own turn. `Game::view` leaves only a player's own conversations in `Game::messages`, so the words never reach another browser, and the history tells only the receiver that a message came. `forget_messages` clears them when a player leaves a region, so the next one does not read them. The list is part of the saved state with a serde default, `KEPT` limits each conversation and `SAVE_VERSION` is unchanged. The words are stored as typed: `safe` in `src/client/messages.rs` escapes them, so use it wherever they are shown.

All texts of the feature are in the `text` module at the top of `src/messages.rs` and of `src/client/messages.rs`. An update from the host changes only the parts of the open screen that differ, so the text being typed stays in place. `Command::ReadMessages` clears the badge.

`web/hold.js` measures the five seconds for the button and for Enter. This is a rule of the interface: the host checks the gold and the turn, and cannot check a finger. Updates pause during a press.

Run `cargo test --locked --test messages` and `node tests/hold.mjs`. `tests/portal.mjs` checks the same rules over HTTP between three accounts and across a restart. On 24 December 2026, in headless Chrome with two players, one of them on a phone-sized touch screen, a press that was too short kept the gold and the text, Enter sent after five seconds, the answer by a long touch opened the turn again, and HTML in a message stayed text.

### Website, accounts and administration

Three applications share one theme and one toolkit, `web/portal.css` and `web/kit.js`: the landing page at `/` (`web/home.*`), the players' pages under `/game` (`web/portal.*`) and the administration at `/admin/manage` (`web/manage.*`). The players' pages and the game call the currency tokens. The database, the packs and the API still say `coins`.

`web/flight.js` draws the landing page. It takes the terrain, ribbons, scenery and shaders of the game and flies through the seven stops of `TOUR`, one per scene of the page: Italy, a region, trade, war, the coast, night and the celebration. `CHOICE` is the still camera of the region picker on the page for a new game. `web/stage.js` runs it in a worker, or on the page where a worker cannot draw. The pictures `web/poster.webp`, `web/poster-tall.webp` and `web/night.webp` were taken from the flight and stay underneath. They are all a visitor sees with data saving on, without WebGL 2 or where a processor has to draw the scene. After a change to the look of the map, take them again.

`src/steward.rs` holds what an administrator may change inside a running game: `Region` and `Province` replace what they own, `Gift` adds to it, and `Notice` writes to the news. `Game::steward` checks every limit before it changes anything. A new owner goes through `change_owner`, as after a conquest. Work that an edit replaces is cancelled and paid back. The page sends the fields that were touched on top of fresh values, so a change by a player in the meantime survives.

`src/platform/admin.rs` answers `/api/admin` for accounts in `admins` and for the host computer itself. Every change writes one line to `audit`. Administrators cannot suspend, demote or delete themselves there. `adjustments` holds the tokens that did not come from a purchase or a boost, refunds and disputes included, and `billing::balance` adds them to the ledger. `paces` holds the clock of a game, from paused to 10×. `src/platform/settings.rs` keeps packs, boosts, the announcement, the links and the switches for the store and new accounts. A missing setting falls back to `data/prices.json`.

With live Stripe keys the store stays closed until an administrator opens it, and it refuses to open without links to the terms and the privacy policy and a support address. No real payment has been made with this version: the Stripe calls are tested with signed fixtures only.

On 24 December 2026 all 177 Rust tests, formatting, native and WASM Clippy, `tests/portal.mjs` (which now follows every file the pages name), `tests/map_view.mjs`, `tests/map_gestures.mjs`, `tests/victory_view.mjs` and `tests/launcher.mjs` passed. In headless Chrome, went through sign-up from a region picked on the landing page, a new game, an invite link in a second browser, the clock, renaming, handing over, leaving, deleting, a purchase, recovery, a wrong password and deleting the account. In the administration, changed tokens, refunded a purchase, edited a region and a province from the map, changed its owner, sent a gift and a message, moved a player, changed the clock and the rules, edited the store and the announcement, and created, promoted, suspended and deleted an account. Looked at every page at 1440 and 390 pixels wide. That browser renders in software, so the frame rate of the landing page on a real graphics card is still to be measured.

## Version 8

Politics and economy now follow Civilization VI and Europa Universalis, and the campaign can be played online. Save version 8.

`src/politics.rs` holds the five forms of government, their economic, military, diplomatic and wildcard slots and thirteen policy cards. `Game::mods` folds a region's form and cards into one `Modifiers` value, and the existing formulas read it: tax revenue, garrison upkeep, influence, attack, defense, march time, duty, freight, investment cost, loans, interest, happiness target, mission support, pact dividends and goodwill with computer governments. `src/treasury.rs` turns the midnight budget into a `Ledger` of taxes, upkeep, pact dividends, tribute and interest. `Game::income` is its total, so the top bar, the ledger and midnight always agree. Loans, emergency loans, bankruptcy, army pay and tribute live there. Army pay scales upkeep and, through `Game::morale`, the attack and defense strength used by battles and forecasts.

`src/treaty.rs` adds declared wars. `casus_belli` picks reconquest, defense of an ally, retaliation, rivalry or a surprise war. `aggression` in `src/diplomacy.rs` opens the war when an attack or a declaration targets a government it is not at war with, and the defender's allies join. Only a surprise war uses the old reactions of every friend; a justified war uses milder `justified` reactions. `hostility_check` blocks attacks during a truce, a non-aggression pact or an alliance, on the host and in the attack plan. Battles and captures move the war score. Deals are an `Offer` of terms (gold, tribute, influence, provinces) both ways plus pledges (peace, trade pact, open borders, non-aggression, alliance) and passage. A computer government answers at once from `consider`, the same list of reasons the deal screen shows. A player gets a `Proposal` for 24 game hours, can accept, decline or counter, and `offer_check` runs again when it is accepted. Peace sends besiegers home before any province changes hands, then starts a five-day truce.

Online play keeps one simulation on the host. `src/lobby.rs` stores a `Seat` per region with a name, and `Game::view` returns the world as one seat sees it: events carry a `to` mask of the regions notified and an `only` mask for private events, and proposals are filtered to their two parties. `src/main.rs` maps each browser's random `X-Player` key to a seat, saves the map in `saves/players.json`, answers unseated keys with status 401 and the lobby and sets `Game::region` to the caller's seat before every command. Clock, admin and edit commands answer only to loopback requests. `--online` binds to every interface and prints the network address.

The client HUD was rebuilt after Civilization VI in `src/client/hud.rs`, before the December 2026 controls above: a top bar of yields, round launch buttons, a leader ribbon sorted by war, players, treaties and opinion, a minimap dock with the lens panel, an action button for play, pause, proposals or the read-only clock, and stacked notifications collected from new events. The old header, tool row and layer list are gone. `src/client/cabinet.rs` draws the government screen, `src/client/treaties.rs` the diplomacy, deal, proposals, war and rankings screens. The Political mode gains a treaties lens. Keys G, D, B and W open the new screens.

On 21 December 2026 all 71 Rust tests passed, including eight new tests in `tests/politics.rs` for governments and the tax preview, army pay, casus belli, allies joining and peace with a truce, private proposals between players, ceded provinces, loans and bankruptcy, and the migration of a version 7 save. Formatting, native and WASM Clippy and `node tests/map_view.mjs` passed. With the host on a test port, a script exercised seating, 401 lobbies, a taken region, a remote admin command refused with 403, private proposals between two seats, an accepted pact and a blocked declaration. In Chrome, checked the HUD at 1440, 1024 and 390 pixels wide, the government, diplomacy, ledger, deal, war, proposals and rankings screens, borrowing and repaying, army pay in the attack forecast, a pact with Toscana and an attack plan that declares war. Two browsers then played one campaign: the second joined from the lobby as Umbria, declared war on Lazio and offered peace for 200 gold, and the host saw the war, the notifications and the proposal and accepted it.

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

The simulation in `src/shipping.rs` computes a time-weighted route over local roads and sea lanes. A launch reserves storage and treasury capacity, removes cargo and debits the buyer. At delivery it credits goods to the destination and protected proceeds to the original seller. Changes in ownership and trade restrictions affect future dispatches. Only eligible arrivals generate goodwill. Recheck reservations whenever adding sources of stock or gold.

In Economy, Goods and Budget share the inspector. `src/client/fleet.rs` handles route framing, tracking, leg direction and the inspector. `src/client/models.rs` builds meshes and projects each vehicle at twelve headings into cached SVG image definitions. The browser interpolates rendered positions between server updates. The regions, cities, routes and picking use the same camera pitch. Rebuild the release WASM first and the portable binary second, as described in GUIDE.md.

On 20 December 2026 all 46 Rust tests passed, including contract timing, arrival, migration, protected payments, storage reservations and route pricing. Formatting and native and WASM Clippy checks passed. Tested the Windows portable build in WebKit using a separate save directory. Verified v4 migration, v5 transit after restart, direct vehicle selection, reverse route labels, ferry travel, narrow layout, cancellation after midnight, receipts, budgets, switching regions and Army commands. The game map uses stylized links between seats, with no street-level routing or free orbit camera.

## Version 4

The Political map evaluates each province against the current command region. Government opinion is directional. Index the observer first and the subject second. Attack consequences apply at dispatch. Orders remember the defender so the same attack does not trigger a second penalty on arrival. The Army forecast uses the same reaction list. Foreign opinions start neutral. Only computer governments react automatically.

The economy uses the camp's fifths of a unit for storage and whole units for quotes. Both treasuries and both stores settle together. Computer governments can gain goodwill once daily per pair. Trades with human partners require a negotiated pact. Contracts lock in the initial quote and repeat on the next six midnights. Each midnight processes camp work and local projects, income including pact dividends, scheduled deliveries, provincial demand and social changes, then arrivals. See GUIDE.md for examples and the source map.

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

- The simulator keeps one campaign with a random key in each browser. Account games have their own page, clock and players. Computer governments defend, run their economies and answer deals, but never declare wars or propose deals themselves.
- The province map is a local tactical layout. The Italy map uses province borders, generated local areas, generated roads and the sea lanes of `data/sea.json`. Roads are straight links between area centers, not a real street network. AI governments answer passage requests by opinion alone and never ask for passage themselves. Attacks fight one battle with the whole garrison, then occupy without further combat unless defenders return. One posted detachment can be positioned per province. Local job changes take effect immediately, while worker transfers travel between town halls.
- If expanding combat, decide how multiple independent formations should share the garrison and fort cover. Keep the existing deterministic arrival tests and add tests for the chosen policy before replacing the one-post rule.
- Check physical touch devices, browser zoom, small landscape screens and accessibility with a screen reader. Test older saves with the actual dataset order intact.
