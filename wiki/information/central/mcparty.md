# MCParty

[Back to Central Plugin API](../central-api.md)

Under `/api/mcparty`, with camelCase fields. Every id is a UUID.

| Method | Path | Body | Answer |
|---|---|---|---|
| `GET` | `/parties?player=`, `?name=` or `?search=&limit=` | | `{parties: [{id, name, leader, members: [{player, name}]}]}`, by name |
| `POST` | `/parties` | `{id, name, leader: {player, name}}` | `done`, `name_taken` or `in_party` |
| `PUT` | `/parties/{id}/name` | `{leader, name}` | `done`, `name_taken` or `changed` |
| `PUT` | `/parties/{id}/members/{player}` | `{name, maxMembers}` | `done`, `in_party`, `full` or `changed` |
| `DELETE` | `/parties/{id}/members/{player}` | | `done` or `changed`. The leader stays |
| `PUT` | `/parties/{id}/leader` | `{leader, member}` | `done` or `changed`. Only a member becomes the leader |
| `DELETE` | `/parties/{id}` | `{leader}` | `done` or `changed`. The name is free at once |
| `PUT` | `/players/{player}` | `{name}` | `204`; the name of a member changed |
| `POST` | `/returns` | `{heirs: [player]}` | `{returns: [{party, heir}]}`, disbanded parties whose items wait for these players |
| `DELETE` | `/returns/{id}` | | `204`; the heir has every item |

A change answers `{outcome}` with `200`, also when a rule refused it, and then nothing is stored. `leader` in a body is who
the caller thinks leads the party. When that is wrong, or the party is gone, the outcome is `changed`. A party name has 1 to
32 characters: `a-z`, `0-9` and single `-` between them. A player is in one party at a time. The items of a party are stored
by MCMultiverse or MCRealm under the account type `party` and the id of the party.
