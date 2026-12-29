# Turns HTTPS on for the game, moves it to another address, or turns it off. server.sh runs
# this file, with its functions and its lock, for two tasks:
#
#   https NAME IP   Players use https://NAME from now on. NAME is a domain, or IP itself.
#   http            Players use plain HTTP again.
#
# With HTTPS the game listens only on this computer. Caddy stands in front of it, gets the
# certificate from Let's Encrypt and renews it. If the certificate does not come, everything
# goes back to how it was.
NAME=${4:-}
IP=${5:-}
CADDYFILE=/etc/caddy/Caddyfile
MARK="# Written by risorgimento-deploy.exe, which replaces this file."
WAS_MARK="# Written by Garibaldi-deploy.exe, which replaces this file."

[ -s "$DATA/saves/italia.sqlite3" ] && grep -qF -- "--data \"$DATA\"" "$UNIT" 2>/dev/null ||
    fail "the game is not on this server yet. Install it first, with 1 in the menu."

# A Caddyfile with other websites stays as it is. The one of the package, one from an earlier
# run and one written by hand after the README can be replaced.
if [ -s "$CADDYFILE" ] && ! grep -qxF -e "$MARK" -e "$WAS_MARK" "$CADDYFILE"; then
    text=$(sed 's/#.*//' "$CADDYFILE" | tr -s '[:space:]' ' ')
    package='^ ?:80 \{ root \* /usr/share/caddy file_server \} ?$'
    tls='(tls \{ issuer acme \{ profile shortlived \} \} )?'
    by_hand="^ ?(\{ default_sni [^ ]+ \} )?[^ ]+ \{ ${tls}reverse_proxy (127\.0\.0\.1|localhost):[0-9]+ \} ?\$"
    [[ $text =~ $package || $text =~ $by_hand ]] ||
        fail "$CADDYFILE on the server has other settings in it, and this would delete them. Nothing was changed."
fi
for port in 80 443; do
    owner=$(ss -ltnpH "sport = :$port" | sed -n 's/.*users:(("\([^"]*\)".*/\1/p' | head -n 1)
    case $owner in
        "" | caddy | risorgimento*) ;;
        *) fail "the program $owner uses port $port on the server, and HTTPS needs it. Nothing was changed." ;;
    esac
done
CURRENT=$(sed -n 's/^IV_PUBLIC_URL=//p' "$DATA/.env" 2>/dev/null | tail -n 1 || :)
options "$UNIT"
if [ "$TASK" = http ] && [ -z "$CURRENT" ] && [[ " ${OPTIONS[*]} " == *" --online "* ]]; then fail "HTTPS is not on."; fi
# The options without the ones that say where to listen.
KEPT=()
INSIDE=
for ((i = 0; i < ${#OPTIONS[@]}; i++)); do
    case ${OPTIONS[i]} in
        --online) ;;
        --port)
            i=$((i + 1))
            INSIDE=${OPTIONS[i]}
            ;;
        *) KEPT+=("${OPTIONS[i]}") ;;
    esac
done
if command -v ufw >/dev/null && [[ $(ufw status) == *"Status: active"* ]]; then
    for port in 80 443; do ufw allow "$port/tcp" >/dev/null; done
fi

if [ "$TASK" = https ]; then
    # Let's Encrypt goes to the IPv6 address of a name first, if it has one.
    for there in $(getent -A ahostsv6 "$NAME" 2>/dev/null | awk '$1 !~ /^::/ {print $1}' | sort -u); do
        [[ $(ip -6 -o addr show scope global) == *" $there/"* ]] ||
            fail "$NAME also has a DNS record of type AAAA with the address $there, which is not this server." \
                "Delete that record where you bought the domain, and try again in an hour. Nothing was changed."
    done
    # Only a computer outside can tell whether the firewall of the provider lets players in.
    say "@ports 80 443"
    read -r -t 90 word || word=
    [ "$word" = go ] || fail "nothing was changed."

    # Older versions get no certificate for an IP.
    have=$(caddy version 2>/dev/null | cut -d' ' -f1 || :)
    if ! command -v curl >/dev/null || [ "$(printf '%s\n' v2.11 "$have" | sort -V | head -n 1)" != v2.11 ]; then
        say "Installing Caddy, the program that gets the certificate and renews it"
        (
            export DEBIAN_FRONTEND=noninteractive NEEDRESTART_SUSPEND=1
            keys=/usr/share/keyrings/caddy-stable-archive-keyring.gpg
            list=/etc/apt/sources.list.d/caddy-stable.list
            get() { apt-get -q -y -o DPkg::Lock::Timeout=180 -o Dpkg::Options::=--force-confold install "$@"; }
            apt-get -q -o DPkg::Lock::Timeout=180 update && get curl gpg ca-certificates &&
                curl -fsSL --retry 3 https://dl.cloudsmith.io/public/caddy/stable/gpg.key | gpg --dearmor >"$WORK/keys" &&
                curl -fsSL --retry 3 -o "$WORK/list" https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt &&
                cp "$WORK/keys" "$keys" && cp "$WORK/list" "$list" && chmod 644 "$keys" "$list" &&
                apt-get -q -o DPkg::Lock::Timeout=180 update && get caddy
        ) </dev/null >"$WORK/apt" 2>&1 || {
            tail -n 8 "$WORK/apt"
            fail "Caddy could not be installed. The game was not touched."
        }
    fi

    # Behind Caddy the game keeps its port, unless Caddy needs that one.
    PORT=${INSIDE:-8080}
    if [ "$PORT" = 80 ] || [ "$PORT" = 443 ]; then
        for PORT in {8080..8099}; do
            if ! used "$PORT"; then break; fi
        done
    fi
    # Browsers name no server when the address is an IP, so default_sni says which certificate they
    # get. Let's Encrypt has certificates for an IP only in the profile for a few days.
    site_of_ip() {
        printf '%s {\n    tls {\n        issuer acme {\n            profile shortlived\n        }\n    }\n    %s\n}\n' "$IP" "$1"
    }
    {
        echo "$MARK"
        printf '{\n    default_sni %s\n' "$IP"
        # Only for tests: a certificate authority other than Let's Encrypt.
        if [ -n "${IV_ACME_CA:-}" ]; then printf '    acme_ca %s\n' "$IV_ACME_CA"; fi
        printf '}\n'
        if [ "$NAME" = "$IP" ]; then
            site_of_ip "reverse_proxy 127.0.0.1:$PORT"
        else
            printf '%s {\n    reverse_proxy 127.0.0.1:%s\n}\n' "$NAME" "$PORT"
            # Links to the address from before lead to the new one.
            printf 'http:// {\n    redir https://%s{uri}\n}\n' "$NAME"
            if grep -qxF "$IP {" "$CADDYFILE" 2>/dev/null; then site_of_ip "redir https://$NAME{uri}"; fi
        fi
    } >"$WORK/Caddyfile"
    caddy adapt --config "$WORK/Caddyfile" --adapter caddyfile >/dev/null 2>"$WORK/adapt" || {
        cat "$WORK/adapt"
        fail "Caddy does not accept its new settings. Nothing was changed."
    }
