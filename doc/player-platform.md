# Player accounts and deployment

## Play on this computer

Double-click **ItaliaVersalis.exe** and leave the console running. The host opens [the landing page](http://127.0.0.1:8080/) and creates its SQLite database beside the executable. No cloud account, separate database service, Node installation or payment keys are needed. Keep the executable in a folder you can write to.

The launcher prefers port 8080. If another program is using it, the local launcher opens a free port and prints the address in the console. Use that address in place of port 8080 in the links below. Launching the same local copy again reopens its browser page. Public hosts, LAN servers and explicit `--port` settings keep their configured port.

| Address | What you can do |
| --- | --- |
| [Home](http://127.0.0.1:8080/) | Choose a region from the animated map, read how to play and explore nine victory paths. |
| [Campaigns](http://127.0.0.1:8080/game) | Create an account, sign in, resume a game or manage invitations. |
| [New game](http://127.0.0.1:8080/game/new) | Choose a name, region and solo or invitation access. |
| [Account](http://127.0.0.1:8080/game/account) | Edit the name and email, change the password, set up recovery and revoke sessions. |
| [Credits](http://127.0.0.1:8080/game/credits) | Check the wallet, buy coins and review the last 100 entries. |
| [Simulator](http://127.0.0.1:8080/admin) | Test scenarios with the local save, clock, editor and reset tools. |
| [Administration](http://127.0.0.1:8080/admin/manage) | Create accounts and campaigns, edit profiles, suspend sign-ins, end sessions, issue one-use recovery codes and manage every campaign roster. |

Use the same address you used before for the simulator. The browser keeps its simulator seat under the original local storage key. Changing between localhost and 127.0.0.1 changes that storage. The simulator is restricted to direct loopback access. A configured public host disables it entirely. Run a separate local copy for testing.

### First campaign

1. Create a player account. The email is a local sign-in identifier. There is no email delivery or ownership verification. Use **Account → Generate code** and save the one-use recovery code privately. Regenerating it or changing your password invalidates the previous code. Without the code there is no self-service password reset.
2. Select **New game**. Each new region starts with the existing 15 troops and 12 workers. Select **Invite friends** to allow other players. The campaign owner can copy its invite code from the dashboard. Friends sign in on the same host, select **Join game** and enter the code.
3. The clock starts on creation at 08:00. One simulated minute takes one real second. A full day takes 24 minutes. Use **V** to track victory. Archive hides a game on your own dashboard while the game continues.
4. Open the coin button in the top bar. Pick a boost, check its cost and confirm. Coins belong to the account, while the reward belongs to that player's region in the selected campaign. The game records the boost in public history.
5. The host measures elapsed time from the saved timestamp. Opening the dashboard or a campaign, joining, or submitting an order processes every intervening event and midnight, even after a restart. Finished games retain their final result.

### Managing a campaign

Open **Menu → Manage campaigns** in the simulator. The console uses the same direct local access as the simulator. Anyone who can access that local address can administer the database. Keep it on a trusted machine. The console is disabled when a public URL is configured.

Select an owner and region when creating a game. **Assign** adds a player or moves them to a free region. Resources stay with the region. Transfer ownership before removing an owner. Closing a campaign freezes it for everyone until an administrator reopens it. Suspending an account revokes its sessions and leaves its regions reserved.

### Touch controls

Drag to pan and pinch to zoom. Tap a province to open its full-screen controls. Use the four tabs to change lens without changing province. The × returns to the map. In **Army**, tap troops, then hold a destination for about half a second. Choose **Move**, **Attack**, **Inspect** or **Deselect**. A move or attack opens the normal order review.

### Data and backup

The default database is `saves/italia.sqlite3`. SQLite is bundled. Stop the host before copying the whole saves folder, including any SQLite WAL files and the simulator's `admin.json` and `players.json`. Treat the backup as private. Keep one server process per database. Access restrictions on the server directory matter because anyone able to edit local files can change accounts or balances.

Passwords use a unique salt and PBKDF2-HMAC-SHA256 with 600,000 iterations. Only hashes of session tokens and recovery codes are stored. Sessions expire after 30 days. Changing your password revokes other sessions. Recovery revokes all old sessions. The browser sends the session cookie automatically. The server validates the owner or membership for each campaign action.

## Configuration

Copy `.env.example` to `.env` next to the executable if configuration is needed. Use one key per line, with no trailing comments. Environment variables override the file. Restart after changes. Keep this file and exports out of version control and outside public static directories.

| Variable | Default and purpose |
| --- | --- |
| `IV_DATABASE_PATH` | `saves/italia.sqlite3` relative to the executable. Use a persistent local volume for a server. |
| `IV_PUBLIC_URL` | Blank locally. Use an HTTPS origin such as `https://play.example.org` behind a reverse proxy. |
| `STRIPE_SECRET_KEY` | Stripe secret API key for hosted Checkout. |
| `STRIPE_WEBHOOK_SECRET` | Signing secret for this specific Stripe endpoint. |
| `IV_ALLOW_DEMO_ONLINE` | False. Set to true only for simulated purchases in a trusted, unkeyed LAN test. |

Use `--port 8123` to change the listening port. `--no-open` suppresses the browser. `--open` also works on a Linux desktop with xdg-open. `--online` binds to all IPv4 interfaces for testing with other machines. Direct LAN traffic uses HTTP, so use disposable passwords and a trusted private network. Keep the default loopback binding on a public server and terminate HTTPS in a local reverse proxy. Preserve the public Host header and request body, and forward the Stripe-Signature header. Configure rate limiting at the proxy, especially for sign-in and checkout. Run under an unprivileged user with a writable data directory.

## Stripe and coins

The host checks Stripe at startup when both keys are present and valid in form. It contacts Stripe through the system curl executable and uses hosted Checkout. An outage leaves the game available. An incomplete configuration disables purchases. A failed Stripe call never switches to simulated fulfillment. Without keys the default local host offers clearly marked simulated purchases. The test, live and local ledgers are separate. Use a separate production database so simulated campaign advantages also stay in development.

| Pack | Coins | One-time price |
| --- | ---: | ---: |
| Pocket | 100 | €1.99 |
| Reserve | 300 | €4.99 |
| Vault | 700 | €9.99 |

50 coins buy 500 regional gold. 30 coins buy 25 influence. Change the pack and boost tables in `src/platform/billing.rs` and rebuild to change these defaults. Clients submit a product code. Prices and amounts come from the server.

1. For a local Stripe test, set a test secret key and use the webhook secret printed by `stripe listen --forward-to http://127.0.0.1:8080/api/stripe/webhook`. Use the default 127.0.0.1 address in the browser so the return URL has the same cookie. The Stripe CLI is optional and used only when testing Stripe webhooks locally.
2. For live Checkout, set the public HTTPS origin, register `/api/stripe/webhook` in Stripe for `checkout.session.completed` and `checkout.session.async_payment_succeeded`, and supply the matching live key and endpoint secret. The host requires HTTPS configuration for live mode.
3. The host verifies webhook signatures over the raw body within five minutes. It checks the stored session ID, reference, currency, amount, payment status and live/test mode. The return page can also request confirmation from Stripe. A unique ledger constraint prevents a duplicate credit. Pending sessions are visible for a day with a manual check option.
4. Test with Stripe test keys and verify webhooks on the deployed host before accepting money. Refunds, disputes and chargebacks need manual reconciliation. This version does not automatically reverse spent boosts.

## Linux

There are three build paths. Each produces the same portable Rust host with its own local database and the embedded browser client.

- **Prebuilt native binary**. The Portable builds GitHub Actions workflow runs on main pushes or manual dispatch. Download the Linux x86-64 artifact, extract it, then use `chmod +x ItaliaVersalis` and `./ItaliaVersalis --no-open`. The workflow uses Ubuntu 24.04. A compatible runtime with libcrypto is required. Install curl and CA certificates for Stripe.
- **Single-file offline launcher**. Upload `ItaliaVersalis-linux.run` to a writable Linux folder, use `chmod +x ItaliaVersalis-linux.run` and run `./ItaliaVersalis-linux.run --no-open`. The first run needs current stable Rust with Cargo, a C compiler and linker, OpenSSL development libraries, tar and sha256sum. On Debian or Ubuntu the build dependencies include `build-essential libssl-dev`. The bundle includes the locked crate sources and prebuilt WebAssembly, so Cargo can build offline. It creates `ItaliaVersalis` beside the launcher and reuses it until the bundle changes. After the first build you can run the native host directly. To regenerate this file on a development machine use `python scripts/package-linux.py` with the WebAssembly target installed.
- **From source**. With the same toolchain, run `rustup target add wasm32-unknown-unknown` then `sh update.sh` and `./ItaliaVersalis`.

The portable Windows and Linux outputs are ignored by Git. Both use the executable directory for assets, configuration and saves. The web client is compiled in, so no additional web folder is required.

## Moving to PostgreSQL or Supabase

SQLite is the runtime database in this version. The host does not connect to Supabase yet. The initial DDL in `migrations/001_platform.sql` is shared with PostgreSQL. All IDs are generated by the host. Game state is versioned JSON text, and account, membership, purchase and wallet data is relational.

1. Stop the host and back up the database. Test on a new, empty PostgreSQL database or Supabase project first.
2. Run `python scripts/export-postgres.py saves/italia.sqlite3 saves/private-import.sql`. The exporter opens a read-only snapshot, checks integrity and emits a transaction for psql. It refuses to overwrite an existing export. Protect the file as carefully as the database.
3. Use your private PostgreSQL connection through the normal psql environment and run `psql -X -f saves/private-import.sql`. The import creates the private `italiaversalis` schema. The exporter omits active sessions and preserves campaign timestamps, dashboard archive choices and suspended accounts. Keep this schema outside Supabase's exposed schemas. Grant access only to a dedicated backend role. Never distribute database credentials to the browser.
4. Compare row counts, balances per account and mode, and a sample of game snapshots before a cutover. Implement a PostgreSQL connection adapter for the SQL in `src/platform`, changing SQLite placeholders and pragmas. Use row locks on campaigns and accounts for claims and spending, preserving uniqueness and atomicity. Run the same service tests against that adapter. Moving to Supabase Auth would be a separate identity migration.

## Verification

Run `cargo test --locked` and rebuild the portable executable. Run `node tests/map_view.mjs`, `node tests/victory_view.mjs` and `node tests/portal.mjs`. These use isolated test data. The billing unit test exercises signed fixtures, altered bodies, expired signatures, wrong totals and repeated delivery without contacting Stripe.
