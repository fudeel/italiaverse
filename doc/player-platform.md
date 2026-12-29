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

1. Create a player account. Without [Firebase](#accounts-at-firebase) the email is only a name to sign in with, and nothing is ever sent to it. Use **Account → Create a code** and save the one-use recovery code privately. Regenerating it or changing your password invalidates the previous code. Without Firebase and without the code nobody can set a forgotten password themselves.
2. **My games** opens. To play with everybody, choose a free region of the live game on top or of any other public game. A region picked on the home page is already chosen. For a game of your own, select **New private game**. Each new region starts with the existing 15 troops and 12 workers. Select **Friends** to allow other players. The host of the game copies its invite link from the page of the game. Friends open the link, or sign in on the same host, select **Join with a code** and enter the code. Players cannot open public games.
3. The clock starts on creation, on the date and the time in Italy. With **Fast**, one simulated minute takes one real second and a full day 24 minutes. With **Real time** the game stays on the Italian clock, and a switch gives it the real weather. The host of the game can pause the clock for everyone, change to real time or run it at 2×, 5× or 10×. After a break a game in real time goes on at the current time. Use **V** to track victory. Archive hides a game on your own dashboard while the game continues.
4. Open the tokens beside the **Store** in the top bar. Pick a boost, check its cost and confirm. Tokens belong to the account, while the reward belongs to that player's region in the selected campaign. The game records the boost in public history.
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

Without Firebase, passwords use a unique salt and PBKDF2-HMAC-SHA256 with 600,000 iterations. Only hashes of session tokens and recovery codes are stored. Sessions expire after 30 days. Changing your password revokes other sessions. Recovery revokes all old sessions. The browser sends the session cookie automatically. The server validates the owner or membership for each campaign action.

## Accounts at Firebase

With `FIREBASE_PRIVATE_KEY` the passwords are at Firebase Authentication. The game keeps its own accounts, sessions and games, and the server alone talks to Google: no page loads anything from there, and no key ever reaches a browser. Firestore gets a copy for the owner to read. **Nothing in the game reads Firestore, so a change made there changes nothing here.** Its rules can stay closed to everybody.

| Collection | A document is | What is in it |
| --- | --- | --- |
| `users` | the UID of a player | `name`, `email`, `emailVerified`, `createdAt`, `updatedAt` |
| `admin` | the UID of an administrator | `uid`, `email` |
| `payments` | the number of an order that was paid | Who paid (`uid`, `account`, `name`, `email`), for what (`product`, `price`, `tokens`, `amountCents`, `currency`, `live`), `status`, which is `paid`, `refunded` or `disputed`, the numbers at Stripe and the times |

**Players from before notice nothing.** At the first start with a key everybody gets a user and a document, without an email. Sessions go on. The old hash stays until the player signs in the next time: then the same password moves to Firebase. Whoever never comes back can still use a link from an email.

**Signing up** sends an email with a link, and a line on top of the pages says so until the address is confirmed. A new address has to be confirmed again. A new password signs every other device out, also one that was set with an email.

**Google.** The browser goes to Google and comes back to `/game/google` with a code, which the server exchanges. An address that has an account already opens that account. If nobody ever confirmed it, its old password, recovery code and sessions end, because Google has just proved whose address it is. **Google opens an account and does not confirm its address:** players who come from there get the same email as everybody else, and buy only after they open its link. Players whom Google alone had confirmed before that rule got the email at the first start with it. Whoever has only Google confirms something important by coming from there again, within ten minutes.

**The administrator** begins with the user name `admin` and no address, so Firebase cannot know them. `IV_ADMIN_EMAIL` gives them one, once. The user name still works for signing in. A password under 12 characters, such as the first one, never moves to Firebase.

**When Google does not answer,** open sessions and games go on. Signing up and signing in with a password wait. What Firebase has to learn is in the table `outbox` and goes out later, after ten seconds at first and six hours at most.

Delete accounts here, not in the console of Firebase. A deleted account leaves Authentication, `users` and `admin`, and its payments lose the name and the email. A user who was deleted in the console comes back when the player changes something or asks for a new password. The players of a database belong to one project: the server does not start with the key of another one.

## Configuration

Every key and setting is in `risorgimento.env` next to the executable, one per line, with no trailing comments, and `src/platform/config.rs` is the only file that reads them. The repository has this file without the keys. On a server the file is `.env` in the data folder, and 5 in the menu of `risorgimento-deploy.exe` sends the settings there. `--check` tries them and changes nothing. Environment variables override both files, and `risorgimento.env` overrides `.env`. Restart after changes. Never commit a key, and keep exports out of version control and outside public static directories.

| Variable | Default and purpose |
| --- | --- |
| `IV_DATABASE_PATH` | `saves/italia.sqlite3` relative to the executable. Use a persistent local volume for a server. |
| `IV_PUBLIC_URL` | Blank locally. Use an HTTPS origin such as `https://play.example.org` behind a reverse proxy. |
| `FIREBASE_PROJECT_ID`, `FIREBASE_CLIENT_EMAIL` | The project of Firebase and the address of its service account, from the JSON file of that account. |
| `FIREBASE_PRIVATE_KEY` | Its private key, as in the JSON file. Blank keeps the accounts on this server alone. |
| `FIREBASE_KEY` | Instead of these three: all of the JSON, or the name of its file. |
| `IV_ADMIN_EMAIL` | The address for the first administrator, whose user name is `admin`. Used once, while they have none. |
| `STRIPE_SECRET_KEY` | The secret or restricted key of Stripe. A live one needs `IV_PUBLIC_URL`. |
| `STRIPE_WEBHOOK_SECRET` | Usually blank, because the server makes its own webhook. Set it only for one made by hand or for `stripe listen`. |
| `IV_GOOGLE_URL`, `IV_STRIPE_URL` | Only for tests: where the stand-ins of `tests/services.mjs` answer. |
| `IV_WEATHER_URL` | The [compact Locationforecast](https://api.met.no/weatherapi/locationforecast/2.0/documentation) of MET Norway. Set another address only for a mirror or a proxy with the same answers. |
| `IV_ALLOW_DEMO_ONLINE` | False. Set to true only for simulated purchases in a trusted, unkeyed LAN test. |

Use `--port 8123` to change the listening port. `--no-open` suppresses the browser. `--open` also works on a Linux desktop with xdg-open. `--online` lets other computers connect on all IPv4 interfaces, under any name or address of the host. That traffic uses HTTP, so on the internet keep the default loopback binding, set `IV_PUBLIC_URL` and terminate HTTPS in a local reverse proxy. Preserve the public Host header and request body, and forward the Stripe-Signature header. Configure rate limiting at the proxy, especially for sign-in and checkout. Run under an unprivileged user with a writable data directory.

## Real weather

While a game with the real weather was open in the last day, the host asks `api.met.no` every three hours for 122 places: the 110 provincial capitals and 12 points at sea. One forecast serves all games and is kept in the database, so a restart does not ask again. The service needs no account and is free, also for a site that sells tokens. Its [terms](https://docs.api.met.no/doc/TermsOfService) ask every site to say who it is. Requests carry the name and the version of the game, and an administrator adds an email or a web address under **Administration → Server**. The host never sends the address of the site or anything about the players. If the service does not answer, games go on with the simulated weather and the host tries again after 15 minutes.

## Stripe and tokens

**Stripe is the only source of the products, the prices and the payments.** The store shows every active product with a one-time price and a number of tokens, sorted by that number. The number is `tokens` in the metadata of the product or, without it, the one in a name such as `10Token`. A product with several prices sells at its default one. Stripe takes no payment under a small amount, such as 0.50 CHF or EUR, so a cheaper product is not in the store. **Administration → Token store** lists what the store shows and says why a product is missing. The server asks every ten minutes, when Stripe reports a change, and once more before a purchase: whoever saw an old price reads that it changed and pays nothing.

With live keys the store stays closed until the server has Firebase, an administrator says who runs the site and saves the link to the terms, and then opens it under **Token store**. A store that was open with test keys does not open by itself with live ones. Without keys the default local host offers clearly marked simulated purchases, from the packs in `data/prices.json`. A failed call to Stripe never becomes a simulated purchase. The test, live and local wallets are separate. Use a separate production database so simulated campaign advantages also stay in development.

50 tokens buy 500 regional gold, 30 buy 25 influence and 10 buy 10 construction tokens. Change the boosts under **Administration → Token store**. Each of the eight tutorials on the dashboard gives 5 tokens the first time that a player completes it, so an account gets 40 at most. The number is `lesson` in `data/prices.json`.

1. Only a player who opened the link in the email can buy, with a password or with Google. The server checks it, not only the page.
2. The player pays on the page of Stripe. The session and the payment carry who buys what in their metadata: the number of the order, the UID, the number of the account, name, email, whether it is confirmed, whether Google is linked, the date they joined, product, price, tokens and site. So a dispute can be answered from the dashboard of Stripe alone.
3. The server registers its webhook at `/api/stripe/webhook` by itself, keeps the secret in the database and makes a new one when somebody deleted it. It checks the signature over the raw body within five minutes, then the session, the reference, the currency, the price, the status and live or test mode. A tax that Stripe adds to the price is fine.
4. The tokens come in once, through whatever is first: the webhook, the page the player returns to, or a question of the server every five minutes about orders without an end. The page says **Payment complete**, **failed**, **cancelled** or that the bank takes its time, and goes on by itself when that changes. In a game a line says that new tokens came in.
5. A full refund or a dispute takes the tokens of that purchase back, also when the player already spent some, so a balance can go below zero. A dispute you win returns them. A refund from the page of a player is sent to Stripe as well. Partial refunds and spent boosts are left as they are.
6. The dashboard decides about [Managed Payments](https://dashboard.stripe.com/settings/managed-payments), which is on for new accounts. With it Stripe is the seller, takes care of VAT and shows the price in the money of the player, for a fee of its own. The game sends nothing about taxes or currencies, so it works with and without. A price without the tax in it gets the tax on top on the page of Stripe.
7. When Stripe refuses a purchase, the player reads that nothing was paid. An administrator who tries to buy reads the reason too, and it is in the log.
8. Try it with a test key first, and with the card 4242 4242 4242 4242.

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

Run `cargo test --locked` and rebuild the portable executable. Run `node tests/map_view.mjs`, `node tests/victory_view.mjs`, `node tests/portal.mjs` and `node tests/accounts.mjs`. These use isolated test data. The last one plays players, Firebase, Google and Stripe on this computer, with `tests/services.mjs`: the move of old accounts, sign-ups, passwords, Google, products, payments, refunds, outages and deletion. The billing unit test exercises signed fixtures, altered bodies, expired signatures, wrong totals and repeated delivery without contacting Stripe.
