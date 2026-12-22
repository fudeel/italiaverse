# Region, research and trade

## Control a city or intersection

Select **Region** (4), then select a city you control. The sidebar opens **Build**. Choose a plot and a building. The queue shows the remaining time. **Finish** spends campaign tokens on the active construction. Cancelling returns the gold and half of each material, rounded down to whole units. **Train**, **Troops** and **Workers** use the same sidebar. Use the close button, Escape or empty map space to clear the selection.

Select a troop marker to choose the units in the bottom-right card. Hover over a destination for 0.7 seconds or hold it for 0.48 seconds on a touchscreen. When the ring completes, choose **Move** or **Attack**. The order uses the selected units and that destination immediately. Select a foreign province in **Political** for a mission, propaganda or aid. The nearest city you control sends it.

Zoom in on the roads in **Region** or **Economy**, or use the list of intersections in a city. A non-city road point with at least two links is a playable intersection. Its province determines ownership. A garrison guards that route. A barricade adds 15 defense and a trap removes one attacker before it expires. Some intersections supply wood, iron, oil, bullion, electronics or silicon at midnight. Claim reserve wood in the market of a city you control. Food, wood and stone normally come from city stock. The other materials come from regional reserves.

## Research and coalitions

Open **Research** (B) in the upper-left menu. A region starts at level 1, gains a level per completed project and studies one project at a time. Projects and unit-level upgrades take 48 campaign hours each. Construction and training bonuses apply to new orders. The existing scientific victory program has separate objectives and counts peaceful midnights.

Use **Political** then **Coalitions** to set a name, charter and recruitment rule. Leaders can invite players, review applications and remove members. Leaving passes leadership to the next member. A coalition has up to five players including the leader. Members share passage and warehouse cooperation and cannot attack one another. **Diplomacy** (D) lists active coalitions. Select a government crest to negotiate a separate deal.

## Trade and storage

In **Economy**, choose a city you control and open **Market**. Select a resource, quantity and unit price in treasury gold. Selling removes the listed quantity immediately. The buy pool groups listings by resource and sorts by unit price. A buyer can take part or all of a listing. Unsold goods return after 48 campaign hours. If the city was lost or has no space, check the reserve in the market.

Build a **Warehouse** at an intersection you control. Select it to deposit or withdraw stock. Each warehouse adds its own storage space. For deliveries, use **Find / Apply for Cooperation** or join a coalition.

1. The receiver opens a warehouse and publishes a request with the quantity and reward per shipment. A request stays open until closed or the warehouse changes hands. More than one partner can supply it.
2. The sender deposits the requested stock in a warehouse and chooses a partner's request. **Accept & send** dispatches immediately. Choose once, daily or weekly. The recurring options repeat from the first departure time.
3. Departure reserves the cargo, the receiving space and the reward. A successful delivery pays the sender in treasury gold, gold bullion or campaign tokens. A failed delivery returns the goods and payment. Stop a schedule or close the request to prevent further departures. Already dispatched cargo finishes its trip.

A recurring route stops if stock, space, payment, cooperation or passage is unavailable when it is due. Shipments spend only campaign balances. Account coins can be converted to campaign tokens through the existing wallet with confirmation.

## Change the balance

Edit [prices.json](../data/prices.json) or [research.json](../data/research.json) in the **data** directory beside the Windows executable. Restart the host and reload the game page. A standalone executable without these files uses its built-in defaults. Keep the files with the host for custom games.

| Setting | Meaning |
| --- | --- |
| `items` | Each key is a unique ID. Keep the existing IDs so saved orders and research links remain valid. |
| `gold`, `power` | Treasury money and influence. Use `bullion` for gold as a material. |
| `food`, `wood`, `stone`, `oil`, `iron`, `bullion`, `electronics`, `silicon` | Material quantities for production and construction. Omitted quantities are zero. |
| `minutes`, `rush_tokens` | Base duration and price for immediately finishing construction. Research duration is fixed. |
| `starting_tokens`, `warehouse_capacity`, `deposit_per_day` | New region allowance, capacity per warehouse and daily output per deposit. |
| `exchange` | Freight, duties and base prices per 50-unit lot in the separate city exchange. The player market uses the seller’s unit price. |
| `packs`, `boosts` | Account credit packs and the cost and reward of each wallet purchase. |
| Research `id`, `level`, `requires` | Link the project to its price ID, minimum research level and prerequisite project IDs. |
| `unlocks` | IDs of the units, buildings and items unlocked by this project. Place each unlock in just one project. |
| `build_pct`, `train_pct` | Percentage reductions in time. Completed projects stack up to an 80% reduction. |

For example, set `items.warehouse.rush_tokens` to 3 to charge three tokens for a new warehouse rush. To require Ballistics for building an arsenal, add `"arsenal"` to the Ballistics unlock list alongside `"artillery"`. Existing units and completed structures stay in place.

All timers use the campaign clock. At the standard live speed, 48 campaign hours take 48 real minutes. The simulator follows its own speed and pause settings.
