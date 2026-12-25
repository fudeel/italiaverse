#!/bin/bash
# Installs, updates, breaks and repairs a server with deploy/server.sh, and checks after each
# step that the database is the same one. It changes the whole computer, so it runs only where
# that is wanted: on the test machines of GitHub, or with IV_TEST_SERVER=yes on one to throw away.
#
#   sudo CI=true tests/deploy.sh Garibaldi-linux.run
set -euo pipefail
[ "${CI:-}" = true ] || [ "${IV_TEST_SERVER:-}" = yes ] || {
    echo "This test installs a server on this computer. Read its first lines."
    exit 1
}
cd "$(dirname "$0")/.."
GAME=$(realpath "$1")
WORK=$(mktemp -d)
DATA=/var/lib/garibaldi
UNIT=/etc/systemd/system/garibaldi.service
for there in /opt/garibaldi "$DATA" "$UNIT"; do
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
port() { sed -n 's/^ExecStart=.*--port \([0-9]*\).*/\1/p' "$UNIT"; }
api() {
    curl -s -b "$WORK/cookie" -c "$WORK/cookie" -H 'Content-Type: application/json' ${2:+-d "$2"} \
        "http://127.0.0.1:$(port)/api/$1"
}
# The account and the game made at the start are still there, and the old session still works.
same() {
    [[ $(api games) == *'"title":"Roma"'* ]] || die "$1: the game is gone"
    [[ $(api session) == *'"name":"Ada"'* ]] || die "$1: the account is gone"
    echo "ok $1"
}

echo "A server as it was before the database had a folder of its own"
useradd --system --user-group --no-create-home garibaldi
install -d -o garibaldi -g garibaldi /opt/garibaldi
install -m 755 "$GAME" /opt/garibaldi/Garibaldi-linux.run
cp "$GAME" /root/Garibaldi-linux.run
runuser -u garibaldi -- /opt/garibaldi/Garibaldi-linux.run --service --online --port 8123 >"$UNIT"
systemctl daemon-reload
systemctl enable --now garibaldi
sleep 3
api register '{"name":"Ada","email":"ada@test.invalid","password":"sample password 123"}' >/dev/null
api create '{"title":"Roma","region":11}' >/dev/null
same "before"
[ -e /opt/garibaldi/saves/italia.sqlite3 ] || die "the test has no old server"

# A version that starts, writes and stops: the worst kind.
cat >"$WORK/broken" <<'END'
#!/bin/bash
case "$*" in
    --version) echo "Garibaldi broken" ;;
    *--service*) printf '[Service]\nUser=garibaldi\nWorkingDirectory=%s\nExecStart=%s --port 8123\n' "$3" "$0" ;;
    *) echo "I am broken"; echo damage >saves/italia.sqlite3; exit 1 ;;
esac
END
deploy broken-first "$WORK/broken" 1
sleep 2
same "a broken version leaves the old server as it was"
[ -e /opt/garibaldi/saves/italia.sqlite3 ] || die "the database did not go back"

deploy move "$GAME" 0
same "the database moved out of the software folder"
[ "$(port)" = 8123 ] || die "the port changed"
[ -e "$DATA/saves/italia.sqlite3" ] || die "no database in $DATA"
[ "$(ls -A /opt/garibaldi)" = Garibaldi-linux.run ] || die "old files are left"
[ ! -e /root/Garibaldi-linux.run ] || die "the uploaded file is left"
grep -q '^@done 8123' "$WORK/log" || die "no result for the program on the PC"
grep -q '^@password' "$WORK/log" || die "no warning about the first password"

deploy again "$GAME" 0
grep -q "newest version already" "$WORK/log" || die "the same version was installed twice"

deploy broken-later "$WORK/broken" 1
sleep 2
same "a broken update is taken back"
[ "$(cmp "$GAME" /opt/garibaldi/Garibaldi-linux.run && echo same)" = same ] || die "the broken version stayed"

# The software can be deleted. The next deployment finds the database.
systemctl stop garibaldi
rm /opt/garibaldi/Garibaldi-linux.run
deploy deleted "$GAME" 0
same "the software was deleted and installed again"

systemctl restart garibaldi
sleep 2
same "after a restart"
echo "Passed moving the database, updates, broken versions, deleted software and restarts."
