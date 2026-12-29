# risorgimento • playtesting and developer handoff

The [README](README.md) contains launch instructions, controls, credits and the completion checklist. This guide gives repeatable scenarios, expected outcomes and the implementation path for the next contributor.

Press **V** for victory progress. The [victory matrix](doc/victory-matrix.md) covers all nine endings, including peaceful walkthroughs for Lazio and Valle d’Aosta. Run `cargo test --locked --test victory` to replay the campaign checks.

## 1. Start a test campaign

1. Start the Windows executable or run `cargo run --locked -- --open` from the project directory.
2. Open [the game simulation](http://127.0.0.1:8080/admin/game-simulation) for the editor and experiments below and sign in as an administrator, the first time with `admin` and `admin`. For regular games, see [accounts and deployment](doc/player-platform.md).
3. Enter your name and choose **Lazio**. The map centers on Roma. Returning players resume their saved region. The region tile lets you switch to any unclaimed region.
4. For repeatable tests, choose **Admin → Reset campaign**, select **Lazio** and click **Reset and start again**. This overwrites the active game. Back up any progress you want to keep first.
5. The clock should show the date and the time in Italy, paused. Lazio begins with 2,450 gold, 120 influence and 15 troops and 12 workers.

Every region starts with **5 infantry, 5 armor and 5 artillery**, all level 1. The game places one unit at a time, starting in the capital and continuing through the remaining provinces in province-code order. The sequence continues across troop types. Workers are counted separately and distributed in the same order. Each province gets a builder first. Population is a level from 1 to 10. Ordinary provinces start at 2–5, capitals at 7–9 and Roma at 10.

| Region | Provinces | Starting troops | Starting workers |
| --- | ---: | --- | --- |
| Valle d'Aosta | 1 | All 15 in Aosta | 12 |
| Umbria | 2 | 8 in Perugia and 7 in Terni | 6 each |
| Lazio | 5 | 1 of each type per province | 3 in two provinces and 2 in three |
| Lombardia | 12 | 2 in three provinces and 1 in nine | 1 each |

The allocation happens once when a campaign begins. Joining later or switching sides gives you the region as it stands. Saves dating from before version 10 keep their original scale until reset.

## 2. Manage workers and armies

Stay on **Region** and hold a province you own until the ring is full. Its panel lists its buildings and what you can build. The green **Build** button above the map views lists every building from anywhere. Choose one and hold the intersection where it goes, or hold a free intersection first and choose **Build** in its menu. Each intersection has room for one thing. Hold a barracks, a motor pool or an arsenal to train its troops and upgrade it in one list. Open **Troops** (2) for the same province and it has **Army** and **Attack and defense**, with the buildings that train and protect. Its **Workers** are a tab of **Economy** (4). The following practice steps are independent of the capture example below.

1. Open **Economy** and choose **Workers** in Roma. Roma starts with a farmer, a builder and one idle worker. Click the town hall and then **Build sites** to assign the idle worker. Two builders finish an arsenal in 180 game minutes. At least one builder must remain during construction.
2. Select an empty plot on the meadow. Choose **Build** beside the arsenal. Press **Play** or **Skip to completion** to advance the campaign clock. The top bar's double-chevron advances to the next event anywhere in Italy.
3. Open **Troops**, choose **Army** and queue infantry and artillery. Production buildings operate independently while construction and hiring continue. Each building processes up to five orders in sequence, sharing its queue with unit research. The builders share one queue. The town hall hires workers up to a total of 24. Click the cross on a pending order to cancel it and reclaim its cost, subject to storage limits.
4. To send newly trained troops to the frontier, click **Rally point** and select Rieti. New troops begin a normal reinforcement march upon completion. Selecting Roma again keeps them home. A full destination leaves the new troops at home. Losing either province clears the route.
5. Click a completed building in the camp to improve it or remove it. Zoom in on the selected province on the main map to see and inspect completed buildings. Use **Train** to research a troop upgrade for every province you control, including existing and traveling units. Level 2 gives 25% extra base strength and level 3 gives 50%.

| Site | Function | Base output or bonus |
| --- | --- | --- |
| Town hall | Hire one worker in one hour | 30 gold and 40 food |
| Barracks | Infantry, and rangers after All-weather training | 1 in 60 minutes, rangers 1 in 90 |
| Motor pool | Armor, and amphibians after Amphibious engineering | 1 in 90 minutes, amphibians 1 in 120 |
| Arsenal | Artillery | 1 in 120 minutes |
| Radar post | Local defense, sees two intersections ahead | +9 per level |
| Command bunker | Local defense | +24 per level |

Every province has six plots in addition to the town hall. Multiple radar posts are allowed. Each other building has a limit of one per province. Training time divides by the level of the building. A building under renovation cannot train troops. Demolition frees the plot without a refund. On a change of government, workers, completed structures and supplies remain in place. Unfinished work and rally orders clear.

Each province produces 36 food, 36 timber and 24 stone per hour before worker assignments. Farmers, woodcutters and quarry workers each add 12 food, timber or stone per game hour, stored locally up to 9,999 per resource. More builders shorten construction time. These assignments leave employment and tax calculations intact. The regional treasury pays gold costs. Each garrisoned troop costs 2 gold per day before adjustments for pay and policies.

### Split a crew and move workers

On the province map, choose the farm, adjust the worker count and choose the pond. A pond holds three fishers who each generate 24 food per hour. Clicking or dragging to the town hall frees workers for other jobs. A local assignment changes production immediately. Builders work on the shared building queue in order.

To move people between provinces, select workers at any job and switch to **Italy**. Select a friendly province with space and confirm the transfer. Workers stop producing when they leave. They travel directly, reserve capacity against the 24-worker limit and arrive idle. If control changes, they try their home and then other friendly towns. If every friendly town is full they disperse. The mode's clock button lists active transfers and other army work.

### Position a detachment

In **Province**, choose a soldier type or drag a box around multiple troop markers. You can set exact numbers in Troops. Click a position or drag the force. One posted detachment per province can take cover within ten local map units of a radar post or command bunker. Each unit in cover adds 1 defense. The displayed troop totals already include this detachment. Repositioning replaces its previous post. Regroup clears the post. Marching and combat reduce the posted counts when fewer soldiers remain.

### Capture a province near Roma

1. Open **Troops** (2). Hold the troop marker of Roma until the ring is full, then hold the name of **Rieti** and choose **Move here**. All 3 units leave at once. Roma temporarily has no garrison. The card offers **Undo** for the first 30 game minutes.
2. Press Play to watch the march. For a reproducible instant test, leave the game paused and click the double-chevron beside Play.
3. Rieti now has **6** troops. Hold their marker, then hold **L'Aquila** and choose **Attack**. On the card set **1 infantry, 2 armor and 2 artillery**, leaving 1 infantry behind, and press **Attack**.
4. Skip to the next arrival. The column halts at the border to fight 4 defenders. Skip again and compare the surviving troops with the preview. Keep advancing until the capital falls. Its seat is a capital, so it takes twice as long to occupy. The province changes to Lazio's color and the survivors become its garrison. Open the event log to verify each stage.
5. For a losing case, reset and send just 2 troops from Rieti into L'Aquila. The battle runs its course and the defenders hold. Each battle reduces happiness by 15 points and prosperity by 8 on either outcome, bounded at zero. An occupation without defenders costs the same once, when it starts.

Attack strength must **exceed** defense at arrival. Infantry contribute 10 strength per unit, armor 16, artillery 13, rangers 9 and amphibians 13, before regional upgrades. Rangers use the level of infantry and amphibians that of armor. Vehicles gain up to 50% more, in proportion to the share of the enemy that fights on foot, and this holds for a garrison's vehicles too. The [weather](#weather-and-celebrations) on arrival changes the strength of the attacker. The defender gains 10% plus one percentage point per five happiness points. Each artillery unit bypasses eight points of fort defense. The campaign defense multiplier applies to the combined result. Pure armor takes two thirds of normal travel time. Artillery slows a column by 25%.

**Suggest** chooses a proportional force in 1% steps, aiming to exceed the current defense by 10%. The forecast estimates casualties from the same calculation used at arrival. If the attack succeeds, it loses the fraction of troops equal to defense divided by attack strength, rounded down. Otherwise, all attackers are lost and the defenders lose three quarters of the corresponding attack-to-defense fraction. The surviving force keeps its composition as closely as possible. The attack fee is 50 gold plus 5 per troop.

Conquest takes time. An attack marches only to the first local area of its target, where it fights the garrison. A battle lasts two hours plus half an hour per 20 strength of the weaker side, up to 12 hours, and the rules above decide it when it ends. Once no defender is left, the army occupies the local areas along the road to the seat, one after another. Each takes six hours, and the seat of a government's capital takes twice as long. [Your reputation](#reputation-and-your-capital) in the province shortens or lengthens all of it. The province changes owner when its seat falls. Defenders who reach the province during the occupation stop it and a new battle starts at once. A second column from the same government joins the siege. Only troops on foot occupy land: vehicles without infantry or rangers can beat the garrison, but then they wait at the border until soldiers on foot join them. A mixed army that wins always keeps at least one soldier on foot. If the province changes hands meanwhile, the besiegers join its garrison when they belong to the new owner, wait in the city when the new owner is a friend, or face the new defender otherwise. Occupied areas take the attacker's color with a hatch. The march plan shows when the province would fall, and the clock button lists every battle and occupation.

Troops march by road between local areas. Each province splits into three to six local areas, and roads join neighboring areas inside a province and across every shared border. [Sea lanes](#sea-lanes-and-ports) join the harbors of the coast. A march takes 60 minutes plus 4 per road kilometre, scaled by the travel rule and the column's composition. Your own areas are always open. An attack may also enter its target province. Every other area, including other provinces of the target's government, needs passage from its owner. Civilian missions can still reach any foreign province directly.

## 3. Win a province without fighting

1. Start with fresh Lazio. Choose **Political** (3) and click **Terni**, north of Roma.
2. **Your reputation here** reads **53%**. Under **Win them over**, select **Diplomatic mission**, which adds 31%. Umbria's opinion contributes four points. The starting treasury covers the fee of 40 gold and 15 influence.
3. Skip to arrival. Your reputation is now **84%**. Send **Propaganda** and skip again. At **100%** Terni joins Lazio with all 7 defenders preserved. No battle occurred.
4. For a tougher test choose a prosperous province, or a capital, and send more missions.
5. To see the opposite outcome, start over and edit Terni. Set employment, prosperity and happiness to 100 and tax to 0. With zero campaign points the same diplomat now reaches just 24%.

Reputation in a foreign province starts with 30% of unhappiness, 20% of unemployment, 20% of the tax rate and 10% of lost prosperity. The sum rounds down. The sender's previous campaign points are added. Each mission checks the current conditions when it **arrives**.

| Mission | Gold | Influence | Campaign points |
| --- | ---: | ---: | --- |
| Diplomatic mission | 40 | 15 | 20 plus 1 per 5 tax points |
| Propaganda | 90 | 8 | 14 plus 1 per 4 unhappiness points |
| Economic aid | 250 | 0 | 18 plus 1 per 4 unemployment points and 1 per 6 lost prosperity points |

A successful peaceful transfer raises happiness by up to 12 points. All campaign points on a province clear when it changes owner. Each region tracks its own progress. At the default settings a reputation of 100% wins the province, on arrival of a mission or at the next midnight. The midnight check only counts governments that have campaign points there.

### Reputation and your capital

Select a foreign province in **Happiness** to see what its people think of you, from 0 to 100%. The card marks the steps: 91% shows you the buildings, 95% the troops, and at 100% the province joins you without a war.

| Reputation | Battle and occupation time | Defense |
| --- | --- | --- |
| 0% | 125% | +20% |
| 30% | 100% | 100% |
| 65% | 75% | −10% |
| 100% | Joins you | Joins you |

The values between these steps are interpolated, and the time multiplies the effect of happiness. Each battle and each occupation costs the attacker 15 campaign points in that province, so a war makes the people harder to win over.

Every government has one capital, marked with a star. It starts in the historic one. To move it, select one of your provinces in **Happiness** and choose **Make this your capital**. The move is free and takes effect at once. You can move again after three days, but not while the old or the new capital is under attack. The capital has a happiness target 20 points higher, takes twice as long to conquer and halves propaganda. The happier it is, the weaker propaganda becomes in all your other provinces, by up to 25%. When a capital falls, the largest remaining city takes over, and its owner can choose another at once.

### Public opinion and government relations

The Political map shows each foreign government's view of you. Gray means neutral. Each new relationship starts at zero. At home the same lens shows approval. Region colors provinces by controller. Every view darkens what you cannot see. [Line of sight](README.md#line-of-sight) has the rules.

At home, approval combines happiness minus 50, one third of the combined jobs and wealth above or below 120, and 25 minus the tax rate. Abroad, the gauge displays the owner's stance. Your reputation in the province decides peaceful accession, independently of its government.

Select a foreign province and open **Diplomacy**. Choose **Oppose** (−30), **Indifferent** (0) or **Support** (+60). Computer governments react to missions, trade and military action. People set their own stances. Every ten points of the owner's stance changes the base mission gain by one point.

| Action | Consequence |
| --- | --- |
| State visit | Send 100 gold and spend 8 influence to improve a computer government's opinion by 20. Available once per day per recipient. |
| Propose a deal to a player | Costs 50 gold when it is sent, whatever the answer, with an optional message of up to 300 characters. Requests for passage cost influence instead. |
| Sign a trade pact | Make a deal with another player before exchanging goods. A direct pact with a computer requires +30 both ways, open markets and 15 influence. Pacts remove duties and pay both sides 12 gold daily. Negative opinion ends a pact. |
| Embargo | Spend 5 influence and close bilateral trade and pacts. Both governments must lift their own restrictions. |
| Attack | An attack declares war unless already at war. Computer governments can react to an attack on a friend or rival. Players retain control of their stance. |

### Local areas, roads and passage

Zoom in to see local area outlines and roads. Zoom further to read area names. Open **Troops** (2) and hold one of your armies until the ring around the pointer is full. A frame, a tick and its card show that it is selected. A right click, **Esc** or the X of the card lets it go. Your armies stay on the map at every zoom, outlined in green. Those of friends are outlined in blue and those of enemies in red. Hover any place and the map draws the best permitted road at once with its travel time, or the shortest corridor with each closed area hatched in red. Hold the place and choose the order to send it. A single click selects and sends nothing. On the way to your own land or that of a friend the troops stay on the land of both if a road there leads to it, and only otherwise cross the land of others. On open roads they leave at once. An attack or a road through closed land opens the order card with the odds, the closed areas crossed and every opinion that changes at dispatch. Only the selected army marches. Hold another place to change the target. A foreign province's panel also lists your nearest armies as **Attack from**. Press **Enter** to confirm or **Esc** to drop the order and keep the army selected.

The army stays selected on the road, and the map marks the place it is bound for with **From here**. Each place you hold then offers the next step from there, up to six. Its way is a dashed line, green where it only moves and orange where it attacks, and stays on the map in **Troops** also when the army is not selected. It leaves for a step as soon as the one before is done: when it arrives, or when the siege ends in its favor. Hold a place for all its orders, such as **Then attack** and **Attack at once instead**, which leaves the road at once and ends the chain. A later attack is paid when the troops set out for it, at the odds and treaties of that moment. A march never starts a war, whoever holds its target by then. If the road is closed or the gold is missing, the troops wait where they are and a note says why. Stopping a column ends its chain too. The whole army goes on, so a city taken on the way is left without a garrison.

You decide whether troops attack or only go somewhere. Hold a foreign place and choose **Attack** or **Move here without attacking**, or press **Move without attacking** on the order card. The troops go to exactly that intersection or city and stand there as guests, beside whoever holds it. They stay selected, so you can send them on from there or attack the place where they stand. Closed land still needs passage or **Cross anyway**. Your coalition partners and allies can never be attacked: their places offer only **Move here**.

An attack on a place meets everybody who defends it. The troops of its holder and those of the holder's partners and allies who stand there fight as one, share the losses, and are all at war with the attacker from that moment. The same goes for a city: guests fight beside the garrison, also when it is empty. Friends of the attacker who stand there keep out of it, and so do guests of anybody else. If two partners besiege the same city, the slower one joins the other inside. Your own troops can expel foreign ones from your land with an attack on the place. Peace sends the guests of both sides home.

Hold a marching column to select it, and hold it once more to change its target, stop it or cancel its route. Its card offers the same. Stop holds it at the next intersection on its road, and it takes the time left to get there. Within 30 game minutes of dispatch the order can be undone in full, gold included. Hover any column, siege or crew of workers to light up its road and read its destination and the time left. Troops at rest say where they wait. War declared by an attack stays declared. A siege can be lifted at any time, and the survivors march to your nearest province.

Crossing closed areas without passage is trespass. At dispatch each owner's opinion of you falls by 35, to −60 at best and −100 at worst, which closes trade and passage with them. If that owner is also the victim or a friend of the victim, the stronger reaction applies once. Cargo cannot trespass. Its route still needs passage.

When a route is closed, the plan offers one request per government that owns a closed area. Each request costs 6 influence plus 2 per area, for up to 24 areas. The owner accepts when its opinion of you, plus 20 with a pact, minus 3 per requested area, is zero or better. The card shows that expected answer. A grant lasts seven days, until midnight after the seventh day. A refusal means that government will not hear you again for 24 hours. An embargo or mutual hostility at −50 closes all passage. Grants also end when the area changes hands or the owner revokes them, which costs 10 of the guest's opinion. **Political** (3) lists the local areas of the selected province, who may cross them and a passage request. A government's screen in **Diplomacy** shows passage in both directions and offers **Revoke passage** when you have granted any.

The owner of a province can also [open or close its border](README.md#your-own-provinces) for each region. A closed border stops allies too, and grants there have no effect until it opens or the owner grants a new one. An open one needs no request.

A closed route displays a request for passage. Computer governments weigh opinion, trade and the number of areas. Other players receive an offer. Check the march plan before confirming a trespass.

Select the troops in Rieti, hold Terni and choose **Attack** to see the attack card and who would object. Governments start neutral, so only existing treaties and relationships can draw other regions into the conflict.

### Sea lanes and ports

The sea has its own network of lanes and crossings, drawn from [sea.json](data/sea.json). A trip runs over roads and lanes alike and takes the quickest way, so an attack on a coastal neighbor often goes by land.

1. Start as Toscana and hold the port of Livorno. Its card shows the port, its siege ships and the lanes.
2. Select the garrison of Livorno, hold Olbia and choose **Attack**. The card says that its port still stands and offers **Port of Olbia**.
3. Hold Oristano instead, which has no port, and attack. The troops sail as a ship, land and fight for the city.
4. Take the city, hold its anchor and build a port there.

| | Cost | Time |
| --- | --- | --- |
| Port | 260 gold, 140 wood, 120 stone, 14 iron | 6 hours |
| Siege ship | 320 gold, 160 wood, 30 iron, 14 oil, 6 electronics | 5 hours |
| Tearing a port down | Troops in the province | 20 hours divided by the number of units, between 2 and 12 |
| Shelling a port | Gold for the voyage | 6 hours divided by the number of ships, at least 2 |

Troops that tear a port down have to stay until it is done. Besiegers can start once they have won the battle. Launching siege ships declares war, and **Call back** turns them around. If a port is built while an attack is at sea, the troops sail home. Older saves get the ports of the first ferry cities when they load. Computer governments do not build new ports yet.

### Exchange goods and manage shortages

![Economy with a timber hauler traveling from Massa to Roma and an armored payment heading back to Massa](docs/Convoys.png)

To reproduce this trip in a new Lazio campaign, open **Economy**, select **Roma** and the wood icon, then **Choose another town**. Select **Massa** under Toscana, import 100 units and confirm. Press Play to move both vehicles.

1. Open **Economy** and select a province. **Production** shows an icon for each of the eight goods, with what the province gains or loses in a full day and what it has. Green with ▲ means it makes more than it uses, red with ▼ means it uses more, and 0 means it does neither. Choose an icon to see what is made and used, and to show that good on the map. The icons under the map do the same for every province.
2. Below, **Send** moves food, wood or stone between your own towns. Pick 50, 100, 200 or 500 units, once or every day for a week. One press sends the goods. **Choose another town** opens the full plan with any town in Italy, also to buy from other governments or to sell to them, once or every day, with the road and requests for passage. To buy from others, the market below is the shorter way.
3. Goods leave immediately and take up reserved space at the destination. The buyer pays at dispatch. The seller receives protected proceeds when the shipment arrives. A foreign seller keeps at least one fifth of daily demand. A foreign buyer keeps 100 gold and buys up to two days of demand. Full towns cannot receive shipments.
4. **Every day for a week** sends one shipment now and six more at successive midnights, at the same price. **Daily routes** lists them and stops future deliveries. Lost ownership, a closed market, insufficient funds or unavailable goods or storage end a contract without charging for the missing shipment. Forecasts assume dispatches succeed. Goods still in transit at midnight cannot meet that night’s demand.

Market prices respond to the foreign town's stock, demand and wealth. Freight costs 2 gold per lot plus 1 per complete 140 km of the planned route and 1 per voyage at sea. Each completed market hall cuts freight by one gold per lot, to a minimum of one. Duty uses the lower of the two opinions. A negative value costs 20%, zero through +29 costs 10% and +30 or better costs 4%. A pact removes duty. At −50 or worse either way, markets close. The first eligible foreign arrival per pair each day improves both opinions by 3 if control is unchanged and trade is open.

**The market.** Open **Trade** (M) in the menu on the left. It is about your whole region, so there is no province to select first.

To buy:

1. Under **Buy**, choose a resource. Each one shows its lowest price for one unit.
2. Everything that others sell of it is listed below, from the lowest price to the highest, with how much there is. Offers priced in another good come after those in gold, and governments that do not trade with you come last.
3. Enter the quantity. The button of every offer says how many units you get and what you pay. You can take a part of an offer, and the rest stays on the market at the same price for one unit.
4. For food, wood and stone, **Delivered to** picks one of your towns. Without a choice the goods go to your capital.

To sell:

1. Under **Sell**, choose a resource. Each one shows how much of it you have.
2. Enter the quantity and the total price in gold, and press **Put up for sale**. The line below the price says what one unit costs and what the lowest price on the market is.
3. Everyone can buy it, unless you pick your coalition or one player under **Who can buy**. That player sees a number on **Trade** and can also decline.

The seller gets the gold at once when somebody buys, and the goods leave on their own. If the warehouse that sends them has enough trucks at home, they take the goods and come back on arrival. Otherwise other carriers do, and the market never charges freight. **On the road** at the bottom lists what is on its way to you or from you.

Goods come from your warehouses first, then from the regional reserve and, for food, wood and stone, from your fullest towns. You need no warehouse to trade. What you offer is set aside, so it can always be delivered. An offer stays open until it is sold out or you press **Withdraw**, which gives back what is left. Every road is open to goods from the market. War, an embargo or an opinion of −50 closes the market between two governments.

Players could ask for goods before. Requests from that time stay open: accept those of others under **Sell**, and withdraw your own under **Buy**.

**Sell at once.** Below the form, **Sell** also lists the towns nearby that buy food, wood or stone right away, with the travel time and the price.

**Warehouse and trucks.** Every province can have one warehouse, and it stands only in the capital of the province, its main town. Build it from **Economy** or from **Region → Build**. It keeps 2,500 goods that your people do not use. **Store** on the same panel moves goods in and out. The warehouse builds up to ten trucks. Each carries 100 units and trades for free, because hired trucks are what freight pays for. A trade uses your trucks when enough of them are at home, and hires trucks for the whole load when not. A daily route keeps its trucks until the last delivery. Trucks lost with a town do not come back.

**Oil, iron, gold bullion, electronics and silicon** belong to the whole region, so there is nothing to send between your towns. Computer governments put part of what they have plenty of up for sale at midnight, for 48 hours, and food, wood and stone as well. The more they have, the less they ask. You find it under **Trade → Buy** with the offers of the players.

**On the road** lists moving cargoes. Select any listed shipment or click a vehicle. The route follows roads between local areas and the sea lanes. Cargo may cross your areas and the partner's. Any other government's areas need its passage, so the exchange dialog shows the same route card and passage requests as the march plan. A contract ends at midnight when its road closes. **A** marks departure and **B** marks arrival. Select the gold payment to reverse the itinerary. Trucks carry timber, food and stone on roads, and cargo vessels handle sea legs. Internal transfers pay freight only. **Skip to arrival** pauses the simulation at the selected shipment’s exact delivery time. An embargo stops future departures. Goods underway still reach the receiving warehouse, even if it has changed hands. Armored payments always reach the original seller.

Households and workshops consume local goods after arrivals and scheduled departures. Unmet food demand costs 3 happiness, a timber shortage costs 2 employment and a stone shortage costs 2 wealth. Daily demand varies with local specialization, population, troops, employment and wealth. Assign workers in **Army** to increase supply. Alternatively, spend 300 units once per good per day on community kitchens (+6 happiness), workshop grants (+6 employment) or road repairs (+6 wealth). This also makes space for imports in a full warehouse.

### Economy and Happiness

In **Political** and **Economy**, hover a building to see what it makes and click it to keep the card open. The houses of a town show its gold, food, wood and stone for a day, with what the town uses below. Fields show food, a mine, well or plant its 24 units a day, and an army building the troops it trains or its defense. The card leads on to the town, its workers or the intersection.

**Economy** maps wealth by color and net daily gold by number. Accounts ranks your provinces by net income. **Budget** shows the tax rate and opens Happiness to change it. A market hall, built from Happiness, costs 320 gold and adds 18 employment and 14 wealth on completion after 12 hours, capped at 100. It can be built once.

**Happiness** maps current happiness and holds everything that changes it. Select one of your provinces to see where its happiness is heading and why, then set its taxes, or those of every province at once. Below are food relief, community kitchens, workshop grants, road repairs, jobs, public fountains and the market hall, the **Welfare state** policy and your capital. **Unhappiest provinces** starts with the lowest values. Food relief costs 80 gold and adds up to 8 points once per province per day. Public fountains cost 260 gold and permanently add 8 to the local target after 8 hours. Both public projects use separate timers and leave all six army plots free. They stay with the province.

### Government, ledger and rankings

1. Press **G** or the crown button for **Government**. The bar at the bottom lists what your government gives now. Choose **Get rich**: the form changes to a merchant republic, its four policies appear above the talents of their branches with a dashed line, and the bar lists the changes and the influence cost. Nothing is sent until you press **Apply**, and **Undo** drops the draft. Click the form or a policy to choose it yourself, and click a chosen policy again to take it out. **No slot** in a branch leads to the forms that have one. When a choice is not allowed the bar says why, and how many days of influence are missing. **Technocracy** stays disabled until you hold eight provinces, and a new form waits three days after the last one.
2. Press **B** for the **Ledger**. Tonight's income and expenses add up to the net shown in the top bar. **Borrow** adds 500 gold and a loan, and the interest line grows by 10. **Repay** returns it. Drag the army pay slider to 60%: the preview shows lower upkeep and combat strength at 80%. Release the slider to apply it, then check the attack plan of any army, whose forecast now uses the lower strength.
3. When the midnight net is negative the ledger warns how many loans are left before bankruptcy. At midnight a shortfall takes emergency loans up to your limit of three plus one for every two provinces. With no credit left the region goes bankrupt: its loans and the tributes it owes are cancelled, every province loses 10 happiness and 5 wealth.
4. Press **W** for **Rankings**. The score adds 100 per province, people, gold, and troops.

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
| Envoy corps | Diplomatic | +5 reputation per mission |
| Trade league | Diplomatic | +6 gold a day per trade pact |
| Good neighbors | Diplomatic | +15 with computer governments |

To try the talents, skip a few days with **Admin → Simulation clock** and open **Government**. Tap **Street orators** three times: the row below opens and the arrow to **Political clubs** turns gold. Choose an economic policy as well: the button now names the points and the influence, and **Apply** sends both. Then open **Influence** to see what the talents add. **Take back** asks first, then leaves you with 0 points until the next midnight.

### Deals, wars and peace

1. As Lazio, press **D**, select **Toscana** and choose **Make a deal**. Offer gold and add a trade pact. Adjust the deal until the computer accepts. Sending to a human recipient costs 50 gold and has room for a message of up to 300 characters. They can accept, decline or counter.
2. Select the army in Rieti, hold **L'Aquila** and choose **Attack**. The attack plan reads **An attack declares war · Surprise war**. Open **Diplomacy → Abruzzo → Declare war** to see the same casus belli with the allies who would join and the fallout. Declare. The top bar shows a war badge and the ribbon a red crest.
3. Each battle won moves the war score by 10 and each captured province by 25, or 50 for a government's capital. The war line in **Diplomacy** shows the score as a tug of war from −100 to +100.
4. Choose **Offer peace**. Ask for gold or a province you have taken and watch the verdict: the computer weighs the war score, four points for each day of war up to 30, and what you ask. When it accepts, provinces change hands, besiegers go home and a five-day truce starts. Neither side can attack during the truce.
5. A non-aggression pact or an alliance also rules out war. **Political** offers **Leave alliance** and **Close borders**. A computer ally loses 25 opinion if you leave.

Deals may carry gold now, a daily tribute for ten days of up to 500 gold, influence, provinces and five treaties: peace, trade pact, open borders, non-aggression pact and defensive alliance. Open borders and non-aggression pacts last ten days. Alliances last until a side leaves.

### The opening peace and neutral countries

1. Create a private game with **Days of peace at the start** at 3. The dove in the bar counts down. Press it to read what an attack costs.
2. Select the army in Rieti, hold **L'Aquila** and choose **Attack**. The order card adds **Breaks the opening peace** and already counts the penalty in the time and the odds. Send it. The dove turns orange, the income in the bar drops and everybody reads who broke the peace. Abruzzo pays nothing.
3. Join with a second account as Umbria and open **Government → Neutrality**. Leave **Nobody** under **Who may cross your land** and press **Declare neutrality**. Umbria turns violet in **Troops** and in **Political → Treaties**.
4. As Lazio, select an army and hold **Perugia**. No order gets through, not even with **Cross anyway**. After Umbria chooses **Everybody**, the same troops may cross and stand there, and still cannot attack.
5. Propose an alliance to Umbria. As Umbria press **Accept**. The warning opens first. **Stay neutral** leaves the proposal as it is, and **Go on and lose it** signs it. **Government → Neutrality** now reads that neutrality is lost for the rest of the game.

Speed at −60% means that a march takes two and a half times as long. What is still going on when the peace ends goes on at the usual pace from that minute. Prices for buildings and training do not change.

### Spies and counter-espionage

1. As Lazio, select **Terni** in **Political** and press **Economy** on the card **Send spy**. It costs 90 gold and 4 influence, and the spy gets there after two hours.
2. Skip two hours. The card lists what the whole of Umbria gains and loses in a day, with its stock below each number. In **Economy** the card in the corner of the map now shows Umbria while one of its provinces is selected.
3. Press **Troops** on the same card. The spy turns at once and for free, and the books of Umbria close again. The risk today is now 6%, and it stays there until the next day if you go back to **Economy**.
4. Open **More → Espionage** and press **Train a spy**. It costs 120 gold and 4 influence, and the spy is ready after four hours. Without research there is room for six. **Your spies** lists where they are, what they watch and the risk of each.
5. Press **B** and open the **Espionage** tab. **Field agents** costs 250 gold and unlocks secret propaganda and sabotage. **Informants** adds 15 points to the risk of every foreign spy in your provinces.
6. Go back to Terni and send **Secret propaganda**. The mission is listed under **In progress** and the screen stays open. It needs a second spy, because the first one stays where it is.
7. Skip three hours. Either your reputation in Terni went up as much as with open propaganda, or the spy was caught and Umbria knows it was you. A second try has its own luck.
8. Fund **False identities** and **Subversion** too. **Start a revolt** needs 50% reputation, takes 12 hours and brings Terni over to you without a declaration of war.

The risk of a mission is its base plus the watch of the other government, plus the guard of the province with up to 30 points, plus 10 points in a capital, minus the cover of your own spies. It always stays between 5% and 95%. A spy that stays runs its own small risk once a day: 1% for happiness, 2% for the region, 3% for politics, 4% for the economy and 6% for troops. Ten points of watch, guard or cover change it by one, and it stays between 1% and 15%.

A province has room for one spy of yours that stays. It leaves by itself when the province becomes yours or joins your coalition. When another region conquers it, the spy stays and watches the new owner.

| Project | Level | Effect |
| --- | ---: | --- |
| Field agents | 1 | Secret propaganda and sabotage |
| False identities | 2 | −10 points of risk, room for two more spies |
| Subversion | 3 | Revolts, −10 points of risk, room for two more spies |
| Informants | 1 | +15 points of risk for foreign spies |
| Counter-intelligence | 2 | +15 points of risk for foreign spies |
| Double agents | 3 | +20 points of risk for foreign spies, and a caught one works for you if you have room |

Computer governments do not send spies yet.

### Weather and celebrations

Every province has one sky: clear, rain, storm, fog or snow. It may change every three hours. Fronts drift from west to east, altitude and winter turn rain into snow, and fog forms in calm air over the Po plain and the inland basins, thickest around dawn. The campaign's climate number, chosen when it starts, decides all of it in advance, so the forecast in the **Weather** view (key 5) is always right and every player sees the same one. Older saves receive a climate when they load.

A game in real time can follow the **real weather** instead. The sky over a province is then the one over its capital city, hour by hour, with a sixth kind, **cloudy**, which changes nothing for the troops. Marches, attacks and sight use the same table below. A new forecast every three hours can change the plans of a march, as in the real world. The Weather view names the source and the hour of the forecast.

Each number below is a percentage of a clear day. A column moves at the pace of its slowest troops, through the weather it meets on the way.

| Time on the road | Infantry | Armor | Artillery | Rangers | Amphibians | At sea |
| --- | --- | --- | --- | --- | --- | --- |
| Rain | 115 | 130 | 140 | 100 | 90 | 100 |
| Storm | 135 | 150 | 170 | 110 | 100 | 150 |
| Fog | 115 | 120 | 120 | 100 | 115 | 120 |
| Snow | 130 | 140 | 160 | 100 | 125 | 110 |

| Strength in an attack | Infantry | Armor | Artillery | Rangers | Amphibians |
| --- | --- | --- | --- | --- | --- |
| Rain | 95 | 80 | 80 | 120 | 125 |
| Storm | 85 | 65 | 60 | 110 | 115 |
| Fog | 100 | 85 | 70 | 120 | 90 |
| Snow | 85 | 80 | 80 | 120 | 85 |

In fog, storms and snow infantry, armor and artillery see only the place where they stand, and amphibians one intersection ahead instead of two. Rangers always see two, and one ranger is enough for the whole army. Research adds to these numbers. Garrisons fight from shelter, so the weather never changes their defense. The time on the attack card, its odds and **Just enough to win** already use the weather on arrival.

The Army tab of a province in the Troops view has the same numbers for the sky over it, under **Troops and weather**. To try it, open **Weather**, find a province where rain is due and compare the attack card of an artillery force with one of rangers. **All-weather training** costs 350 gold and 14 influence at research level 2, and **Amphibious engineering** 500 gold and 22 influence at level 3.

Provinces at 85 happiness or more celebrate with party balloons and fireworks, which glow brightest at night. From 92 a hot-air balloon rises and coastal towns moor yachts and motor cruisers offshore. A province whose army buildings add up to four levels or more gets a factory with smoking chimneys beside the town. Eight levels or more cover it in smog. Battles raise dark smoke, flames and muzzle flashes, and occupied areas smoulder. Each of these belongs to a view: the feasts to Happiness, the factory and the smog to Region and Troops, the battles to Troops, and clouds, rain, snow and fog to Weather, where the **3D weather** switch hides them. The layers button beside the zoom controls hides every effect and animation. The rules stay. With reduced motion set in the operating system the effects stay still.

With the **3D / 2D** switch on **2D** the same things are said by signs that stand still. A celebrating province has one sign, balloons from 85 happiness and a hot-air balloon from 92. A province full of army buildings has the factory without smoke, and a battle has crossed swords on the attacking army. The weather is the round sign over every town in the Weather view.

The light follows the campaign clock from dawn to night, when towns light their windows. Snow lies on high ground from November to March, whatever falls that day. Clouds over the sea, sailing boats, gulls, cars and chimney smoke are decoration only and never stand for anything in the game.

## 4. Exercise the admin controls

1. **Province editor** — Select a province and choose **Admin → Province editor**. Change owner, garrison, population, campaign points, happiness, employment, tax rate and prosperity. The campaign points belong to the region currently under your command.
2. **Regional economy** — Tick the checkbox at the bottom of the province editor. Happiness, employment, taxes and prosperity apply across its original geographic region, even after conquest. Owner, population, campaign points and troops apply only to the selected province. Switch to Economy or Happiness to inspect the result.
3. **Regional reserves** — Take command of the region you want to change. In Admin, edit its gold and influence. The command applies immediately.
4. **Campaign rules** — Adjust the reputation at which a province joins, defense percentage, travel time, tax revenue and daily influence. 100% is the base multiplier. 0% travel time schedules arrival one game minute later. Use Skip to next event for instant resolution. Existing orders retain their arrival times. Defense and support use the current rules at resolution.
5. **Simulation clock** — Use custom speed, jump by hours, advance one or seven days, or resolve just the next group of simultaneous arrivals. One day is 1,440 game minutes. A jump does not change the play/pause setting.
6. **Economy** — On your own land, **Happiness** sets taxes or spends 200 gold on up to 12 employment points, 8 prosperity and 5 happiness. At midnight taxes above 55% cost one employment point. Rates below 20% create one. Happiness and prosperity move toward their targets by at most one point each day. The base influence is 5 per day, and the people add more: see **Government → Influence**.
7. **Competing orders** — Dispatch a mission, pause and switch sides. Queue a response from the rival. The original sender stays attached to each order. Ties resolve in dispatch order. At midnight camp work, worker arrivals and civic projects complete first. The daily economy updates before troop and diplomatic arrivals.
8. **Persistence** — Pause with an order in flight, stop the host and restart it. Verify that the order and edited values survive, and time is paused. The host writes through a temporary file before replacing the save.
9. **Online play** — Open `/game` in two browser profiles. Create two accounts. Choose **Friends** for a new game in the first profile and copy the link from its page. Join with the second account and pick an unoccupied region. Declare war and propose peace for 200 gold. Check that the host sees the proposal and only the host of the game can pause the clock or change its speed. Restart and sign in again to check that both accounts keep their regions.

10. **Tutorials** — Open `/game` with a new account. Eight small cards stand above the games. Open one and press only what the arrow points at until it ends: the account has 5 tokens more. Play it again: no more tokens. During a tutorial open another view or another screen, and the arrow leads back. Drag the map away and press **Show me where**.
11. **Administration** — Open `/admin`. Give a player tokens and take some back, then read the reason in the player's token history. Open a game, click a province on the map and change its owner, troops and buildings, then its region's gold and goods, once with a positive and once with a negative number. Send a gift and a message and read both in History in the game. Pause the clock and skip a day. Every change appears under **Activity**.
12. **Public games** — Open **Games → New public game**, choose a slow speed, 5,000 gold and a season of 30 days, and open it. Sign in as a player in a second browser profile, find it under **Public games** and join. The region has the resources you chose, and its page offers no clock, invite or rename. Close new places under **Clock and rules** and check that a third player cannot join.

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
cargo build --locked --release --features portable --bin risorgimento --target-dir target
Copy-Item -LiteralPath target/release/risorgimento.exe -Destination risorgimento.exe
```

`powershell -ExecutionPolicy Bypass -File update.ps1` runs the same three steps and refuses while the game is running.

The portable binary saves beside itself under `saves/`. Pass `--no-open` to suppress automatic browser launch. For an isolated test, copy the portable executable to a separate directory and use `--no-open --port 15886`. Only the separate directory isolates the save. When redistributing the binary keep the map attribution and font licenses with it. The generated executable, Cargo build outputs and saves are excluded from source control.

If port 8080 is busy, stop the previous host before starting another instance. For a damaged save, stop the host and move the save to a backup location. Starting with the save absent creates a clean campaign. If a browser still shows previous artwork after a rebuild, use Ctrl+F5.

`python scripts/package-linux.py` builds `risorgimento-linux.run`, the one file for Linux servers, on any system.

`cargo build --release` in the folder `deploy` builds `risorgimento-deploy.exe`, which puts the game on a server and turns HTTPS on. Set `IV_DEPLOY_SERVER` to an address to have it filled in the first time. `tests/deploy.sh` checks `deploy/server.sh` on a real system with systemd, and `deploy/https.sh` as well if it gets the program Pebble, a certificate authority for tests. It installs the game on the computer it runs on, so start it with `tests/server.sh`, which makes a server in a container with Docker.

Run `cargo test --locked --test language` after changing a text. It finds texts that a language misses, texts that nothing shows and keys without a text.

Run `node tests/portal.mjs`, `node tests/victory_view.mjs`, `node tests/launcher.mjs` and `node tests/map_view.mjs` after packaging. Set `IV_TEST_HOST` to another executable, such as `risorgimento-linux.run`, to test that one. The [platform guide](doc/player-platform.md) covers Linux builds and the SQLite export.

## 6. Source map

| Location | Responsibility |
| --- | --- |
| `src/platform/`, `migrations/` | Authentication, player games, SQLite, payments and wallets |
| `src/platform/config.rs`, `risorgimento.env` | Every key and setting of the server. No other file reads a key |
| `src/platform/members.rs`, `src/platform/google.rs`, `src/platform/firebase.rs` | Accounts at Firebase, signing in with Google, and the requests to both |
| `src/platform/mirror.rs` | What Firestore and Firebase learn from the server, with a list of what still has to go out |
| `src/platform/shop.rs`, `src/platform/billing.rs` | Products, prices and the webhook of Stripe, and orders, payments and wallets |
| `src/platform/web.rs` | Requests of the server to other servers, through curl |
| `tests/accounts.mjs`, `tests/services.mjs` | Accounts and payments from the first email to the refund, with stand-ins for Google and Stripe |
| `src/platform/rooms.rs` | The page of one game: standings, news, clock, invites and players |
| `languages/`, `src/language.rs`, `web/text.js`, `build.rs` | Every text that people read, one file per language, how Rust and the pages find them, and the script that puts the files into the program. `tests/language.rs` and `tests/text.mjs` check them |
| `deploy/`, `tests/deploy.sh`, `tests/server.sh` | The program for Windows that puts the game on a server and turns HTTPS on, the two scripts it runs there, a test of the scripts, and the container it runs in. `.github/workflows/portable.yml` publishes the releases it installs |
| `src/setup.rs`, `tests/setup.rs` | What every region of a new game starts with, its rules, goal and season, and the limits for them |
| `src/simulator.rs` | The test simulation of the administrators, on a thread of its own |
| `src/platform/backup.rs` | Copies of the database: daily, before an update, on request, and putting one back |
| `src/platform/admin.rs`, `src/platform/settings.rs`, `src/platform/audit.rs` | Administration, what it can change without a restart, and the log of every change |
| `src/steward.rs`, `tests/steward.rs` | What an administrator may change inside a running game, and tests that it leaves a world the rules accept |
| `web/home.html`, `web/home.js`, `web/home.css` | Landing page: seven scenes over one flight |
| `web/flight.js`, `web/stage.js` | The 3D flight over Italy and the region picker of a new game, in a worker where the browser allows it |
| `web/portal.js`, `web/portal.css` | The players' pages: games, tokens, account and the page of a game. The stylesheet also carries the look of the other two |
| `web/manage.js`, `web/manage.css`, `web/edit.js` | Administration pages, and the order that the world editor makes of the typed changes. `tests/portal.mjs` sends such orders to a host |
| `web/kit.js`, `web/atlas.js`, `web/regions.js` | Icons, requests, messages and dialogs, the flat maps, and the colors and capitals of the regions, shared by all three |
| `src/field.rs`, `src/client/field.rs` | Civilian groups, projects, defensive positions, tactical view and selection |
| `src/camp.rs` | Worker assignments, local stores, queues, upgrades, rally routes, army composition and battle previews |
| `src/diplomacy.rs`, `src/client/council.rs` | Opinions, reaction forecasts, political actions and the relations screen |
| `src/trust.rs`, `src/borders.rs`, `src/client/homeland.rs`, `tests/homeland.rs` | The own provinces in the Political view: trust of the people, guard against spies, and who may cross the border |
| `src/politics.rs`, `src/client/cabinet.rs` | Forms of government, policy cards and their modifiers, rankings, and the government screen with its ready-made plans, policies and the bar that sends the draft |
| `src/client/research.rs`, `data/research.json` | The research screen: a tab per branch, a row per track, a column per level and the selected project |
| `src/victory.rs`, `src/client/victory.rs` | Victory requirements, civilian research, shared results and the trophy screen |
| `src/treasury.rs` | Midnight budget, the ledger lines, loans, bankruptcy, army pay and tribute |
| `src/treaty.rs`, `src/client/treaties.rs` | Casus belli, wars, war score, truces, treaties, deals and proposals, and their screens |
| `src/messages.rs`, `src/client/messages.rs`, `web/hold.js` | Messages between players: price, turns and privacy, the message screen, and the button that answers a long press. `tests/messages.rs` and `tests/hold.mjs` cover them |
| `src/peace.rs`, `tests/peace.rs` | The opening peace: how long it lasts, who broke it and what that costs until it is over |
| `src/neutrality.rs`, `src/client/neutrality.rs`, `tests/neutrality.rs` | Neutral countries: what they may do, how neutrality is lost, and the screens for both, with the warning before an order that ends it |
| `src/espionage.rs`, `src/client/spies.rs`, `tests/espionage.rs` | Spies: training, what a spy that stays watches, missions, the risk of being caught and what follows from it, and their screen |
| `src/books.rs` | Who may read the profits and losses of a region, and the numbers that the host sends to those who may |
| `src/sight.rs`, `tests/sight.rs` | Line of sight: what a government sees, and what the host leaves out of a player's world |
| `src/frontier.rs`, `tests/frontier.rs` | Where the borders of the regions run on the map while a province is occupied, given back or handed over |
| `src/weather.rs`, `src/client/sky.rs`, `tests/weather.rs` | The weather of every province, what it does to marches, attacks and sight, the Weather view, and tests for it, the specialists and conquest on foot |
| `src/calendar.rs`, `tests/calendar.rs` | The date and the time in Italy, summer time included, and the clock of games in real time |
| `web/privacy.html`, `web/privacy.js`, `web/consent.js`, `src/platform/export.rs` | The privacy policy, the notice about cookies with the gate for services that need a yes, and the file with a player’s own data. `tests/consent.mjs` covers the notice, and [Privacy and outside requests](doc/privacy.md) lists every request to other servers |
| `src/platform/weather.rs` | The forecast of MET Norway for the real weather, asked for once for all games |
| `src/lobby.rs` | Player seats, names and the view of the world from one seat |
| `src/client/hud.rs` | Top bar, main screens, crests, map views, speed and Play, notifications and the lobby |
| `src/client/command.rs` | Selecting armies, columns and sieges, the order card, and the orders for a place on the map |
| `src/client/menu.rs` | The orders of a place that a long press opens, for the selected troops or for what stands there |
| `src/tutorial.rs`, `src/platform/lessons.rs` | The scenes and the goals of the tutorials, and how the host plays them, keeps them and gives the tokens. `tests/tutorial.rs` completes every one of them with the orders it teaches |
| `src/client/coach.rs`, `web/coach.js` | The card of a tutorial with the next thing to press, and the arrow, the ring and the veil without color |
| `src/client/yard.rs` | What can be built where: the list behind **Build** in Region, the panel of an intersection, which of them are free and why a building is not possible yet |
| `src/client/peek.rs`, `src/client/works.rs` | The note beside the pointer, and what each building on the map makes |
| `src/orders.rs`, `tests/orders.rs` | Stopping, undoing, redirecting and recalling anything on the road, gathering troops and lifting sieges |
| `src/guests.rs`, `tests/guests.rs` | Troops at places that others hold, who defends a place against whom, and who goes to war over it |
| `src/chain.rs`, `tests/chain.rs` | Orders that follow one another: what the next step takes, when the troops leave for it and why they stay |
| `tests/politics.rs` | Governments, army pay, casus belli, allies, peace and truces, private proposals with their price and message, ceded provinces, loans and bankruptcy, and migration |
| `src/economy.rs`, `src/client/market.rs` | Civilian demand, shortages, public works, quotes, trade transfers and contracts |
| `src/logistics.rs`, `src/client/trade.rs`, `tests/market.rs` | Offers of players and computer governments, purchases of a part, who sees what, goods set aside, deliveries on their own, and the market screen |
| `src/shipping.rs`, `src/client/fleet.rs` | Road routing over local areas, timed trips, protected payments, the shipment inspector and map tracking |
| `src/areas.rs` | Local areas inside each province, their names, outlines and the road network |
| `src/sea.rs`, `data/sea.json`, `scripts/sea-lanes.mjs` | Harbors, crossings and lanes, and the script that draws them |
| `src/harbor.rs`, `tests/harbor.rs` | Ports, landings, tearing ports down and siege ships |
| `src/comuni.rs`, `src/client/towns.rs` | Comuni grouped into the local areas, area outlines traced along comune borders, and the comuni where each province works |
| `src/production.rs`, `data/resources.csv` | The good each province makes, what its land suits, and the rules for changing it |
| `src/passage.rs`, `src/client/roads.rs` | Passage rights, permitted routes, negotiation, the live route preview and route cards |
| `tests/passage.rs` | Passage grants, refusals, expiry, revocation, trespass, cargo routes and migration |
| `tests/statecraft.rs` | Political, trade, migration and replay checks |
| `src/client/balance.rs` | Profit and loss of the goods: the card of the region, and the headline and balance sheet of a province |
| `src/client/barracks.rs` | Interactive camp, rally points, workers and mixed-force dispatch |
| `src/game.rs` | Game state, commands, economic changes, support, combat, events, arrival scheduling, rules and validation |
| `src/siege.rs`, `tests/siege.rs` | Timed battles, occupation of local areas, relief, joined columns and conquest estimates |
| `src/reputation.rs`, `src/capital.rs` | What a province thinks of each government, conquest and propaganda effects, peaceful accession, and the capital each government chooses |
| `src/client/happiness.rs` | The Happiness panel: mood, taxes, services, welfare, capital, and missions abroad |
| `src/geo.rs` | Province identity, topology, projection, adjacency, capitals, island links and connectivity test |
| `src/main.rs` | Native HTTP host, clock integration, file persistence, player keys and seats, request restrictions and static assets |
| `src/client/mod.rs` | WebAssembly boundary, view state, UI dispatch, form decoding and clock display |
| `src/client/ui.rs`, `dialogs.rs`, `art.rs` | Province panel, orders, dialogs, admin forms and SVG icons |
| `src/client/map.rs` | Camera, projections, interactive paths, label placement, units and moving order overlays |
| `web/scene.js` | WebGL 2 scene: reads the markers Rust places, draws armies, models, shadows and daylight, adapts its detail and recovers a lost context |
| `vendor/tiny_http`, `tests/connections.rs` | The HTTP server library with a fix of ours for browsers that open several connections at once |
| `web/full.js`, `tests/full.mjs`, `web/app.webmanifest` | Full screen with the first press and its button, and the icon of the game on a home screen |
| `web/loading.js`, `tests/loading.mjs` | The loading screen: the step the game is at, a bar that follows the files, and the way out after a failed start |
| `web/models.js` | Meshes and shaders that the game and the landing page both draw with |
| `web/terrain.js`, `web/ribbons.js`, `web/camera.js` | Faceted ground and sea, territory colors, roads, rivers, borders and routes, and the camera and light the shaders share |
| `web/scatter.js`, `web/life.js` | Where woods, farms and streets stand, and what moves: smoke, fire, fireworks, wakes, boats, cars, gulls and mist |
| `src/client/props.rs` | Low-poly scenery: trees, farms, houses, city landmarks, production sites and small moving things |
| `tests/map_view.mjs` | Run `node tests/map_view.mjs` after building the release WebAssembly library to verify the camera, road overlay and mesh exports |
| `src/client/models.rs` | Mesh construction, orthographic projection, depth buffer, lighting and cached textures, including the boats, balloons, factory and soft weather sprites |
| `src/client/flat.rs` | The flat signs of the 2D map, one for every picture of `models.rs` under the same id |
| `src/client/effects.rs` | Where the weather shows, festivities, smog, battle smoke and occupied areas drawn over the map |
| `src/client/ground.rs`, `src/chart.rs`, `data/chart.json` | The ground of the 2D map: shallows, high land, rivers and the signs for mountains, woods, fields and farms |
| `web/ground.js`, `web/brush.js` | Paint that ground in square pieces beside the page, so that a phone can move the map without drawing it again |
| `src/bin/terrain.rs`, `data/rivers.json` | After geography, river or road edits, run `cargo run --release --bin terrain -- --landscape` for the 3D map and the same with `--chart` for the 2D map. Run `cargo run --release --bin terrain` for the fallback texture. |
| `web/` | Browser shell, event and HTTP bridge, styles, local fonts, licenses and artwork |
| `data/climate.csv` | Typical altitude and fog of every province, in the order of the map |
| `data/` | ISTAT province and comune topology, surrounding land extract and approximate city anchors |
| `tests/field.rs`, `tests/campaign.rs`, `tests/camp_rules.rs`, `tests/reinforcements.rs` | Deterministic simulation and validation tests |

**Local API** — `GET /api/map` serves the bundled Italian TopoJSON. `GET /api/game` returns the state as the requesting seat sees it. `POST /api/command` accepts a JSON-encoded Rust Command and returns the new state. Examples include `{"Speed":20}`, `{"Advance":60}`, `"Next"` and `{"Join":{"region":8,"name":"Anna"}}`. Every request carries the browser's player key in the `X-Player` header. A key without a seat gets status 401 and the lobby. Every request also needs the session cookie of an administrator and gets status 403 without it. The browser polls while visible.

**Save compatibility** - Version 8 adds forms of government, the treasury, wars, truces, treaties, proposals and player seats. Older saves start with a regional council everywhere, full army pay and no loans. Attacks already marching in a version 7 save put their two sides at war when it loads. Version 7 adds sieges in progress. Attacks already marching from version 6 keep their road and timing, then besiege the seat of their target when they arrive. Version 6 adds passage rights, request cooldowns and road itineraries for marches. Shipments in transit from version 5 move onto the nearest road route and keep their arrival time. Marches already underway keep their original timing. Version 5 migrates version 1–4 saves, preserving elapsed days on the new 2026 calendar. The host preserves the first backup for each original version, for example `saves/admin-v4.backup.json`. Version 4 retains existing contracts and ties. Versions 1–3 start with neutral relations, no contracts and unchanged stock. Legacy attacks already en route trigger reactions upon arrival. All versions use positions in the bundled province array. Preserve that order or migrate by province code before changing datasets. Regional IDs are zero-based. The geographic home region and current controller are distinct. A missing rules block uses defaults.

## 7. Verification and next milestones

- [x] Test map connectivity, all 20 region choices, both battle outcomes, preserving peaceful garrisons, accumulated campaigns, invalid commands, sea routes, daily rules, bulk edits, saving and replay, victory and reset.
- [x] Check desktop and narrow browser layouts. Exercise switching, clock changes, changing resources, regional edits, investing, recruiting, reinforcements, combat and peaceful transfers.
- [x] Split provinces into local areas with roads, permitted routes, passage negotiation and a live route preview for troops and cargo.
- [x] Make battles and occupation take game time, and bring the map to life with fog, smoke, smog and celebrations.
- [x] Weather that changes marches, attacks and sight, with a forecast and troops trained for it. Only troops on foot conquer.
- [x] Add forms of government with policy cards, a ledger with loans and bankruptcy, declared wars with casus belli and war score, truces, treaties, deals and rankings.
- [x] Seat one player per region on a local network, with a lobby, private proposals and notifications, and admin commands only for administrators.
- [x] Add persistent user accounts, server-side authorization and a list of active games.
- [x] Manage players, games, tokens and the store from an administration, and change anything inside a running game.
- [x] Let administrators open public games with their own speed, resources and rules, and run everything from one static Linux file.
- [ ] Load test the host with many games. Keep the current deterministic solo scenarios as regression tests.
- [ ] Add autonomous opponents that declare wars and propose deals of their own. Battles between ships at sea remain open work.

