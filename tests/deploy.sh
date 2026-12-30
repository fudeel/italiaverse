#!/bin/bash
# Installs, updates, breaks and repairs a server with deploy/server.sh, and checks after each
# step that the database is the same one. Then it sets keys with deploy/keys.sh, for the services
# of tests/services.mjs, and turns HTTPS on and off with deploy/https.sh. It needs Node.js. It
# changes the whole computer, so it runs only where that is wanted: on the test machines of
# GitHub, or with IV_TEST_SERVER=yes on one to throw away. tests/server.sh makes such a one.
#
#   sudo CI=true tests/deploy.sh risorgimento-linux.run [PEBBLE]
#
# PEBBLE is the certificate authority for tests of Let's Encrypt. Without it HTTPS is left out:
#   go install github.com/letsencrypt/pebble/v2/cmd/pebble@v2.10.3
set -euo pipefail
[ "${CI:-}" = true ] || [ "${IV_TEST_SERVER:-}" = yes ] || {
    echo "This test installs a server on this computer. Read its first lines."
    exit 1
}
cd "$(dirname "$0")/.."
GAME=$(realpath "$1")
PEBBLE=${2:+$(realpath "$2")}
WORK=$(mktemp -d)
DATA=/var/lib/risorgimento
UNIT=/etc/systemd/system/risorgimento.service
for there in /opt/risorgimento "$DATA" "$UNIT"; do
    if [ -e "$there" ]; then
        echo "The game is installed here already."
        exit 1
    fi
done

die() {
    echo "FAILED: $*"
    exit 1
}
deploy() {
    mkdir -p "$WORK/$1"
    cp "$2" "$WORK/$1/game.run"
    bash deploy/server.sh "$WORK/$1" >"$WORK/log" 2>&1 && code=0 || code=$?
    sed 's/^/    /' "$WORK/log"
    [ "$code" = "$3" ] || die "$1 ended with $code"
}
# Another task of the script. The answer to the question about the ports comes first. KEYS are
# lines that travel with it.
KEYS=
task() {
    rm -rf "$WORK/task"
    mkdir "$WORK/task"
    if [ -n "$KEYS" ]; then printf '%s\n' "$KEYS" >"$WORK/task/keys"; fi
    echo "$1" | IV_ACME_CA=https://localhost:14000/dir bash deploy/server.sh "$WORK/task" "" "${@:3}" \
        >"$WORK/log" 2>&1 && code=0 || code=$?
    sed 's/^/    /' "$WORK/log"
    [ "$code" = "$2" ] || die "${*:3} ended with $code"
}
port() { sed -n 's/^ExecStart=.*--port \([0-9]*\).*/\1/p' "$UNIT"; }
# The reason that the last task gave. Another one would hide that the test checks nothing.
said() { grep -qF -- "$1" "$WORK/log" || die "it did not say: $1"; }
SITE=
api() {
    curl -s -b "$WORK/cookie" -c "$WORK/cookie" -H 'Content-Type: application/json' ${2:+-d "$2"} \
        "${SITE:-http://127.0.0.1:$(port)}/api/$1"
}
# The account and the game made at the start are still there, and the old session still works.
same() {
    [[ $(api games) == *'"title":"Roma"'* ]] || die "$1: the game is gone"
    [[ $(api session) == *'"name":"Ada"'* ]] || die "$1: the account is gone"
    echo "ok $1"
}

echo "A server as it was before the database had a folder of its own"
useradd --system --user-group --no-create-home risorgimento
install -d -o risorgimento -g risorgimento /opt/risorgimento
install -m 755 "$GAME" /opt/risorgimento/risorgimento-linux.run
cp "$GAME" /root/risorgimento-linux.run
runuser -u risorgimento -- /opt/risorgimento/risorgimento-linux.run --service --online --port 8123 >"$UNIT"
systemctl daemon-reload
systemctl enable --now risorgimento
sleep 3
api register '{"name":"Ada","email":"ada@test.invalid","password":"sample password 123"}' >/dev/null
api create '{"title":"Roma","region":11}' >/dev/null
same "before"
[ -e /opt/risorgimento/saves/italia.sqlite3 ] || die "the test has no old server"

# A version that starts, writes and stops: the worst kind.
cat >"$WORK/broken" <<'END'
#!/bin/bash
case "$*" in
    --version) echo "risorgimento broken" ;;
    *--service*) printf '[Service]\nUser=risorgimento\nWorkingDirectory=%s\nExecStart=%s --port 8123\n' "$3" "$0" ;;
    *) echo "I am broken"; echo damage >saves/italia.sqlite3; exit 1 ;;
