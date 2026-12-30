#!/bin/bash
# Installs or updates the game on an Ubuntu or Debian server. risorgimento-deploy.exe sends this
# file and runs it as root. The two halves of the server never mix:
#   /opt/risorgimento       the software, replaced every time
#   /var/lib/risorgimento   the database, its copies, the test simulation and .env, never deleted
# A version that does not start is taken back, with the database as it was.
#
#   server.sh FOLDER [KEY] [TASK]   FOLDER is for temporary files. A game.run in it is installed
#                                   instead of the newest one from GitHub. KEY may sign in from
#                                   now on. The TASKs env and keys are in keys.sh, and any other
#                                   one than update in https.sh.
set -euo pipefail
export LC_ALL=C
# A lost connection must not stop the work half way.
trap '' HUP PIPE

WORK=$1
KEY=${2:-}
TASK=${3:-update}
APP=/opt/risorgimento
GAME=$APP/risorgimento-linux.run
DATA=/var/lib/risorgimento
UNIT=/etc/systemd/system/risorgimento.service
FROM=https://github.com/fudeel/italiaverse/releases/latest/download/risorgimento-linux.run
NOW=$(date -u +%Y-%m-%d-%H%M%S)
COPY=$DATA/before-deploy/$NOW

say() { printf '%s\n' "$@" || :; }
fail() {
    say "" "STOPPED: $*"
    exit 1
}
fetch() {
    if command -v curl >/dev/null; then
        curl -fsSL --retry 3 --connect-timeout 15 -o "$2" "$1"
    else
        wget -q -O "$2" "$1"
    fi
}
# The first line of what the game answers on this computer.
answer() {
    local line=
    { exec 3<>"/dev/tcp/127.0.0.1/$PORT"; } 2>/dev/null || return 1
    printf 'GET /admin HTTP/1.0\r\nHost: 127.0.0.1:%s\r\n\r\n' "$PORT" >&3
    read -r -t 5 line <&3 || :
    exec 3>&-
    [[ $line == HTTP/* ]]
}
used() { [ -n "$(ss -ltnH "sport = :$1")" ]; }
alive() { ! systemctl is-failed --quiet risorgimento && [ "$(systemctl show -p NRestarts --value risorgimento)" = 0 ]; }
# Another program on the port can answer too, so the port has to belong to the service.
ours() { [[ $(ss -ltnpH "sport = :$PORT") == *"pid=$(systemctl show -p MainPID --value risorgimento),"* ]]; }
# What a unit tells the game, apart from what every unit does.
options() {
    local words i
    OPTIONS=()
    read -ra words <<<"$(sed -n 's/^ExecStart=//p' "$1")"
    for ((i = 1; i < ${#words[@]}; i++)); do
        case ${words[i]} in
            --no-open) ;;
            --data) i=$((i + 1)) ;;
            *) OPTIONS+=("${words[i]}") ;;
        esac
    done
}
# The port among these options.
find_port() {
    local i
    PORT=8080
    for ((i = 0; i < ${#OPTIONS[@]}; i++)); do
        if [ "${OPTIONS[i]}" = --port ]; then PORT=${OPTIONS[i + 1]}; fi
    done
}
# Start the game with these options and wait until it answers on PORT.
launch() {
    runuser -u risorgimento -- "$GAME" --service --data "$DATA" "${OPTIONS[@]}" >"$UNIT"
    systemctl daemon-reload
    systemctl enable risorgimento 2>/dev/null
    RAN=1
    SINCE=$(date '+%Y-%m-%d %H:%M:%S')
    systemctl restart risorgimento
    for _ in {1..60}; do
        if answer || ! alive; then break; fi
        sleep .5
    done
    sleep 2
    answer
    alive
    ours
}
# The last lines, for the program on the PC.
finish() {
    if journalctl -u risorgimento --since "$SINCE" -o cat --no-pager | grep -q 'first password'; then say "@password"; fi
    say "@done $PORT $(sed -n 's/^IV_PUBLIC_URL=//p' "$DATA/.env" 2>/dev/null | tail -n 1 || :)"
}

# Every setting has its line in .env, also without a value, so that whoever opens the file sees
# what there is. This adds the ones that are missing and leaves the others as they are.
fields() {
    local line note= new=
    touch "$DATA/.env"
    while IFS= read -r line; do
        case $line in
            '#'*) note+=$line$'\n' ;;
            *=*)
                grep -qE "^[[:space:]]*${line%%=*}[[:space:]]*=" "$DATA/.env" || new+=$'\n'$note$line$'\n'
                note=
                ;;
        esac
    done <<'END'
# The address of the website with HTTPS. The numbers 2 to 4 of risorgimento-deploy.exe set it.
IV_PUBLIC_URL=
# FIREBASE: the project and the address of its service account.
FIREBASE_PROJECT_ID=risorgimento-app
FIREBASE_CLIENT_EMAIL=firebase-adminsdk-fbsvc@risorgimento-app.iam.gserviceaccount.com
# The text after "private_key": in the JSON file, from -----BEGIN to KEY-----\n
FIREBASE_PRIVATE_KEY=
# The email address of the administrator, whose user name is admin.
IV_ADMIN_EMAIL=
# STRIPE: the secret key, which begins with sk_live_ or sk_test_.
STRIPE_SECRET_KEY=
# Blank: the server makes its own webhook at Stripe. For one that you made, its whsec_ key.
STRIPE_WEBHOOK_SECRET=
# WEATHER: blank asks MET Norway.
IV_WEATHER_URL=
END
    if [ -n "$new" ]; then
        { sed -e '$a\' "$DATA/.env" && printf '%s' "$new"; } >"$WORK/fields"
        install -m 600 -o risorgimento -g risorgimento "$WORK/fields" "$DATA/.env"
    fi
}

# The user of the game, and what belongs to it.
user() {
    id risorgimento >/dev/null 2>&1 ||
        useradd --system --user-group --home-dir "$DATA" --no-create-home --shell /usr/sbin/nologin risorgimento
}
own() {
    chown -R risorgimento:risorgimento "$DATA"
    if [ -d "$DATA/before-deploy" ]; then chown -R root:root "$DATA/before-deploy"; fi
}

# The game was called Garibaldi until 29 December 2026, on the server as well. Give such an
# installation the new name, with everything in it. Without this the game would start beside
# the old one, with an empty database.
WAS_APP=/opt/garibaldi
WAS_DATA=/var/lib/garibaldi
WAS_UNIT=/etc/systemd/system/garibaldi.service
BESIDE=beside-$NOW
rename() {
    [ -e "$WAS_UNIT" ] || [ -e "$WAS_DATA" ] || return 0
    [ -s "$WAS_DATA/saves/italia.sqlite3" ] && [ -x "$WAS_APP/Garibaldi-linux.run" ] &&
        grep -qF -- "--data \"$WAS_DATA\"" "$WAS_UNIT" 2>/dev/null ||
        fail "the game is here under its old name, Garibaldi, but not in the usual folders. Nothing was changed."
    say "The game is here under its old name, Garibaldi. Giving it the new one"
    options "$WAS_UNIT"
    find_port
    cp -a "$WAS_UNIT" "$WORK/garibaldi.service"
    SINCE=today
    trap rename_back EXIT
    systemctl stop garibaldi
    # A game that was started beside the old one with the new name steps aside. Its data stay.
    systemctl disable --now risorgimento 2>/dev/null || :
    for there in "$APP" "$DATA" "$UNIT"; do
        if [ -e "$there" ]; then mv "$there" "$there.$BESIDE"; fi
    done
    user
    mv "$WAS_DATA" "$DATA"
    own
    mv "$WAS_APP" "$APP"
    mv "$APP/Garibaldi-linux.run" "$GAME"
    launch
    trap - EXIT
    systemctl disable garibaldi 2>/dev/null || :
    rm -f "$WAS_UNIT"
    systemctl daemon-reload
    if [ -e "$DATA.$BESIDE" ]; then
        mkdir -p "$DATA/found"
        mv "$DATA.$BESIDE" "$DATA/found/$BESIDE"
        say "Kept the data of a second game, which was beside it, in $DATA/found/$BESIDE"
    fi
    rm -rf "$APP.$BESIDE" "$UNIT.$BESIDE"
    say "Moved the database and its copies from $WAS_DATA to $DATA"
}
rename_back() {
    trap - EXIT
    set +e
    say "" "It did not start under the new name. These are its last words:"
    journalctl -u risorgimento --since "$SINCE" -n 15 --no-pager -o cat
    systemctl disable --now risorgimento 2>/dev/null
    if [ ! -e "$WAS_APP" ]; then
        rm -f "$UNIT"
        mv "$APP" "$WAS_APP"
        if [ -e "$WAS_APP/${GAME##*/}" ]; then mv "$WAS_APP/${GAME##*/}" "$WAS_APP/Garibaldi-linux.run"; fi
    fi
    if [ ! -e "$WAS_DATA" ]; then mv "$DATA" "$WAS_DATA"; fi
    chown -R garibaldi:garibaldi "$WAS_DATA"
    if [ -d "$WAS_DATA/before-deploy" ]; then chown -R root:root "$WAS_DATA/before-deploy"; fi
    for there in "$APP" "$DATA" "$UNIT"; do
        if [ -e "$there.$BESIDE" ] && [ ! -e "$there" ]; then mv "$there.$BESIDE" "$there"; fi
    done
    cp -a "$WORK/garibaldi.service" "$WAS_UNIT"
    systemctl daemon-reload
    systemctl enable garibaldi 2>/dev/null
    systemctl start garibaldi
    say "" "STOPPED: the game runs again under its old name, with all its data."
    exit 1
}

[ "$(id -u)" = 0 ] || fail "sign in as root."
[ "$(uname -m)" = x86_64 ] || fail "the game needs a 64-bit Intel or AMD server, and this one is $(uname -m)."
command -v systemctl >/dev/null || fail "this server has no systemd. Use Ubuntu or Debian."
[ "$(df -Pm /opt | awk 'NR==2 {print $4}')" -ge 300 ] || fail "less than 300 MB of disk space is free."
exec 9>/run/risorgimento-deploy.lock
flock -n 9 || fail "another deployment is running."

if [[ $KEY =~ ^ssh-ed25519\ [A-Za-z0-9+/=]+\ risorgimento-deploy$ ]]; then
    install -d -m 700 /root/.ssh
    touch /root/.ssh/authorized_keys
    chmod 600 /root/.ssh/authorized_keys
    if ! grep -qF "$KEY" /root/.ssh/authorized_keys; then
        printf '\n%s\n' "$KEY" >>/root/.ssh/authorized_keys
        say "This PC can deploy without the password from now on."
    fi
fi

if [ "$TASK" != update ]; then
    rename
    script=https
    if [ "$TASK" = keys ] || [ "$TASK" = env ]; then script=keys; fi
    . "$(dirname "$0")/$script.sh"
    exit 0
fi

# Everything that can go wrong with the new version comes before the game stops.
if [ ! -s "$WORK/game.run" ]; then
    say "Getting the newest version from GitHub"
    for try in 1 2 3; do
        # A version published this very moment can give two files that do not match.
        [ "$try" = 1 ] || sleep 15
        fetch "$FROM.sha256" "$WORK/sum" && fetch "$FROM" "$WORK/game.run" &&
            [ "$(cut -d' ' -f1 "$WORK/sum")" = "$(sha256sum "$WORK/game.run" | cut -d' ' -f1)" ] && break
        [ "$try" != 3 ] || fail "the newest version could not be downloaded. Nothing was changed."
    done
fi
rename
if [ -d "$DATA/saves" ] && cmp -s "$WORK/game.run" "$GAME" && systemctl is-active --quiet risorgimento &&
    grep -qF -- "--data \"$DATA\"" "$UNIT"; then
    PORT=$(sed -n 's/^ExecStart=.*--port \([0-9]*\).*/\1/p' "$UNIT")
    say "The server has the newest version already: $("$GAME" --version)"
    say "@done ${PORT:-8080} $(sed -n 's/^IV_PUBLIC_URL=//p' "$DATA/.env" 2>/dev/null || :)"
    exit 0
fi
user
install -d -m 755 -o root -g root "$APP"
install -d -m 700 -o risorgimento -g risorgimento "$DATA"
install -d -m 700 -o root -g root "$DATA/before-deploy"
install -m 755 "$WORK/game.run" "$APP/incoming.run"
VERSION=$(runuser -u risorgimento -- "$APP/incoming.run" --version 2>/dev/null) || {
    rm -f "$APP/incoming.run"
    fail "the new version does not run on this server. Nothing was changed."
}
say "Installing $VERSION"

# An earlier installation tells the port and the other options, and where its database is.
OPTIONS=()
HOMES=("$APP" /root)
if [ -e "$UNIT" ]; then
    grep -q '^ExecStart=.*risorgimento' "$UNIT" || fail "$UNIT belongs to something else."
    options "$UNIT"
    HOMES=("$(sed -n 's/^WorkingDirectory=//p' "$UNIT")" "${HOMES[@]}")
fi
# Copies of the game that somebody started by hand.
BY_HAND=()
for process in /proc/[0-9]*; do
    file=$(readlink "$process/exe" 2>/dev/null) || continue
    [[ ${file##*/} == risorgimento* || ${file##*/} == Garibaldi* ]] || continue
    grep -q risorgimento.service "$process/cgroup" 2>/dev/null && continue
    BY_HAND+=("${process#/proc/}")
    HOMES+=("$(dirname "$file")")
done

# From here to the check, any failure brings the old version back.
MOVED=
RAN=
SINCE=today
OLD_UNIT=
[ ! -e "$UNIT" ] || OLD_UNIT=$(cat "$UNIT")
back() {
    trap - EXIT
    set +e
    if [ -n "$RAN" ]; then
        say "" "The new version did not start. These are its last words:"
        journalctl -u risorgimento --since "$SINCE" -n 15 --no-pager -o cat
    fi
    systemctl stop risorgimento 2>/dev/null
    rm -f "$APP/incoming.run"
    if [ -e "$APP/previous.run" ]; then mv -f "$APP/previous.run" "$GAME"; fi
    # The new version may have changed the database. The copy goes in whole or not at all.
    if [ -n "$RAN" ] && [ -d "$COPY" ] && cp -a "$COPY" "$DATA/saves/back"; then
        rm -f "$DATA"/saves/italia.sqlite3*
        find "$DATA/saves/back" -type f -exec mv -f -t "$DATA/saves" {} +
        rmdir "$DATA/saves/back"
        chown -R risorgimento:risorgimento "$DATA/saves"
    fi
    if [ -n "$MOVED" ] && [ -d "$DATA/saves" ]; then mv "$DATA/saves" "$MOVED/saves"; fi
    if [ -n "$OLD_UNIT" ]; then
        printf '%s\n' "$OLD_UNIT" >"$UNIT"
        systemctl daemon-reload
        systemctl start risorgimento
        say "" "STOPPED: the version from before is running again, with all its data."
    else
        systemctl disable risorgimento 2>/dev/null
        rm -f "$UNIT"
        systemctl daemon-reload
        say "" "STOPPED: nothing was installed. All data is still there."
    fi
    exit 1
}
trap back EXIT
if [ -n "$OLD_UNIT" ]; then systemctl stop risorgimento; fi
for id in "${BY_HAND[@]}"; do
    say "Stopping the game that was started by hand"
    kill "$id" 2>/dev/null || :
    for _ in {1..50}; do
        [ -e "/proc/$id" ] || break
        sleep .1
    done
done

# The database of the service is the real one, and without a service the one used last. Any
# others are kept as well.
newest() { stat -c %Y "$1"/saves/italia.sqlite3* | sort -n | tail -n 1; }
FROM_HOME=
if [ -e "$DATA/saves/italia.sqlite3" ]; then
    :
elif [ -n "$OLD_UNIT" ] && [ -e "${HOMES[0]}/saves/italia.sqlite3" ]; then
    FROM_HOME=${HOMES[0]}
else
    for home in "${HOMES[@]}"; do
        [ -e "$home/saves/italia.sqlite3" ] || continue
        if [ -z "$FROM_HOME" ] || [ "$(newest "$home")" -gt "$(newest "$FROM_HOME")" ]; then FROM_HOME=$home; fi
    done
fi
SAVES=${FROM_HOME:-$DATA}/saves
if [ -e "$SAVES/italia.sqlite3" ]; then
    mkdir "$COPY"
    find "$SAVES" -maxdepth 1 -type f ! -name 'local-host.*' -exec cp -a -t "$COPY" {} +
    say "Saved a copy of the database in $COPY"
fi
if [ -n "$FROM_HOME" ]; then
    # In two steps, so that a half-moved database never passes for a whole one.
    if [ -e "$DATA/moving" ]; then
        mkdir -p "$DATA/found"
        mv "$DATA/moving" "$DATA/found/$NOW-moving"
    fi
    mv "$SAVES" "$DATA/moving"
    mv "$DATA/moving" "$DATA/saves"
    MOVED=$FROM_HOME
    say "Moved the database from $SAVES to $DATA/saves"
    if [ -e "$FROM_HOME/data/prices.json" ]; then cp -a "$FROM_HOME/data" "$DATA/"; fi
    if grep -qE '^(IV|STRIPE|FIREBASE)_' "$FROM_HOME/.env" 2>/dev/null; then cp -a "$FROM_HOME/.env" "$DATA/"; fi
fi
own

if [ -e "$GAME" ]; then mv -f "$GAME" "$APP/previous.run"; fi
mv -f "$APP/incoming.run" "$GAME"
chown root:root "$APP"
if [ -z "$OLD_UNIT" ]; then
    PORT=80
    if used 80; then PORT=8080; fi
    OPTIONS=(--online --port "$PORT")
fi
find_port
launch
trap - EXIT

# The new version runs. Now the old software can go.
if command -v ufw >/dev/null && [[ $(ufw status) == *"Status: active"* ]]; then ufw allow "$PORT/tcp" >/dev/null; fi
for home in "${HOMES[@]}"; do
    [ "$home" != "$DATA" ] || continue
    if [ -e "$home/saves/italia.sqlite3" ]; then
        mkdir -p "$DATA/found/$NOW"
        mv "$home/saves" "$DATA/found/$NOW/$(basename "$home")"
        say "Kept another database from $home in $DATA/found/$NOW"
    fi
    [ "$home" = "$APP" ] || rm -f "$home/risorgimento-linux.run"
done
rm -f "$APP/previous.run" /root/risorgimento-install.sh
if [ -n "$MOVED" ] && [ -e "$DATA/.env" ] && [ "$MOVED" != "$DATA" ]; then rm -f "$MOVED/.env"; fi
find "$DATA/before-deploy" -mindepth 1 -maxdepth 1 -type d | sort | head -n -10 | xargs -r -d '\n' rm -r
fields
say "Removed the old software"
say "$VERSION is running and starts with the server"
finish
