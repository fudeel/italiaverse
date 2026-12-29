# Privacy and outside requests

What risorgimento asks other servers for, what it stores about people and what whoever runs it still has to do. The page that players read is `/privacy`, from `web/privacy.html` and the section `privacy` of the files in `languages/`. Change it together with this file. This is no legal advice.

## Requests to other domains

A browser that opens risorgimento talks to the server of the game and to nobody else, before and after any choice. Fonts, icons, pictures, scripts and the 3D world are inside the program. There are no statistics, no advertising and no embedded content. The Content-Security-Policy in `src/main.rs` makes the browser block every other server, and `tests/portal.mjs` fails when a page, a style or a script names one.

| Who asks | Where | When | What the other side learns |
| --- | --- | --- | --- |
| The browser | `checkout.stripe.com` | The player presses the button to pay | What any visited site learns. Stripe has its own policy and cookies |
| The browser | The terms, `met.no`, `stripe.com`, the authorities | The player follows a link | What any visited site learns |
| The server | `api.met.no` | Every three hours, while a game with the real weather is open | The address of the server, the version of the game, the contact of the administrator and 122 fixed places. Nothing about players |
| The server | `api.stripe.com` | Only with Stripe keys: at startup, at a purchase and at a refund | The number of the order, the product and the price. No name and no email |
| `risorgimento-deploy.exe` | `github.com` | An administrator updates the server | Nothing about players |
| `risorgimento-deploy.exe` | `dl.cloudsmith.io` and the servers of Ubuntu or Debian | An administrator turns HTTPS on and Caddy is not there yet | Nothing about players |
| Caddy on the server | Let's Encrypt | HTTPS is on: at the start and at every renewal | The domain or the IP of the server, which also become part of public lists of certificates. Nothing about players |

## Cookies and storage

Everything here is technical: it keeps somebody signed in or remembers a choice they made. None of it exists before that. European and Swiss law ask for information about these, not for consent. The privacy page lists each name, its purpose and how long it stays.

`web/consent.js` shows the notice. Today `EXTRAS` is empty, so the notice informs and has one button, the ×. To add a service that is not technical:

1. Describe it on the privacy page: who runs it, what it learns, how long and in which country.
2. Allow its server in the Content-Security-Policy.
3. Add `{id, name, start}` to `EXTRAS`. `start` loads it, and nothing else may.

The notice then asks everybody again, with two buttons that look alike. The service starts only after **Accept**. **Refuse**, the × and no answer leave it off. The answer lasts six months, and the privacy page gets a button to change it. `tests/consent.mjs` covers all of this.

## Personal data

| Data | Purpose and legal basis | Kept |
| --- | --- | --- |
| Name, email, hash of the password and of the recovery code | Account, contract | Until the account is deleted |
| Sign-ins | Account, contract | 30 days |
| Region, orders, last visit, messages, deals | Games, contract | Until the player leaves the game or deletes the account. The last 30 messages of a conversation |
| Tutorials opened and completed, with the time | Games, contract | Until the account is deleted. The scene of one that was left half way, 30 days |
| Purchases and movements of tokens | Contract, accounting duties | Ten years, without name and email after the account is deleted |
| Record of changes, `audit` | Legitimate interest in security | 365 days. Names of deleted accounts are replaced at once |
| IP address | Legitimate interest in security | In memory only, to limit attempts to sign in |
| Copies of the database | Security | Daily ones 14 days. The last 5 from before an update and before a restore, the last 10 of `risorgimento-deploy.exe`. Those made by hand until somebody deletes them |

**Account → Your data** gives players a JSON file with all of it, from `src/platform/export.rs`. They change and delete their account on the same page. After a restore, delete again the accounts that were deleted since that copy.

## What the program cannot do

- **Details of the operator.** Enter them under **Administration → Website**. Swiss law asks for name, postal address and email when something is offered online. The Italian duty to show the *partita IVA* on the home page is for those who have an Italian one. With a Swiss company or VAT number, show that.
- **HTTPS.** Without it, passwords and emails travel readable. See [Turn HTTPS on](../README.md#turn-https-on).
- **A representative in the EU.** Article 27 of the GDPR asks for one when somebody outside the EU offers something to people there and does it more than occasionally. It is a person or a company in an EU country, appointed in writing.
- **A contract with whoever hosts the server** about processing data on your behalf. Most hosts offer one in the customer account.
- **A breach.** Tell the authority within 72 hours, and the players if the risk for them is high.
- **Before selling tokens for real money:** terms, the right of withdrawal, and EU value added tax from the first sale to a consumer there.
