#!/bin/bash
# Runs tests/deploy.sh on an Ubuntu server of its own, in a container with systemd. This computer
# stays as it is, and ports 80 and 443 are free there whatever runs here. It needs Docker.
#
#   tests/server.sh risorgimento-linux.run [PEBBLE]      as for tests/deploy.sh
set -euo pipefail
GAME=$(realpath "$1")
PEBBLE=${2:+$(realpath "$2")}
cd "$(dirname "$0")/.."
docker build --quiet --tag risorgimento-test-server - <<'END'
FROM ubuntu:24.04
RUN apt-get -q update && DEBIAN_FRONTEND=noninteractive apt-get -q -y --no-install-recommends install \
    systemd systemd-sysv dbus iproute2 curl gpg ca-certificates openssl procps nodejs
STOPSIGNAL SIGRTMIN+3
CMD ["/sbin/init"]
END
SERVER=$(docker run --detach --privileged --tmpfs /run --tmpfs /run/lock risorgimento-test-server)
trap 'docker rm --force --volumes "$SERVER" >/dev/null' EXIT
for _ in {1..30}; do
    state=$(docker exec "$SERVER" systemctl is-system-running 2>/dev/null || :)
    case $state in running | degraded) break ;; esac
    sleep 1
done
docker exec "$SERVER" mkdir -p /test/tests
docker cp --quiet deploy "$SERVER:/test/"
docker cp --quiet tests/deploy.sh "$SERVER:/test/tests/"
docker cp --quiet tests/services.mjs "$SERVER:/test/tests/"
docker cp --quiet "$GAME" "$SERVER:/test/game.run"
if [ -n "$PEBBLE" ]; then docker cp --quiet "$PEBBLE" "$SERVER:/test/pebble"; fi
docker exec --env IV_TEST_SERVER=yes "$SERVER" bash /test/tests/deploy.sh /test/game.run ${PEBBLE:+/test/pebble}