fi

# From here on, any failure puts the files and the two programs back as they were.
RAN=
SINCE=$(date '+%Y-%m-%d %H:%M:%S')
CADDY_RAN=
if systemctl is-active --quiet caddy; then CADDY_RAN=1; fi
# What Caddy wrote since it started with the new settings.
STARTED=
CADDY_FAILED=
words() { [ -z "$STARTED" ] || journalctl "_SYSTEMD_INVOCATION_ID=$STARTED" -o cat --no-pager; }
mkdir "$WORK/before"
for file in "$UNIT" "$DATA/.env" "$CADDYFILE"; do
    if [ -e "$file" ]; then cp -a "$file" "$WORK/before/"; fi
done
back() {
    trap - EXIT
    set +e
    words >"$WORK/caddy"
    systemctl stop caddy risorgimento 2>/dev/null
    rm -f "$DATA/.env"
    for file in "$UNIT" "$DATA/.env" "$CADDYFILE"; do
        [ ! -e "$WORK/before/${file##*/}" ] || cp -a "$WORK/before/${file##*/}" "$file"
    done
    systemctl daemon-reload
    systemctl start risorgimento
    if [ -n "$CADDY_RAN" ]; then systemctl start caddy; else systemctl disable caddy 2>/dev/null; fi
    errors=$(sed -n '/"level":"error"/s/.*"error":"\(\([^"\\]\|\\.\)*\)".*/\1/p' "$WORK/caddy" |
        sed 's/.*authorization failed: //; s/ (ca=[^ ]*)$//; s/\\"/"/g' | sort -u | tail -n 4)
    if [ -n "$errors" ]; then
        say "" "What Let's Encrypt and Caddy said:" "$errors"
    else
        journalctl -u risorgimento --since "$SINCE" -n 8 --no-pager -o cat
    fi
    say "" "STOPPED: that did not work, so the game runs again as it did before."
    exit 1
}
trap back EXIT

# Put the public address into .env, or take it out, and leave the other settings there.
address() {
    touch "$DATA/.env"
    # The second part ends the last line, if it has no end.
    sed -e '/^[[:space:]]*IV_PUBLIC_URL[[:space:]]*=/d' -e '$a\' "$DATA/.env" >"$WORK/env"
    if [ -n "$1" ]; then printf 'IV_PUBLIC_URL=%s\n' "$1" >>"$WORK/env"; fi
    install -m 600 -o risorgimento -g risorgimento "$WORK/env" "$DATA/.env"
}

if [ "$TASK" = http ]; then
    systemctl disable --now caddy 2>/dev/null || :
    address ""
    PORT=80
    if used 80; then PORT=8080; fi
    OPTIONS=(--online --port "$PORT" "${KEPT[@]}")
    launch
    trap - EXIT
    say "HTTPS is off"
    finish
    exit 0
fi

say "Moving the game behind HTTPS. It is away for a moment"
systemctl stop caddy 2>/dev/null || :
address "https://$NAME"
OPTIONS=(--port "$PORT" "${KEPT[@]}")
launch
cat "$WORK/Caddyfile" >"$CADDYFILE"
systemctl enable caddy 2>/dev/null
systemctl restart caddy || CADDY_FAILED=1
STARTED=$(systemctl show -p InvocationID --value caddy)
[ -z "$CADDY_FAILED" ]
say "Getting the certificate for $NAME"
READY=
for _ in {1..60}; do
    # The same visit as a browser makes, with a full check of the certificate.
    if curl -fsS -o /dev/null --max-time 10 --noproxy "$NAME" --connect-to "::127.0.0.1:443" "https://$NAME/admin" 2>/dev/null; then
        READY=1
        break
    fi
    if [[ $(words) == *'"will retry"'* ]]; then break; fi
    sleep 1
done
[ -n "$READY" ]
trap - EXIT
say "The certificate is there, and the server renews it by itself"
finish
