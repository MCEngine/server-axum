# MCLog

[Back to Central Plugin API](../central-api.md)

Under `/api/mclog`. One log for the whole network. A search ranks the newest 5000 entries that were embedded with the same
model by cosine similarity. Model names are stored in lower case.

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `POST` | `/logs` | `{contents}`, at most 100000 characters | `201 {id, contents, created_at}` |
| `GET` | `/logs` | `?limit` (1 to 500, default 20) | `{logs}`, newest first |
| `GET` | `/logs/count` | | `{count}` |
| `PUT` | `/logs/{id}/embeddings` | `{model_name, embedding}`, a list of 1 to 8192 numbers | `204`; `404 log_not_found` |
| `POST` | `/logs/search` | `{model_name, embedding, limit?}` with `limit` 1 to 100, default 10 | `{matches: [{id, contents, created_at, similarity}]}`, best first |
| `POST` | `/logs/prune` | `{before}`, in milliseconds since 1970 | `{deleted}`: how many older entries were deleted |
