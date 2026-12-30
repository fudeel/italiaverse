# risorgimento

A browser strategy game about leading one of 20 Italian regions. Win peacefully through diplomacy, trade, culture, prosperity or science, share a coalition victory, claim territory, unite Italy or lead the rankings at the deadline. Play alone against the other governments or open the campaign to friends on your network.

Choose any unclaimed region. New campaigns start on the date and the time in Italy, wherever the players and the server are. All 110 provinces can change hands. The populations, economies and armies are fictional.

Every region starts with **15 level 1 troops** (5 infantry, 5 armor and 5 artillery) and **12 separate workers**. They are spread as evenly as possible across the region. Lazio has 3 troops in each of 5 provinces. Valle d'Aosta has all 15 in one. Each training order adds one unit, and population is shown on a 1–10 scale.

**Existing saves** keep working. The database gains what is new when the game starts, after a copy of it was saved. The test simulation keeps its own files. See [the platform guide](doc/player-platform.md) for authentication, Stripe, Linux and PostgreSQL migration.

See the [Region, research and trade guide](doc/region.md) for the controls, warehouses, market, coalitions and editable price and research files.

## Contents

- [Play](#play)
- [Host it on a Linux server](#host-it-on-a-linux-server)
- [Update the game](#update-the-game)
- [How to play](#how-to-play)
- [Victory matrix](doc/victory-matrix.md)
- [Controls](#controls)
- [Languages](#languages)
- [Saves](#saves)
- [How it is built](#how-it-is-built)
- [Development status](#development-status)
- [Credits](#credits)

## Play

**Windows** — Double-click `risorgimento.exe` and keep its console open. [Home](http://127.0.0.1:8080/) opens automatically. Pick a region there to join the live game, or create an account and open [the dashboard](http://127.0.0.1:8080/game), where the **Public games** come first. Below them, choose **New private game** or join a friend by invite code. Save a recovery code in **Account**. Use **Tokens** to try simulated purchases, then open the token button in the game to spend them. No keys are needed locally.

**Game simulation** — [/admin/game-simulation](http://127.0.0.1:8080/admin/game-simulation) is a game of its own for tests, with the editor, every clock speed and separate saves. It is open to administrators only. Whoever opens it runs the clock.

**Administration** — [/admin](http://127.0.0.1:8080/admin) opens the dashboard of the whole platform: players and their tokens, public and private games and what each region owns in them, the token store, the website, the server with its database and a log of every change. Sign in with the user name `admin` and the password `admin` the first time and [change the password](#change-the-password-of-the-administrator). All other accounts are normal players. See [the platform guide](doc/player-platform.md#administration).

If port 8080 is busy, the default local launcher selects a free port. Use the address printed in the console for all pages, including `/admin`. Double-click the launcher again to reopen the running game.

**Private games** belong to the player who creates them, alone or with invited friends. They start immediately and advance one game minute per real second, even while everyone is offline. A full game day takes 24 minutes. The host processes any elapsed time on the next read or action, including after a restart. Archiving only hides the campaign on your own dashboard. A game can also run in **real time**: its clock is the clock on the wall in Italy, with summer time, and it can follow the [real weather](#weather-and-life-on-the-map). The host of a game can pause it for everyone, run it in real time or up to 10 times faster, rename it, renew the invite, remove a player, hand it over, close it or delete it.

**Public games** are opened by administrators under **Administration → Games → New public game**. The administrator sets the speed, from a game day in real time to one in 2.4 minutes, whether a game in real time has the real weather, the gold, influence, tokens, goods, troops and workers every region starts with, the rules, the way to win, the length of the season, the days of peace at its start, the number of players and whether tokens can be spent. Every player finds the game at the top of **My games** and joins by choosing a free region.

**The live game** is the one public game that the home page offers to new players. They pick one of its free regions on the map and create an account. **My games** then opens with the live game on top, and the region is already chosen there. An administrator chooses it with **Make it live** on the page of a public game under **Administration → Games**, or with the switch **Live game** while opening one.

**Play now** on the home page always leads to **My games**, after the sign-up for new players. Signing in does too. Nobody starts a private game on the way in: that takes **New private game** on that page. Links to one game, such as an invite, still open that game after the sign-up.

**Linux** — Run `./risorgimento-linux.run`. It needs nothing else. See [Host it on a Linux server](#host-it-on-a-linux-server).

**From source** — Open PowerShell in this folder. The first command is needed only once.

```powershell
rustup target add wasm32-unknown-unknown
cargo run --locked -- --open
```

With a populated Cargo cache, set `$env:CARGO_NET_OFFLINE = "true"` to build offline. On other platforms run `cargo run --locked` and open the address yourself. Only one copy of the game can use port 8080 at a time.

**Online** — Start the game with `--online` to let other computers connect. Each player signs in with an account on that host and claims one seat. The clock runs continuously, including while everyone is offline. Use HTTPS on the internet, as described below.

## Host it on a Linux server

`risorgimento-linux.run` is one file with everything in it: the website, the games, the administration and the database. The server needs no Rust, compiler, database service or other package. The file runs on any 64-bit Intel or AMD Linux.

### Put it on the server with a double-click

`risorgimento-deploy.exe` installs the game on an Ubuntu or Debian server from a Windows PC, updates it later, turns HTTPS on, and gives it the [keys of Firebase and Stripe](#set-the-keys-of-firebase-and-stripe). Get it once from the [newest release](https://github.com/fudeel/italiaverse/releases/latest) and double-click it. Windows may warn about an unknown publisher. Choose **More info → Run anyway**.

1. It shows the IP address from the last time. Press Enter to keep it, or type another one.
2. The first time, it offers to remember this PC. With yes, only the first start asks for the root password.
3. A menu asks what to do. Press Enter to install the game or update it, or type a number for [HTTPS](#turn-https-on) or the [keys](#set-the-keys-of-firebase-and-stripe).
4. Type the root password of the server when it asks. It goes straight to the `ssh` of Windows, and nothing stores it.

An update puts the newest release on the server, and says at which address the game runs. Every tested change on main becomes a release, so the same program always installs the newest one. To install another file, drop a `risorgimento-linux.run` on the program. That skips the menu.

The software and the data are in two folders on the server:

| Folder | What is in it |
| --- | --- |
| `/opt/risorgimento` | The software. Every update replaces it, and you can delete it at any time |
| `/var/lib/risorgimento` | The database in `saves`, its copies, the test simulation, `.env` with all [keys](#set-the-keys-of-firebase-and-stripe), and in `before-deploy` the database as it was before each of the last 10 updates. No update deletes it |

The first time, it moves the database of an earlier installation to its new folder and removes the old files. If a new version does not start, the version from before comes back with all its data.

A server from when the game was called Garibaldi gets the new name with the first choice from the menu, whichever it is. The software, the database with its copies, `.env` and the service move to the names above, and HTTPS and the address stay as they are. If the game does not start under the new name, it goes back to the old one. The older `Garibaldi-deploy.exe` cannot find the game after that, so use only `risorgimento-deploy.exe`.

The key of a remembered PC is `.ssh\risorgimento_deploy` in your user folder. To forget the PC, delete the line that ends with `risorgimento-deploy` from `/root/.ssh/authorized_keys` on the server. The address is in `%APPDATA%\risorgimento\deploy.txt`.

The other commands of this page run on such a server like this, here for a new password:

```sh
sudo -u risorgimento /opt/risorgimento/risorgimento-linux.run --data /var/lib/risorgimento --password admin
```

### Start it by hand

On other systems, get `risorgimento-linux.run` from the [newest release](https://github.com/fudeel/italiaverse/releases/latest), or build it on any computer with Rust and Python with `python scripts/package-linux.py`. Add `--arm` for an ARM server.

Put the file in a folder of its own on the server and run it:

```sh
chmod +x risorgimento-linux.run
./risorgimento-linux.run --online
```

Players open `http://ADDRESS-OF-YOUR-SERVER:8080/` and you open `/admin` on the same address. If the page does not load, allow port 8080 in the firewall of the server and of your hosting provider. The first start creates the folder `saves` beside the file, with the database in it. Add `--data FOLDER` to this and to every other command to keep `saves` and `.env` in a folder of their own.

### Change the password of the administrator

The first start creates one administrator with the user name `admin` and the password `admin`. **Until you change it, anyone who finds the page can run your server.** The console and every page of the administration remind you. There are two ways:

- In the browser, open **Administration → Server → Your password**.
- On the server, run `./risorgimento-linux.run --password admin` in the same folder. It asks for the new password and writes it to the database. This works while the server runs, and also when you forgot the old one.

The database holds only a hash of the password, so do not type a password into it with a database tool. The game never sets the first password again. All other accounts are normal players. You can give the role to one of them on the page of that player, or with `--admin EMAIL`.

### Start it with the server

This makes Linux start the game after a reboot and after a crash. Run it in the folder of the file, as the user who should own the game:

```sh
./risorgimento-linux.run --service --online | sudo tee /etc/systemd/system/risorgimento.service
sudo systemctl daemon-reload
sudo systemctl enable --now risorgimento
```

`sudo systemctl status risorgimento` shows whether it runs, and `sudo systemctl restart risorgimento` restarts it. Add `--port 80` after `--online` to leave the port out of the address.

### Turn HTTPS on

Without HTTPS, passwords travel readable over the internet, and browsers call the page not secure. Start `risorgimento-deploy.exe` and choose from its menu:

| Number | What it does |
| --- | --- |
| **2** | HTTPS for the IP address of the server, such as `https://203.0.113.7`. You need nothing else |
| **3** | HTTPS for your own domain, such as `https://play.example.org`. Choose it again to change the domain |
| **4** | Back to plain HTTP |

For a domain, first open its DNS settings where you bought it and make one record of type A with the IP address of the server. Delete other records of type A or AAAA for the same name. The program checks this and says what is missing.

The program installs [Caddy](https://caddyserver.com) on the server. It gets a free certificate from Let's Encrypt and renews it. One for an IP lasts about six days, so a server that is off for longer shows a warning in the browser until Caddy has renewed it. Players need TCP ports 80 and 443. If the firewall of your provider blocks them, the program says so before it changes anything. The game is away for a few seconds. If no certificate comes, the server goes back to how it was.

Afterwards the game answers only at the new address, and everyone signs in there once more. When you move from the IP to a domain, links to the IP lead to the domain. Updates keep HTTPS. A server where you did the steps below by hand works too, as long as its Caddyfile has nothing but the game.

### Turn HTTPS on by hand

Point your domain at the server, install [Caddy](https://caddyserver.com/docs/install), which gets the certificate by itself, and write this in `/etc/caddy/Caddyfile`:

```
play.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

Create a file named `.env` beside `risorgimento-linux.run`, or in the data folder if you use one, with the line `IV_PUBLIC_URL=https://play.example.org`. Create the service again as above, this time without `--online`, so that players reach the game only through HTTPS.

### Set the keys of Firebase and Stripe

Without keys everything works on the server alone, and nobody can buy tokens. With the key of Firebase, players sign in with an email or with Google, get an email that confirms their address, and set a forgotten password themselves. With the key of Stripe they buy tokens. Turn HTTPS on first.

**All settings and keys are in one file: [`risorgimento.env`](risorgimento.env) in the folder of the project.** The game reads it when it lies beside the program, as `risorgimento.exe` does after `update.ps1`. For the server, number **5** of `risorgimento-deploy.exe` sends it there. The repository has the file without the keys. **Never push it with a key in it, and never put one into a chat or an email.** Whoever sees one can use it. `update.ps1` and number 5 tell git to leave out what you write into the file, and so does this command:

```sh
git update-index --skip-worktree risorgimento.env
```

1. In the [Firebase console](https://console.firebase.google.com), open **Project settings → Service accounts** and choose **Generate new private key**. You get a JSON file. Open it with Notepad.
2. In `risorgimento.env`, write what the JSON file has after `"private_key":` right after `FIREBASE_PRIVATE_KEY=`. It goes from `-----BEGIN` to `KEY-----\n`, and it does not matter if the quotes come along. `FIREBASE_PROJECT_ID` and `FIREBASE_CLIENT_EMAIL` are there already. For another project they are in the same JSON file.
3. In the [Stripe dashboard](https://dashboard.stripe.com/apikeys), copy the **secret key** and write it after `STRIPE_SECRET_KEY=`. It begins with `sk_live_`, or with `sk_test_` for pretend money. The game does not need the publishable key.
4. Write the email address of the administrator after `IV_ADMIN_EMAIL=` and save.
5. Start `risorgimento-deploy.exe` in the same folder, choose **5** and press Enter. You can also drag `risorgimento.env` onto the program, wherever it is.

The game tries the keys before it restarts. If one does not work, the window says why and the server goes on as before. A setting that is blank in your file stays as it is on the server. There the file is `/var/lib/risorgimento/.env`, which only the game and root can read. Without `risorgimento.env` beside it, number 5 opens that one in Notepad.

To replace a key later, do the same again and delete the old one in the console it came from. A game that you start on your PC with the keys uses the same Firebase as the server, so its players are the same people there. Leave `FIREBASE_PRIVATE_KEY` blank to play and test alone.

What only you can do, once:

- **Firebase → Authentication → Sign-in method:** turn on **Email/Password** and **Google**.
- **Google Cloud → APIs and services → [Credentials](https://console.cloud.google.com/apis/credentials):** open the web client and add `https://YOUR-ADDRESS/game/google` to **Authorized redirect URIs**. Until then the button of Google stays hidden. The window of step 3 says so and shows the address.
- **Firebase → Project settings → Public-facing name:** the name that the emails show.
- **Stripe → Products:** one product for each pack, with a one-time price. The number in the name is the number of tokens, such as `10Token`. A product with another name needs `tokens` in its metadata. Everything you change there arrives in the game by itself. Let the price include the tax, so nobody pays more than the store says.
- **Stripe → [Managed Payments](https://dashboard.stripe.com/settings/managed-payments):** with it Stripe takes care of VAT and complaints, for a fee on each sale. It is on for new accounts. The game works with and without it.

The server tells Stripe by itself where to report payments. **Administration → Server → Connected services** shows whether everything answers. [The platform guide](doc/player-platform.md#accounts-at-firebase) has the details.

### Say who runs the site

Players have to know who uses their data. Open **Administration → Website → Who runs the site** and enter your name or that of your company, your full postal address, the support email and who hosts the server in which country. A company or VAT number is optional. Until it is complete, every page of the administration reminds you, and a store with real money stays closed.

Name, address and number then stand at the bottom of every page, the home page included, and all of it on the [privacy page](http://127.0.0.1:8080/privacy). These details are only in the database, so never write them into this repository, which is public. [Privacy and outside requests](doc/privacy.md) says what the game stores, what it asks other servers for, and what remains to be done outside the program.

### Back up and restore

The server saves a copy of the database every day in `saves/backups` and keeps the last 14. It also saves one before an update changes the database, and keeps the last 5 of those. Download them to another computer from time to time. To make one yourself, press **Save a copy now** under **Administration → Server** or run `./risorgimento-linux.run --backup`. Both work while people play.

To put a copy back, stop the server first. What was there before is saved as well:

```sh
sudo systemctl stop risorgimento
./risorgimento-linux.run --restore saves/backups/italia-2026-12-24.sqlite3
sudo systemctl start risorgimento
```

The copies hold every account, token and game. A copy from before somebody deleted their account brings that account back, so delete it again under **Administration → Players**. Delete copies you made by hand when you no longer need them. The test simulation is in `saves/admin.json`.

### Update the server

Double-click `risorgimento-deploy.exe` again. If you started the game by hand, replace the file and keep the folder `saves`. Accounts, passwords, tokens and games stay as they are:

```sh
mv risorgimento-linux-new.run risorgimento-linux.run
chmod +x risorgimento-linux.run
sudo systemctl restart risorgimento
```

`./risorgimento-linux.run --help` lists all commands. The [platform guide](doc/player-platform.md) covers payments and the settings in `risorgimento.env`.

## Update the game

On Windows, `risorgimento.exe` is built from the source and is not stored in Git, so it does not change when new code arrives. Close the game, then run these two commands in PowerShell from this folder:

```powershell
git pull
```

```powershell
powershell -ExecutionPolicy Bypass -File update.ps1
```

[update.ps1](update.ps1) builds the browser client, then the game executable, and copies it over `risorgimento.exe`. It stops with a message if the game is still running. Your saves are not touched, and older saves upgrade the next time they load. If the browser still shows the old look, press Ctrl+F5.

## How to play

### Tutorials

New players find eight short tutorials above the games on the [dashboard](http://127.0.0.1:8080/game): building, training troops, attacking, the economy, trade, happiness, government and diplomacy. Each one is a small scene in Umbria of about a minute. An arrow points at the next thing to press while everything else loses its color, and a card says why. The clock stands still while the player thinks and runs fast while there is something to wait for. Nobody has to play them, and every one can be played again.

A completed tutorial gives **5 tokens** to the account, once. The cards move below the games when all eight are done.

### Winning a campaign

Press **V** or select the gold trophy for the nine victory paths. Each shows your progress and the actions you can take. The [victory matrix](doc/victory-matrix.md) gives exact targets and two peaceful openings. You can win without expanding beyond your starting borders. All paths are active by default. In the simulation, before starting the clock, an administrator can use **Victory rules** to choose a single objective, and a public game can be opened with one. Unification always counts.

The first victory stops the clock. An administrator in the simulation can keep the result and continue in free play, or start a new campaign. With **World score** active, the highest score wins if no other path wins within 365 days. Older saves get 365 midnights from the upgrade.

### The six map views

The game opens on **Region**, where you build. **Troops** is for war, and the other four views color the same map by one subject and change what a province offers. Every view shows its own subject and nothing of the others, on the map and in the panel of a province. The top bar is the same in all of them. Press 1 to 6 to switch. Your selection stays.

| View | What it is for | A first order to try |
| --- | --- | --- |
| 1 · Region | Cities, intersections, all buildings and the borders of every region | Press **Build**, choose a barracks and hold an intersection. |
| 2 · Troops | Armies, who is friend and foe, attack and defense, the army buildings, barricades, traps and ports, and what the weather does to each kind of troops | Hold a troop marker until the ring is full, then hold a city or an intersection. |
| 3 · Political | Opinion of your rule, treaties, envoys, your reputation abroad and the borders of your provinces | Click Terni as Lazio and send missions. At 100% it joins you without a fight. |
| 4 · Economy | Wealth, goods, production sites, shipments and workers | Select Roma, choose Food and check tonight's demand. |
| 5 · Happiness | How your people feel, and the taxes, services, welfare and capital that change it | Click your unhappiest province and lower its taxes. |
| 6 · Weather | The sky over every province and the next 24 hours, with clouds, rain, snow and fog on the 3D map | Click a province you want to attack and wait for a clear day. |

### Line of sight

The Region view shows your own land in full light, with every detail, even where you keep no troops. Beyond your border you see what your troops and buildings see. The rest is dark and hides its roads, intersections, towns, buildings and troops. Bold lines mark every region: yellow around yours, white around the others. The other views darken the same land, but keep the names and numbers of its provinces, dimmed.

Borders move with the war. While troops occupy a province, the border of their region goes forward through it comune by comune and reaches the far side when its main town falls. If the siege is lost, the border goes back.

| Who looks | Intersections ahead |
| --- | --- |
| Infantry, armor, artillery, town halls and other buildings | 1 |
| Infantry, armor and artillery in fog, storms or snow | 0, only where they stand |
| Rangers, and amphibians except in fog, storms or snow | 2 |
| Radar posts | 2 |
| Troops after **Field optics** | 1 more |
| Troops and radar posts after **Aerial reconnaissance** | 1 more again |


A column on the road lights the land around it as it goes. From a harbor you see the nearest buoys, never the far shore. Allies in a coalition and a spy who watches troops show you a province too.

The people help a government they like. Above 90% reputation a province shows you its buildings, and from 95% its troops as well. An attack on troops you cannot see gives no forecast, and its card says so.

### Armies and conquest

Open **Troops** and hold a troop marker until the ring around the pointer is full. A tick and a card show that it is selected. Then hold the place where it should go and choose the order from the list. Nothing on this map answers a single click, so you never send an army by mistake. A right click, Escape or the X of the card lets the troops go.

Your troops have a green outline, those of allies and coalition partners a blue one and those of governments you are at war with a red one. Everybody else has none. Under the pointer the outline grows broader.

Your own land and open roads need no confirmation: the troops leave at once. An attack, or a road through closed land, opens a small card with the odds, the price and who will object. One button confirms it. Troops that move to your own land or to that of a friend first look for a way that stays on the land of both, even if it is longer. Only if there is none do they cross the land of others.

**Orders follow one another.** The troops you sent stay selected, and a mark reads **From here** at the place they are bound for. The next place you hold is their next step, and they go there on their own when the one before is done. A chain holds up to six steps, moves and attacks alike: march to Rieti, then attack Terni, then come back to Viterbo. The steps have numbers on the map and on the card, where each one can be taken out. An attack that comes later is confirmed like any other. Its price and its odds count when the troops set out for it. If they cannot, they stay where they are and a note says why.

**The way of your troops** is a dashed line, green while they only move and orange where they go to attack. In Troops it stays on the map as long as they are on the road, selected or not.

**Hold a place** to see every order for it: move or attack, now or as the next step, send half or just enough, stop next to it, gather all troops there, drop the last step, stop, or look at the place.

A marching column stays yours to command. Hold it to select it. Its card, or holding it once more, offers **Change target** and **Stop** or **Cancel the route**. Stop holds the troops at the next intersection on their road. During the first 30 game minutes the button reads **Undo** and brings back the troops and the gold. Hold a siege to **Withdraw**. Envoys and workers on the road can be called back too. **More → Under way** lists everything that is moving.

**Army** in a province, in Troops, has **Call all here**, which gathers your free troops in one place before an attack. The plus and minus buttons on the card split an army.

Conquest takes time. An attack stops at the border of its target and fights the garrison, for two hours or more depending on the size of the armies. Then it occupies the local areas on the road to the main town, six hours each and twice as long for the last one in a capital. The province changes hands when its main town falls. Defenders who come back stop the occupation and fight again. These are baseline times at 50% happiness. Lower happiness shortens conquest, and 100% happiness doubles the time. A good reputation in the province makes it quicker and weakens the defense, and a bad one does the opposite. The attack card estimates when the province will fall using [conquest.json](data/conquest.json).

**Only troops on foot can take a province.** Vehicles hit soldiers on foot up to 50% harder and win battles, but then they wait outside until infantry or rangers arrive to occupy the land.

| Troops | Trained in | On foot | Strength | Best use |
| --- | --- | --- | --- | --- |
| Infantry | Barracks | Yes | 10 | Cheap, takes provinces |
| Armor | Motor pool | No | 16 | Fast on clear days, beats soldiers on foot |
| Artillery | Arsenal | No | 13 | Beats fortifications |
| Rangers | Barracks, after **All-weather training** | Yes | 9 | Bad weather, scouting, takes provinces |
| Amphibians | Motor pool, after **Amphibious engineering** | No | 13 | Rain and storms |

### Building

**Region** always shows a **Build** button above the map views. It lists every building, first what you can build now and below it what is missing for the others. Choose one and its translucent preview follows the pointer. The intersections that can take it light up. Hold one until the ring is full, and the work starts there. **An intersection has room for one thing**: a building, a barricade, a trap, a market or a fountain. To build something else there, demolish what stands on it first.

You can also start from the place. Hold a free intersection of yours to open its menu, and choose **Build** there to see what it can take. The building then goes up at that intersection at once. Hold a building to upgrade it, look at it or tear it down. If it makes something, the same list makes it: troops in a barracks, motor pool or arsenal, siege ships in a port, trucks in a warehouse. A single click never selects or builds anything in this view.

Buildings have an outline: green for yours, blue for those of allies and coalition partners, red for those of your enemies. All others have none. The outline grows stronger under the pointer.

A warehouse stands only in the capital of a province. The [Region guide](doc/region.md) covers spy missions, the market, construction and research.

### Sea, ports and siege ships

Lanes cross the whole sea between 39 cities close to the shore, and buoys mark the 220 places where they meet. Goods sail along them from any coastal city. Troops need a port of yours, of an ally or of a government that opens its borders to you.

**Hold the anchor beside a coastal city to build a port.** It takes 6 hours. No enemy can land while the port stands. A coast without a port is open: attack its city from one of your ports and your troops come ashore there.

There are two ways to destroy an enemy port:

- **From the ground:** hold a road intersection in the province, or win the battle for its city. Then open the port and press **Tear it down**. The more troops, the quicker it goes, from 12 hours down to 2.
- **From the sea:** unlock **Naval gunnery** in Research and build siege ships in your port, up to five. Open the enemy port and press **Shell it**. Ships at anchor there fight back, and yours sail home afterwards.

A port goes to whoever takes its city. Lazio has its port in Latina, because Roma lies 26 km from the sea. Cagliari, Genova, Livorno, Latina, Messina, Napoli, Olbia, Palermo, Reggio Calabria and Sassari start with one.

### The screen

![The campaign screen as Lazio: balances along the top, the main screens on the left, map views at the bottom left, speed and Play at the bottom right and an attack card for the selected army](docs/HUD.png)

The top bar always shows your gold and influence with what every day adds, the average happiness, your soldiers and, below the name of your region, its provinces. Click a figure to open its screen. The tokens stand apart in a golden frame: those of your region in this game, those of your account and the **Store** that sells them. Your name at the far right opens the account, your games, the language and **Sign out**. The website has your account in the same corner, from the home page on. On a phone the figures have a line of their own, and gold, influence and tokens stay in sight above an open screen. The six buttons on the left open **Government**, **Diplomacy**, **Messages**, **Research**, **Market** and **Victory**. **More** holds the rest. Map views sit at the bottom left and speed is beside **Play**. In the Political view, governments you are at war with, have a treaty with or owe an answer appear as crests under the date. In the Economy view, small chips point at idle workers or a hungry province. Click one to go there.

### Government

Open **Government** (G). Your government rules every province of your region. One page has all of it: your points and the form of government at the top, a goal for each taste below, and four branches, **Propaganda**, **Economy**, **Diplomacy** and **Army**. Each branch has its policies above its talents. Whatever you tap is explained in the bar at the bottom and joins one draft. **Apply** sends it with its price, and **Undo** drops it.

The quickest way is a goal: **Get rich**, **Attack**, **Defend** or **Win friends** fills in a form and its policies. To decide each part yourself, click the form or a policy slot. Economic policies are in Economy, diplomatic ones in Diplomacy, military ones in Army, and Propaganda has the slot that takes any policy. The form decides how many slots there are. **Welfare state** is switched in the Happiness view.

| Form | Slots | Bonus |
| --- | --- | --- |
| Regional council | 1 economic, 1 military, 1 diplomatic | None |
| Merchant republic | 2 economic, 1 diplomatic, 1 wildcard | +5% tax revenue |
| Federation | 1 economic, 1 military, 2 diplomatic | +2 influence a day |
| Military junta | 1 economic, 2 military, 1 wildcard | +5% defense |
| Technocracy | 2 economic, 1 military, 1 diplomatic, 1 wildcard | Needs 8 provinces |

The policies change taxes, upkeep, freight, happiness, reputation from missions, attack, defense and march time. Enacting a reform costs 10 influence for each new policy, and a new form costs 60 more. After a change of form the next one waits three days. Policies can change at any time.

### Political talents

Policies cost influence, talents cost points. You get one point at every midnight of the game, up to 10. Tap a talent in **Government** to read it and to add a point, then press **Apply**.

A talent has one to three ranks, and each costs a point. A row opens when you have spent 2 points in the same branch for every row above it. An arrow leads to a talent that needs all ranks of the one above. The last talent of a branch takes 7 points, so nobody can have two of them.

**Take back** clears all talents. Your points go back to 0 as well, and you get one again at every midnight.

### Where influence comes from

**Government → Influence** lists every source of the influence that you receive at midnight:

| Source | Influence a day |
| --- | --- |
| Base | 5, or what the rules of the campaign say |
| Happy people | 0.2 for every population level at 100% happiness |
| Economy | 0.15 for every population level at 100% employment and prosperity |
| Trust of the people | Up to +50% of what the people of a province give, at 100% trust there |
| Propaganda | +1% of what the people give for every 2 campaign points in foreign provinces, up to +75% |
| Political presence | +10% of what the people give for each policy and +5% for each government with a treaty, a pact or a coalition, up to +75% |
| Government and policies | The bonus of the form and of the policies |
| Talents | Points a day and up to +85% of what the people give |

Lazio starts with about 11 a day. The numbers are in [politics.json](data/politics.json).

### Your own provinces

Select one of your provinces in **Political**.

| Order | What it does | Price |
| --- | --- | --- |
| Meet the people | +10% trust, more with a government or a policy that wins support | 40 gold and 4 influence, once a day |
| Send aid | +8% to +48% trust, the most where jobs and wealth are missing | 150 gold, once a day |
| Strengthen the guard | +10% risk for every foreign spy on a mission in this province and +1% a day for one that stays, up to three times | 150 gold and 6 influence, then twice and three times as much |

Trust gives influence and makes it harder for other governments to win the province over. It falls by 3% a day, and a new owner starts from zero without a guard.

**Borders** decides for each province whether the troops and cargoes of the other regions may cross it: **Open** to all, **Closed** to all, or **By treaty**, which is how every province starts. **Choose the regions** opens or closes it for one region at a time, and **Use in all my provinces** copies the choice. To let everybody through one province only, close it, copy that to all, and open the one you want. In **Political** a lock on the map marks a province that nobody may cross, and an open lock one that somebody may.

Your choice counts more than a treaty. A computer government that had the right to cross thinks 10 points less of you when you close a province to it. Closed borders never stop an enemy at war, and a neutral country opens or closes its whole land at once.

### Diplomacy and war

Open **Diplomacy** (D) to see every government and the active coalitions. Create a coalition there, review applications and invite up to four other players. Select a government for relations and **Make a deal** to negotiate tribute, transfers or treaties.

A deal for another player costs 50 gold to send, whatever the answer, and can carry a message of up to 300 characters. Only the two players read it, beside the proposal. Computer governments answer at once and for free.

**Declare war** shows the cause, any allies who will join and possible reactions from computer governments. Attacking also declares war. Alliances, non-aggression pacts and truces can block a declaration. Battles and captures change the war score. Peace starts a five-day truce.

### The opening peace

Every new game begins with three days of peace, in game time. Whoever creates it chooses another number from 0 to 365, in **New private game** or in **New public game**. The dove in the top bar shows the time left. Everybody can build, train troops and spies, trade and send spies.

An attack is possible, but it breaks the peace, and until the peace is over the attacker pays for it. The order card says so before you confirm.

| Effect on whoever starts a war | Until the peace ends |
| --- | ---: |
| Speed of the troops | −60% |
| Life and strength of the troops, in attack and defense | −60% |
| Time to take a province | +60% |
| Goods that towns and troops use, and army pay | +60% |
| Goods, taxes and influence | −60% |

The attacked, their allies and everybody who starts no war pay nothing, also when they strike back. Neither does a government that throws uninvited troops out of its own land.

### Neutral countries

A region at peace with everybody can declare itself neutral under **Government → Neutrality**. Nobody can attack it, and it attacks nobody. It trains as many troops as it likes, trades, spreads propaganda and uses spies, so it can still win provinces with its reputation or with a revolt. Its roads are open to the troops of all regions or to those of nobody. It cannot choose favorites.

Neutrality is lost for the rest of the game if the region

- joins a coalition or an alliance, or signs a trade pact with a country that is not neutral,
- gives gold, influence, a tribute or land to a country that is not neutral, or sends it aid or a state visit,
- has one of its spies caught.

A warning opens before any order or answer that would end it. Trade on the market, gifts from others and non-aggression pacts are no help and change nothing.

### Spies

Open **More → Espionage**, or select a foreign province in **Political**. Every government starts with two spies and can have six, or ten after research. **Train a spy** costs 120 gold and 4 influence and takes four hours.

A spy stays in a province until you recall it or somebody catches it. Choose what it watches when you send it, for 90 gold and 4 influence, and choose something else whenever you like, at once and for free.

| It watches | What you read | Risk per day |
| --- | --- | ---: |
| Happiness | How people feel, where that is heading, and why | 1% |
| Region | Buildings, works under way, traps, research and tokens | 2% |
| Political | Government, influence, whom it likes, and whom the people there prefer | 3% |
| Economy | What the whole region makes, uses, earns and spends in a day, its wealth, its treasury and its reserves | 4% |
| Troops | Every soldier in the province and on its roads, and what it trains | 6% |

If you change what a spy watches, the riskiest side of the day counts. Even the best counter-espionage never brings the risk above 15% a day.

**Happiness and the economy of others** are secret. You read those of your own region and of your allies, and what a spy of yours watches. A spy on happiness tells about its province. One on the economy is enough for the whole region: wealth, jobs, taxes, what each province makes, profits and losses, and the treasury. All other provinces are gray in **Economy** and **Happiness**, and their panel shows a lock.

A mission is different. It keeps a spy busy until it is over, and its card shows the risk of being caught before you send anyone.

| Mission | What it does | Risk |
| --- | --- | ---: |
| Secret propaganda | Wins people over without your name, and helps your open propaganda for a day | 20% |
| Sabotage infrastructure | Stops local production and fortifications for a day | 30% |
| Start a revolt | The province joins you without a war. It needs 50% reputation there, and a capital never revolts | 40% |

Nobody learns who sent a spy unless the spy is caught. A caught spy is lost, both governments read who sent it, and a computer government thinks 25 points less of you.

The **Espionage** tab in **Research** has two rows. **Secret operations** unlocks the missions, lowers the risk of your spies and makes room for four more. **Counter-espionage** raises the risk of every foreign spy in your provinces, by up to 50 points for a mission and 5 for a day of watching, and in the end turns a caught spy into one of yours. You can also strengthen the guard of [one province](#your-own-provinces).

### Messages to other players

Open **Messages** (C), or press **Message** on the card of a government that a player runs. Write up to 280 characters, then hold the button, or the Enter key, for five seconds. The button fills from left to right. Letting go early sends nothing and costs nothing.

Each message costs 50 gold, answers included. After a message to a player you wait for their answer before you can write to them again. Conversations with different players do not wait for each other. Only the two players can read a conversation. It is saved with the game, with its last 30 messages, and ends when one of them leaves the region. Computer governments do not read messages.

### Production

Open **Economy** and select one of your provinces. **Production** starts with the good it works on. **Change** shows what else it can make, and a click puts the whole province to work on that good. Its farms, logging camps or mines appear in some of its towns.

| Good | Rich land or deposit | Other provinces |
| --- | --- | --- |
| Food, wood, stone | 1,152 a day | 288 a day |
| Iron | 120 a day | 30 a day |
| Oil | 96 a day | locked |
| Electronics | 64 a day | locked |
| Silicon | 72 a day | locked |
| Gold bullion | 48 a day | locked |

New sites start after six hours. Food, wood and stone stay in the town of the province. Everything else goes to the reserve of your region at midnight. **Workers**, below the list on the same page, still add to food, wood and stone.

Below the headline, **Profit and loss a day** lists what the province makes, uses, gains and has in stock of every good. A good that loses shows for how many days its stock lasts. The card in the bottom right corner of the map adds up your whole region. Click a good there to see the share of every province on the map, or click its title to fold it.

### Politics and trade

Choose a foreign province in **Political** to send a mission directly. To buy and sell, open **Market** (M). Under **Buy**, choose a good, find what others sell of it with the lowest price first, press **Buy**, enter how much and press **OK**. Under **Sell**, choose a good, a quantity and a price. The payment is immediate and the trucks leave on their own. **Exchange**, beside it, swaps goods for goods with other regions, your coalition or one player, which takes a warehouse, and moves food, wood and stone between your own provinces. **Happiness** controls local taxes and investments. Regional balances settle at midnight and stop at zero.

The separate freight system also supports trade pacts and scheduled deliveries. To follow one of these shipments, use the steps below.

To follow a shipment:

1. Open **Exchange** in **Economy** and choose **My provinces** to send goods to another town of yours, or open **Market** (M) and sell to a town under **Sell now**.
2. Select the truck on the map or under **On the way**. The dotted line runs from A (departure) to B (arrival). Click the protected payment to follow the armored truck back. The simulation also lets you skip to arrival.
3. **Every day** repeats a delivery for a week. **On the way** lists it, and the cross ends it.

### Exploring the 3D map

The campaign opens on your capital. Hold **Shift** and drag the map or drag the compass to turn and tilt the camera. Click the compass to face north again. Zoom in to see raised roads, individual fields, woodlands and the farms, camps and mines of every province. Point at one to see where it stands and what the province makes. The mountain button switches between natural terrain and the current mode's colors. Numbers on the city markers continue to reflect the selected mode.

The 3D view is a low-poly world: faceted hills and snowy peaks, a rolling sea with foam on the beaches, rivers, woods, farms and towns that grow with their population. Thirty-one cities carry a landmark, from the Colosseo to the Mole. Armies appear as squads with the men, armor and guns they really hold, under a banner in the color of their region. The sun follows the campaign clock, windows light up after dark and snow lies on the high ground in winter.

It uses WebGL 2 and works offline. The picture lowers its own detail when a computer cannot keep up. On devices without WebGL the interactive atlas stays available.

While the game opens, a loading screen names the step it is at and a bar shows how far it is. It stays until the map can be played, also when you change from 2D to 3D for the first time. If the game cannot load, the screen says so and offers **Try again**.

### 3D or 2D

The **3D / 2D** switch above the map views changes how the game is drawn. It starts in 3D. In 2D the map is a drawn atlas that stands still: the sea grows deeper away from the coast, snow lies on the Alps, and hills, woods, fields, farms and rivers cover the land. The closer you come, the more there is to see. Every army, building, truck, ship and worker is a simple sign, troops wear the color of their region and crossed swords mark a battle. Nothing moves by itself and no 3D world is loaded, so the game starts sooner and runs on weaker phones, tablets and computers. The rules, the orders and the five views are the same. You can switch at any time, the browser remembers the choice, and the website then keeps a still picture in place of its flight over Italy.

### Weather and life on the map

Every province has its own weather: clear, rain, storm, fog or snow. It changes every three hours, moves from west to east and is the same for every player. Snow falls in the mountains and the north in winter, and fog likes the Po valley around dawn. Bad weather makes marches longer, weakens most attackers and shortens what troops see. Garrisons fight from shelter and keep their defense. The Weather view shows the forecast for the next 24 hours, and the attack card already counts the weather on arrival.

Games in **real time** can have the **real weather** instead: the sky of each province is the one over its capital city in Italy at this hour, and the forecast is the real one. Whoever creates a private game switches it on, and administrators do it for a public game, at the start or later. The server asks MET Norway for the forecast every three hours, once for all games, so it has to reach the internet. It is the forecast of a weather model hour by hour, not a measurement, so a passing shower can be missing. Without a forecast the simulated weather goes on and the Weather view says so.

The happiest provinces celebrate with party balloons and fireworks, and the very happiest add a hot-air balloon and yachts off the coast. The Happiness view shows this. Provinces with many army buildings get a smoking factory, then smog, in Region and Troops. Battles fill the sky with smoke and flames in Troops. Clouds, rain, snow and fog are on the 3D map of the Weather view, and the **3D weather** switch there hides them, which makes the map lighter for phones and tablets. The browser remembers it, and the weather still counts for your troops. The layers button beside the zoom controls turns every effect and animation off.

[GUIDE.md](GUIDE.md) has step-by-step walkthroughs, the exact rules and admin experiments.

## Controls

| Control | Effect |
| --- | --- |
| Hold a troop marker, or close to it | Select the army. In Region and Troops only a long press selects or orders anything. |
| Hold a place with troops selected | Open the orders for them there: move, attack, half of them or the next step of their chain. |
| Hold a marching column | Select it to add steps to its chain. Hold it once more to change its target or cancel its route. |
| Right click | Let go: the list of orders, then the order on the card, then the selection. Escape and the X of the card do the same. |
| Hover anything on the map | Its outline grows: green for your troops, blue for friends, red for enemies, light blue for a building, white for a city. A note names it. The road of troops shows where they are going, with the time left. |
| Hold a siege | See how it goes, or withdraw. |
| S | Stop or undo the selected column, or withdraw from the selected siege. |
| Enter | Confirm the card, like its red button. |
| Escape | Drop the order, then the selection. Also closes dialogs. |
| A | Select every troop in the selected province. |
| Hold a province or a city in Region or Troops | Show it. A single click selects nothing there. |
| Hold an intersection or a building in Region | Open its menu, with **Build** or with **Train**, **Upgrade** and more. |
| Hold a highlighted intersection with a building chosen | Build there. Escape, a right click or **Cancel** lets go of it. |
| Click a province in the other views | Show it in the current view. |
| Click a building in Political or Economy | See what a town, a farm, a mine or an army building makes. Hover it for a quick look. |
| Hold a place with nothing selected | Open the orders of what stands there. |
| 1–6 | Region, Troops, Political, Economy, Happiness and Weather. |
| G, D, B, M, V and W | Government, Diplomacy, Research, Market, Victory paths and World rankings. |
| More | Under way, World rankings, Find a town, History, Help and, in account games, your campaigns. |
| Token button, in account games | Spend tokens on this game, get more, open the page of the game or, for administrators, its administration. |
| Upper-left region button | Choose a free region in the same campaign. Changing regions does not replenish troops or workers. |
| Drag, wheel, + or − | Move and zoom the map. On a touch screen the 2D map runs on for a moment after a swipe, and a touch stops it. Home or H returns to your capital. F fits Italy. |
| 3D / 2D switch | Draw the game as a 3D world or as a drawn map with simple signs. |
| Full screen button | Turn full screen on or off. The browser remembers it. See [Full screen](#full-screen). |
| Red X, on phones and tablets | Close the screen, always at the top left. |
| 3D weather switch in the Weather view | Show or hide clouds, rain, snow and fog on the 3D map. |
| Eye button | Show the map buttons: all effects and animation, natural colors, zoom and fit Italy. |
| Compass or Shift + drag | Rotate horizontally and tilt vertically in 3D. Middle-button drag works too. |
| Q, E and R | Turn left, turn right or restore north and the default elevation in 3D. |
| T | Toggle natural terrain colors in 3D. |
| Pinch | Zoom around the midpoint of two fingers on the campaign map. |
| Simulator Play or Space | Run or pause. At 1× one game hour lasts six real seconds. |
| Simulator speed buttons | 1×, 5×, 20× or 100×. Click the date for a custom rate up to 10,000× or to advance time at once. |
| Simulator double-chevron or N | Jump to the next arrival, battle, completed order or scheduled dispatch. With nothing pending it opens the time controls. |
| Admin | Edit a province, change regional funds, set campaign rules, switch sides, read events or reset the campaign. |
| L and ? | Open History or Help. |

### Full screen

Browsers let a page fill the screen only after a tap or a click. So the game goes to full screen with the first one, also on the loading screen.

| Device | Full screen |
| --- | --- |
| Android phone or tablet | With the first tap |
| iPad | With the first tap. Safari shows its own button in the top left corner, and the game stays below it |
| iPhone | Not in the browser, because Apple allows it for films only. Tap **Share → Add to Home Screen** and open the game from its icon, without the bars of the browser |
| Computer | With the first click. In Chrome and Edge, Escape still closes the screens of the game and holding it leaves full screen, on an address with HTTPS or on the same computer. Elsewhere Escape leaves full screen at once |

The full screen button beside the 3D / 2D switch leaves it, and then the next games start without it too. On Android and on the iPad the game can also have an icon on the home screen.

## Languages

The website, the players' pages, the administration and the game speak **English** and **Italian**. Everybody first sees the language of their browser. Pick another one from the menu with the globe at the top of the website and of the players' pages, at the bottom of the menu of the administration, or in **Help** (**?**) inside a game. Players of one game can each read it in their own language.

All texts are in one file per language: [`languages/en.json`](languages/en.json) and [`languages/it.json`](languages/it.json). To add a language to a running server:

1. Create a folder named `languages` beside `risorgimento-linux.run` or `risorgimento.exe`.
2. Copy `en.json` into it under the code of the new language, such as `fr.json` for French or `de.json` for German.
3. In the section `language`, write its own name, such as `Français`, its locale, such as `fr-FR`, and its signs for thousands and decimals.
4. Translate the texts. Leave the keys on the left and marks such as `{0}` as they are. Whatever you leave out shows in English.
5. Start the game again. The new language is in every menu.

A file named `it.json` or `en.json` in that folder changes texts of a language that the game already has, and it needs only the texts you want to change. To put a language into the program itself, add its file to the folder `languages` of the source code and build the game.

## Saves

Account campaigns, membership, sessions and wallet transactions use `saves/italia.sqlite3`. The host saves orders and catches up on elapsed time when a campaign is accessed. Each browser may open several campaigns independently. Each player manages their own archive.

The test simulation keeps `saves/admin.json` and `saves/players.json`. It saves after each command and about every two seconds during play. Older simulator saves are backed up when migrated. Reset affects only this simulation. The database is copied every day. See [Back up and restore](#back-up-and-restore).

## How it is built

The native Rust host owns the simulation and serves the game locally. The Rust WebAssembly client owns the camera, builds the meshes and positions the SVG controls and hit targets. WebGL 2 renders the low-poly terrain, models, shadows and animations from those same coordinates. The software renderer supplies the interface icons and fallback map. The browser code contains no game rules and needs no npm toolchain.

The host defaults to loopback. Sign-in uses expiring session cookies and server-side authorization, and the administration and the simulation need the administrator role. A browser token only tells the regions of the simulation apart. The landing page draws the same terrain, models and light as the game in a worker, and shows a picture of them on a device without WebGL 2, without a graphics card or with data saving on. Unclaimed governments defend their provinces, run their economies and answer deals.

[GUIDE.md](GUIDE.md) covers tests, release builds and a map of the source. [HANDOFF.md](HANDOFF.md) records each release, how it was verified and the remaining work.

## Development status

- [x] Rust simulation, HTTP host and WebAssembly client in one file, for Windows and for any Linux server.
- [x] 20 playable regions, 110 provinces, regional capitals and connected land borders.
- [x] Interactive map with six views, event log, province details and selectable regions.
- [x] Orbiting 3D camera, terrain, animated marches and envoys, route lines and arrival countdowns.
- [x] Local areas joined by roads, live best-route previews and passage negotiated with each area's owner.
- [x] Timed battles and occupation, battle smoke, smog over army industry and celebrations in the happiest towns.
- [x] Weather with a forecast that changes marches, attacks and sight, two kinds of troops for bad weather, and conquest on foot only.
- [x] Sea lanes with crossings, ports that stop landings, troops at sea and siege ships that shell ports.
- [x] Workers, construction, troop training, regional upgrades, rally points, reinforcements and peaceful campaigns.
- [x] Nine victory paths with live progress, shared coalition results, a civilian satellite program and free play.
- [x] Daily taxes, employment, happiness, prosperity, income, garrison upkeep, civilian demand and influence.
- [x] Opinion of your rule, directional relations between governments, third-party reactions, state visits, embargoes, pacts and goods exchange.
- [x] Province and region edits, campaign rules, clock overrides, automatic saving and reset.
- [x] Campaign tests and Windows browser checks. See [GUIDE.md](GUIDE.md).
- [x] Forms of government and policy cards, political talents, influence from the people, regional budgets and tribute, and rankings.
- [x] Declared wars with a casus belli, war score, allies who join, truces, and deals with gold, tribute, provinces and treaties.
- [x] A heads-up display after Civilization VI with a leader ribbon, treaty lens, notifications and an action button.
- [x] Online play with one seat per region, private proposals and notifications, and a continuous clock.
- [x] An opening peace whose length the creator chooses, with a penalty for whoever breaks it, and neutral countries.
- [x] Trained spies who stay in a province and watch one of five sides of it, three missions, a risk of being caught, and a research branch for espionage and counter-espionage.
- [x] Private messages between players, paid with gold, one at a time until the other side answers.
- [x] Eight optional tutorials with arrows on the real screens, each with tokens as a gift.
- [x] Player accounts, recovery, active games, invitations, archiving and private campaign seats.
- [x] Local SQLite, PostgreSQL export, token history, boosts and simulated or Stripe Checkout purchases with refunds and disputes.
- [x] Accounts at Firebase with verified emails, new passwords by email and sign-in with Google, copied to Firestore together with the payments.
- [x] An animated public website, a page for each game with its clock, invites and standings, and an administration for players, games, tokens, the store and the server.
- [x] Private games for players, and public games with their own speed, starting resources and rules for administrators to open.
- [x] Daily copies of the database, one before every update, and commands to back up, restore and change a password.
- [ ] Computer-controlled opponents that declare wars and propose deals, field battles between moving armies and battles between ships at sea.
- [ ] Long-term balancing, accessibility testing, wider browser coverage and load tests.

## Credits

- Italian administrative boundaries © ISTAT, 1 January 2026 edition via [geojson-italy](https://github.com/guglielmo/geojson-italy), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). [Province TopoJSON](https://github.com/guglielmo/geojson-italy/blob/main/topojson/limits_IT_provinces.topo.json) stored locally in `data/italy.topo.json`, upstream blob `c77852f99245c03a5dbf15a83e51ecc7bc733fce`. The client reprojects, colors and labels boundaries. Shared arcs determine adjacency.
- Comune boundaries from the same ISTAT edition via geojson-italy, CC BY 4.0. [Municipality TopoJSON](https://github.com/guglielmo/geojson-italy/blob/main/topojson/limits_IT_municipalities.topo.json), upstream blob `1e03a92de76ae8d4f13cce1e9b060ddd5e3dd41f`, stored in `data/comuni.topo.json` with only the name, province abbreviation and ISTAT code kept on each comune.
- Surrounding land from [Natural Earth 1:50m](https://github.com/nvkelso/natural-earth-vector/blob/master/geojson/ne_50m_land.geojson), public domain. The local extract clips and rounds the geometry, replacing the Italian coast with the ISTAT shapes. Seat coordinates and sea crossings are approximate game anchors. Relief is procedural and illustrative.
- Real weather based on data from [MET Norway](https://www.met.no/en), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), through its [Locationforecast service](https://api.met.no/weatherapi/locationforecast/2.0/documentation). The game reduces each forecast to one of its six skies.
- Cinzel and DM Sans from [Google Fonts](https://github.com/google/fonts), licensed under the SIL Open Font License. See [Cinzel-OFL.txt](web/Cinzel-OFL.txt) and [DM-Sans-OFL.txt](web/DM-Sans-OFL.txt).
- The game generates its meshes locally. Vehicles face their current road or sea lane in 3D and use twelve cached headings on the fallback map. Distances are illustrative and roads follow the game's local areas.
