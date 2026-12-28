//! One campaign from the outside: its roster, invitation, clock and status. The host of a game
//! and the administrators change them through the same functions.
use super::*;
use audit::About;
use auth::User;
use versalis::{
    lobby::FORMER,
    victory::{PATHS, TRACKS},
    weather::Report,
};

/// Clock speeds a host can choose, in campaign minutes per real minute. Zero stops the clock,
/// and in real time a day takes a real day.
pub(super) const RATES: [i64; 6] = [0, games::REAL, 60, 120, 300, 600];
/// Administrators can also run games for weeks.
pub(super) const SLOW: [i64; 3] = [4, 12, 24];
/// The same speeds as the pages know them: campaign minutes per real second.
pub(super) fn pace(rate: i64) -> f64 {
    rate as f64 / 60.
}
pub(super) fn paces() -> Vec<f64> {
    let mut all = [&RATES[..], &SLOW].concat();
    all.sort();
    all.into_iter().map(pace).collect()
}
/// The clock speed in a request.
pub(super) fn rate(v: &Value, slow: bool) -> Result<i64> {
    v["pace"]
        .as_f64()
        .map(|p| (p * 60.).round() as i64)
        .filter(|r| RATES.contains(r) || slow && SLOW.contains(r))
        .ok_or_else(|| Error::invalid(t!("rooms.choose_clock_speed")))
}
/// The real weather for a new campaign, if the request wants it. Only a campaign in real time
/// can follow it.
pub(super) fn real_weather(v: &Value, rate: i64) -> Result<Option<Report>> {
    if v["weather"] != true {
        return Ok(None);
    }
    if rate != games::REAL {
        return Err(Error::invalid(t!("rooms.real_weather_needs_real_time")));
    }
    Ok(Some(Report::default()))
}

/// What a public game shows to everybody, and who may join it.
pub(super) struct Listing {
    pub about: String,
    pub places: usize,
    pub boosts: bool,
    pub joining: bool,
}
impl Listing {
    pub fn read(v: &Value) -> Result<Self> {
        let about = field(v, "about")?.trim();
        if about.chars().count() > 200 || about.chars().any(char::is_control) {
            return Err(Error::invalid(t!("rooms.keep_description_under_200")));
        }
        let places = v["places"].as_u64().filter(|n| (1..=20).contains(n));
        Ok(Self {
            about: about.to_owned(),
            places: places.ok_or_else(|| Error::invalid(t!("rooms.allow_1_20_players")))? as usize,
            boosts: v["boosts"] == true,
            joining: v["joining"] != false,
        })
    }
    pub fn save(&self, db: &Connection, game: &str) -> Result<()> {
        db.execute(
            "INSERT INTO public_games(campaign_id,about,places,boosts,joining) VALUES (?1,?2,?3,?4,?5)
            ON CONFLICT(campaign_id) DO UPDATE SET about=excluded.about,places=excluded.places,
                boosts=excluded.boosts,joining=excluded.joining",
            params![game, self.about, self.places, self.boosts, self.joining],
        )?;
        Ok(())
    }
}

