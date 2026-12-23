#!/usr/bin/env bash
# Starts the failed jobs of a workflow run again, but only if every one of them
# failed because GitHub had no free machine ("not acquired by Runner"), which
# happens to macOS jobs. Real failures are left alone.
#
# Usage: retry-lost-runners.sh OWNER/REPO RUN_ID [--dry-run]
set -euo pipefail

repo=$1
run=$2
max_attempts=8

attempt=$(gh api "repos/$repo/actions/runs/$run" --jq .run_attempt)
if [ "$attempt" -ge "$max_attempts" ]; then
  echo "Giving up after $attempt attempts."
  exit 0
fi

jobs=$(gh api --paginate "repos/$repo/actions/runs/$run/jobs?filter=latest&per_page=100" \
  --jq '.jobs[] | select(.conclusion | IN("success", "skipped", "neutral") | not) | .id')
if [ -z "$jobs" ]; then
  echo "No failed jobs."
  exit 0
fi

for job in $jobs; do
  messages=$(gh api "repos/$repo/check-runs/$job/annotations" --jq '.[].message')
  if [[ $messages != *"not acquired by Runner"* ]]; then
    echo "Job $job really failed: no retry."
    exit 0
  fi
done

echo "No machine was free in attempt $attempt: trying again."
if [ "${3:-}" != "--dry-run" ]; then
  gh run rerun "$run" --repo "$repo" --failed
fi