esac
END
deploy broken-first "$WORK/broken" 1
sleep 2
same "a broken version leaves the old server as it was"
[ -e /opt/risorgimento/saves/italia.sqlite3 ] || die "the database did not go back"

deploy move "$GAME" 0
same "the database moved out of the software folder"
[ "$(port)" = 8123 ] || die "the port changed"
[ -e "$DATA/saves/italia.sqlite3" ] || die "no database in $DATA"
[ "$(ls -A /opt/risorgimento)" = risorgimento-linux.run ] || die "old files are left"
[ ! -e /root/risorgimento-linux.run ] || die "the uploaded file is left"
grep -q '^@done 8123' "$WORK/log" || die "no result for the program on the PC"
grep -q '^@password' "$WORK/log" || die "no warning about the first password"

deploy again "$GAME" 0
grep -q "newest version already" "$WORK/log" || die "the same version was installed twice"

deploy broken-later "$WORK/broken" 1
sleep 2
same "a broken update is taken back"
[ "$(cmp "$GAME" /opt/risorgimento/risorgimento-linux.run && echo same)" = same ] || die "the broken version stayed"

# The software can be deleted. The next deployment finds the database.
systemctl stop risorgimento
rm /opt/risorgimento/risorgimento-linux.run
deploy deleted "$GAME" 0
same "the software was deleted and installed again"

systemctl restart risorgimento
sleep 2
same "after a restart"

# The game was called Garibaldi before. This gives the server the names it had then.
WAS=/opt/garibaldi/Garibaldi-linux.run
as_garibaldi() {
    systemctl disable --now risorgimento 2>/dev/null
    id garibaldi >/dev/null 2>&1 || useradd --system --user-group --no-create-home garibaldi
    mv /opt/risorgimento /opt/garibaldi
    mv /opt/garibaldi/risorgimento-linux.run "$WAS"
    mv "$DATA" /var/lib/garibaldi
    chown -R garibaldi:garibaldi /var/lib/garibaldi
    sed 's#/risorgimento-linux.run#/Garibaldi-linux.run#; s#risorgimento#garibaldi#g' "$UNIT" >/etc/systemd/system/garibaldi.service
    rm "$UNIT"
    if [ -e /etc/caddy/Caddyfile ]; then sed -i 's#risorgimento-deploy.exe#Garibaldi-deploy.exe#' /etc/caddy/Caddyfile; fi
    systemctl daemon-reload
    systemctl enable --now garibaldi 2>/dev/null
}
renamed() {
    for there in /opt/garibaldi /var/lib/garibaldi /etc/systemd/system/garibaldi.service; do
        [ ! -e "$there" ] || die "$there is left"
    done
}

as_garibaldi
# It starts with its old name only.
mv "$WAS" /opt/real.run
cat >"$WAS" <<'END'
#!/bin/bash
case "$0 $*" in
    *--service*) printf '[Service]\nUser=risorgimento\nExecStart=%s --data "%s" --port 8123\n' "$0" "$3" ;;
    */opt/risorgimento/*) echo "I am broken"; exit 1 ;;
    *) exec /opt/real.run "$@" ;;
esac
END
chmod 755 "$WAS"
systemctl restart garibaldi
deploy broken-rename "$GAME" 1
sleep 2
SITE=http://127.0.0.1:8123
same "a new name that does not work is taken back"
systemctl is-active --quiet garibaldi || die "the old service does not run"
[ -x "$WAS" ] && [ -e /var/lib/garibaldi/saves/italia.sqlite3 ] && [ ! -e "$DATA" ] || die "the old folders are not back"
SITE=
mv /opt/real.run "$WAS"
systemctl restart garibaldi
# What the first version with the new name did: a second game beside the old one, without data.
mkdir -p "$DATA/saves"
echo "a second game" >"$DATA/saves/italia.sqlite3"
deploy rename "$GAME" 0
same "the game got its new name with everything in it"
renamed
[ "$(port)" = 8123 ] || die "the new name changed the port"
grep -qx "a second game" "$DATA"/found/beside-*/saves/italia.sqlite3 || die "the data of the second game are gone"
echo "Passed moving the database, updates, broken versions, deleted software, restarts and the new name."

