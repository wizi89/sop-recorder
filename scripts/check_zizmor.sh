#!/usr/bin/env bash
# The zizmor gate (CI job `zizmor`): first prove it still goes red on its bad
# fixture, then audit the repo. Fails on any unsuppressed finding, on a
# secret referenced outside an environment, and when
# it audited fewer files than .github/workflows holds (a gate that scanned
# nothing proves nothing, G11). Settings: .github/zizmor.yml.
# Needs zizmor on PATH (CI installs it from .github/zizmor-requirements.txt;
# locally: uvx zizmor@<version in that file>). GH_TOKEN, when set, turns on
# the online audits (impostor commits, known-vulnerable actions).
# Without zizmor (cloud sessions) it skips, as CI runs it; in CI (CI set) a
# missing zizmor fails.
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v zizmor >/dev/null; then
  [ -n "${CI:-}" ] && { echo "FAIL: zizmor missing in CI"; exit 1; }
  echo "zizmor not installed; CI runs this gate"; exit 0
fi

fixture=scripts/zizmor_fixture/bad-release.yml
if out=$(zizmor --offline --no-config --format plain "$fixture" 2>/dev/null); then
  echo "FAIL: zizmor passed the bad fixture $fixture"; exit 1
fi
for audit in template-injection unpinned-uses dangerous-triggers cache-poisoning; do
  if ! grep -q "\[$audit\]" <<<"$out"; then
    echo "FAIL: zizmor no longer reports $audit on $fixture"; exit 1
  fi
done
out=$(zizmor --offline --no-config --persona auditor --format plain "$fixture" 2>/dev/null || true)
if ! grep -q '\[secrets-outside-env\]' <<<"$out"; then
  echo "FAIL: zizmor no longer reports secrets-outside-env on $fixture"; exit 1
fi
echo "bad fixture: red as expected (template-injection, unpinned-uses, dangerous-triggers, cache-poisoning, secrets-outside-env)"

online=(--offline)
[ -n "${GH_TOKEN:-}" ] && online=()
log=$(mktemp)
status=0
zizmor "${online[@]}" --format plain . 2>"$log" || status=$?
audited=$(grep -c 'completed .*\.github' "$log" || true)
expected=$(find .github/workflows -maxdepth 1 -name '*.yml' | wc -l)
rm -f "$log"
echo "zizmor: audited $audited files (.github/workflows holds $expected)"
if [ "$audited" -lt "$expected" ]; then
  echo "FAIL: zizmor audited fewer files than the workflows directory holds"; exit 1
fi
[ "$status" -eq 0 ] || exit "$status"

# Secrets only behind an environment (the signing keys in `release`, which
# admits only main and v* tags). The audit is auditor-persona only, so it
# runs on its own; every other auditor finding is left out.
# zizmor exits non-zero here on the other auditor findings; only the count matters.
json=$(zizmor --offline --persona auditor --format json . 2>/dev/null || true)
outside=$(python3 -c 'import json,sys; print(sum(f["ident"] == "secrets-outside-env" for f in json.load(sys.stdin)))' <<<"$json")
echo "zizmor: $outside secret reference(s) outside an environment"
if [ "$outside" != 0 ]; then
  zizmor --offline --persona auditor --format plain . 2>/dev/null | grep -A8 'secrets-outside-env' || true
  echo "FAIL: a secret is referenced outside an environment"; exit 1
fi
