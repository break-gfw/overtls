#!/usr/bin/env bash
# Run in an isolated Linux container as root from the checkout root.
set -e
[[ $EUID == 0 ]] || { echo "Requires root in a test container" >&2; exit 1; }
umask 022
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
random_string_gen() { echo test; }
reverse_proxy_location=test-route
web_svr_reverse_proxy_port=10000
web_svr_listen_port=443
svr_listen_port=443
dangerous_mode=false
sspanel_node_id=1
sspanel_api_token=test-only
for script in install/overtls-install*.sh; do
    bash -n "$script"
    case "$script" in
        *caddy*|*2026*) ;;
        *)
            grep -q 'baseurl=https://nginx.org/packages/mainline/centos/7/' "$script"
            grep -q 'gpgcheck=1' "$script"
            grep -q '55385da31d198fa6a5012d40ae98ecb272a6c4e8fffffba94719ffd3e87de37a' "$script"
            grep -q 'sha256sum --check --status' "$script"
            grep -q 'rpm --import "$nginx_key_file"' "$script"
            grep -q 'gpgkey=file:///etc/pki/rpm-gpg/RPM-GPG-KEY-nginx-overtls' "$script"
            ! grep -q 'gpgcheck=0' "$script"
            ! grep -q 'apt-key add' "$script"
            grep -q 'signed-by=/usr/share/keyrings/nginx-overtls-archive-keyring.gpg' "$script"
            grep -q 'http:\/\/nginx\.org\/packages\/mainline\/(debian|ubuntu)' "$script"
            grep -q 'apt-get update -y' "$script"
            grep -q 'write_file_atomically' "$script"
            grep -q 'write_keyring_atomically' "$script"
            ! rg -n 'cat>/etc/yum\.repos\.d/nginx\.repo|cat >/etc/apt/sources\.list\.d/nginx-overtls\.list|gpg --batch --yes --dearmor --output "\$nginx_keyring"' "$script"
            ;;
    esac
    case "$script" in
        *overtls-install.sh|*overtls-install-musl.sh)
            grep -q 'location = /${reverse_proxy_location}/' "$script"
            ;;
        *overtls-install-caddy.sh)
            grep -q '@overtls_tunnel path /${reverse_proxy_location}/' "$script"
            grep -q 'reverse_proxy @overtls_tunnel' "$script"
            ;;
    esac
    source <(sed -n '/^function write_overtls_config_file()/,/^)/p' "$script")
    dir="$work/$(basename "$script")"
    cfg="$dir/config.json"
    for use_sspanel in false true; do
        result=$(write_overtls_config_file "$cfg")
        [[ $result == "$cfg" ]]
        [[ $(stat -c '%u:%g:%a' "$dir") == 0:0:700 ]]
        [[ $(stat -c '%u:%g:%a' "$cfg") == 0:0:600 ]]
        grep -q '"/test-route/"' "$cfg"
        if [[ $script == *2026* && $use_sspanel == true ]]; then
            grep -q '"webapi_token": "test-only"' "$cfg"
        else
            ! grep -q 'webapi_token' "$cfg" || exit 1
        fi
        chmod 0755 "$dir"
        chmod 0644 "$cfg"
    done
    # A failed update must leave the previous config intact.
    cp "$cfg" "$dir/previous"
    if (cat() { return 1; }; write_overtls_config_file "$cfg"); then exit 1; fi
    cmp "$cfg" "$dir/previous"
    ! compgen -G "$dir/.config.*" || exit 1
    ln -s "$dir" "$dir.link"
    if write_overtls_config_file "$dir.link/config.json"; then exit 1; fi
    echo "$script passed"
done
