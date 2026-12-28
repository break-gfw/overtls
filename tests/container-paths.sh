#!/usr/bin/env bash
# Run from the checkout root. Exercise both startup gates without launching services.
set -eu
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
path="/$(openssl rand -hex 32)/"
printf '%s\n' "$path" > "$temp/secret"
for script in docker/run.sh docker_overtls_caddy/rootfs/etc/s6-overlay/s6-rc.d/init/up.real; do
    sed -n '/^load_tunnel_path() {/,/^}/p' "$script" > "$temp/check"
    echo 'load_tunnel_path' >> "$temp/check"
    unset TUNNEL_PATH_FILE
    for invalid in '' /secret-tunnel-path/ /admin/,/log/ "$path,/log/" "$path," "$path"$'\n'"$path"; do
        if TUNNEL_PATH="$invalid" sh "$temp/check"; then
            echo "$script accepted an invalid path" >&2
            exit 1
        fi
    done
    TUNNEL_PATH="$path,$path" sh "$temp/check"
    TUNNEL_PATH_FILE="$temp/secret" sh "$temp/check"
done
