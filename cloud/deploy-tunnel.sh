#!/bin/sh
set -eu
cd "$(dirname "$0")"

docker compose -f compose.tunnel.yaml config --quiet
docker compose -f compose.tunnel.yaml up -d --build --wait skrinsut
docker compose -f compose.tunnel.yaml ps
docker compose -f compose.tunnel.yaml exec -T skrinsut node -e "console.log('Public URL  ' + process.env.PUBLIC_URL)"
echo 'Route your hostname to http://skrinsut:47831 through your tunnel.'
echo 'Read the owner key in a private terminal with docker exec skrinsut cat /data/owner.key'
