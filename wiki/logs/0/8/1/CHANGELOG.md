# Changelog — 0.8.1

**2026-12-23** — Skills can be equipped on servers that use the central database.

## Fixed

- `PUT /v1/identities/:uuid/skills/:slot` accepts the whole serialized item. It refused
  anything longer than 255 characters, which the items of MCIdentitySkills are.

## Changed

- Migration `017` gives equipped skills a long text column.
- `version` in `package.json` from `0.8.0` to `0.8.1`.

## Upgrading

Nothing to do. The migration runs on start and keeps the skills already equipped.
