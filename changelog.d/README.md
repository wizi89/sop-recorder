# Changelog entries

A pull request with a change a user can notice adds one file here instead of a line in
`CHANGELOG.md`, so parallel pull requests never conflict on the same lines.

## File format

Name: the branch name with every `/` turned into `-`, plus `.md`. Branch `agent/232-changelog-d`
becomes `agent-232-changelog-d.md`.

Content: a Keep a Changelog heading (`### Added`, `### Changed` or `### Fixed`) and the line under
it, written for the user. A pull request with changes of more than one kind uses one heading per kind.

```markdown
### Fixed

- The review screen keeps its scroll position after a step is deleted.
```

## Release step

Before a `v*` tag, the owner moves every entry here into the new version's section of
`CHANGELOG.md` (entries under the same heading are merged under one heading), then deletes the
entry files. This `README.md` stays.
