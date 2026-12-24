//! Selection-specific controls shared by the map, the inspector and touch menu.
use super::{ui::button, *};
use crate::{
    catalog::{GOODS, PRICES, TREE, item},
    coalitions::Action as Group,
    logistics::{Action as Trade, Currency, Frequency},
    network::RoadOrder,
};
use std::fmt::Write;

pub(super) fn action(cmd: Command, label: &str) -> String {
    let json = serde_json::to_string(&cmd)
        .unwrap()
        .replace('&', "&amp;")
        .replace('\'', "&#39;")
        .replace('<', "&lt;");
    format!("<button type='button' class='tiny' data-action='act:{json}'>{label}</button>")
}
fn hidden(k: &str, v: impl std::fmt::Display) -> String {
    format!("<input type='hidden' name='{k}' value='{v}'>")
}
fn field(label: &str, k: &str, n: i64, max: i64) -> String {
    format!(
        "<label>{label}<input required type='number' name='{k}' min='1' max='{max}' value='{n}'></label>"
    )
}
fn resources(selected: usize) -> String {
    let mut s = String::from("<label>Resource<select name='good'>");
    for (k, name) in GOODS.iter().enumerate() {
        write!(
            s,
            "<option value='{k}' {}>{name}</option>",
            if k == selected { "selected" } else { "" }
        )
        .unwrap()
    }
    s + "</select></label>"
}
fn form(id: &str, key: &str, fields: String, submit: &str) -> String {
    format!(
        "<form class='operations' id='{id}'>{}{fields}<button class='primary'>{submit}</button></form>",
        hidden("form", key)
    )
}
pub fn title_case(id: &str) -> String {
    let mut s = id.replace('_', " ");
    s[..1].make_ascii_uppercase();
    s
}
fn payment(p: Currency) -> &'static str {
    match p {
        Currency::Money => "treasury gold",
        Currency::Bullion => "bullion",
        Currency::Tokens => "tokens",
    }
}
impl App {
    pub fn operation(&self, f: &BTreeMap<String, String>) -> Option<Command> {
        let value = |k: &str| {
            f.get(k)
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or_default()
        };
        let i = self.selected;
        let a = self.node.unwrap_or(usize::MAX);
        let qty = value("qty") as i64;
        let good = value("good");
        let id = value("id") as u32;
        Some(Command::Trade(match f.get("form")?.as_str() {
            "create-group" => {
                return Some(Command::CoalitionOrder(Group::Create {
                    name: f.get("name")?.clone(),
                    charter: f.get("charter")?.clone(),
                    open: value("open") == 1,
                }));
            }
            "sell" => Trade::Sell {
                province: i,
                good,
                qty,
                unit: value("unit") as i64,
            },
            "buy" => Trade::Buy {
                province: i,
                listing: id,
                qty,
            },
            "store" => Trade::Store {
                area: a,
                good,
                qty,
                withdraw: value("withdraw") == 1,
            },
            "request" => Trade::Request {
                to: a,
                good,
                qty,
                pay: match value("pay") {
                    1 => Currency::Bullion,
                    2 => Currency::Tokens,
                    _ => Currency::Money,
                },
                reward: value("reward") as i64,
            },
            "ship" => Trade::Ship {
                from: a,
                offer: id,
                frequency: match value("frequency") {
                    1 => Frequency::Daily,
                    2 => Frequency::Weekly,
                    _ => Frequency::Once,
                },
            },
            _ => return None,
        }))
    }
    pub fn research_screen(&self) -> String {
        let g = &self.g;
        let d = &g.network.regions[g.region];
        let wallet = &g.regions[g.region];
        let mut s = format!(
            "<section class='lab-summary'><div><small>Research level {}</small><strong>{} gold invested</strong></div><div><small>Available</small><b>{} gold · {} influence</b></div><div><small>Time saved</small><b>Build {}% · Train {}%</b></div></section>",
            d.level(),
            number(d.invested),
            number(wallet.gold),
            wallet.power,
            d.bonus(true),
            d.bonus(false)
        );
        if let Some(t) = TREE
            .iter()
            .filter(|t| t.min_investment > d.invested)
            .min_by_key(|t| t.level)
        {
            write!(s,"<div class='research-meter'><progress max='{}' value='{}'></progress><span>{} gold to level {}</span></div>",t.min_investment,d.invested,t.min_investment-d.invested,t.level).unwrap();
        }
        let branches = TREE
            .iter()
            .map(|t| t.branch.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        let mut levels = TREE
            .iter()
            .map(|t| (t.level, t.min_investment))
            .collect::<Vec<_>>();
        levels.sort();
        levels.dedup();
        s += "<div class='tech-lanes'>";
        for branch in branches {
            write!(
                s,
                "<section class='tech-lane'><header>{}{branch}</header>",
                art::icon(if branch == "Army" { "shield" } else { "map" })
            )
            .unwrap();
            for &(level, _) in &levels {
                for t in TREE
                    .iter()
                    .filter(|t| t.level == level && t.branch == branch)
                {
                    let p = item(&t.id);
                    let done = d.completed.contains(&t.id);
                    let paid = d.paid(&t.id);
                    let left = (p.gold - paid).max(0);
                    let err = g.study_check(t).err();
                    let state = if done {
                        "done"
                    } else if err.is_some() {
                        "locked"
                    } else {
                        "ready"
                    };
                    let model = match t.id.as_str() {
                        "ballistics" => "cannon",
                        "engineering" => "worker",
                        "fortification" => "castle",
                        "logistics" => "stable",
                        "automation" => "works",
                        "weathercraft" => "ranger",
                        "amphibious" => "amphibian",
                        _ => "tower",
                    };
                    let mut effects = t
                        .unlocks
                        .iter()
                        .map(|id| format!("Unlock {}", id.replace('_', " ")))
                        .collect::<Vec<_>>();
                    if t.build_pct > 0 {
                        effects.push(format!("Build time −{}%", t.build_pct));
                    }
                    if t.train_pct > 0 {
                        effects.push(format!("Training time −{}%", t.train_pct));
                    }
                    for (who, n) in [("Troops", t.troop_sight), ("Radar posts", t.tower_sight)] {
                        if n > 0 {
                            let s = if n == 1 { "" } else { "s" };
                            effects.push(format!("{who} see {n} intersection{s} farther"));
                        }
                    }
                    let needed = t
                        .requires
                        .iter()
                        .filter_map(|id| TREE.iter().find(|q| q.id == *id).map(|q| q.name.as_str()))
                        .collect::<Vec<_>>();
                    let prereq = if needed.is_empty() {
                        String::new()
                    } else {
                        format!(" · After {}", needed.join(" + "))
                    };
                    write!(s,"<article class='tech-node {state}'><small>Level {level}{prereq}</small><div class='tech-title'>{}<div><b>{}</b><span>{}</span></div></div>",barracks::model(model),t.name,effects.join(" · ")).unwrap();
                    if done {
                        s += "<strong>Unlocked</strong>";
                    } else if let Some(reason) = err {
                        write!(s, "<div class='tech-lock'>{reason}</div>").unwrap()
                    } else {
                        write!(s,"<progress value='{}' max='{}'></progress><small>{paid} / {} gold · {} influence to finish</small><div class='tech-buy'>",paid.min(p.gold),p.gold.max(1),p.gold,p.power).unwrap();
                        let part = (p.gold / 4).max(1).min(wallet.gold).min(left);
                        if part > 0 && part < left {
                            s += &action(
                                Command::InvestTech(t.id.clone(), part, paid),
                                &format!("Invest {part}"),
                            )
                        }
                        if wallet.gold >= left && wallet.power >= p.power {
                            s += &action(
                                Command::InvestTech(t.id.clone(), left, paid),
                                &format!("Unlock · {left} gold"),
                            )
                        } else if wallet.power < p.power {
                            s += "<small>Need more influence</small>"
                        } else if part == 0 {
                            s += "<small>Need more gold</small>"
                        }
                        s += "</div>";
                    }
                    s += "</article>";
                }
            }
            s += "</section>";
        }
        s + "</div>"
    }
    pub fn coalition_screen(&self, manage: bool) -> String {
        let g = &self.g;
        let r = g.region;
        let mut s = String::new();
        if manage && g.membership(r).is_none() {
            s+=&form("new-coalition","create-group","<label>Name<input name='name' required maxlength='32' placeholder='Coalition name'></label><label>Charter<input name='charter' maxlength='140' placeholder='Shared goals'></label><label>Recruitment<select name='open'><option value='1'>Accept applications</option><option value='0'>Invite only</option></select></label>".into(),"Make a coalition")
        }
        for c in &g.network.coalitions {
            let id = c.id;
            let leader = c.members[0];
            let member = c.members.contains(&r);
            write!(s,"<article class='operation-card'><div class='line'><h3>{}</h3><b>{} / 5</b></div><small>{} · Led by {}</small><p>{}</p>",c.name,c.members.len(),if c.open{"Applications open"}else{"Invite only"},REGIONS[leader],c.charter).unwrap();
            let row = |b: usize, ops: String| {
                format!(
                    "<div class='oprow'><span>{} · {}</span>{ops}</div>",
                    REGIONS[b],
                    g.player(b).map_or("", |p| &p.name)
                )
            };
            let do_it = |a, label: &str| action(Command::CoalitionOrder(a), label);
            for &b in &c.members {
                s += &row(
                    b,
                    if manage && r == leader && b != r {
                        do_it(Group::Remove(id, b), "Remove")
                    } else {
                        String::new()
                    },
                )
            }
            if !manage {
                s += "</article>";
                continue;
            }
            if r == leader && c.members.len() < 5 {
                for &b in &c.applications {
                    s += &row(
                        b,
                        do_it(Group::Review(id, b, true), "Approve")
                            + &do_it(Group::Review(id, b, false), "Decline"),
                    )
                }
                for p in &g.players {
                    let b = p.region;
                    if g.membership(b).is_none()
                        && g.active_region(b)
                        && !c.applications.contains(&b)
                    {
                        s += &row(
                            b,
                            if c.invites.contains(&b) {
                                "Invited".into()
                            } else {
                                do_it(Group::Invite(id, b), "Invite")
                            },
                        )
                    }
                }
            }
            if member {
                s += &do_it(
                    Group::Leave(id),
                    if c.members.len() == 1 {
                        "Disband"
                    } else {
                        "Leave coalition"
                    },
                )
            } else if g.membership(r).is_none() && c.members.len() < 5 {
                if c.invites.contains(&r) {
                    s += &do_it(Group::Respond(id, true), "Accept invitation");
                    s += &do_it(Group::Respond(id, false), "Decline")
                } else if c.applications.contains(&r) {
                    s += &do_it(Group::Withdraw(id), "Withdraw application")
                } else if c.open {
                    s += &do_it(Group::Apply(id), "Apply to join")
                }
            }
            s += "</article>";
        }
        s
    }
    pub fn stock_grid(&self, values: crate::catalog::Stock) -> String {
        let mut s = String::from("<div class='stock-grid'>");
        for (k, v) in values.iter().enumerate() {
            write!(
                s,
                "<div title='{}'>{}<b>{}</b></div>",
                GOODS[k],
                art::icon(art::GOOD_ICONS[k]),
                number(*v)
            )
            .unwrap()
        }
        s + "</div>"
    }
    pub fn balances(&self) -> String {
        let r = self.g.region;
        let stock = std::array::from_fn(|k| self.g.available_stock(r, self.selected, k));
        self.stock_grid(stock)
    }
    pub fn marketplace(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let i = self.selected;
        if !g.owns(i) {
            return button("home", "focus", "Trade from home", "secondary");
        }
        let k = self.market_good;
        let good = title_case(GOODS[k]);
        let mut s = String::from("<div class='stock-grid pick'>");
        for (j, name) in GOODS.iter().enumerate() {
            write!(
                s,
                "<button data-action='pool:{j}' aria-pressed='{}' title='{name}' aria-label='{name}'>{}<b>{}</b></button>",
                j == k,
                art::icon(art::GOOD_ICONS[j]),
                number(g.available_stock(r, i, j))
            )
            .unwrap()
        }
        s += "</div>";
        for (j, name) in GOODS.iter().enumerate().take(3) {
            let n = g.network.regions[r].reserve[j];
            if n > 0 {
                s += &action(
                    Command::Trade(Trade::Claim(i, j)),
                    &format!("Claim {n} {name} from reserve"),
                )
            }
        }
        write!(s, "<h3>Sell {}</h3>", GOODS[k]).unwrap();
        s += &form(
            &format!("sell-{i}-{k}"),
            "sell",
            hidden("good", k)
                + &field("Quantity", "qty", 1, 9999)
                + &field("Gold each", "unit", 1, 100000),
            "Sell",
        );
        write!(s, "<h3>Buy {}</h3>", GOODS[k]).unwrap();
        let listings = &g.network.commerce.listings;
        if !listings.iter().any(|l| l.good == k) {
            write!(s, "<p class='tip'>Nobody sells {good} now</p>").unwrap()
        }
        for l in listings.iter().filter(|l| l.good == k) {
            write!(s,"<article class='operation-card'><div class='oprow'><b>{} · {} units</b><strong>{} gold / unit</strong></div><small>{} left</small>",REGIONS[l.seller],l.qty,l.unit,duration(l.until-g.now)).unwrap();
            if l.seller == r {
                s += "<b>Your listing</b>"
            } else {
                s += &form(
                    &format!("listing-{}", l.id),
                    "buy",
                    hidden("id", l.id) + &field("Quantity", "qty", 1, l.qty),
                    "Buy",
                )
            }
            s += "</article>"
        }
        if listings.iter().any(|l| l.seller == r) {
            s += "<h3>My sales</h3>"
        }
        for l in listings.iter().filter(|l| l.seller == r) {
            write!(
                s,
                "<div class='oprow'><b>{} {} × {}</b><small>{} left</small></div>",
                l.qty,
                GOODS[l.good],
                l.unit,
                duration(l.until - g.now)
            )
            .unwrap()
        }
        s
    }
    /// The intersections of the province, folded away. The map shows them too.
    pub fn road_list(&self) -> String {
        let mut s = String::from("<details class='roads'><summary>Road intersections</summary>");
        for (a, x) in self
            .w
            .areas
            .iter()
            .enumerate()
            .filter(|(a, x)| x.province == self.selected && self.w.junction(*a))
        {
            let n = self.g.network.nodes.get(&a);
            let kind = if let Some(site) = self.g.sites_at(&self.w, a).first() {
                site.name()
            } else if n.is_some_and(|n| n.job.is_some()) {
                "Under construction"
            } else {
                self.w.deposit(a).map_or("", |k| GOODS[k])
            };
            write!(s,"<button class='row' data-action='node:{a}'><div><b>{}</b></div><strong>{kind}</strong></button>",x.name).unwrap()
        }
        s + "</details>"
    }
    pub fn junction_panel(&self, a: usize) -> String {
        let g = &self.g;
        let r = g.region;
        let node = g.network.nodes.get(&a);
        let area = &self.w.areas[a];
        let mut s = format!(
            "<div class='scene'><div><div><small>{} · Intersection</small><h1>{}</h1></div></div></div><section class='details' data-scroll id='junction-{a}'>",
            self.w.places[area.province].city(),
            area.name
        );
        if let Some(k) = self.w.deposit(a) {
            write!(
                s,
                "<div class='line'><b>{} {} deposit</b><span>+{} a day</span></div>",
                art::icon(art::GOOD_ICONS[k]),
                GOODS[k],
                PRICES.deposit_per_day
            )
            .unwrap()
        }
        let army = g.at_node(&self.w, a);
        let held = g.military_owner(&self.w, a) == r;
        if held {
            s += "<div class='duo'>";
            if count(army) > 0 {
                s += &button(
                    &format!("station:{a}"),
                    "swords",
                    &format!("Move {} troops", count(army)),
                    "primary",
                )
            }
            s += &button(&format!("muster:{a}"), "flag", "Call all here", "secondary");
            s += "</div>"
        } else if g.hostility_check(r, g.military_owner(&self.w, a)).is_ok() {
            s += "<p class='tip'>Select an army, then click this intersection to attack it.</p>"
        }
        if !g.owns(area.province) {
            return s + "</section>";
        }
        if !g.controls_site(&self.w, a) {
            return s
                + "<p class='missing'>Enemies hold it. Retake it to use its buildings.</p></section>";
        }
        let city = &g.camps[area.province];
        for (slot, site) in city.sites.iter().enumerate() {
            if *site == Some(a) {
                let name = city.plots[slot].map_or_else(
                    || "Under construction".to_string(),
                    |b| format!("{} · Lv {}", b.kind.name(), b.level),
                );
                s += &button(&format!("manage-site:{slot}"), "map", &name, "secondary");
            }
        }
        if node.is_some_and(|n| n.warehouse) {
            s += &self.warehouse(a)
        }
        s += "<h3>Build here</h3>";
        s += &self.balances();
        if let Some(job) = node.and_then(|n| n.job.as_ref()) {
            write!(s,"<div class='job'><div><b>{}</b><small>{}</small><div class='track'><i style='width:{}%'></i></div></div>",title_case(&job.id),duration(job.end-g.now),(g.now-job.start)*100/(job.end-job.start).max(1)).unwrap();
            s += &action(
                Command::Junction(RoadOrder::Rush(a, job.key)),
                &format!("Finish · {} {}", job.paid.rush_tokens, art::icon("token")),
            );
            s += &action(Command::Junction(RoadOrder::Cancel(a, job.key)), "Cancel");
            s += "</div>";
        }
        for (id, name, desc) in [
            ("warehouse", "Warehouse", "Stores and ships goods"),
            ("barricade", "Barricade", "+15 defense at this crossing"),
            ("trap", "Trap", "Stops one attacker"),
        ] {
            let p = item(id);
            let check = g.node_plan(&self.w, a, id);
            let built = check.as_ref().is_err_and(|e| e == "Already built");
            write!(
                s,
                "<div class='structure'>{}<div><b>{name}</b><small>{desc}</small>",
                barracks::model(id)
            )
            .unwrap();
            if built {
                s += "</div><strong>Built</strong></div>";
                continue;
            }
            s += &self.price_tag(
                area.province,
                p.gold,
                p.materials(),
                g.network.regions[r].minutes(p.minutes, true),
            );
            if let Err(why) = &check {
                write!(s, "<small class='missing'>{why}</small>").unwrap()
            }
            write!(
                s,
                "</div><button class='tiny fill' data-action='site:{id}' {}>Build</button></div>",
                if check.is_err() { "disabled" } else { "" }
            )
            .unwrap()
        }
        s += &button(
            &format!("pick:{}", area.province),
            "map",
            self.w.places[area.province].city(),
            "secondary",
        );
        s + "</section>"
    }
    fn warehouse(&self, a: usize) -> String {
        let g = &self.g;
        let c = &g.network.commerce;
        let r = g.region;
        let mut s = format!(
            "<h3>Warehouse</h3><small>{} / {} spaces free · {} inbound</small>",
            g.storage_room(a),
            PRICES.warehouse_capacity,
            c.reserved(a)
        );
        s += &self.stock_grid(g.network.nodes[&a].stock);
        s += &form(
            &format!("store-{a}"),
            "store",
            resources(0)
                + &field("Quantity", "qty", 1, 9999)
                + "<label>Direction<select name='withdraw'><option value='0'>Deposit</option><option value='1'>Withdraw</option></select></label>",
            "Transfer",
        );
        s += "<h3>Send resources</h3>";
        let mut found = false;
        for o in c.offers.iter().filter(|o| g.cooperating(r, o.receiver)) {
            found = true;
            write!(s,"<article class='operation-card'><b>{} · {} #{}</b><small>{} requests {} {} · Pays {} {} on delivery</small>",REGIONS[o.receiver],self.w.areas[o.to].name,o.to,self.w.places[o.province].city(),o.qty,GOODS[o.good],o.reward,payment(o.pay)).unwrap();
            let (trip, blocked) = self.w.path(
                a,
                o.to,
                &g.open_areas(
                    &self.w,
                    crate::passage::Travel::Cargo {
                        region: r,
                        partner: o.receiver,
                    },
                ),
            );
            if !blocked.is_empty() {
                s += &self.offers(&blocked);
                s += "</article>";
                continue;
            }
            write!(
                s,
                "<small>Travel time {}. In stock here {}</small>",
                duration(trip.duration(g.rules.travel_pct)),
                g.network.nodes[&a].stock[o.good]
            )
            .unwrap();
            if g.network.nodes[&a].stock[o.good] < o.qty {
                s += "<small>Deposit the requested goods before sending.</small></article>";
                continue;
            }
            s += &form(
                &format!("ship-{a}-{}", o.id),
                "ship",
                hidden("id", o.id)
                    + "<label>Frequency<select name='frequency'><option value='0'>Once</option><option value='1'>Daily</option><option value='2'>Weekly</option></select></label>",
                "Accept & send",
            );
            s += "</article>"
        }
        if !found {
            s += "<p class='tip'>No open requests from partners.</p>"
        }
        for route in c.routes.iter().filter(|s| s.from == a) {
            write!(
                s,
                "<div class='oprow'><span>{:?} · next in {}</span>{}</div>",
                route.frequency,
                duration(route.next - g.now),
                action(Command::Trade(Trade::Stop(route.id)), "Stop")
            )
            .unwrap()
        }
        for l in c.loads.iter().filter(|l| l.from == a || l.terms.to == a) {
            write!(
                s,
                "<div class='oprow'><b>#{} · {} {}</b><span>ETA {}</span></div>",
                l.id,
                l.terms.qty,
                GOODS[l.terms.good],
                duration(l.end - g.now)
            )
            .unwrap()
        }
        s += &button(
            "open:cooperation",
            "branch",
            "Find / Apply for Cooperation",
            "secondary",
        );
        s += "<h3>Receive resources</h3><small>Set a reward per delivery. Funds are reserved at departure.</small>";
        s += &form(
            &format!("request-{a}"),
            "request",
            resources(0)
                + &field("Quantity", "qty", 1, 9999)
                + "<label>Payment<select name='pay'><option value='0'>Treasury gold</option><option value='1'>Gold bullion</option><option value='2'>Tokens</option></select></label><label>Reward<input name='reward' type='number' min='0' max='1000000' value='10' required></label>",
            "Publish request",
        );
        for o in c.offers.iter().filter(|o| o.to == a) {
            write!(
                s,
                "<div class='oprow'><b>{} {} · {} {}</b>{}</div>",
                o.qty,
                GOODS[o.good],
                o.reward,
                payment(o.pay),
                action(Command::Trade(Trade::Close(o.id)), "Close")
            )
            .unwrap()
        }
        s
    }
    pub fn cooperation_screen(&self) -> String {
        let g = &self.g;
        let c = &g.network.commerce;
        let r = g.region;
        let mut s = String::from(
            "<p>Partners can accept each other’s warehouse requests. Coalition members cooperate automatically.</p>",
        );
        for p in g
            .players
            .iter()
            .filter(|p| p.region != r && g.active_region(p.region))
        {
            let b = p.region;
            write!(s, "<div class='oprow'><b>{} · {}</b>", REGIONS[b], p.name).unwrap();
            let op = |cmd, label: &str| action(Command::Trade(cmd), label);
            if g.partners(r, b) {
                s += "Coalition member"
            } else if c.linked(r, b) {
                s += &op(Trade::End(b), "End cooperation")
            } else if c.pending.contains(&[b, r]) {
                s += &op(Trade::Reply(b, true), "Approve");
                s += &op(Trade::Reply(b, false), "Decline")
            } else if c.pending.contains(&[r, b]) {
                s += &op(Trade::End(b), "Withdraw")
            } else {
                s += &op(Trade::Apply(b), "Apply")
            }
            s += "</div>"
        }
        if g.players.len() < 2 {
            s += "<p>No other players have joined yet. Storage is available immediately.</p>"
        }
        s
    }
}
