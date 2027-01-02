---
name: Agent Modalities
description: A model and a switch for each kind of AI work of an account, no conversations any more, 1.18.0.
tags:
  - agents/history
updated: 2027-01-02
---

# Agent Modalities

Migration `054-central-mcagents-modalities` adds `mcagents_modalities` and drops `mcagents_sessions` and `mcagents_logs`.
The routes are in `src/modules/central/mcagents/modalities/`. The name of a kind of work is free text up to 32 characters,
so a new kind needs no new server.
