/**
 * Issues, lists and revokes scoped central API keys against the configured
 * database: `npm run central-key -- create lobby-1 mcrealm,mcmultiverse`.
 *
 * The only entry point beside `src/index.ts`; like it, it reads the
 * environment through `loadConfig` and nowhere else.
 */
import { loadConfig } from '../config.js';
import { createDatabase, dialectTypes, migrateToLatest } from '../db/index.js';
import { systemClock } from '../lib/clock.js';
import { createApiKeyRepository, createApiKeyService } from '../modules/central/keys/index.js';
import { parseCentralKeyArgs, runCentralKeyCommand } from './centralKeyCommand.js';

const config = loadConfig();
let command;
try {
  command = parseCentralKeyArgs(process.argv.slice(2));
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(2);
}

const database = await createDatabase(config);
try {
  await migrateToLatest(database.db, dialectTypes(config.DATABASE_PROVIDER));
  const keys = createApiKeyService(createApiKeyRepository(database.db), systemClock);
  for (const line of await runCentralKeyCommand(command, keys)) console.log(line);
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
} finally {
  await database.close();
}
