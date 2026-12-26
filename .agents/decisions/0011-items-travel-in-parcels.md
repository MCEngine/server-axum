---
name: 0011 Items Travel in Parcels Decision
description: Why items that leave an account go through an outbox table, and why a claimed parcel is never dropped twice.
tags:
  - agents/decision
date: 2026-12-26
status: accepted
---

# Items travel in parcels

## Context

A death with drop on death and the heir of a deleted account take items from one row and put them somewhere else. The game server did this in two steps, so a crash between them lost the items. No transaction covers the ground of a Minecraft world.

## Options

- **Give back on failure:** the game server remembers the items and stores them again. A crash forgets them.
- **One route that moves items between two accounts:** the heir has the pages in memory, so the server would write under a live inventory. It does nothing for a death.
- **A transactional outbox:** the transaction that empties the pages stores the items as a parcel, and somebody delivers it later.

## Decision

The outbox, one table per plugin, in `src/modules/central/universe/parcels.rs`. An account confirms a parcel with `received` in the snapshot that holds its items, so that way is exact. A parcel for the ground is claimed by one server, dropped, and finished once the world was saved.

## Consequences

- A crash between claim and finish leaves a parcel nobody drops again, because nobody can tell whether the items are on the ground. It keeps its items for a person to decide. Losing them silently and doubling them are both worse.
- Ids come from the game server, inserts ignore a known id, and finished rows stay 30 days, so a request may be sent again.
- The two plugins keep the same rules in their own SQL storages.
