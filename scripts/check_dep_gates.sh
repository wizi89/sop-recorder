#!/usr/bin/env bash
# The dependency gates (CI job `deps`). Each first proves it still goes red
# on a vulnerable fixture, built in a temp dir so no vulnerable lockfile is
# ever committed (Dependabot and Aikido would flag it), then checks the real
# dependencies:
#   - cargo-deny with src-tauri/deny.toml: advisories, licences, sources, bans;
#   - npm audit on the production dependencies, failing at high or critical.
# Needs cargo-deny and npm on PATH, and network (advisory DB, npm registry).
# Without cargo-deny (cloud sessions) it skips that gate, which CI runs; in CI
# (CI set) a missing cargo-deny fails.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

if command -v cargo-deny >/dev/null; then
# cargo-deny fixture: smallvec 1.6.0 (RUSTSEC-2021-0003, a vulnerability) and a
# GPL licence on the fixture crate itself.
mkdir -p "$tmp/crate/src"
cat > "$tmp/crate/Cargo.toml" <<'TOML'
[package]
name = "deny-fixture"
version = "0.1.0"
edition = "2021"
license = "GPL-3.0-only"

[dependencies]
smallvec = "=1.6.0"

[workspace]
TOML
: > "$tmp/crate/src/lib.rs"
(cd "$tmp/crate" && cargo generate-lockfile --quiet)
if out=$(cargo deny --manifest-path "$tmp/crate/Cargo.toml" --config "$PWD/src-tauri/deny.toml" \
    check advisories licenses 2>&1); then
  echo "FAIL: cargo-deny passed the vulnerable fixture"; exit 1
fi
for want in RUSTSEC-2021-0003 GPL-3.0-only; do
  grep -q "$want" <<<"$out" || { echo "FAIL: cargo-deny no longer reports $want on its fixture"; exit 1; }
done
echo "cargo-deny fixture: red as expected (RUSTSEC-2021-0003, GPL-3.0-only rejected)"
elif [ -n "${CI:-}" ]; then
  echo "FAIL: cargo-deny missing in CI"; exit 1
else
  echo "cargo-deny not installed; CI runs this gate"
fi

# npm audit fixture: minimist 1.2.5 (critical prototype pollution) as a
# production dependency.
mkdir -p "$tmp/npm"
cat > "$tmp/npm/package.json" <<'JSON'
{ "name": "audit-fixture", "version": "1.0.0", "dependencies": { "minimist": "1.2.5" } }
JSON
cat > "$tmp/npm/package-lock.json" <<'JSON'
{
  "name": "audit-fixture", "version": "1.0.0", "lockfileVersion": 3, "requires": true,
  "packages": {
    "": { "name": "audit-fixture", "version": "1.0.0", "dependencies": { "minimist": "1.2.5" } },
    "node_modules/minimist": {
      "version": "1.2.5",
      "resolved": "https://registry.npmjs.org/minimist/-/minimist-1.2.5.tgz"
    }
  }
}
JSON
if (cd "$tmp/npm" && npm audit --omit=dev --audit-level=high >/dev/null 2>&1); then
  echo "FAIL: npm audit passed the vulnerable fixture"; exit 1
fi
echo "npm audit fixture: red as expected (minimist 1.2.5)"

if command -v cargo-deny >/dev/null; then
  echo "--- cargo-deny on src-tauri/"
  (cd src-tauri && cargo deny --locked check)
fi
echo "--- npm audit, production dependencies, high or critical"
npm audit --omit=dev --audit-level=high
