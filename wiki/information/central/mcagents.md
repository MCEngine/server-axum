# MCAgents

[Back to Central Plugin API](../central-api.md)

Under `/api/mcagents`, with snake_case fields. A lookup that finds nothing is `404`, which the plugin reads as "none".
Here `account_type` has up to 50 characters and `account_uuid` up to 64, in any form.

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `POST` | `/platforms` | `{display_name, url}` | The platform. An existing one of that name is answered as it is, because every server asks for `openrouter` when it starts |
| `GET` | `/platforms` | | `[platform]` |
| `GET` | `/platforms/{id}` | | `{id, display_name, url, created_at, updated_at}` |
| `POST` | `/models` | `{platform_id, model_id}` | The model, registered once |
| `GET` | `/models` | `?platform_id` | `[model]` |
| `GET` | `/models/find` | `?platform_id&model_id` | The model |
| `DELETE` | `/models` | `?platform_id&model_id` | `204`; an account that chose it keeps it. `404 model_not_found` |
| `POST` | `/accounts` | `{account_type, account_uuid, platform_id, token}` | The account; a second save replaces the token |
| `GET` | `/accounts` | `?account_type&account_uuid&platform_id` | The account |
| `DELETE` | `/accounts` | `?account_type&account_uuid&platform_id?` | `204`; the key of that account for the platform, or for every platform when none is named |
| `GET` | `/modalities` | `?account_type&account_uuid` | A list of `{modality, platform_id, model_id, is_on}`, one for each kind of AI work the account chose something for, with `null` where it chose nothing |
| `POST` | `/modalities/model` | `{account_type, account_uuid, modality, platform_id, model_id}` with a `modality` such as `text` or `image`, up to 32 characters | `204`; the model for that work. The switch stays as it is |
| `POST` | `/modalities/switch` | `{account_type, account_uuid, modality, is_on}` | `204`; the model stays as it is |
| `POST` | `/modes` | `{account_type, account_uuid, agent_mode}` with `agentic`, `filter` or `manual` | `204`; how often the account is asked before an AI tool runs |
| `GET` | `/modes` | `?account_type&account_uuid` | `{account_type, account_uuid, agent_mode, created_at, updated_at}`; `404 mode_not_found` |
| `POST` | `/limits` | `{account_type, account_uuid, limit_name, amount}` with `slaves` or `iterations`, and an amount from 0 to 2147483647 | `204`; how many slave agents and rounds the account allows, where the highest amount means no limit |
| `GET` | `/limits` | `?account_type&account_uuid` | A list of `{limit_name, amount}`, empty when the account chose none |
| `POST` | `/prompts` | `{account_type, account_uuid, prompt_id, prompt, tools}` | The stored prompt; an id that exists is left as it is |
| `GET` | `/prompts/find` | `?account_type&account_uuid&prompt_id` | The prompt |
| `GET` | `/prompts` | `?account_type&account_uuid` | By `prompt_id` |
| `PUT` | `/prompts/tools` | `{account_type, account_uuid, prompt_id, tools}` | The prompt |
| `PUT` | `/prompts` | `{account_type, account_uuid, prompt_id, prompt, tools}` | The changed prompt; `404 prompt_not_found` |
| `DELETE` | `/prompts` | `?account_type&account_uuid&prompt_id` | `204` |

MCAgents encrypts a `token` with its own secret before it sends it, so the server never holds a usable AI key.
