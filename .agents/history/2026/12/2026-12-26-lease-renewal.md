---
name: Lease Renewal
description: Record of the route that renews a world lease of MCRealm only while it still names the instance, released as 1.4.0.
tags:
  - agents/history
date: 2026-12-26
related:
  - "[[repository-map]]"
---

# Lease Renewal

`POST /worlds/{id}/lease` grants a free lease, so an instance that lost its lease and asked again could not tell that another instance had the world in between.

- `PUT /worlds/{id}/lease` prolongs only a lease whose row still names the instance (`leases::renew`). The rows are never pruned, so an expired one still proves that nobody took the world.
- Needed by MCRealm 0.14.0.
- Test: `renews_a_lease_only_while_no_other_instance_had_the_world` in `tests/server/central_mcrealm.rs`.
