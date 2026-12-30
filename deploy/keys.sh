# Shows and replaces .env, the one file with the settings and keys of the game. server.sh runs this
# file, with its functions and its lock, for the tasks env and keys.
#
# The task env sends .env to the program on the PC, in lines that begin with @env. For the task
# keys the new .env comes in the file keys of the folder for temporary files, never on a command
# line, where other programs of the server could read it. The game tries it before it restarts,
# and when a key does not work everything goes back to how it was.
SETTINGS=$DATA/.env

[ -s "$DATA/saves/italia.sqlite3" ] && grep -qF -- "--data \"$DATA\"" "$UNIT" 2>/dev/null ||
    fail "the game is not on this server yet. Install it first, with 1 in the menu."
[[ $("$GAME" --help) == *--check* ]] ||
    fail "the game on this server is older than its keys. Update it first, with 1 in the menu."
options "$UNIT"
find_port
SINCE=today

if [ "$TASK" = env ]; then
    fields
    # The second part ends the last line, if it has no end.
    sed -e 's/^/@env /' -e '$a\' "$SETTINGS"
    say "@done $PORT"
    exit 0
fi

SETTING='(IV|FIREBASE|STRIPE)_[A-Z_]+'
[ -s "$WORK/keys" ] && ! grep -qvE "^(#[^[:cntrl:]]*|$SETTING=[^[:cntrl:]]*)?\$" "$WORK/keys" ||
    fail "these are no settings of the game. Nothing was changed."

RAN=
if [ -e "$SETTINGS" ]; then cp -a "$SETTINGS" "$WORK/before"; fi
back() {
    trap - EXIT
    set +e
    if [ -n "$RAN" ]; then journalctl -u risorgimento --since "$SINCE" -n 8 --no-pager -o cat; fi
    rm -f "$SETTINGS"
    if [ -e "$WORK/before" ]; then cp -a "$WORK/before" "$SETTINGS"; fi
    if [ -n "$RAN" ]; then systemctl restart risorgimento; fi
    say "" "STOPPED: that did not work, so the game goes on with the settings from before."
    exit 1
}
trap back EXIT

# Each new value takes the place of the old one. A setting that the new file does not name stays as
# it is, such as the address of the website. A value written by hand can go over many lines.
touch "$SETTINGS"
awk -v new="$WORK/keys" '
    function name_of(line) {
        sub(/^[ \t]*/, "", line)
        sub(/[ \t]*=.*/, "", line)
        return line
    }
    BEGIN {
        while ((getline line < new) > 0)
            if (line ~ /^[A-Z_]+=/) { value[name_of(line)] = line; order[++n] = name_of(line) }
    }
    end != "" { if (index($0, end)) end = ""; next }
    /^[ \t]*[A-Z_]+[ \t]*=/ && (name_of($0) in value) {
        name = name_of($0)
        if (!(name in done)) print value[name]
        done[name] = 1
        if ($0 ~ /=[ \t]*[{]/) end = "}"
        if ($0 ~ /=[ \t"]*-----BEGIN/) end = "-----END"
        if (end != "" && index($0, end)) end = ""
        next
    }
    { print }
    END { for (i = 1; i <= n; i++) if (!(order[i] in done)) { print value[order[i]]; done[order[i]] = 1 } }
' "$SETTINGS" >"$WORK/env"
install -m 600 -o risorgimento -g risorgimento "$WORK/env" "$SETTINGS"
fields
say "Trying the keys"
runuser -u risorgimento -- "$GAME" --data "$DATA" "${OPTIONS[@]}" --check 2>&1 |
    sed '/^$/d; /^thread .* panicked at/d; /^note: run with/d'
say "Restarting the game with them"
launch
trap - EXIT

# What is still missing in the consoles of Google and Stripe is in the log a moment later.
heard() { journalctl -u risorgimento --since "$SINCE" -o cat --no-pager; }
if grep -qE '^FIREBASE_(PRIVATE_)?KEY=.' "$SETTINGS"; then
    for _ in {1..30}; do
        if [[ $(heard) == *"Firebase connected"* ]]; then break; fi
        sleep .5
    done
    sleep 2
fi
heard | grep -A 1 '^Google does not know' || :
heard | grep -E '^(Stripe|Firebase) (refuse|do)' || :
say "The settings and keys are in $SETTINGS, which only the game and root can read"
finish
