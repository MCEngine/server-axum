---
name: MCPass Pass Names
description: A pass definition has a display name that can change, while rows keep referring to its id.
tags:
  - agents/history
date: 2027-01-02
related:
  - "[[repository-map]]"
---

# MCPass Pass Names

- Migration `044` adds `name` to `mcpass_definitions`; a blank name means the id.
- `PUT /api/mcpass/definitions/{pass_id}/name` renames a pass. Released as 1.9.0.
