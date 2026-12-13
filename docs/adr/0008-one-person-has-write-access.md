# One person has write access; workflows are not hardened against writers

The owner is the only person with write access to this repository. Agents (Claude Code) push and
open PRs under the owner's account and rules. Every repository secret is therefore trusted to
everyone who can write, and that is one person.

Anyone with write access can read a repository-level secret: a workflow pushed on any branch runs
with it. Hardening a single workflow against a writer (for example running the blocked-term check
from the default branch through `pull_request_target`) does not close that, and it costs a CodeQL
alert, GitHub's event policy for public repositories, and a required check that may stop
reporting. So workflows are hardened against forks and outside contributors, not against people
with write access.

Release signing stays behind the `release` environment and the admin-only `v*` tag rule, because
those protect what ships to users, not only a secret.

## Consequences

- The blocked-term check keeps running on `pull_request` with `BLOCKED_TERMS`, using the default
  branch's copy of its script.
- Before anyone else gets write access, this decision is reopened, and these change first:
  - `BLOCKED_TERMS` and every other repository secret move into environments limited to `main`.
  - The blocked-term check splits into an unprivileged `pull_request` job and a `workflow_run`
    job that holds the secret and reports `term-check` as a commit status.
  - One-way Door approval must come from someone other than the PR author.
- A security finding that only a writer can exploit is recorded as accepted under this ADR, not
  fixed.
