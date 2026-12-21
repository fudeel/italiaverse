# ItaliaVersalis • playtesting and developer handoff

The [README](README.md) contains launch instructions, controls, credits and the completion checklist. This guide gives repeatable scenarios, expected outcomes and the implementation path for the next contributor.

## 1. Start a test campaign

1. Start the Windows executable or run `cargo run --locked -- --open` from the project directory.
2. Open [the local campaign](http://127.0.0.1:8080/) if it did not appear automatically. No account is required.
3. Check the region tile. The first launch selects Lazio and centers Roma. Click the tile to take control of another region.
4. For repeatable tests, switch to Lazio, then choose **Admin → Reset campaign → Reset and start again**. This overwrites the active game. Back up any progress you want to keep first.
5. The clock should show 1 Jan 2026, 08:00, paused. Lazio begins with 2,450 gold, 120 influence and 20,500 troops.

## 2. Manage workers and armies

Choose **Army** and select an owned province. Switch between **Italy** for strategic orders and **Province** for local work. Army keeps your workers and troops separate inside the same inspector. The following practice steps are independent of the capture example below.

1. Choose **Workers** in Roma. A camp starts with 12 workers, including one idle worker. Click the town hall and then **Build sites** to assign the idle worker. A four-person crew finishes an arsenal in 90 game minutes. At least one builder must remain during construction.
2. Select an empty plot on the meadow. Choose **Build** beside the arsenal. Press **Play** or **Skip to completion** to advance the campaign clock. The top bar's double-chevron advances to the next event anywhere in Italy.
3. Choose **Train** and queue infantry and artillery. Production buildings operate independently while construction and hiring continue. Each building processes up to five orders in sequence, sharing its queue with unit research. The builders share one queue. The town hall hires workers up to a total of 24. Click the cross on a pending order to cancel it and reclaim its cost, subject to storage limits.
4. To send newly trained troops to the frontier, click **Rally point** and select Rieti. New troops begin a normal reinforcement march upon completion. Selecting Roma again keeps them home. A full destination leaves the new troops at home. Losing either province clears the route.
5. Click a completed building in the camp to improve it or remove it. Zoom in on the selected province on the main map to see and inspect completed buildings. Use **Train** to research a troop upgrade for every province you control, including existing and traveling units. Level 2 gives 25% extra base strength and level 3 gives 50%.

| Site | Function | Base output or bonus |
| --- | --- | --- |
| Town hall | Hire one worker in one hour | 30 gold and 40 food |
| Barracks | Infantry | 500 in 60 minutes |
| Motor pool | Armor | 250 in 90 minutes |
| Arsenal | Artillery | 100 in 120 minutes |
| Radar post | Local defense | +450 per level |
| Command bunker | Local defense | +1,200 per level |

Every province has six plots in addition to the town hall. Multiple radar posts are allowed. Each other building has a limit of one per province. Training time divides by the level of the building. A building under renovation cannot train troops. Demolition frees the plot without a refund. On a change of government, workers, completed structures and supplies remain in place. Unfinished work and rally orders clear.

Farmers, woodcutters and quarry workers each produce 12 food, timber or stone per game hour, stored locally up to 9,999 per resource. More builders shorten construction time. These assignments leave employment and tax calculations intact. The regional treasury pays gold costs. Garrison upkeep still depends on troop count.

### Split a crew and move workers

On the province map, choose the farm, adjust the worker count and choose the pond. A pond holds three fishers who each generate 24 food per hour. Clicking or dragging to the town hall frees workers for other jobs. A local assignment changes production immediately. Builders work on the shared building queue in order.

To move people between provinces, select workers at any job and switch to **Italy**. Select a friendly province with space and confirm the transfer. Workers stop producing when they leave. They travel directly, reserve capacity against the 24-worker limit and arrive idle. If control changes, they try their home and then other friendly towns. If every friendly town is full they disperse. The mode's clock button lists active transfers and other army work.

### Position a detachment

In **Province**, choose a soldier type or drag a box around multiple troop markers. You can set exact numbers in Troops. Click a position or drag the force. One posted detachment per province can take cover within ten local map units of a radar post or command bunker. It adds 10% of its headcount to base defense. The displayed troop totals already include this detachment. Repositioning replaces its previous post. Regroup clears the post. Marching and combat reduce the posted counts when fewer soldiers remain.

### Capture a province near Roma

1. Select **Roma → Army → Troops → Reinforce Rieti**. Enter **4,400** infantry. The origin immediately drops to 4,000. The soldiers are in transit.
2. Press Play to watch the march. For a reproducible instant test, leave the game paused and click the double-chevron at the top or **Admin → Active orders → Skip to next event**.
3. Rieti now has **8,000** troops. Select **Rieti → Army → Troops → Attack L'Aquila**. Send **7,800** troops.
4. Skip to the next arrival. The column halts in L'Aquila's first local area and the battle against 5,600 defenders begins. Smoke and flames rise over the area and the label counts down 5 h 21 min. Skip again. Lazio wins with 1,080 troops left and starts occupying the seat. L'Aquila is the seat of Abruzzo's capital, so this takes 12 hours. Skip once more. The province changes to Lazio's color, the survivors become its garrison and Rieti has 200 troops left. Open the event log to verify each stage.
5. For a losing case, reset and send just 2,800 troops from Rieti into L'Aquila. The battle runs its course and the defenders hold. Each battle reduces happiness by 15 points and prosperity by 8 on either outcome, bounded at zero. An occupation without defenders costs the same once, when it starts.

Attack strength must **exceed** defense at arrival. Infantry contribute 1 strength per soldier, armor 1.6 and artillery 1.3, before regional upgrades. The defender gains 10% plus one percentage point per five happiness points. Each artillery soldier bypasses four points of fort defense. The campaign defense multiplier applies to the combined result. Pure armor takes two thirds of normal travel time. Artillery slows a column by 25%.

**Suggest** chooses a proportional force in 1% steps, aiming to exceed the current defense by 10%. The forecast estimates casualties from the same calculation used at arrival. If the attack succeeds, it loses the fraction of troops equal to defense divided by attack strength, rounded down. Otherwise, all attackers are lost and the defenders lose three quarters of the corresponding attack-to-defense fraction. The surviving force keeps its composition as closely as possible. The attack fee is 50 gold plus 1 per complete 100 troops.

Conquest takes time. An attack marches only to the first local area of its target, where it fights the garrison. A battle lasts two hours plus half an hour per 1,000 strength of the weaker side, up to 12 hours, and the rules above decide it when it ends. Once no defender is left, the army occupies the local areas along the road to the seat, one after another. Each takes six hours, and the seat of a regional capital takes twelve. The province changes owner when its seat falls. Defenders who reach the province during the occupation stop it and a new battle starts at once. A second column from the same government joins the siege. If the province changes hands meanwhile, the besiegers join its garrison when they belong to the new owner, or face the new defender otherwise. Occupied areas take the attacker's color with a hatch. The march plan shows when the province would fall, and the clock button lists every battle and occupation.

Troops march by road between local areas. Each province splits into three to six local areas, and roads join neighboring areas inside a province and across every shared border. The six ferry links in `src/geo.rs` join the central areas of their ports. A march takes 60 minutes plus 4 per road kilometre, scaled by the travel rule and the column's composition. Your own areas are always open. An attack may also enter its target province. Every other area, including other provinces of the target's government, needs passage from its owner. Civilian missions can still reach any foreign province directly.

### Fortify a road and watch the crews

1. Press 4, select Roma and open **Fortify**. Set the crew to 4 and choose **Watchtower**. The camera closes in on Roma and the grid appears.
2. Click a green square a few squares off a trunk road. The hint names the town the workers come from. Choose **Wall**, click a square across the road, then another a few squares away: the preview shows the line and its cost.
3. Press Space. The crews follow the road, slow down in open country and build. Each structure is ready after its labor divided by the crew: 960 worker-minutes for a watchtower, 240 for a wall square. They walk home when done and the town's idle workers return.
4. Declare war on Abruzzo and attack L'Aquila from Rieti. When the siege comes within 5 km of Abruzzo's watchtower near L'Aquila, the tower fires and the besiegers lose 40 soldiers every half hour. Outside your sight the land turns dark and the garrisons there disappear.

## 3. Win a province without fighting

1. Start with fresh Lazio. Choose **Political → Missions** from an owned province. The directory ranks targets by support for your rule. Choose **Terni**, or click it north of Roma.
2. Under **Peaceful accession**, select **Diplomatic mission**. The forecast should read **53% → 88%**. Umbria's opinion contributes four points. The starting treasury covers the fee of 40 gold and 15 influence.
3. Send the envoy. Skip to arrival. Terni joins Lazio with all 1,600 defenders preserved. No battle occurred.
4. Repeat on a fresh game with **Propaganda** or **Economic aid**. Both also succeed in Terni. For a tougher test choose a prosperous province and send multiple missions.
5. To see the opposite outcome, start over and edit Terni. Set employment, prosperity and happiness to 100 and tax to 0. With zero campaign points the same diplomat now reaches just 24%. The province stays in Umbria.

Support starts with 30% of unhappiness, 20% of unemployment, 20% of the tax rate and 10% of lost prosperity. The sum rounds down. The sender's previous campaign points are added. Each mission checks the current conditions when it **arrives**.

| Mission | Gold | Influence | Campaign points |
| --- | ---: | ---: | --- |
| Diplomatic mission | 40 | 15 | 20 plus 1 per 5 tax points |
| Propaganda | 90 | 8 | 14 plus 1 per 4 unhappiness points |
| Economic aid | 250 | 0 | 18 plus 1 per 4 unemployment points and 1 per 6 lost prosperity points |

A successful peaceful transfer raises happiness by up to 12 points. All campaign points on a province clear when it changes owner. Each region tracks its own progress. At the default settings reaching 75% on arrival wins the province. Entering high numbers in the editor alone does not trigger a transfer.

### Public opinion and government relations

The Political map always looks toward the region you command. A green province welcomes your rule, a red one opposes it and a gold one is undecided. The bright border traces your territory. Switch sides with the shield to see a different perspective. **Army** still colors provinces by controller.

At home, opinion combines happiness minus 50, one third of the combined jobs and wealth above or below 120, and 25 minus the tax rate. Abroad, start with the owner's opinion of you. Add twice the local accession support percentage minus 50, limited to −25 through +65. The final score stays between −100 and +100. The separate support percentage determines peaceful accession.

Governments have their own views of each other. In **Political → Relations**, pick a region to see both opinions, governments that favor or oppose it, and the consequences of an attack. Each full ten points of the owner's opinion of you adds or subtracts one point from the base mission gain above. On arrival, diplomacy adds 4 to their opinion, aid adds 10 and propaganda costs 15.

| Action | Consequence |
| --- | --- |
| State visit | Transfer 100 gold and spend 8 influence. Their opinion rises 20 and yours rises 10. Each pair can host a visit from the same sender once every 24 game hours. |
| Sign a trade pact | Requires open markets and at least +30 both ways. Spend 15 influence. Both sides gain 5 opinion, pay no duties on new contracts and receive 12 gold each midnight. Negative opinion on either side ends the pact. Voluntary withdrawal costs 15 opinion. |
| Embargo | Spend 5 influence, lose 20 opinion and close all bilateral trade and pacts. Lifting your own embargo restores 5 opinion. Both governments must lift their restrictions. |
| Attack | An attack on a government you are not at war with declares war first. Without a casus belli this is a surprise war: the target's opinion drops to −70 or worse and yours falls 25, governments friendly to the target (+30 or more), including pact partners, turn hostile toward you, and rivals at −30 or below can gain 8 opinion if the target was above −50. With a casus belli the target falls 35, to −50 at best, its pact partners and allies lose 20 opinion of you and its friends 10. Attacks during a war cause no new reactions. |

### Local areas, roads and passage

Zoom in to see local area outlines and roads. Zoom further to read area names. In **Army → Italy**, click one of your armies to select it. A ring marks it and your armies stay on the map at every zoom. Hover any province and the map draws the best permitted road at once with its travel time, or the shortest corridor with each closed area hatched in red. Click, right-click or drag the army onto the province to open the march plan. Only the selected army marches: the plan never picks troops from another province. It docks beside the map at every screen width, so the whole road stays in view. Your areas are green, foreign open areas violet, the target orange and closed areas red. Click another province to change the target, or click another army to march with it instead. **Esc** closes the plan and keeps the army selected. A foreign province's panel also lists your nearest armies under **Attack with**. **Attack…** and **March without passage…** open a confirmation with the odds, the closed areas crossed and every opinion that changes at dispatch. Press **Enter** to send or **Esc** to go back.

Crossing closed areas without passage is trespass. At dispatch each owner's opinion of you falls by 35, to −60 at best and −100 at worst, which closes trade and passage with them. If that owner is also the victim or a friend of the victim, the stronger reaction applies once. Cargo cannot trespass. Its route still needs passage.

When a route is closed, the plan offers one request per government that owns a closed area. Each request costs 6 influence plus 2 per area, for up to 24 areas. The owner accepts when its opinion of you, plus 20 with a pact, minus 3 per requested area, is zero or better. The card shows that expected answer. A grant lasts seven days, until midnight after the seventh day. A refusal means that government will not hear you again for 24 hours. An embargo or mutual hostility at −50 closes all passage. Grants also end when the area changes hands or the owner revokes them, which costs 10 of the guest's opinion. **Political** lists the local areas of the selected province, who may cross them and a passage request. **Relations** shows passage in both directions and offers **Revoke passage** when you have granted any.

As Lazio in a new game, open **Army → Italy** and drag Roma's soldiers onto **Napoli**. Two Caserta areas held by Campania block the road. Campania's opinion of Lazio is −42, so the request is expected to fail, and a refusal stops further requests for a day. Drag onto **Firenze** instead. Three Toscana areas block that road, but Toscana is friendly and the request scores +33. Once Toscana agrees, the plan routes through the granted areas. Without asking, **Attack…** crosses them as trespass and the confirmation lists Toscana's drop. Attacking Firenze still turns Toscana hostile at dispatch, which closes its roads to Lazio again. Troops already marching keep their route.

Try **Army → Rieti → Attack Terni** as Lazio in a new game. Review the forecast. Toscana starts friendly to both Lazio and Umbria. Dispatching the attack turns Toscana against Lazio and closes its markets, even if the troops lose. This happens once at dispatch. If the destination changes hands before combat, the new defender also reacts on arrival. The campaign history records the reactions.

### Exchange goods and manage shortages

![Economy with a timber hauler traveling from Massa to Roma and an armored payment heading back to Massa](docs/Convoys.png)

To reproduce this trip in a new Lazio campaign, choose **Roma → Economy → Timber → Dispatch**. Select **Massa** under Toscana, import 100 units and confirm. Press Play to move both vehicles or choose **Fleet** to follow a different shipment.

1. Open **Economy**, select a province and choose **Food**, **Timber** or **Stone**. The signed map values show a full day of worker output minus demand. The inspector projects the next midnight using current stocks, production for the remaining hours and scheduled shipments. **Accounts** lists likely shortages across your territory.
2. Choose **Dispatch**. Select your province and another town. Choose import or export and a quantity of 50–500 in lots of 50. **Best offer** compares valid foreign offers after expenses. For domestic transfers, choose one of your other towns. You pay only freight.
3. Check both stock counts, the goods value, fees and the treasury forecast. Goods leave immediately and take up reserved space at the destination. The buyer pays at dispatch. The seller receives protected proceeds when the shipment arrives. A foreign seller keeps at least one fifth of daily demand. A foreign buyer keeps 100 gold and buys up to two days of demand. Full warehouses cannot receive shipments.
4. Choose **7 deliveries** for one departure now and six more at successive midnights. The quote locks in for the contract. **Routes** lets either participant cancel future deliveries. Lost ownership, a closed market, insufficient funds or unavailable goods or storage end a contract without charging for the missing shipment. Forecasts assume dispatches succeed. Goods still in transit at midnight cannot meet that night’s demand.

Market prices respond to the foreign town's stock, demand and wealth. Freight costs 2 gold per lot plus 1 per complete 140 km of the planned route and 1 per ferry crossing. Each completed market hall cuts freight by one gold per lot, to a minimum of one. Duty uses the lower of the two opinions. A negative value costs 20%, zero through +29 costs 10% and +30 or better costs 4%. A pact removes duty. At −50 or worse either way, markets close. The first eligible foreign arrival per pair each day improves both opinions by 3 if control is unchanged and trade is open.

Use **Fleet** to review moving cargoes. Select any listed shipment or click a vehicle. The route follows roads between local areas and the ferry links. Cargo may cross your areas and the partner's. Any other government's areas need its passage, so the exchange dialog shows the same route card and passage requests as the march plan. A contract ends at midnight when its road closes. **A** marks departure and **B** marks arrival. Select the gold payment to reverse the itinerary. Trucks carry timber, food and stone on roads, and cargo vessels handle sea legs. Internal transfers pay freight only. **Skip to arrival** pauses the simulation at the selected shipment’s exact delivery time. An embargo stops future departures. Goods underway still reach the receiving warehouse, even if it has changed hands. Armored payments always reach the original seller.

Households and workshops consume local goods after arrivals and scheduled departures. Unmet food demand costs 3 happiness, a timber shortage costs 2 employment and a stone shortage costs 2 wealth. Daily demand varies with local specialization, population, troops, employment and wealth. Assign workers in **Army** to increase supply. Alternatively, spend 300 units once per good per day on community kitchens (+6 happiness), workshop grants (+6 employment) or road repairs (+6 wealth). This also makes space for imports in a full warehouse.

### Economy and Happiness

**Economy** maps wealth by color and net daily gold by number. Accounts ranks your provinces by net income. Choose **Budget** and use the tax slider for a preview, then apply the rate. A market hall costs 320 gold and adds 18 employment and 14 wealth on completion after 12 hours, capped at 100. It can be built once.

**Happiness** maps current happiness. The Wellbeing list starts with the lowest values. Food relief costs 80 gold and adds up to 8 points once per province per day. Public fountains cost 260 gold and permanently add 8 to the local target after 8 hours. Both public projects use separate timers and leave all six army plots free. They stay with the province.

### Government, ledger and rankings

1. Press **G** or the crown button for **Government**. The left card shows your form of government and its bonus. Pick **Merchant republic**: its slots become two economic, one diplomatic and one wildcard. Click **Tax reform** in the library to place it, then click it in its slot to take it out again. The verdict at the bottom lists the influence cost and the reason a choice is not allowed. **Enact** applies it. **Technocracy** stays disabled until you hold eight provinces, and a new form waits three days after the last one.
2. Press **B** for the **Ledger**. Tonight's income and expenses add up to the net shown in the top bar. **Borrow** adds 500 gold and a loan, and the interest line grows by 10. **Repay** returns it. Drag the army pay slider to 60%: the preview shows lower upkeep and combat strength at 80%. Release the slider to apply it, then check the attack plan of any army, whose forecast now uses the lower strength.
3. When the midnight net is negative the ledger warns how many loans are left before bankruptcy. At midnight a shortfall takes emergency loans up to your limit of three plus one for every two provinces. With no credit left the region goes bankrupt: its loans and the tributes it owes are cancelled, every province loses 10 happiness and 5 wealth and reputation falls by 20.
4. Press **W** for **Rankings**. The score adds 100 per province, people, gold, troops and reputation.

| Card | Slot | Effect |
| --- | --- | --- |
| Tax reform | Economic | +10% tax revenue |
| Free ports | Economic | Half duty and −1 freight per lot |
| Public works | Economic | Fund local jobs for 150 gold |
| Central bank | Economic | Half loan interest, two more loans |
| Welfare state | Economic | +5 happiness target, −5% tax |
| Conscription | Military | −50% garrison upkeep |
| Fortress doctrine | Military | +10% defense |
| Rapid deployment | Military | −15% march time |
| Shock troops | Military | +10% attack |
| Cultural exchange | Diplomatic | +3 influence a day |
| Envoy corps | Diplomatic | +5 support per mission |
| Trade league | Diplomatic | +6 gold a day per trade pact |
| Good neighbors | Diplomatic | +15 with computer governments |

### Deals, wars and peace

1. As Lazio in a new game, press **D**. Choose **Toscana** in the list, then **Make a deal**. Offer 300 gold and add **Trade pact**. Toscana's verdict lists its reasons with their weights: its opinion of you, your reputation, what you offer and the pact. A positive total means yes. Press **Send**. Toscana accepts at once, the gold moves and Toscana's crest in the ribbon turns to a pact.
2. Select the army in Rieti and click **L'Aquila**. The attack plan reads **An attack declares war · Surprise war · reputation −15**. Open **Diplomacy → Abruzzo → Declare war** to see the same casus belli with the allies who would join and the fallout. Declare. The top bar shows a war badge and the ribbon a red crest.
3. Each battle won moves the war score by 10 and each captured province by 25, or 50 for a regional capital. The war line in **Diplomacy** shows the score as a tug of war from −100 to +100.
4. Choose **Offer peace**. Ask for gold or a province you have taken and watch the verdict: the computer weighs the war score, four points for each day of war up to 30, and what you ask. When it accepts, provinces change hands, besiegers go home and a five-day truce starts. Neither side can attack during the truce.
5. A non-aggression pact or an alliance also rules out war. **Relations** offers **Leave alliance** and **Close borders**. Leaving an alliance costs 25 of their opinion and 10 reputation.

Deals may carry gold now, a daily tribute for ten days of up to 500 gold, influence, provinces and five treaties: peace, trade pact, open borders, non-aggression pact and defensive alliance. Open borders and non-aggression pacts last ten days. Alliances last until a side leaves. Reputation starts at 50, moves back toward 50 by one point each midnight and adds half its distance from 50 to every deal you offer.

### Weather and celebrations

Fog gathers in the Po plain and the inland basins from late evening, is thickest around dawn and lifts by late morning. Some days stay clear and others stay murky. Provinces at 85 happiness or more celebrate with party balloons and fireworks, which glow brightest at night. From 92 a hot-air balloon rises and coastal towns moor yachts and motor cruisers offshore. A province whose army buildings add up to four levels or more gets a factory with smoking chimneys beside the town. Eight levels or more cover it in smog. Battles raise dark smoke, flames and muzzle flashes, and occupied areas smoulder. The cloud button beside the zoom controls turns weather and effects off. With reduced motion set in the operating system the effects stay still.

## 4. Exercise the admin controls

1. **Province editor** — Select a province and choose **Admin → Province editor**. Change owner, garrison, population, campaign points, happiness, employment, tax rate and prosperity. The campaign points belong to the region currently under your command.
2. **Regional economy** — Tick the checkbox at the bottom of the province editor. Happiness, employment, taxes and prosperity apply across its original geographic region, even after conquest. Owner, population, campaign points and troops apply only to the selected province. Switch to Economy or Happiness to inspect the result.
3. **Regional reserves** — Take command of the region you want to change. In Admin, edit its gold and influence. The command applies immediately.
4. **Campaign rules** — Adjust the support threshold, defense percentage, travel time, tax revenue and daily influence. 100% is the base multiplier. 0% travel time schedules arrival one game minute later. Use Skip to next event for instant resolution. Existing orders retain their arrival times. Defense and support use the current rules at resolution.
5. **Simulation clock** — Use custom speed, jump by hours, advance one or seven days, or resolve just the next group of simultaneous arrivals. One day is 1,440 game minutes. A jump does not change the play/pause setting.
6. **Economy** — On your own land, **Economy → Budget** sets taxes or spends 200 gold on up to 12 employment points, 8 prosperity and 5 happiness. At midnight taxes above 55% cost one employment point. Rates below 20% create one. Happiness and prosperity move toward their targets by at most one point each day. The default regional influence gain is 5 per day.
7. **Competing orders** — Dispatch a mission, pause and switch sides. Queue a response from the rival. The original sender stays attached to each order. Ties resolve in dispatch order. At midnight camp work, worker arrivals and civic projects complete first. The daily economy updates before troop and diplomatic arrivals.
8. **Persistence** — Pause with an order in flight, stop the host and restart it. Verify that the order and edited values survive, and time is paused. The host writes through a temporary file before replacing the save.
9. **Online play** — Start the host with `--online`, then open the printed network address from a second computer or a private browser window. The newcomer sees the lobby: enter a name and pick a free region. The host's ribbon shows the new player's name and an online light. From the second browser declare war on the host and offer peace for 200 gold. The host's action button turns into **Answer proposal**, and **Proposals** offers **Counter**, **Decline** and **Accept**. Only the two parties see the proposal. Time controls and admin answer only to the host computer. Another browser may claim a region whose player has been away for 20 seconds.

## 5. Build, test and package

Use current stable Rust with Edition 2024 support, the native linker and the WebAssembly standard library. Development uses a local Rust host plus a WebAssembly library. The normal host launch builds the client automatically. To use a client you already built, run `cargo run --locked -- --skip-build`.

```powershell
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --lib --target wasm32-unknown-unknown -- -D warnings
```

The Windows build embeds all game assets. Stop any running copy before replacing it. Run both builds in order after changing the client or shared rules.

```powershell
cargo build --locked --release --lib --target wasm32-unknown-unknown --target-dir target
cargo build --locked --release --features portable --bin italiaversalis --target-dir target
Copy-Item -LiteralPath target/release/italiaversalis.exe -Destination ItaliaVersalis.exe
```

`powershell -ExecutionPolicy Bypass -File update.ps1` runs the same three steps and refuses while the game is running.

The portable binary saves beside itself under `saves/`. Pass `--no-open` to suppress automatic browser launch. For an isolated test, copy the portable executable to a separate directory and use `--no-open --port 15886`. Only the separate directory isolates the save. When redistributing the binary keep the map attribution and font licenses with it. The generated executable, Cargo build outputs and saves are excluded from source control.

If port 8080 is busy, stop the previous host before starting another instance. For a damaged save, stop the host and move the save to a backup location. Starting with the save absent creates a clean campaign. If a browser still shows previous artwork after a rebuild, use Ctrl+F5.

## 6. Source map

| Location | Responsibility |
| --- | --- |
| `src/field.rs`, `src/client/field.rs` | Civilian groups, projects, defensive positions, tactical view and selection |
| `src/camp.rs` | Worker assignments, local stores, queues, upgrades, rally routes, army composition and battle previews |
| `src/diplomacy.rs`, `src/client/council.rs` | Opinions, reaction forecasts, political actions and the relations screen |
| `src/politics.rs`, `src/client/cabinet.rs` | Forms of government, policy cards and their modifiers, rankings, the government screen and the ledger |
| `src/treasury.rs` | Midnight budget, the ledger lines, loans, bankruptcy, army pay and tribute |
| `src/treaty.rs`, `src/client/treaties.rs` | Casus belli, wars, war score, truces, treaties, reputation, deals and proposals, and their screens |
| `src/lobby.rs` | Player seats, names and the view of the world from one seat |
| `src/client/hud.rs` | Top bar, launch buttons, leader ribbon, lenses, action button, notifications and the lobby |
| `tests/politics.rs` | Governments, army pay, casus belli, allies, peace and truces, private proposals, ceded provinces, loans and bankruptcy, and migration |
| `src/economy.rs`, `src/client/market.rs` | Civilian demand, shortages, public works, quotes, trade transfers and contracts |
| `src/shipping.rs`, `src/client/fleet.rs` | Road routing over local areas, timed trips, protected payments, the shipment inspector and map tracking |
| `src/areas.rs` | Local areas inside each province, their names, outlines and the road network |
| `src/passage.rs`, `src/client/roads.rs` | Passage rights, permitted routes, negotiation, the live route preview and route cards |
| `tests/passage.rs` | Passage grants, refusals, expiry, revocation, trespass, cargo routes and migration |
| `tests/statecraft.rs` | Political, trade, migration and replay checks |
| `src/client/barracks.rs` | Interactive camp, rally points, workers and mixed-force dispatch |
| `src/game.rs` | Game state, commands, economic changes, support, combat, events, arrival scheduling, rules and validation |
| `src/works.rs`, `src/client/works.rs`, `tests/works.rs` | The map grid, watchtowers and walls, work crews and sorties with timed waypoints, tower fire, walls that stop columns, the Fortify tab, placement preview and structure card |
| `src/sight.rs` | What each government and its allies see, and the fog that hides other forces from a seat |
| `src/siege.rs`, `tests/siege.rs` | Timed battles, occupation of local areas, relief, joined columns and conquest estimates |
| `src/geo.rs` | Province identity, topology, projection, adjacency, capitals, island links and connectivity test |
| `src/main.rs` | Native HTTP host, clock integration, file persistence, player keys and seats, request restrictions and static assets |
| `src/client/mod.rs` | WebAssembly boundary, view state, UI dispatch, form decoding and clock display |
| `src/client/ui.rs`, `dialogs.rs`, `art.rs` | Province panel, orders, dialogs, admin forms and SVG icons |
| `src/client/map.rs` | Camera, projections, interactive paths, label placement, units and moving order overlays |
| `web/scene.js`, `web/terrain.js` | WebGL 2 scene, terrain shaders, model instances, effects and context recovery |
| `tests/map_view.mjs` | Run `node tests/map_view.mjs` after building the release WebAssembly library to verify the camera, road overlay and mesh exports |
| `src/client/models.rs` | Mesh construction, orthographic projection, depth buffer, lighting and cached textures, including the boats, balloons, factory and soft weather sprites |
| `src/client/effects.rs` | Fog, festivities, smog, battle smoke and occupied areas drawn over the map |
| `src/bin/terrain.rs` | After geography or road edits, run `cargo run --release --bin terrain -- --landscape` for the 3D map. Run `cargo run --release --bin terrain` for the fallback texture. |
| `web/` | Browser shell, event and HTTP bridge, styles, local fonts, licenses and artwork |
| `data/` | ISTAT province topology, surrounding land extract and approximate city anchors |
| `tests/field.rs`, `tests/campaign.rs`, `tests/camp_rules.rs`, `tests/reinforcements.rs` | Deterministic simulation and validation tests |

**Local API** — `GET /api/map` serves the bundled Italian TopoJSON. `GET /api/game` returns the state as the requesting seat sees it. `POST /api/command` accepts a JSON-encoded Rust Command and returns the new state. Examples include `{"Speed":20}`, `{"Advance":60}`, `"Next"` and `{"Join":{"region":8,"name":"Anna"}}`. Every request carries the browser's player key in the `X-Player` header. A key without a seat gets status 401 and the lobby. Requests from this computer may use the clock and admin commands, and other computers get status 403 for them. The browser polls while visible.

**Save compatibility** - Version 10 adds structures, work crews, sorties and halts at walls. Older saves get one watchtower per province on load. Version 9 maps version 8 districts onto comuni. Version 8 adds forms of government, the treasury, wars, truces, treaties, proposals, reputation and player seats. Older saves start with a regional council everywhere, full army pay, no loans and reputation 50. Attacks already marching in a version 7 save put their two sides at war when it loads. Version 7 adds sieges in progress. Attacks already marching from version 6 keep their road and timing, then besiege the seat of their target when they arrive. Version 6 adds passage rights, request cooldowns and road itineraries for marches. Shipments in transit from version 5 move onto the nearest road route and keep their arrival time. Marches already underway keep their original timing. Version 5 migrates version 1–4 saves, preserving elapsed days on the new 2026 calendar. The host preserves the first backup for each original version, for example `saves/admin-v4.backup.json`. Version 4 retains existing contracts and ties. Versions 1–3 start with scenario relations, no contracts and unchanged stock. Legacy attacks already en route trigger reactions upon arrival. All versions use positions in the bundled province array. Preserve that order or migrate by province code before changing datasets. Regional IDs are zero-based. The geographic home region and current controller are distinct. A missing rules block uses defaults.

## 7. Verification and next milestones

- [x] Test map connectivity, all 20 region choices, both battle outcomes, preserving peaceful garrisons, accumulated campaigns, invalid commands, sea routes, daily rules, bulk edits, saving and replay, victory and reset.
- [x] Check desktop and narrow browser layouts. Exercise switching, clock changes, changing resources, regional edits, investing, recruiting, reinforcements, combat and peaceful transfers.
- [x] Split provinces into local areas with roads, permitted routes, passage negotiation and a live route preview for troops and cargo.
- [x] Make battles and occupation take game time, and bring the map to life with fog, smoke, smog and celebrations.
- [x] Add forms of government with policy cards, a ledger with loans and bankruptcy, declared wars with casus belli and war score, truces, treaties, deals and rankings.
- [x] Seat one player per region on a local network, with a lobby, private proposals and notifications, and admin commands only from the host computer.
- [x] Add a map grid with watchtowers and walls built by visible work crews, tower fire, off-road travel and a fog of war.
- [ ] Count tower losses in the attack forecast and move camp buildings onto the live map.
- [ ] Add persistent user accounts and server-side authorization in place of browser keys.
- [ ] Introduce a match ID and an active-game list. Associate authenticated accounts with their active matches.
- [ ] Store commands and snapshots transactionally. Add concurrent ordering tests, rate limits and load testing. Keep the current deterministic solo scenarios as regression tests.
- [ ] Add autonomous opponents that declare wars and propose deals of their own. Ferries carry commercial shipments. The Army map also has decorative ships. Naval combat remains open work.

