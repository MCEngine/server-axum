# Changelog 1.9.0

Released: 2027-01-02

The central server keeps the titles of MCMembership, the definitions of MCAchievement and the new data of MCPass,
MCStory and MCIdentityRune. MCMembership 5.0.0, MCAchievement 0.15.0, MCPass 0.21.0, MCStory 0.16.0 and
MCIdentityRune 0.18.0 need this version when they store on the central server.

## Added

- `/api/mcmembership/titles` lists, creates, changes and deletes titles and lists who holds one.
- `POST /api/mcmembership/memberships/expire` archives the memberships that have ended. See
  [Central API](../../../../information/central-api.md).
- `/api/mcachievement/definitions` keeps achievement definitions, and one progress record can be deleted.
- `PUT /api/mcpass/definitions/{pass_id}/name` renames a pass.
- `/api/mcstory` deletes stories and achievements and renames achievements.
- `DELETE /v1/runes/{code}` deletes a rune type.

## Changed

- Achievement progress is kept per scope, as `count` in place of `tier`.
- A MCStory achievement key has one title and description for every holder.

- A membership names its title by `title_id`, not by a free `type` text.

## Upgrading

1. Back up the database, then start this version. Migration 042 **drops every MCMembership membership and its
   archive**. Migration 043 **drops all MCAchievement progress**. Migrations 044 and 045 keep their data.
2. Update MCMembership to 5.0.0 and MCAchievement to 0.15.0 on the game servers at the same time. Older versions no
   longer work with it.

To go back, restore the backup and start 1.8.0.
