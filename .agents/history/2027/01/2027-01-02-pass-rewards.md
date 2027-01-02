---
name: Pass Rewards
description: Costs, seasons, unlocked rewards and task progress of MCPass, 1.17.0.
tags:
  - agents/history
updated: 2027-01-02
---

# Pass Rewards

Migration `053-central-mcpass-rewards` adds `mcpass_seasons`, `mcpass_costs`, `mcpass_rewards` and `mcpass_progress`, the same
tables MCPass 0.23.0 creates in its own database. `rewards.rs` holds the statements and `reward_routes.rs` the routes under
`/api/mcpass`. The client of MCPass ran its storage tests against this server.
