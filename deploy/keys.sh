# Puts the keys of Firebase and Stripe into the settings of the game. server.sh runs this file,
# with its functions and its lock, for the task keys.
#
# The lines NAME=VALUE come in the file keys of the folder for temporary files, never on a command
# line, where other programs of the server could read them. The game tries them before it
# restarts, and with a key that does not work everything goes back to how it was.
SETTINGS=$DATA/.env

[ -s "$DATA/saves/italia.sqlite3" ] && grep -qF -- "--data \"$DATA\"" "$UNIT" 2>/dev/null ||
    fail "the game is not on this server yet. Install it first, with 1 in the menu."
[[ $("$GAME" --help) == *--check* ]] ||
    fail "the game on this server is older than its keys. Update it first, with 1 in the menu."
[ -s "$WORK/keys" ] && ! grep -qvE '^(FIREBASE_KEY|STRIPE_SECRET_KEY|IV_ADMIN_EMAIL)=[^[:cntrl:]]+$' "$WORK/keys" ||
    fail "these are no keys for the game. Nothing was changed."
options "$UNIT"
find_port

RAN=
SINCE=today
if [ -e "$SETTINGS" ]; then cp -a "$SETTINGS" "$WORK/before"; fi
back() {
    trap - EXIT
    set +e
    if [ -n "$RAN" ]; then journalctl -u risorgimento --since "$SINCE" -n 8 --no-pager -o cat; fi
    rm -f "$SETTINGS"
    if [ -e "$WORK/before" ]; then cp -a "$WORK/before" "$SETTINGS"; fi
    if [ -n "$RAN" ]; then systemctl restart risorgimento; fi
    say "" "STOPPED: that did not work, so the game goes on with the keys from before."
    exit 1
}
trap back EXIT

names=$(sed 's/=.*//' "$WORK/keys" | paste -sd '|')
# The game sets up its own webhook at Stripe. One that was made by hand belongs to the old key.
if [[ $names == *STRIPE* ]]; then names+="|STRIPE_WEBHOOK_SECRET"; fi
touch "$SETTINGS"
{
    # The second part ends the last line, if it has no end.
    sed -E -e "/^[[:space:]]*($names)[[:space:]]*=/d" -e '$a\' "$SETTINGS"
    cat "$WORK/keys"
} >"$WORK/env"
install -m 600 -o risorgimento -g risorgimento "$WORK/env" "$SETTINGS"
say "Trying the keys"
runuser -u risorgimento -- "$GAME" --data "$DATA" "${OPTIONS[@]}" --check 2>&1 |
    sed '/^$/d; /^thread .* panicked at/d; /^note: run with/d'
say "Restarting the game with them"
launch
trap - EXIT

# What is still missing in the consoles of Google and Stripe is in the log a moment later.
heard() { journalctl -u risorgimento --since "$SINCE" -o cat --no-pager; }
if grep -q '^FIREBASE_KEY=.' "$SETTINGS"; then
    for _ in {1..30}; do
        if [[ $(heard) == *"Firebase connected"* ]]; then break; fi
        sleep .5
    done
    sleep 2
fi
heard | grep -A 1 '^Google does not know' || :
heard | grep -E '^(Stripe|Firebase) (refuse|do)' || :
say "The keys are in $SETTINGS, which only the game and root can read"
finish
