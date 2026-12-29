#!/bin/sh
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
env_file="$here/.env"

umask 077
trap 'rm -f "$env_file.tmp"' EXIT
touch "$env_file"
chmod 600 "$env_file"

random_hex() {
    head -c "$1" /dev/urandom | od -An -vtx1 | tr -d ' \n'
}

random_base64() {
    head -c "$1" /dev/urandom | base64 | tr -d '\n'
}

without() {
    grep -v "$@" "$env_file" > "$env_file.tmp" || [ $? -eq 1 ]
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
        without -e "^$name="
        printf '%s=%s\n' "$name" "$value" >> "$env_file.tmp"
        mv "$env_file.tmp" "$env_file"
        chmod 600 "$env_file"
        printf 'wrote  %s\n' "$name"
    fi
}

value_of() {
    sed -n "s/^$1=//p" "$env_file" | tail -n 1
}

without_keys() {
    without -e '^APP_KEY=' -e '^APP_PREVIOUS_KEYS='
}

put_in_place() {
    chmod 600 "$env_file.tmp"
    mv "$env_file.tmp" "$env_file"
}

new_key() {
    if has APP_PREVIOUS_KEYS; then
        printf 'The last change is not finished: run setup.sh forget-old-key first.\n' >&2
        exit 1
    fi
    if ! has APP_KEY; then
        printf 'There is no APP_KEY yet: run setup.sh first.\n' >&2
        exit 1
    fi
    old=$(value_of APP_KEY)
    without_keys
    printf 'APP_KEY=base64:%s\nAPP_PREVIOUS_KEYS=%s\n' "$(random_base64 32)" "$old" >> "$env_file.tmp"
    put_in_place
    printf 'APP_KEY is new, the old one is in APP_PREVIOUS_KEYS. Start a.cloud now.\n'
}

forget_old_key() {
    if ! has APP_PREVIOUS_KEYS; then
        printf 'There is no old key to forget.\n' >&2
        exit 1
    fi
    if ! docker compose -f "$here/compose.yml" run --rm -T acloud key:check; then
        printf 'The old key stays: not every stored secret has the new one yet.\n' >&2
        exit 1
    fi
    kept=$(value_of APP_KEY)
    without_keys
    printf 'APP_KEY=%s\n' "$kept" >> "$env_file.tmp"
    put_in_place
    printf 'The old key is no longer in %s. Start a.cloud again.\n' "$env_file"
}

case "${1:-}" in
    new-key)
        new_key
        exit 0
        ;;
    forget-old-key)
        forget_old_key
        exit 0
        ;;
esac
default_url="${1:-http://localhost:8080}"

ensure COMPOSE_PROJECT_NAME acloud
ensure POSTGRES_PASSWORD "$(random_hex 24)"
ensure APP_KEY "base64:$(random_base64 32)"
ensure APP_URL "$default_url"
host=$(printf '%s' "$default_url" | sed -e 's|^[a-z]*://||' -e 's|[/:].*$||')
ensure ACLOUD_HOST "$host"

printf '\n%s is ready (mode 0600). Existing values were never changed.\n' "$env_file"
printf 'Edit APP_URL there, or run setup.sh with the public URL, before the first start.\n'
