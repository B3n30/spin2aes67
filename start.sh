#!/bin/bash
set -euo pipefail
opt(){ jq -er ".$1" /data/options.json; }
nic=$(opt interface)
[[ "$nic" =~ ^[a-zA-Z0-9_.-]+$ ]] || exit 2
SOURCE_IP=$(ip -4 -o addr show dev "$nic" scope global | awk 'NR==1{split($4,a,"/");print a[1]}')
: "${SOURCE_IP:?No global IPv4 address}"
DEST="$(opt multicast_ip):$(opt port)"
PT=$(opt payload_type)
export SOURCE_IP DEST PT
mkdir -p /run/aes67
sed "s/^interface = .*/interface = \"$nic\"/" /etc/statime.toml > /run/aes67/ptp.toml
statime -c /run/aes67/ptp.toml &
clock=$!
trap 'kill "$clock" ${audio:-} 2>/dev/null || true' EXIT
trap 'exit 0' TERM INT
for i in {1..60}; do
  kill -0 "$clock"
  if [[ -S /run/aes67/clock ]]; then break; fi
  sleep 1
done
[[ -S /run/aes67/clock ]] || { echo "Clock socket unavailable"; exit 1; }
spin2aes67 --name "$(opt name)" --url "$(opt url)" --volume-control bridge --state-file /data/volume.json &
audio=$!
wait -n "$clock" "$audio"
exit 1
