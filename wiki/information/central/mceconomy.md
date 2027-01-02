# MCEconomy, Market and SlayerRewards

[Back to Central Plugin API](../central-api.md)

One `POST` route for each plugin, with snake_case fields. `action` in the body names the operation; an unknown one is
`400 unknown_action` with the known ones in `details.known`. An amount of money is a whole number of up to 64 bits. The
answers write it as a text, and a request may use a text or a number.

## `POST /api/economy`

| `action` | Fields | Answer |
|---|---|---|
| `create_account` | `account_type`, `account_uuid` | `{account}`; an existing account is returned as it is |
| `get_account` | `account_type`, `account_uuid` | `{account}`, `null` when there is none |
| `create_currency` | `system_code`, `display_name`, `is_transferable` (default `true`) | `{currency}` with its numeric `id`; a known code has its name and flag updated |
| `get_currencies` | | `{currencies: [...]}` |
| `get_wallet` | `account_type`, `account_uuid`, `currency_id` | `{wallet}`, opened at `"0"` (with its account) the first time; `404 currency_not_found` |
| `change_balances` | `operation_id` (a UUID), `changes`, `logs` | `{applied: true, wallets}`, one wallet for each change and in their order; `409 balance_refused` |

`change_balances` is the only way to change money. It does everything or nothing, for at most 1000 changes and 1000
logs.

- A change is `{account_type, account_uuid, currency_id, amount, minimum?, maximum?, set?}`. `amount` is added, and a
  negative one is taken. With `set: true` it is the new balance. `minimum` (default 0) and `maximum` are the limits of
  the balance after the change. When one is passed, nothing changes and the answer is `409 balance_refused`.
- A log is `{account_type, account_uuid, scope, currency_id, amount}` with the optional `transaction_uuid`,
  `reference_type` and `reference_id`.
- A repeated `operation_id` changes nothing and answers the balances of now, so a request whose answer was lost can be
  sent again with the same id. The server knows an id for 24 hours.

## `POST /api/economy/market`

| `action` | Fields | Answer |
|---|---|---|
| `save_item` | `market_name`, `item_index`, `metadata`, `buy_price`, `sell_price`, `currency`, `amount` | `{success: true}`; replaces the item at that index |
| `get_item` | `market_name`, `item_index` | `{item}`, `null` when there is none |
| `get_items` | `market_name` | `{items}`, by index |
| `list_markets` | | `{markets}`, by name |
| `delete_item` | `market_name`, `item_index` | `{success}`: whether there was one to delete |

## `POST /api/economy/slayerrewards`

| `action` | Fields | Answer |
|---|---|---|
| `log_kill` | `player_uuid`, `mob_type`, and optional `world`, `x`, `y`, `z` | `{success: true}` |
| `log_reward` | `player_uuid`, `mob_type`, `currency`, `amount` | `{success: true}` |
| `get_kills` | `player_uuid`, `limit` (1 to 1000, default 50) | `{kills}`, newest first. An entry is kept for 90 days |
| `get_rewards` | `player_uuid`, `limit` (1 to 1000, default 50) | `{rewards}`, newest first. The same |
