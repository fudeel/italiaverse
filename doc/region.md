# Region, research and trade

## Control a city or intersection

On **Region** (1), select a city you control. The sidebar opens **Build**. Choose a plot and a building. A translucent model follows your pointer and snaps to eligible road intersections. Click to start construction or, on a touchscreen, tap a junction and press **Place**. **Cancel** or Escape leaves placement without spending anything. The chosen junction determines which province supplies the plot and local materials. Market halls and public fountains use the same controls. The queue shows the remaining time. **Finish** spends campaign tokens on the active construction. Cancelling returns the gold and half of each material, rounded down to whole units. **Train**, **Troops** and **Workers** use the same sidebar. Use the close button, Escape or empty map space to clear the selection.

Select a troop marker to choose the units on its card. Move the pointer near a junction or city to preview the road. Click the destination or drag the troops there. A move over open roads starts at once. An attack or a road through closed land asks for one confirmation. Click a marching column to change its target, stop it at the next junction or call it back. Holding a place for 0.48 seconds opens the action wheel. Release early or pan to cancel.

Zoom in on the roads in **Region** or **Economy**, or use the list of intersections in a city. A non-city road point with at least two links is a playable intersection. A junction order ends at that point. Winning a fight there stations your survivors at the junction. The province and city remain under their existing government. Select the stationed troops and issue a new attack on the city to start a siege. Leaving a foreign junction empty returns control to the province. Peace recalls the occupying force.

With troops deselected, hold a completed building you control to open its actions. **Next** switches buildings sharing the same junction. **Upgrade** improves a regional building. **Train** at a barracks, motor pool or arsenal recruits infantry, armor or artillery respectively. Recruits gather at that intersection. City buildings still use their rally point. **Demolish** asks for confirmation and gives no refund. Finish or cancel pending work first. Empty a warehouse and close its requests and deliveries before removing it.

A garrison guards its route. A barricade adds 15 defense and a trap removes one attacker before it expires. Some intersections supply wood, iron, oil, bullion, electronics or silicon at midnight. Claim reserve wood in the market of a city you control. Food, wood and stone normally come from city stock. The other materials come from regional reserves.

## Relations and conquest

