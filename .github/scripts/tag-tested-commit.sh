#!/usr/bin/env bash
set -euo pipefail

if [[ ! "$DRAFT" =~ ^[0-9]+$ || ! "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "::error::There is no draft of this run to tag"
  exit 1
fi

repository="repos/$GITHUB_REPOSITORY"
found=$(gh api "$repository/releases/$DRAFT" --jq '"\(.draft) \(.tag_name)"')
if [[ "$found" != "true $TAG" ]]; then
  echo "::error::Release $DRAFT is not a draft of $TAG (draft and tag: $found)"
  exit 1
fi
if [[ "$(gh api --paginate "$repository/releases" --jq ".[] | select(.tag_name == \"$TAG\" and .draft == false) | .id")" != "" ]]; then
  echo "::error::$TAG is already published and stays where it is"
  exit 1
fi

tagged() { gh api "$repository/git/ref/tags/$TAG" --jq .object.sha; }
if [[ "$(tagged)" != "$GITHUB_SHA" ]]; then
  gh api --method PATCH "$repository/git/refs/tags/$TAG" --field "sha=$GITHUB_SHA" --field force=true --silent
fi
[[ "$(tagged)" == "$GITHUB_SHA" ]]
echo "$TAG is $GITHUB_SHA"
