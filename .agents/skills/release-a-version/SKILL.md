---
name: release-a-version
description: Ships an approved version of server-axum, from the version in Cargo.toml to the changelog and the check of the migrations. Use it only when the owner approved a version of server-axum.
metadata:
  tags: agents/skill area/release
  updated: "2026-12-27"
---

# Release a Version

Outcome: `master` holds the new version, and the plugins that need it can be released after it.

## When to Use

- The owner approved a version of this repository. No workflow and no tag: the version is only in `Cargo.toml`.

## Prerequisites

- Every pull request of the version is merged into `master`.

## Steps

1. Create `release/{version}` from `master`.
2. Set `version` in `Cargo.toml`. In `Cargo.lock` change only the entry `mcengine-server-axum`; other crates can have the same number. Any `cargo` command does it for you.
3. Set the image tag in `README.md`, `wiki/environments/deployment.md` and `skills/server-axum-run-server/SKILL.md`.
4. Write `wiki/logs/{major}/{minor}/{patch}/CHANGELOG.md`. Name the migrations, the plugin versions that need this one, the oldest plugin versions that still work, and how to go back.
5. Run every step of [Run the Checks](../run-the-checks/SKILL.md) on all four databases. MySQL takes longest: run one test file at a time there, such as `cargo test --test server news::`, so a failure shows early.
6. Update the version and the numbers in `.agents/state/project-status.md`, and add the release to the history entry of the work.
7. Open the pull request `Release {version}` and squash merge it as `release: {version}` once it is approved.
8. Release the plugins that need this version only after that.

## Verification

- `git grep -n "{old version}"` finds the old number only in `wiki/logs/`, `.agents/history/` and in entries of other crates in `Cargo.lock`.
- `cargo run` on a copy of a database of the version before starts and logs no failed migration.
