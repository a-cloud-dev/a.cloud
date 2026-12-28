#!/usr/bin/env bash
set -euo pipefail

version=$(jq --exit-status --raw-output '.["."]' .release-please-manifest.json)
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "::error::$version in .release-please-manifest.json is not a version" >&2
  exit 1
fi

status=$(curl --silent --show-error --output /dev/null --write-out '%{http_code}' \
  --header "Authorization: Bearer $GH_TOKEN" \
  "https://api.github.com/repos/$GITHUB_REPOSITORY/releases/tags/v$version")
case "$status" in
  200) release=false ;;
  404) release=true ;;
  *)
    echo "::error::GitHub answered $status when asked for the release v$version" >&2
    exit 1
    ;;
esac
printf 'tag=v%s\nrelease=%s\n' "$version" "$release"
