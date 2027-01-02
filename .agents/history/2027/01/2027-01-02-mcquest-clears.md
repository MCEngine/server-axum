---
name: MCQuest Clears
description: A permanent record of every clear, 1.13.0.
tags:
  - agents/history
updated: 2027-01-02
---

# MCQuest Clears

MCQuest 0.3.0 keeps one record of every clear. Added migration `049-central-mcquest-clears` (the `mcquest_clears` table
and `started_at` on the progress) and the route that writes a record. No route deletes a record, also not the deletion of
its quest. `startedAt` defaults to 0 on the progress, so an older plugin still saves.
