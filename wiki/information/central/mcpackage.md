# MCPackage

[Back to Central Plugin API](../central-api.md)

Under `/api/mcpackage`. What MCPackage installed on each game server. A server is the UUID MCPackage made once in its
data folder. The project id is in the body or the query and not in the path, because on GitHub it is `owner/repo`.

| Method | Path | Body or query | Answer |
|---|---|---|---|
| `GET` | `/servers/{server_id}/packages` | `?platform` optional | `{packages: [{platform, project_id, version_id, version, file_name, installed_at}]}` |
| `PUT` | `/servers/{server_id}/packages` | one record; only `platform` and `project_id` are required | `204`; replaces the record of that platform and project |
| `DELETE` | `/servers/{server_id}/packages` | `?platform&project_id`, both required | `204`, also when no such record exists |
