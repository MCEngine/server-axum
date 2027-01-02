# Central Brain

[Back to Central Plugin API](../central-api.md)

Under `/api/mcagents`, with the scope `mcagents`. The tool `ask_global` of MCAgents asks an agent that runs on this
server, for what one game server cannot know. That agent has two tools:

| Tool | What it does |
|---|---|
| `search_knowledge` | Ranks the knowledge pages below by their closeness to the question, and with `include_logs` the log of [MCLog](mclog.md) too |
| `web_search` | Asks the model again with the web search of OpenRouter, and keeps the pages it names |

**The key of the caller pays.** Every call to the AI API uses the `token` of the request. The server never stores it.

| Method | Path | Body | Answer |
|---|---|---|---|
| `POST` | `/api/mcagents/ask_global` | `{question, token, model?, api_url?, include_logs?}` | `{answer, sources: [{type, title, ref}], model, steps, total_tokens}` |
| `POST` | `/api/mcagents/knowledge` | `{title, content, source?, token, api_url?}` | `201` and the page; embedded once with the key of the caller |
| `GET` | `/api/mcagents/knowledge` | `?limit` (1 to 500, default 50) | `{knowledge}`, newest first |
| `DELETE` | `/api/mcagents/knowledge/{id}` | | `204` |

The log holds what players wrote, so it is read only when `include_logs` is `true` **and** the key has the scope
`mclog`. Without the scope the field does nothing. One round runs at most 4 tool calls, and an answer of the AI API has
at most 8 MB.

`model` and the number of rounds have defaults in [Environment Variables](../../environments/env.md#central-plugin-api).
`api_url` names another OpenAI-compatible API for the key. Unless it is `CENTRAL_OPENROUTER_URL`, it must be `https` on
a public address, or the answer is `400 unsafe_api_url`. A redirect of the API is refused. A failure of the API is
`502 ai_api_failed` with its reason.
