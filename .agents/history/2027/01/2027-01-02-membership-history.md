---
name: Membership History
description: One row for each time an account got a title, 1.15.0.
tags:
  - agents/history
updated: 2027-01-02
---

# Membership History

MCMembership 5.2.0 shows how many times and when a player got a title. Migration `051-central-membership-history` adds
`mcmembership_history` and drops `mcmembership_archived`, whose rows are not carried over. Saving a membership ends the
time before as `replaced`; taking it away ends it as `revoked`, or `expired` at its own end when that has passed. Added
the routes `/memberships/history` and `/memberships/counts`, and the optional `given_by` when saving.
