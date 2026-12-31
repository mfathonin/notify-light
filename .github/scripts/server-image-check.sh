#!/usr/bin/env bash
set -euo pipefail

root="$(mktemp -d)"
cleanup() {
  docker rm -f notify-light-image-check >/dev/null 2>&1 || true
  sudo rm -rf -- "$root"
}
trap cleanup EXIT

docker build --tag notify-light-server:preview .
mkdir "$root/state" "$root/config"
chmod 755 "$root" "$root/config"
chmod 700 "$root/state"
sudo chown 10001:10001 "$root/state"
printf 'listen = "127.0.0.1:18082"\ndatabase = "/state/events.sqlite"\n' > "$root/config/server.toml"
docker run --name notify-light-image-check --network host --read-only --cap-drop ALL \
  --security-opt no-new-privileges --mount "type=bind,src=$root/config,dst=/config,readonly" \
  --mount "type=bind,src=$root/state,dst=/state" -d notify-light-server:preview
for attempt in $(seq 1 40); do
  if curl --silent --show-error --fail --max-time 1 http://127.0.0.1:18082/healthz > "$root/result"; then
    break
  fi
  sleep 0.25
done
python3 - "$root/result" <<'PY'
import json
import sys
with open(sys.argv[1]) as handle:
    assert json.load(handle) == {"status": "ok"}
PY
docker stop --timeout 8 notify-light-image-check
sudo test -f "$root/state/events.sqlite"
docker start notify-light-image-check
for attempt in $(seq 1 40); do
  if curl --silent --show-error --fail --max-time 1 http://127.0.0.1:18082/healthz > /dev/null; then
    break
  fi
  sleep 0.25
done
docker inspect --format '{{.State.Running}} {{.Config.User}}' notify-light-image-check | grep -Fx 'true 10001:10001'
curl --silent --show-error --fail --max-time 1 http://127.0.0.1:18082/healthz > /dev/null
