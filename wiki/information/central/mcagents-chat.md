# MCAgentsChat

[Back to Central Plugin API](../central-api.md)

Under `/api/mcagents-chat`. An open chat session follows a player from one game server to the next. The id is the UUID
of the player, or of the server for its console.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/sessions/{id}` | | `{session_id, plugin, model_id, turns: [{role, content}], total_tokens, updated_at}`; `404 session_not_found` |
| `PUT` | `/sessions/{id}` | `{plugin, model_id?, turns?, total_tokens?}` where `plugin` names the plugin whose tools the AI gets, `role` is `user` or `assistant`, and at most 2000 turns | `204`; replaces the session |
| `DELETE` | `/sessions/{id}` | | `204` |