pub(super) struct Room {
    pub id: String,
    pub owner: String,
    pub title: String,
    pub invite: Option<String>,
    pub closed: bool,
    pub game: Game,
    pub clock: i64,
    pub rate: i64,
    /// Only public games have one. The administrators run them, so no player is the host.
    pub listing: Option<Listing>,
}
pub(super) fn title(v: &Value) -> Result<&str> {
    let title = field(v, "title")?.trim();
    if !(1..=48).contains(&title.chars().count()) || title.chars().any(char::is_control) {
        return Err(Error::invalid(t!("rooms.give_campaign_name_1")));
    }
    Ok(title)
}
pub(super) fn code() -> String {
    crypto::random()[..20].to_owned()
}
fn pace_name(rate: i64) -> String {
    match rate {
        0 => t!("rooms.clock_paused").into(),
        games::REAL => t!("rooms.day_takes_real_day").into(),
        24 => t!("rooms.day_takes_hour").into(),
        2..60 => t!("rooms.day_takes_hours", 24 / rate),
        60 => t!("rooms.clock_at_normal_speed").into(),
        n => t!("rooms.clock_at", n / 60),
    }
}
impl Room {
    /// Load a campaign and bring its world up to the present.
    pub fn open(db: &Connection, w: &World, id: &str) -> Result<Self> {
        let mut room = Self::load(db, w, id)?;
        if !room.closed {
            games::advance(&mut room.game, w, &mut room.clock, now_ms(), room.rate);
        }
        Ok(room)
    }
    /// Load a campaign as it was saved, for those who only look at it.
    pub fn load(db: &Connection, w: &World, id: &str) -> Result<Self> {
        let (state, mut room) = db
            .query_row(
                "SELECT c.state,c.owner_id,c.title,c.invite,c.archived,c.tick_ms,COALESCE(p.rate,60),
                    g.about,g.places,g.boosts,g.joining FROM campaigns c LEFT JOIN speeds p ON p.campaign_id=c.id
                LEFT JOIN public_games g ON g.campaign_id=c.id WHERE c.id=?1 AND c.state<>''",
                [id],
                |r| {
                    let about: Option<String> = r.get(7)?;
                    let listing = match about {
                        Some(about) => Some(Listing {
                            about,
                            places: r.get(8)?,
                            boosts: r.get(9)?,
                            joining: r.get(10)?,
                        }),
                        None => None,
                    };
                    let room = Self {
                        id: id.to_owned(),
                        owner: r.get(1)?,
                        title: r.get(2)?,
                        invite: r.get(3)?,
                        closed: r.get(4)?,
                        clock: r.get(5)?,
                        rate: r.get(6)?,
                        listing,
                        game: Game::new(w, 0),
                    };
                    Ok((r.get::<_, String>(0)?, room))
                },
            )
            .optional()?
            .ok_or_else(Error::missing)?;
        room.game = games::decode(&state, w)?;
        Ok(room)
    }
    pub fn save(&self, db: &Connection) -> Result<()> {
        games::save(db, &self.id, &self.game, self.clock)
    }
    /// Whether this account runs the campaign as its host.
    pub fn hosts(&self, account: &str) -> bool {
        self.listing.is_none() && self.owner == account
    }
    /// The region an account holds in this campaign.
    pub fn region(&self, db: &Connection, account: &str) -> Result<Option<usize>> {
        Ok(db
            .query_row(
                "SELECT region FROM seats WHERE campaign_id=?1 AND account_id=?2",
                params![self.id, account],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn account(&self, db: &Connection, region: usize) -> Result<String> {
        db.query_row(
            "SELECT account_id FROM seats WHERE campaign_id=?1 AND region=?2",
            params![self.id, region],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Error::invalid(t!("rooms.player_already_left")))
    }
    /// Regions a new player can take.
    pub fn free(&self, db: &Connection) -> Result<Vec<usize>> {
        let mut query = db.prepare("SELECT region FROM seats WHERE campaign_id=?1")?;
        let taken: Vec<usize> = query
            .query_map([&self.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let g = &self.game;
        Ok((0..20)
            .filter(|&r| g.active_region(r) && !g.human(r) && !taken.contains(&r))
            .collect())
    }
    /// Regions that a player can take without the help of an administrator. A public game has
    /// a number of places and can stop taking players.
    pub fn vacant(&self, db: &Connection) -> Result<Vec<usize>> {
        if let Some(l) = &self.listing
            && (!l.joining || self.players(db)?.len() >= l.places)
        {
            return Ok(vec![]);
        }
        self.free(db)
    }
    pub fn players(&self, db: &Connection) -> Result<Vec<Value>> {
        let mut query = db.prepare(
            "SELECT s.account_id,s.region,s.seen_ms,a.name FROM seats s JOIN accounts a ON a.id=s.account_id
            WHERE s.campaign_id=?1 ORDER BY s.account_id=?2 DESC,s.region",
        )?;
        let time = now_ms();
        Ok(query
            .query_map(params![self.id, self.owner], |r| {
                let (id, seen): (String, i64) = (r.get(0)?, r.get(2)?);
                Ok(json!({
                    "host":self.hosts(&id),"id":id,"region":r.get::<_,usize>(1)?,"seen":seen,
                    "online":seen>time-6000,"name":r.get::<_,String>(3)?
                }))
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
    fn running(&self) -> Result<()> {
        if self.closed || self.game.victory.finished() {
            return Err(Error::invalid(if self.closed {
                t!("rooms.reopen_campaign_first")
            } else {
                t!("rooms.campaign_over")
            }));
        }
        Ok(())
    }
    fn private(&self) -> Result<()> {
        if self.listing.is_some() {
            return Err(Error::invalid(t!("rooms.everybody_can_join_public")));
        }
        Ok(())
    }
    fn roster(&self) -> Result<()> {
        if self.game.victory.finished() {
            return Err(Error::invalid(t!("rooms.finished_campaign_rosters_locked")));
        }
        Ok(())
    }
    pub fn rename(&mut self, db: &Connection, v: &Value) -> Result<String> {
        self.title = title(v)?.to_owned();
        db.execute(
            "UPDATE campaigns SET title=?1 WHERE id=?2",
            params![self.title, self.id],
        )?;
        Ok(t!("rooms.renamed", self.title))
    }
    /// Open the campaign to friends with a new code, or withdraw the code.
    pub fn invite(&mut self, db: &Connection, open: bool) -> Result<String> {
        self.private()?;
        if open {
            self.running()?;
        }
        self.invite = open.then(code);
        db.execute(
            "UPDATE campaigns SET invite=?1 WHERE id=?2",
            params![self.invite, self.id],
        )?;
        Ok(if open {
            t!("rooms.new_invite_code")
        } else {
            t!("rooms.invite_code_withdrawn")
        }
        .into())
    }
    pub fn set_pace(&mut self, db: &Connection, rate: i64, who: &str) -> Result<String> {
        self.running()?;
        db.execute(
            "INSERT INTO speeds(campaign_id,rate) VALUES (?1,?2) ON CONFLICT(campaign_id) DO UPDATE SET rate=excluded.rate",
            params![self.id, rate],
        )?;
        if rate != self.rate {
            let text = format!("{} · {who}", pace_name(rate));
            self.game.record("settings", text, None);
            // The real weather belongs to the real time. A break does not end it.
            if ![0, games::REAL].contains(&rate) {
                self.game.report = None
            }
        }
        // A clock in real time only counts whole minutes, so the next one starts afresh.
        let real = [self.rate, rate].contains(&games::REAL);
        self.rate = rate;
        if real {
            self.resume()
        }
        self.game.speed = games::speed(rate);
        Ok(pace_name(rate))
    }
    /// Go on after a break. In real time the campaign takes the date of today.
    pub fn resume(&mut self) {
        self.clock = now_ms();
        if self.rate == games::REAL {
            self.game.resume(italian(self.clock))
        }
        weather::follow(&mut self.game)
    }
    /// Let a campaign in real time follow the real weather, or go back to the simulated one.
    pub fn set_weather(&mut self, v: &Value) -> Result<String> {
        self.running()?;
        self.game.report = real_weather(v, self.rate)?;
        weather::follow(&mut self.game);
        let text = if self.game.report.is_some() {
            t!("rooms.real_weather_on")
        } else {
            t!("rooms.real_weather_off")
        };
        self.game.record("settings", text.into(), None);
        Ok(text.into())
    }
    /// Change what a public game shows and who may join it.
    pub fn relist(&mut self, db: &Connection, v: &Value) -> Result<String> {
        if self.listing.is_none() {
            return Err(Error::invalid(t!("rooms.private_game")));
        }
        let listing = Listing::read(v)?;
        listing.save(db, &self.id)?;
        self.listing = Some(listing);
        Ok(t!("rooms.changed_public_page").into())
    }
    /// Make a public game the live one, which the home page offers to new players, or end that.
    /// There is one at a time.
    pub fn feature(&self, db: &Connection, on: bool) -> Result<String> {
        if self.listing.is_none() {
            return Err(Error::invalid(t!("rooms.private_game")));
        }
        if on {
            self.running()?;
            settings::write(db, "live", &json!(self.id))?;
        } else if games::featured(db)?.as_ref() == Some(&self.id) {
            settings::write(db, "live", &Value::Null)?;
        }
        Ok(if on {
            t!("rooms.live_now")
        } else {
            t!("rooms.not_live")
        }
        .into())
    }
    /// A closed campaign stands still for everyone until it is reopened.
    pub fn close(&mut self, db: &Connection, close: bool) -> Result<String> {
        if self.closed == close {
            return Err(Error::invalid(t!("rooms.refresh_see_current_campaign")));
        }
        db.execute(
            "UPDATE campaigns SET archived=?1 WHERE id=?2",
            params![close, self.id],
        )?;
        self.closed = close;
        if !close {
            self.resume()
        }
        Ok(if close {
            t!("rooms.closed")
        } else {
            t!("rooms.reopened")
        }
        .into())
    }
    pub fn transfer(&mut self, db: &Connection, account: &str) -> Result<String> {
        self.private()?;
        self.roster()?;
        let r = self.region(db, account)?.ok_or_else(Error::missing)?;
        if !self.game.human(r) {
            return Err(Error::invalid(t!("rooms.choose_active_player")));
        }
        for p in &mut self.game.players {
            p.host = p.region == r;
        }
        self.game.region = r;
        self.owner = account.to_owned();
        db.execute(
            "UPDATE campaigns SET owner_id=?1 WHERE id=?2",
            params![account, self.id],
        )?;
        Ok(t!("rooms.hosts_now", REGIONS[r]))
    }
    /// The region goes on under the computer. Its land and resources stay with it.
    pub fn remove(&mut self, db: &Connection, account: &str) -> Result<String> {
        self.roster()?;
        if self.hosts(account) {
            return Err(Error::invalid(t!(
                "rooms.transfer_ownership_before_removing"
            )));
        }
        let r = self.region(db, account)?.ok_or_else(Error::missing)?;
        self.game.unseat(r);
        self.vacate(db, account)?;
        Ok(t!("rooms.free", REGIONS[r]))
    }
    fn vacate(&self, db: &Connection, account: &str) -> Result<()> {
        db.execute(
            "DELETE FROM seats WHERE campaign_id=?1 AND account_id=?2",
            params![self.id, account],
        )?;
        Ok(())
    }
    /// Give a player a free region, or move them to another one.
    pub fn assign(&mut self, db: &Connection, u: &User, r: usize) -> Result<String> {
        self.roster()?;
        if let Some(old) = self.region(db, &u.id)? {
            self.game.unseat(old);
            self.vacate(db, &u.id)?;
        }
        let host = self.hosts(&u.id);
        self.game.seat(r, &u.name, host).map_err(Error::invalid)?;
        games::seat(db, &self.id, u, r)?;
        if host {
            self.game.region = r;
        }
        Ok(t!("rooms.plays", u.name, REGIONS[r]))
    }
    /// A finished campaign keeps its result, without the name and the messages of this player.
    fn retire(&mut self, r: usize) {
        self.game.forget_messages(r);
        self.game.forget_name(r);
        for p in self.game.players.iter_mut().filter(|p| p.region == r) {
            p.name = FORMER.into();
        }
    }
    /// Take an account out of a campaign, whatever its state. The oldest guest becomes the
    /// host, and a campaign without players is deleted.
    pub fn forget(mut self, db: &Connection, account: &str) -> Result<()> {
        let r = self.region(db, account)?;
        if self.listing.is_some() && self.owner == account {
            // Another administrator takes over a public game. Its players stay.
            db.execute(
                "UPDATE campaigns SET owner_id=(SELECT account_id FROM admins WHERE account_id<>?1 ORDER BY created LIMIT 1) WHERE id=?2",
                params![account, self.id],
            )?;
        } else if self.owner == account {
            let heir: Option<String> = db
                .query_row(
                    "SELECT account_id FROM seats WHERE campaign_id=?1 AND account_id<>?2 ORDER BY seen_ms DESC,region LIMIT 1",
                    params![self.id, account],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(heir) = heir else {
                return self.discard(db);
            };
            db.execute(
                "UPDATE campaigns SET owner_id=?1 WHERE id=?2",
                params![heir, self.id],
            )?;
            if let Some(next) = self.region(db, &heir)? {
                for p in &mut self.game.players {
                    p.host = p.region == next;
                }
                self.game.region = next;
            }
        }
        if let Some(r) = r {
            if self.game.victory.finished() {
                self.retire(r)
            } else {
                self.game.unseat(r);
            }
            self.vacate(db, account)?;
        }
        self.save(db)
    }
    /// Delete a campaign. Wallet entries keep pointing at an empty shell of it.
    pub fn discard(self, db: &Connection) -> Result<()> {
        for table in ["seats", "speeds", "public_games"] {
            db.execute(
                &format!("DELETE FROM {table} WHERE campaign_id=?1"),
                [&self.id],
            )?;
        }
        if exists(db, "SELECT 1 FROM ledger WHERE campaign_id=?1", [&self.id])? {
            db.execute(
                "UPDATE campaigns SET state='',title='Deleted campaign',invite=NULL,archived=1 WHERE id=?1",
                [&self.id],
            )?;
        } else {
            db.execute("DELETE FROM campaigns WHERE id=?1", [&self.id])?;
        }
        Ok(())
    }
}

/// The game page of a player: their region, the race for victory and the roster.
pub(super) fn view(db: &mut Connection, w: &World, u: &User, v: &Value) -> Result<Value> {
    let tx = transaction(db)?;
    let room = Room::open(&tx, w, field(v, "id")?)?;
    let r = room.region(&tx, &u.id)?.ok_or_else(Error::missing)?;
    room.save(&tx)?;
    let host = room.hosts(&u.id);
    let mut players = room.players(&tx)?;
    let mut free = vec![];
    if !room.closed && !room.game.victory.finished() {
        free = room.vacant(&tx)?;
    }
    let boosts: i64 = tx.query_row(
        "SELECT COALESCE(-SUM(amount),0) FROM ledger WHERE campaign_id=?1 AND account_id=?2",
        params![room.id, u.id],
        |r| r.get(0),
    )?;
    tx.commit()?;
    for p in &mut players {
        p["you"] = json!(p["region"] == r);
        // Accounts stay private. The page names players by region.
        p.as_object_mut().unwrap().remove("id");
    }
    // Only what this player may know of the world.
    let g = room.game.look(w, r);
    let board = g.victory_board(w);
    let mine = || g.provinces.iter().filter(|p| p.owner == r);
    let land = mine().count();
    let goals: Vec<_> = PATHS
        .into_iter()
        .filter(|&p| g.victory.enabled(p))
        .map(|p| {
            let track = TRACKS.iter().position(|&(t, _)| t == p);
            json!({
                "title":p.title(),"share":g.path_share(&board,r,p),
                "nights":track.map(|k|TRACKS[k].1),
                "streak":track.map(|k|g.victory.progress[r].streaks[k]),
                "goals":g.goals(&board,r,p).iter().map(|x|json!({"label":x.label,"value":x.value,
                    "target":x.target,"met":x.met(),"binary":x.binary})).collect::<Vec<_>>()
            })
        })
        .collect();
    let standings: Vec<_> = g
        .ranking()
        .into_iter()
        .map(|r| json!({"region":r,"score":g.score(r),"land":board.regions[r].land}))
        .collect();
    let events: Vec<_> = g
        .log
        .iter()
        .take(14)
        .map(|e| json!({"at":g.date(e.at),"icon":e.icon,"text":e.message,"mine":e.notifies(r)}))
        .collect();
    let owners: Vec<_> = g.provinces.iter().map(|p| p.owner).collect();
    let average =
        |f: fn(&versalis::game::Province) -> u32| mine().map(f).sum::<u32>() / (land as u32).max(1);
    Ok(json!({
        "id":room.id,"title":room.title,"public":room.listing.is_some(),
        "about":room.listing.as_ref().map(|l|&l.about),"host":host,"invite":if host {room.invite}else{None},
        "closed":room.closed,"finished":g.victory.finished(),
        "result":g.victory.result.as_ref().map(|c|json!({"text":c.summary(),"won":c.won(r)})),
        "minute":g.date(g.now),"weather":g.report.is_some(),"pace":pace(room.rate),"paces":RATES.map(pace),"region":r,"players":players,"free":free,
        "you":{"gold":g.regions[r].gold,"income":g.income(r),"power":g.regions[r].power,
            "tokens":g.network.regions[r].tokens,"troops":g.garrisons(r),"land":land,"spent":boosts,
            "happiness":average(|p|p.happiness),"jobs":average(|p|p.jobs),
            "capital":(land>0).then(||w.places[g.capital(r)].city())},
        "goals":goals,"standings":standings,"events":events,"owners":owners
    }))
}

/// Changes a host makes to their game, and a guest's own exit.
pub(super) fn manage(db: &mut Connection, w: &World, u: &User, v: &Value) -> Result<Value> {
    let op = field(v, "op")?;
    let tx = transaction(db)?;
    let mut room = Room::open(&tx, w, field(v, "id")?)?;
    let me = room.region(&tx, &u.id)?.ok_or_else(Error::missing)?;
    let host = room.hosts(&u.id);
    let id = room.id.clone();
    let note = |detail: &str| {
        let about = About {
            game: Some(&id),
            user: Some(&u.id),
        };
        audit::note(&tx, &u.name, about, op, detail)
    };
    if op == "leave" {
        if host {
            return Err(Error::invalid(t!("rooms.make_another_player_host")));
        }
        // A finished game only disappears from the player's own list.
        if room.game.victory.finished() {
            room.retire(me);
            room.vacate(&tx, &u.id)?;
        } else {
            room.remove(&tx, &u.id)?;
        }
        room.save(&tx)?;
        note(&t!("coalitions.left", u.name, REGIONS[me]))?;
        tx.commit()?;
        return Ok(json!({}));
    }
    if !host {
        return Err(Error::denied());
    }
    let guest = |room: &Room| {
        let r = games::region(v)?;
        if r == me {
            return Err(Error::invalid(t!("rooms.choose_another_player")));
        }
        room.account(&tx, r)
    };
    let detail = match op {
        "rename" => room.rename(&tx, v)?,
        "invite" => room.invite(&tx, true)?,
        "revoke" => room.invite(&tx, false)?,
        "pace" => room.set_pace(&tx, rate(v, false)?, &t!("rooms.set_by", REGIONS[me]))?,
        "weather" => room.set_weather(v)?,
        "close" => room.close(&tx, true)?,
        "reopen" => room.close(&tx, false)?,
        "remove" => {
            let account = guest(&room)?;
            room.remove(&tx, &account)?
        }
        "transfer" => {
            let account = guest(&room)?;
            room.transfer(&tx, &account)?
        }
        "delete" => {
            if room.players(&tx)?.len() > 1 {
                return Err(Error::invalid(t!("rooms.other_players_game_make")));
            }
            let title = room.title.clone();
            room.discard(&tx)?;
            note(&t!("rooms.deleted", title))?;
            tx.commit()?;
            return Ok(json!({}));
        }
        _ => return Err(Error::invalid(t!("rooms.unknown_change"))),
    };
    room.save(&tx)?;
    note(&detail)?;
    let invite = room.invite.clone();
    tx.commit()?;
    Ok(json!({"invite":invite}))
}
