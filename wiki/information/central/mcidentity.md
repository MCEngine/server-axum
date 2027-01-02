# MCIdentity

[Back to Central Plugin API](../central-api.md)

Under `/v1`, with camelCase fields. Stats belong to identity keys. A player wears at most one key, and the stats routes
of a player act on that key. The profession, slot and cosmetic routes keep what they are given under the `{uuid}` of the
path; MCIdentityProfessions sends the UUID of the key for professions and their progress.

| Method | Path | Body | Answer |
|---|---|---|---|
| `POST` | `/v1/professions` | `{systemCode, displayName}` | `204`. A code already registered keeps its first name. |
| `GET` | `/v1/professions` | | `[{systemCode, displayName}]` |
| `POST` | `/v1/keys` | `{keyUuid, stats: {...}}` with the ten stats below | `204`. A key that exists keeps its stats |
| `GET` | `/v1/players/{uuid}/key` | | `{keyUuid}`; `404 key_not_worn` |
| `POST` | `/v1/players/{uuid}/key` | `{keyUuid}` | `204`. `404 key_not_found`, or `409 key_not_free` when the key is worn or the player wears one |
| `DELETE` | `/v1/players/{uuid}/key` | | `{keyUuid}` of the key taken off; `404 key_not_worn` |
| `GET` | `/v1/options/drop-on-death` | | `{enabled}`, `false` until set |
| `PUT` | `/v1/options/drop-on-death` | `{enabled}` | `204` |
| `GET` | `/v1/players/{uuid}/stats` | | `{statPoints, energy, health, food, strength, defense, wisdom, luck, agility, resilience}` |
| `PUT` | `/v1/players/{uuid}/stats` | all ten | `404 player_not_found` for a player who wears no key |
| `GET` | `/v1/players/{uuid}/stats/{key}` | | `{value}`; an unknown key is `400 unknown_stat` |
| `POST` | `/v1/players/{uuid}/stats/{key}/add` | `{amount}` | Added in one statement, so concurrent adds all land |
| `POST` | `/v1/players/{uuid}/stats/change` | `{changes: {"<stat>": amount}}` | All ten stats after the change. `409 not_enough`, and nothing changes, when a stat would fall below 0 |
| `GET` | `/v1/players/{uuid}/profession` | | `{professionCode}`; `404 profession_not_worn` |
| `PUT` | `/v1/players/{uuid}/profession` | `{professionCode}` | `422 unknown_profession` when the code is not registered |
| `GET` | `/v1/players/{uuid}/professions/{code}/progress` | | `{level, exp}`; `404 progress_not_found` when never worn |
| `PUT` | `/v1/players/{uuid}/professions/{code}/progress` | `{level, exp, expected?: {level, exp}}` | Creates or replaces. With `expected` only over that progress, or `409 progress_changed` |
| `POST` | `/v1/profession-wears` | `{playerUuid, professionCode?, cause}` | `{changed}` |
| `POST` | `/v1/profession-wears/time` | `{playerUuid, seconds}` | |
| `GET` | `/v1/profession-wears/totals?player=` | | `[{professionCode, wearers, times, playedSeconds}]` |
| `GET` | `/v1/profession-wears?profession=&limit=` | | the newest wears of a profession |
| `POST` | `/v1/skills`, `/v1/runes` | `{systemCode, displayName, item}` | Registering again replaces the name and item |
| `GET` | `/v1/skills`, `/v1/runes` | | `[{systemCode, displayName, item}]` |
| `DELETE` | `/v1/runes/{code}` | | Empties the slots that hold it; `404` `rune_not_found` |
| `GET` | `/v1/identities/{uuid}/skills`, `/v1/identities/{uuid}/runes` | | `{"<slot>": "<skillItem or runeCode>"}` |
| `PUT` | `/v1/identities/{uuid}/skills/{slot}` | `{skillItem, skill_code?, expect_empty?}`, `null` clears | `skillItem` is the whole serialized item, limited only by the size of the [body](../../central-api.md#bodies). `409 already_equipped` when another slot holds the skill with that `skill_code` |
| `PUT` | `/v1/identities/{uuid}/runes/{slot}` | `{runeCode, expect_empty?}`, `null` clears | At most 255 characters |
| `GET` | `/v1/identities/{uuid}/cosmetics` | | `{skin, aura}`, both `null` when nothing is saved |
| `PUT` | `/v1/identities/{uuid}/cosmetics` | `{skin}` and/or `{aura}` | A field left out is kept; a field sent as `null` is cleared |

With `expect_empty: true` a slot is only filled: `409 slot_taken` when it holds something, and `409 already_equipped` when
another slot holds the same. Of two servers that equip at once, one is refused.
