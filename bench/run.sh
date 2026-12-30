#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

project=acloud-bench
systems=${SYSTEMS:-"acloud apache fpm"}
stamp=$(date -u +%Y%m%dT%H%M%SZ)
out=results/$stamp

dc() {
    docker compose -p "$project" -f compose.yml --profile acloud --profile apache --profile fpm "$@"
}

random_hex() {
    head -c "$1" /dev/urandom | od -An -vtx1 | tr -d ' \n'
}

prepare_env() {
    if [ -f .env ]; then
        return
    fi
    umask 077
    {
        printf 'BENCH_DB_PASSWORD=%s\n' "$(random_hex 16)"
        printf 'BENCH_ADMIN_PASSWORD=%s\n' "$(random_hex 16)"
        printf 'BENCH_APP_KEY=base64:%s\n' "$(head -c 32 /dev/urandom | base64 | tr -d '\n')"
    } > .env
}

machine_info() {
    mkdir -p "$out"
    {
        printf '# Machine and versions\n\n'
        printf -- '- date (UTC): %s\n' "$stamp"
        printf -- '- host: %s\n' "$(uname -srm)"
        printf -- '- cpu: %s\n' "$(sysctl -n machdep.cpu.brand_string 2>/dev/null || grep -m1 'model name' /proc/cpuinfo | cut -d: -f2 | xargs)"
        printf -- '- docker: %s\n' "$(docker version --format '{{.Server.Version}}')"
        printf -- '- docker vm: %s CPUs, %s bytes memory, %s\n' \
            "$(docker info --format '{{.NCPU}}')" "$(docker info --format '{{.MemTotal}}')" "$(docker info --format '{{.OperatingSystem}}')"
        printf -- '- limits per app container: cpus=%s memory=%s; database: cpus=%s memory=%s; nginx (fpm only): cpus=%s\n' \
            "${BENCH_CPUS:-4}" "${BENCH_MEMORY:-4g}" "${BENCH_DB_CPUS:-2}" "${BENCH_DB_MEMORY:-2g}" "${BENCH_WEB_CPUS:-1}"
        printf -- '- oha: %s\n' "$(dc run --rm -T tools oha --version)"
        printf -- '- images:\n'
        for image in postgres:17-alpine redis:7-alpine "nextcloud:${NEXTCLOUD_VERSION:-35.0.4}-apache" "nextcloud:${NEXTCLOUD_VERSION:-35.0.4}-fpm" nginx:1.29-alpine "${ACLOUD_IMAGE:-acloud:local}"; do
            printf '  - %s %s\n' "$image" "$(docker image inspect "$image" --format '{{.Id}}' 2>/dev/null || echo 'not present')"
        done
    } > "$out/machine.md"
}

tune_nextcloud() {
    local service=$1
    local occ=(dc exec -T -u www-data "$service" php occ)
    "${occ[@]}" config:system:set memcache.local --value '\OC\Memcache\APCu'
    "${occ[@]}" config:system:set memcache.distributed --value '\OC\Memcache\Redis'
    "${occ[@]}" config:system:set memcache.locking --value '\OC\Memcache\Redis'
    "${occ[@]}" config:system:set redis host --value nc-redis
    "${occ[@]}" config:system:set redis port --value 6379 --type integer
    "${occ[@]}" config:system:set filelocking.enabled --value true --type boolean
    "${occ[@]}" config:system:set loglevel --value 2 --type integer
    "${occ[@]}" background:cron
}

nextcloud_app_password() {
    local service=$1
    dc exec -T -u www-data -e OC_PASS="$BENCH_ADMIN_PASSWORD" "$service" \
        php occ user:auth-tokens:add --password-from-env bench | tail -n 1
}

teardown() {
    dc down --remove-orphans
    for volume in ac-pgdata ac-data nc-pgdata nc-html; do
        docker volume rm "${project}_$volume" > /dev/null 2>&1 || true
    done
}

start_system() {
    local system=$1
    teardown
    case $system in
        acloud) dc up -d --wait ac-db acloud ;;
        apache) dc up -d --wait nc-db nc-redis nc-apache ;;
        fpm) dc up -d --wait nc-db nc-redis nc-fpm nc-web ;;
        *) printf 'unknown system %s\n' "$system" >&2; exit 2 ;;
    esac
}

provision() {
    local system=$1
    case $system in
        acloud)
            printf '%s\n' "$BENCH_ADMIN_PASSWORD" | dc exec -T acloud /app/acloud user:create bench --admin --password-stdin
            BASE=http://acloud:8080
            AUTH=
            ;;
        apache)
            tune_nextcloud nc-apache
            BASE=http://nc-apache
            AUTH=bench:$(nextcloud_app_password nc-apache)
            ;;
        fpm)
            tune_nextcloud nc-fpm
            BASE=http://nc-web
            AUTH=bench:$(nextcloud_app_password nc-fpm)
            ;;
    esac
}

record_versions() {
    local system=$1 file="$out/$1/versions.txt"
    {
        printf 'system: %s\n' "$system"
        case $system in
            acloud)
                printf 'image: %s\n' "$(docker image inspect "${ACLOUD_IMAGE:-acloud:local}" --format '{{.Id}} {{index .Config.Labels "org.opencontainers.image.version"}}')"
                printf 'postgres: %s\n' "$(dc exec -T ac-db postgres --version)"
                ;;
            apache | fpm)
                local service=nc-$system
                printf 'nextcloud: %s\n' "$(dc exec -T -u www-data "$service" php occ status --output=json | tr -d '\n')"
                printf 'php: %s\n' "$(dc exec -T "$service" php -r 'echo PHP_VERSION, " opcache=", ini_get("opcache.enable"), " jit=", ini_get("opcache.jit"), " apcu=", (int) apcu_enabled();')"
                printf 'postgres: %s\n' "$(dc exec -T nc-db postgres --version)"
                printf 'redis: %s\n' "$(dc exec -T nc-redis redis-server --version)"
                ;;
        esac
    } > "$file"
}

idle_memory() {
    local system=$1
    sleep "${BENCH_IDLE_SECONDS:-60}"
    docker stats --no-stream --format '{{json .}}' $(dc ps -q) > "$out/$system/idle-memory.jsonl"
}

measure() {
    local system=$1
    mkdir -p "$out/$system"
    start_system "$system"
    provision "$system"
    record_versions "$system"
    idle_memory "$system"
    dc run --rm -T \
        -e SYSTEM="$system" -e BASE="$BASE" -e AUTH="$AUTH" \
        -e BENCH_USER=bench -e BENCH_PASSWORD="$BENCH_ADMIN_PASSWORD" \
        -e OUT="/out/$stamp/$system" \
        tools /bench/scenarios.sh
    teardown
}

prepare_env
if [ "$(docker info --format '{{.Architecture}}')" = x86_64 ]; then
    export BENCH_PHP_EXTRA=php-jit.ini
fi
set -a
. ./.env
set +a
mkdir -p results
dc build tools
machine_info
for system in $systems; do
    measure "$system"
done
dc --profile tools down --volumes --remove-orphans
./report.sh "$out" > "$out/results.md"
printf 'written %s/results.md\n' "$out"