echo "The keys of Firebase and Stripe"
node --input-type=module -e '
import {renameSync,writeFileSync} from "node:fs";
import {services,account} from "./tests/services.mjs";
const S=await services(),work=process.argv[1];
S.product("10Token",799);
writeFileSync(work+"/account",account);
writeFileSync(work+"/services",S.url);
// In one step, so that nobody reads a file that is only half there.
setInterval(()=>{
  writeFileSync(work+"/users.new",[...S.documents.keys()].join("\n"));
  renameSync(work+"/users.new",work+"/users");
},200);
' "$WORK" &
trap 'kill $(jobs -p)' EXIT
for _ in {1..50}; do
    [ ! -s "$WORK/services" ] || break
    sleep .1
done
THERE=$(cat "$WORK/services")
SETTINGS=$DATA/.env
printf '# mine\nIV_GOOGLE_URL=%s\nIV_STRIPE_URL=%s/stripe\nSTRIPE_WEBHOOK_SECRET=whsec_old' "$THERE" "$THERE" >"$SETTINGS"
chown risorgimento:risorgimento "$SETTINGS"

task "" 0 env
grep -q '^@done 8123' "$WORK/log" || die "no result for the program on the PC"
for name in IV_PUBLIC_URL FIREBASE_PRIVATE_KEY IV_ADMIN_EMAIL STRIPE_SECRET_KEY IV_WEATHER_URL; do
    [ "$(grep -c "^@env $name=\$" "$WORK/log")" = 1 ] || die "$name has no line of its own"
done
[ "$(grep '^STRIPE_WEBHOOK' "$SETTINGS")" = STRIPE_WEBHOOK_SECRET=whsec_old ] || die "a setting got lost"
cp "$SETTINGS" "$WORK/settings"
task "" 0 env
cmp "$SETTINGS" "$WORK/settings" || die "looking at the settings changes them"
[ "$(sed -nE 's/^@env ?//p' "$WORK/log")" = "$(cat "$SETTINGS")" ] || die "the PC gets other settings"
same "the settings as they are"

KEYS='PATH=elsewhere'
task "" 1 keys
said "these are no settings of the game"
KEYS='FIREBASE_KEY={"type":"service_account"}'
task "" 1 keys
said "FIREBASE_KEY misses a part"
said "STOPPED: that did not work, so the game goes on with the settings from before."
KEYS=STRIPE_SECRET_KEY=sk_live_sample
task "" 1 keys
said "A live key needs a site with HTTPS."
cmp "$SETTINGS" "$WORK/settings" || die "a wrong key changed the settings"
same "wrong keys change nothing"

