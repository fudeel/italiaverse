# Player accounts and deployment

## Play on this computer

Double-click **risorgimento.exe** and leave the console running. The host opens [the landing page](http://127.0.0.1:8080/) and creates its SQLite database beside the executable. No cloud account, separate database service, Node installation or payment keys are needed. Keep the executable in a folder you can write to.

The launcher prefers port 8080. If another program is using it, the local launcher opens a free port and prints the address in the console. Use that address in place of port 8080 in the links below. Launching the same local copy again reopens its browser page. Public hosts, LAN servers and explicit `--port` settings keep their configured port.

| Address | What you can do |
| --- | --- |
| [Home](http://127.0.0.1:8080/) | Fly over Italy in seven scenes, pick a free region of the live game on the map, and explore nine victory paths. **Play now** leads to My games, after the sign-up for new players. |
| [My games](http://127.0.0.1:8080/game) | Create an account, sign in, join a public game or resume one. The live game is on top, and private games are below the public ones. Each game has its own page with standings, news, players, the clock and invites. |
| [New private game](http://127.0.0.1:8080/game/new) | Choose a region on the map, a name and solo or invitation access. |
| [Account](http://127.0.0.1:8080/game/account) | Edit the name and email, change the password, set up recovery and revoke sessions. |
| [Tokens](http://127.0.0.1:8080/game/credits) | Check the wallet, buy tokens and review the last 100 entries. |
| [Administration](http://127.0.0.1:8080/admin) | Open public games, manage players, tokens, games, the store, the website and the server, and change anything inside a running game. For administrators. |
| [Game simulation](http://127.0.0.1:8080/admin/game-simulation) | Test scenarios with a save, clock, editor and reset of their own. For administrators. |

The browser remembers its region in the simulation under the address you used, so localhost and 127.0.0.1 count as two browsers. A region whose browser is closed can be taken over from the lobby. The administration used to be at `/admin/manage`, which leads to `/admin` now.

### First campaign

1. Create a player account. The email is a local sign-in identifier. There is no email delivery or ownership verification. Use **Account → Create a code** and save the one-use recovery code privately. Regenerating it or changing your password invalidates the previous code. Without the code there is no self-service password reset.
2. **My games** opens. To play with everybody, choose a free region of the live game on top or of any other public game. A region picked on the home page is already chosen. For a game of your own, select **New private game**. Each new region starts with the existing 15 troops and 12 workers. Select **Friends** to allow other players. The host of the game copies its invite link from the page of the game. Friends open the link, or sign in on the same host, select **Join with a code** and enter the code. Players cannot open public games.
3. The clock starts on creation, on the date and the time in Italy. With **Fast**, one simulated minute takes one real second and a full day 24 minutes. With **Real time** the game stays on the Italian clock, and a switch gives it the real weather. The host of the game can pause the clock for everyone, change to real time or run it at 2×, 5× or 10×. After a break a game in real time goes on at the current time. Use **V** to track victory. Archive hides a game on your own dashboard while the game continues.
4. Open the token button in the top bar. Pick a boost, check its cost and confirm. Tokens belong to the account, while the reward belongs to that player's region in the selected campaign. The game records the boost in public history.
5. The host measures elapsed time from the saved timestamp. Opening the dashboard or a campaign, joining, or submitting an order processes every intervening event and midnight, even after a restart. Finished games retain their final result.

### Hosting a game

The player who creates a game is its host. **My games → the name of the game** opens its page. There the host sets the clock and the real weather, renews or turns off the invite, removes a player, hands the game to another player, and renames, closes, reopens or deletes it. A closed game stops for everyone. Other players can leave, and the computer takes over their region.

## Administration

[/admin](http://127.0.0.1:8080/admin) opens for accounts with the administrator role, on the computer of the host as well as elsewhere. The first start creates one, with the user name `admin` and the password `admin`. The console and every page of the administration show a warning until the password changes, and nothing ever sets it again. A database that has an administrator already gets no other one.

Every account that registers is a normal player. An administrator gives the role on the page of a player. On the server, the same file does it, and sets a new password for any account by its email or for `admin`:

```sh
./risorgimento-linux.run --admin you@example.org
./risorgimento-linux.run --password admin
```

A new password needs at least 12 characters and signs the account out everywhere. The last administrator cannot delete their account.

| Page | What you can do |
| --- | --- |
| Overview | The live game, players online, running games, sales and new players of the last 30 days, and the latest changes. |
| Players | Search, create accounts, edit the name and email, give or take tokens with a reason the player sees, refund a purchase, issue a one-use recovery code, sign out every device, suspend, delete, and give the administrator role. |
| Games → New public game | Choose the name, speed, real weather for a game in real time, description and number of players, whether tokens can be spent, what every region starts with, the rules, the way to win and the length of the season, and whether it is the live game. |
| Games → a public game | **Make it live** puts the game on the home page, in place of the one before. **Take off the home page** ends that. A game that is closed, finished or deleted leaves the home page by itself. |
| Games → World | Click a province on the map to change its owner, population, happiness, taxes, troops, workers, stores and buildings. Change the gold, influence, tokens, reserves, troop levels and research of any region. Every number is a change: 500 adds 500, -500 takes 500 away, and an empty field leaves the value as it is. The result shows under the field before you save. Send a gift or a message to one player or to everyone. |
| Games → Players | Add a player, move one to a free region, remove one, hand over the game and manage the invite. Resources stay with the region. |
| Games → Clock and rules | Pause, change the speed from real time to 10×, switch the real weather of a game in real time on or off, skip ahead in the others, edit the campaign rules, and continue a finished game in free play. For a public game, also change its description, its number of players and whether anyone can still join. |
| Token store | Open or close the store, set the packs and their prices, and choose what tokens buy in a game. |
| Website | Say who runs the site, for the bottom of every page and the [privacy page](privacy.md), with the support email and the link to the terms. Write an announcement for every page, and open or close new accounts. |
| Activity | Every change by an administrator, a host or Stripe, with its time and author. |
| Server | Change your password, see where the database is, save a copy of it, check whether visitors connect with HTTPS, see when the real weather arrived and save the contact that goes with its requests. |

Nobody hosts a public game: the administrators set its clock and rules, and players can only play, archive or leave. Players read what an administrator changed in the news of their game. Suspending an account signs it out and leaves its regions reserved.

### Touch controls

Drag to pan and pinch to zoom. Tap a province to open its full-screen controls, or hold it in **Region** and **Troops**, where a tap selects nothing. Use the six buttons at the bottom to change view without changing province. The × returns to the map. In **Troops**, hold your troops until the ring is full to select them, then hold a destination the same way. Its orders come up from the bottom of the screen, such as **Move here**, **Attack**, **Look at the city** and **Deselect the troops**. An attack opens the normal order review. The troops stay selected, so the next place can be their next step.

### Data and backup

The default database is `saves/italia.sqlite3`. SQLite is bundled. While the server runs, copy it only with `--backup` or **Administration → Server → Save a copy now**, since a plain copy of the file can miss the newest changes. The server saves a copy every day in `backups` beside the database, keeps the last 14, and saves one before an update changes the database and before a restore, of which the last 5 each stay. `--restore FILE` puts one back while the server is stopped. The simulation keeps `admin.json` and `players.json` in `saves`. Treat the copies as private. Keep one server process per database. Access restrictions on the server directory matter because anyone able to edit local files can change accounts or balances.

Passwords use a unique salt and PBKDF2-HMAC-SHA256 with 600,000 iterations. Only hashes of session tokens and recovery codes are stored. Sessions expire after 30 days. Changing your password revokes other sessions. Recovery revokes all old sessions. The browser sends the session cookie automatically. The server validates the owner or membership for each campaign action.

## Configuration

Copy `.env.example` to `.env` next to the executable if configuration is needed. Use one key per line, with no trailing comments. Environment variables override the file. Restart after changes. Keep this file and exports out of version control and outside public static directories.

| Variable | Default and purpose |
| --- | --- |
| `IV_DATABASE_PATH` | `saves/italia.sqlite3` relative to the executable. Use a persistent local volume for a server. |
| `IV_PUBLIC_URL` | Blank locally. Use an HTTPS origin such as `https://play.example.org` behind a reverse proxy. |
| `STRIPE_SECRET_KEY` | Stripe secret API key for hosted Checkout. |
| `STRIPE_WEBHOOK_SECRET` | Signing secret for this specific Stripe endpoint. |
| `IV_WEATHER_URL` | The [compact Locationforecast](https://api.met.no/weatherapi/locationforecast/2.0/documentation) of MET Norway. Set another address only for a mirror or a proxy with the same answers. |
| `IV_ALLOW_DEMO_ONLINE` | False. Set to true only for simulated purchases in a trusted, unkeyed LAN test. |

Use `--port 8123` to change the listening port. `--no-open` suppresses the browser. `--open` also works on a Linux desktop with xdg-open. `--online` lets other computers connect on all IPv4 interfaces, under any name or address of the host. That traffic uses HTTP, so on the internet keep the default loopback binding, set `IV_PUBLIC_URL` and terminate HTTPS in a local reverse proxy. Preserve the public Host header and request body, and forward the Stripe-Signature header. Configure rate limiting at the proxy, especially for sign-in and checkout. Run under an unprivileged user with a writable data directory.

## Real weather

While a game with the real weather was open in the last day, the host asks `api.met.no` every three hours for 122 places: the 110 provincial capitals and 12 points at sea. One forecast serves all games and is kept in the database, so a restart does not ask again. The service needs no account and is free, also for a site that sells tokens. Its [terms](https://docs.api.met.no/doc/TermsOfService) ask every site to say who it is. Requests carry the name and the version of the game, and an administrator adds an email or a web address under **Administration → Server**. The host never sends the address of the site or anything about the players. If the service does not answer, games go on with the simulated weather and the host tries again after 15 minutes.

## Stripe and tokens

The host checks Stripe at startup when both keys are present and valid in form. It contacts Stripe through the system curl executable and uses hosted Checkout. An outage leaves the game available. An incomplete configuration disables purchases. With live keys the store also stays closed until an administrator says who runs the site and saves the link to the terms, then opens it under **Token store**. A failed Stripe call never switches to simulated fulfillment. Without keys the default local host offers clearly marked simulated purchases. The test, live and local ledgers are separate. Use a separate production database so simulated campaign advantages also stay in development.

| Pack | Tokens | One-time price |
| --- | ---: | ---: |
| Pocket | 100 | €1.99 |
| Reserve | 300 | €4.99 |
| Vault | 700 | €9.99 |

50 tokens buy 500 regional gold, 30 buy 25 influence and 10 buy 10 construction tokens. Change the packs and boosts under **Administration → Token store**. The defaults are in `data/prices.json`. Each of the eight tutorials on the dashboard gives 5 tokens the first time that a player completes it, so an account gets 40 at most. The number is `lesson` in the same file. Clients submit a product code. Prices and amounts come from the server.

1. For a local Stripe test, set a test secret key and use the webhook secret printed by `stripe listen --forward-to http://127.0.0.1:8080/api/stripe/webhook`. Use the default 127.0.0.1 address in the browser so the return URL has the same cookie. The Stripe CLI is optional and used only when testing Stripe webhooks locally.
2. For live Checkout, set the public HTTPS origin, register `/api/stripe/webhook` in Stripe for `checkout.session.completed`, `checkout.session.async_payment_succeeded`, `charge.refunded`, `charge.dispute.created` and `charge.dispute.closed`, and supply the matching live key and endpoint secret. The host requires HTTPS configuration for live mode.
3. The host verifies webhook signatures over the raw body within five minutes. It checks the stored session ID, reference, currency, amount, payment status and live/test mode. The return page can also request confirmation from Stripe. A unique ledger constraint prevents a duplicate credit. Pending sessions are visible for a day with a manual check option.
4. Test with Stripe test keys and verify webhooks on the deployed host before accepting money. A full refund or a dispute takes the tokens of that purchase back, also when the player already spent some, so a balance can go below zero. A dispute you win returns them. A refund from the page of a player is sent to Stripe as well. Partial refunds and spent boosts are left as they are.

## Linux

[Host it on a Linux server](../README.md#host-it-on-a-linux-server) in the README goes through the start, the password, the service, HTTPS, copies and updates.

`risorgimento-linux.run` is linked statically against musl. It contains SQLite, the WebAssembly client and every file of the website, and uses only the kernel, so it does not depend on the distribution or its age. Only Stripe and the real weather need more: `/usr/bin/curl` and the CA certificates of the system.

- **Prebuilt**. The Portable builds workflow on GitHub builds it for every push to main, runs the packaged tests on it and publishes it as a release once the Windows build passed as well.
- **On an Ubuntu or Debian server**. `risorgimento-deploy.exe` from the same release signs in with ssh and installs it. [`deploy/server.sh`](../deploy/server.sh) is what it runs there. From its menu it also turns HTTPS on, with [`deploy/https.sh`](../deploy/https.sh) and Caddy as the reverse proxy. The software is in `/opt/risorgimento` and the data in `/var/lib/risorgimento`.
- **On a development computer**. `python scripts/package-linux.py` builds it on Linux, Windows or a Mac with Rust and Python. It installs Zig and cargo-zigbuild from PyPI in `target/linux-tools` as the C compiler and linker. `--arm` builds `risorgimento-linux-arm.run` for ARM servers.
- **For this computer only**. `sh update.sh` builds `./risorgimento` with the compiler of the system, which is quicker while you work on the game.

Earlier versions of `risorgimento-linux.run` compiled the game on the server. Replace that file and keep the folder `saves`. The files `risorgimento` and `.iv-linux-version` beside it are not needed any more.

The Windows and Linux outputs are ignored by Git. Both use the folder of the executable for configuration and saves, or the folder after `--data`.

## Moving to PostgreSQL or Supabase

SQLite is the runtime database in this version. The host does not connect to Supabase yet. The DDL in `migrations/` is shared with PostgreSQL. All IDs are generated by the host. Game state is versioned JSON text, and account, membership, purchase and wallet data is relational.

1. Stop the host and back up the database. Test on a new, empty PostgreSQL database or Supabase project first.
2. Run `python scripts/export-postgres.py saves/italia.sqlite3 saves/private-import.sql`. The exporter opens a read-only snapshot, checks integrity and emits a transaction for psql. It refuses to overwrite an existing export. Protect the file as carefully as the database.
3. Use your private PostgreSQL connection through the normal psql environment and run `psql -X -f saves/private-import.sql`. The import creates the private `risorgimento` schema. The exporter omits active sessions and preserves campaign timestamps, dashboard archive choices and suspended accounts. Keep this schema outside Supabase's exposed schemas. Grant access only to a dedicated backend role. Never distribute database credentials to the browser.
4. Compare row counts, balances per account and mode, and a sample of game snapshots before a cutover. Implement a PostgreSQL connection adapter for the SQL in `src/platform`, changing SQLite placeholders and pragmas. Use row locks on campaigns and accounts for claims and spending, preserving uniqueness and atomicity. Run the same service tests against that adapter. Moving to Supabase Auth would be a separate identity migration.

## Verification

Run `cargo test --locked` and rebuild the portable executable. Run `node tests/map_view.mjs`, `node tests/victory_view.mjs` and `node tests/portal.mjs`. These use isolated test data. The billing unit test exercises signed fixtures, altered bodies, expired signatures, wrong totals and repeated delivery without contacting Stripe.
