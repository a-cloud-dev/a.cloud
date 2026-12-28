#!/usr/bin/env bash
set -euo pipefail

docker build --tag acloud-ci-db:local --file deploy/Dockerfile.db .
docker run --detach --name acloud-ci-db --publish 127.0.0.1:5499:5432 --shm-size 512m \
  --env POSTGRES_USER=acloud --env POSTGRES_DB=acloud --env POSTGRES_HOST_AUTH_METHOD=trust \
  --env PG_MAX_CONNECTIONS=400 --env PG_MEMORY_MB=1024 \
  acloud-ci-db:local -c fsync=off

sudo apt-get update
sudo apt-get install --yes --no-install-recommends postgresql-common ca-certificates
sudo /usr/share/postgresql-common/pgdg/apt.postgresql.org.sh -y
sudo apt-get install --yes --no-install-recommends postgresql-client-17
echo /usr/lib/postgresql/17/bin >> "$GITHUB_PATH"

for _ in $(seq 1 60); do
  docker exec acloud-ci-db pg_isready -q -h 127.0.0.1 -U acloud -d acloud && exit 0
  sleep 1
done
docker logs acloud-ci-db
exit 1
