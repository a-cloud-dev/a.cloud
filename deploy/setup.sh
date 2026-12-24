#!/bin/sh
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
env_file="$here/.env"
default_url="${1:-http://localhost:8080}"

umask 077
touch "$env_file"
chmod 600 "$env_file"

random_hex() {
    head -c "$1" /dev/urandom | od -An -vtx1 | tr -d ' \n'
}

random_base64() {
    head -c "$1" /dev/urandom | base64 | tr -d '\n'
}

has() {
    grep -q "^$1=." "$env_file"
}

ensure() {
    name=$1
    value=$2
    if has "$name"; then
        printf 'kept   %s\n' "$name"
    else
        grep -v "^$name=" "$env_file" > "$env_file.tmp" || true
        printf '%s=%s\n' "$name" "$value" >> "$env_file.tmp"
        mv "$env_file.tmp" "$env_file"
        chmod 600 "$env_file"
        printf 'wrote  %s\n' "$name"
    fi
}

ensure COMPOSE_PROJECT_NAME acloud
ensure POSTGRES_PASSWORD "$(random_hex 24)"
ensure APP_KEY "base64:$(random_base64 32)"
ensure APP_URL "$default_url"
host=$(printf '%s' "$default_url" | sed -e 's|^[a-z]*://||' -e 's|[/:].*$||')
ensure ACLOUD_HOST "$host"

printf '\n%s is ready (mode 0600). Existing values were never changed.\n' "$env_file"
printf 'Edit APP_URL there, or run setup.sh with the public URL, before the first start.\n'