Select a foreign province in **Happiness**. [Reputation and your capital](../GUIDE.md#reputation-and-your-capital) explains what your reputation there does. The nearest city you control sends propaganda, aid or a diplomatic mission to the selected province. For espionage, choose **Send spy** and an assignment. A province can have one spy en route from your region. Each report or effect lasts 24 campaign hours after arrival.

| Assignment | Effect |
| --- | --- |
| Steal secrets | Reveal completed research, campaign tokens, oil, iron and local traps. |
| Scout troops | Report the garrison by unit type and reveal troops at road intersections. |
| Sabotage infrastructure | Disable local production and fortifications while repairs are underway. |
| Support propaganda | Add 10 reputation to each of your propaganda missions arriving in that province. |

Happiness at the start of the siege sets the duration of battles and occupation. Travel time stays the same. Each phase rounds up to a whole campaign minute.

| Happiness | Share of normal time | Time for an ordinary area |
| --- | --- | --- |
| 0–19% | 50% | 3h |
| 20–39% | 80% | 4h 48m |
| 40–49% | 90% | 5h 24m |
| 50% | 100% | 6h |
| 75% | 150% | 9h |
| 100% | 200% | 12h |

Above 50%, each point adds 2% of the normal duration. Your reputation multiplies this by 125% at 0, 100% at 30 and down to 50% close to 100. The seat of a capital doubles it again. A siege keeps its initial multiplier even if the fighting lowers happiness.

## Research and coalitions

Open **Research** (B) in the upper-left menu. **Army** and **Industry** are tabs. Each row is a line of projects and each column a research level, with the current one in blue. A green tick marks a finished project, a gold frame one you can fund, a blue frame one in progress and a lock one that needs something first. Click a project to see its benefit, requirements and price. Click a missing requirement to go to it. **Pay** funds a part and **Unlock now** pays the rest. Each gold payment counts toward the next level. Level 2 opens at 250 gold and level 3 at 1,000. Prerequisites still apply. The last payment includes any influence due and unlocks the project immediately. Time alone adds no progress.

**Field optics** (Army, level 2, after Ballistics) lets troops see one more road intersection ahead. **Aerial reconnaissance** (Army, level 3) adds one more for troops and radar posts.

The last rows of **Army** upgrade your infantry, armor and artillery. One city with the right building pays. Unit upgrades, here or in **Train**, take effect immediately across your region and their gold cost counts toward research. Construction and training bonuses apply to new orders. Previously paid projects are credited when loading an older campaign. The scientific victory program has separate objectives and counts peaceful midnights.

Open **Diplomacy** (D) and its coalitions to set a name, charter and recruitment rule. Leaders can invite players, review applications and remove members. Leaving passes leadership to the next member. A coalition has up to five players including the leader. Members share passage and warehouse cooperation and cannot attack one another. **Diplomacy** (D) lists active coalitions. Select a government crest to negotiate a separate deal.

## Trade and storage

In **Economy**, choose a city you control and one of the goods. Oil, iron, gold bullion, electronics and silicon trade on a common market. **Buy** lists offers by unit price, and a buyer can take part or all of one. **Sell** offers yours to the other players at a price in treasury gold. Selling removes the listed quantity immediately. Unsold goods return after 48 campaign hours. If the city was lost or has no space, check the reserve in the market. Every midnight, computer governments that hold 200 or more of a good offer 50 of it.

Build a **Warehouse** in the capital of a province you control, its main town. It cannot stand at an intersection. Open it from **Economy** to store and take out goods and to build trucks. Each warehouse adds its own storage space. For deliveries between players, open **Requests from other players** and use **Find / Apply for Cooperation**, or join a coalition.

1. The receiver opens a warehouse and publishes a request with the quantity and reward per shipment. A request stays open until closed or the warehouse changes hands. More than one partner can supply it.
2. The sender deposits the requested stock in a warehouse and chooses a partner's request. **Accept & send** dispatches immediately. Choose once, daily or weekly. The recurring options repeat from the first departure time.
3. Departure reserves the cargo, the receiving space and the reward. A successful delivery pays the sender in treasury gold, gold bullion or campaign tokens. A failed delivery returns the goods and payment. Stop a schedule or close the request to prevent further departures. Already dispatched cargo finishes its trip.

A recurring route stops if stock, space, payment, cooperation or passage is unavailable when it is due. Shipments spend only campaign balances. Account coins can be converted to campaign tokens through the existing wallet with confirmation.

## Change the balance

Edit [prices.json](../data/prices.json), [research.json](../data/research.json) or [conquest.json](../data/conquest.json) in the **data** directory beside the Windows executable. Restart the host and reload the game page. A standalone executable without these files uses its built-in defaults. Keep the files with the host for custom games.

| Setting | Meaning |
| --- | --- |
| `items` | Each key is a unique ID. Keep the existing IDs so saved orders and research links remain valid. |
| `gold`, `power` | Treasury money and influence. Use `bullion` for gold as a material. |
| `food`, `wood`, `stone`, `oil`, `iron`, `bullion`, `electronics`, `silicon` | Material quantities for production and construction. Omitted quantities are zero. |
| `minutes`, `rush_tokens` | Base duration and price for immediately finishing construction. The four `spy_*` entries set mission fees and travel times. |
| `starting_tokens`, `warehouse_capacity`, `deposit_per_day` | New region allowance, capacity per warehouse and daily output per deposit. |
| `surplus_price` | Gold for one unit of each good that computer governments sell at midnight. 0 keeps a good off the market. |
| `exchange` | Freight, duties and base prices per 50-unit lot in the separate city exchange. The player market uses the seller’s unit price. |
| `packs`, `boosts` | Account credit packs and the cost and reward of each wallet purchase. |
| Research `id`, `level`, `requires` | Link the project to its price ID, minimum research level and prerequisite project IDs. |
| Research `branch`, `track`, `model` | The tab, the row and the picture of the project. A project without a `track` joins the row of the project it requires. `model` is optional and names a mesh. |
| Research `min_investment` | The total gold required for this level. Use the same threshold for all projects of a level and make it reachable from earlier levels. |
| Conquest `below` | Pairs of exclusive happiness limits and duration percentages. The first matching pair applies. Keep limits in ascending order. |
| `neutral_happiness`, `full_happiness_pct` | Happiness at baseline duration and the time percentage at maximum happiness. The game interpolates between them. |
| `area_minutes`, `capital_pct` | Normal occupation time for a local area, and the percentage of it that a capital takes. |
| `neutral_reputation`, `hated_pct`, `loved_pct` | The reputation that leaves conquest at its normal time, and the time percentages at reputation 0 and 100. |
| `reputation_defense_pct` | How much defense a province gains against a government it hates and loses against one it loves. |
| `unlocks` | IDs of the units, buildings and items unlocked by this project. Place each unlock in just one project. |
| `build_pct`, `train_pct` | Percentage reductions in time. Completed projects stack up to an 80% reduction. |
| `troop_sight`, `tower_sight` | Road intersections added to what troops and radar posts see. Completed projects add up. |

For example, set `items.warehouse.rush_tokens` to 3 to charge three tokens for a new warehouse rush. To require Ballistics for building an arsenal, add `"arsenal"` to the Ballistics unlock list alongside `"artillery"`. Existing units and completed structures stay in place.

All timers use the campaign clock. At the standard live speed, 48 campaign hours take 48 real minutes. The simulation and public games follow their own speed and pause settings.