# The way the key is in the JSON, with \n for every line end. Somebody wrote another one by hand,
# over many lines, and the new one takes the place of all of it.
KEYS="FIREBASE_PROJECT_ID=sample-project
FIREBASE_CLIENT_EMAIL=server@sample-project.test
FIREBASE_PRIVATE_KEY=$(sed -E 's/.*"private_key":"([^"]*)".*/\1/' "$WORK/account")
IV_ADMIN_EMAIL=boss@test.invalid"
perl -0pi -e 's/^FIREBASE_PRIVATE_KEY=$/FIREBASE_PRIVATE_KEY=-----BEGIN old\nIV_X=\n-----END old/m' "$SETTINGS"
task "" 0 keys
said "Firebase: the project sample-project answers."
grep -q '^@done 8123' "$WORK/log" || die "no result for the program on the PC"
! grep -q "PRIVATE KEY" "$WORK/log" || die "the key is on the screen"
[ "$(stat -c '%a %U' "$SETTINGS")" = "600 risorgimento" ] || die "others can read the keys"
! grep -qE '^(IV_X|-)' "$SETTINGS" || die "a part of the old key is left"
[ "$(grep -A 1 '^# The text after' "$SETTINGS" | cut -c 1-21)" = "$(printf '# The text after "pri\nFIREBASE_PRIVATE_KEY=')" ] ||
    die "the new key is in another place"
grep -q '^# mine$' "$SETTINGS" && grep -q '^STRIPE_WEBHOOK_SECRET=whsec_old$' "$SETTINGS" || die "other settings are gone"
# What does not get through at once goes out again after ten seconds.
for _ in {1..30}; do
    sleep .5
    if grep -q '^admin/' "$WORK/users" && [ "$(grep -c '^users/' "$WORK/users")" = 2 ]; then break; fi
done
grep -q '^admin/' "$WORK/users" && [ "$(grep -c '^users/' "$WORK/users")" = 2 ] || {
    cat "$WORK/users"
    journalctl -u risorgimento -n 20 --no-pager -o cat
    die "Firebase does not know the players"
}
same "the key of Firebase"
KEYS=IV_ADMIN_EMAIL=chief@test.invalid
task "" 0 keys
[ "$(grep -c IV_ADMIN_EMAIL "$SETTINGS")" = 1 ] && grep -q '^FIREBASE_PRIVATE_KEY=-' "$SETTINGS" || die "one setting replaced another"
same "one key alone"
KEYS=
printf '  ' | cat "$GAME" - >"$WORK/newest"
deploy with-keys "$WORK/newest" 0
grep -q '^FIREBASE_PRIVATE_KEY=-' "$SETTINGS" || die "an update lost the keys"
same "an update keeps the keys"
echo "Passed setting keys, wrong keys and an update with keys."
[ -n "$PEBBLE" ] || exit 0

echo "HTTPS, with Pebble in the place of Let's Encrypt"
IP=$(hostname -I | cut -d' ' -f1)
echo "$IP play.test.invalid" >>/etc/hosts
TRUSTED=/usr/local/share/ca-certificates
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=localhost -addext subjectAltName=DNS:localhost \
    -keyout "$WORK/pebble.key" -out "$TRUSTED/risorgimento-pebble.crt" 2>/dev/null
cat >"$WORK/pebble.json" <<END
{"pebble": {
    "listenAddress": "127.0.0.1:14000", "managementListenAddress": "127.0.0.1:15000",
    "certificate": "$TRUSTED/risorgimento-pebble.crt", "privateKey": "$WORK/pebble.key",
    "httpPort": 80, "tlsPort": 443,
    "profiles": {
        "default": {"description": "90 days", "validityPeriod": 7776000},
        "shortlived": {"description": "6 days", "validityPeriod": 518400}
    }
}}
END
PEBBLE_VA_NOSLEEP=1 "$PEBBLE" -config "$WORK/pebble.json" >"$WORK/pebble.log" 2>&1 &
sleep 2
curl -sk -o "$TRUSTED/risorgimento-test.crt" https://localhost:15000/roots/0 || die "Pebble does not answer"
update-ca-certificates >/dev/null
visit() { curl -s -o /dev/null -w '%{http_code} %{redirect_url}' "$1"; }

task no 1 https "$IP" "$IP"
said "@ports 80 443"
said "STOPPED: nothing was changed."
same "a closed firewall changes nothing"
task go 1 https gone.test.invalid "$IP"
said "gone.test.invalid"
said "STOPPED: that did not work, so the game runs again as it did before."
sleep 2
same "without a certificate the server is as it was"
[ "$(visit "http://$IP:8123/admin")" = "200 " ] || die "players cannot reach the game any more"

task go 0 https "$IP" "$IP"
grep -q "^@done 8123 https://$IP\$" "$WORK/log" || die "no result for the program on the PC"
SITE=https://$IP
api login '{"email":"ada@test.invalid","password":"sample password 123"}' >/dev/null
same "HTTPS for the IP"
KEYS=$'STRIPE_SECRET_KEY=sk_live_sample\nSTRIPE_WEBHOOK_SECRET='
task "" 0 keys
KEYS=
said "Stripe: real money, 1 products for tokens: 10Token"
grep -q "^@done 8123 https://$IP\$" "$WORK/log" || die "the keys changed the address"
grep -q '^STRIPE_WEBHOOK_SECRET=$' "$SETTINGS" || die "a setting cannot be made blank"
same "the key of Stripe"
[ "$(visit "http://$IP/admin")" = "308 https://$IP/admin" ] || die "http does not lead to https"
[ "$(visit "http://$IP:8123/admin")" = "000 " ] || die "the game is still open without HTTPS"

printf ' ' | cat "$GAME" - >"$WORK/newer"
deploy with-https "$WORK/newer" 0
same "an update keeps HTTPS"

task go 0 https play.test.invalid "$IP"
SITE=https://play.test.invalid
api login '{"email":"ada@test.invalid","password":"sample password 123"}' >/dev/null
same "HTTPS for a domain"
[ "$(visit "https://$IP/game?x=1")" = "302 $SITE/game?x=1" ] || die "the old address does not lead to the new one"
as_garibaldi
task go 0 https play.test.invalid "$IP"
same "the new name keeps the domain"
renamed
task go 1 https gone.test.invalid "$IP"
said "STOPPED: that did not work, so the game runs again as it did before."
sleep 2
same "a wrong domain leaves the one that works"

task go 0 http
SITE=
[ "$(port)" = 80 ] || die "plain HTTP is not on port 80"
api login '{"email":"ada@test.invalid","password":"sample password 123"}' >/dev/null
same "HTTPS is off again"
task go 1 http
said "HTTPS is not on."
echo "Passed turning HTTPS on for an IP and a domain, updates, failures and turning it off."
