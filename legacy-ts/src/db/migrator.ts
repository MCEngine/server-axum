import type { Kysely } from 'kysely';
import { Migrator, type Migration, type MigrationProvider } from 'kysely/migration';
import type { Database } from './schema.js';
import type { DialectTypes } from './types.js';
import { migration001Initial } from './migrations/001-initial.js';
import { migration002News } from './migrations/002-news.js';
import { migration003CentralIdentity } from './migrations/003-central-identity.js';
import { migration004CentralEconomy } from './migrations/004-central-economy.js';
import { migration005CentralMcagents } from './migrations/005-central-mcagents.js';
import { migration006CentralNetworkData } from './migrations/006-central-network-data.js';
import { migration007CentralKnowledge } from './migrations/007-central-knowledge.js';
import { migration008CentralMcstory } from './migrations/008-central-mcstory.js';
import { migration009McstoryAccounts } from './migrations/009-mcstory-accounts.js';
import { migration010CentralUniverse } from './migrations/010-central-universe.js';
import { migration011CentralApiKeys } from './migrations/011-central-api-keys.js';
import { migration012WorldAccess } from './migrations/012-world-access.js';
import { migration013AccountMembership } from './migrations/013-account-membership.js';
import { migration014RealmAccess } from './migrations/014-realm-access.js';
import { migration015RealmInstances } from './migrations/015-realm-instances.js';
import { migration016WorldBundles } from './migrations/016-world-bundles.js';
import { migration017SkillItems } from './migrations/017-skill-items.js';

/**
 * The migrations, in order, as a literal list.
 *
 * Kysely's file-system provider reads a directory at runtime, which does not
 * survive being compiled to `dist/` or bundled. Listing them means the set that
 * ships is the set that was compiled, and adding one is a visible diff here
 * rather than a file that silently is or is not present.
 */
export function migrations(types: DialectTypes): Record<string, Migration> {
  return {
    '001-initial': migration001Initial(types),
    '002-news': migration002News(types),
    '003-central-identity': migration003CentralIdentity(types),
    '004-central-economy': migration004CentralEconomy(types),
    '005-central-mcagents': migration005CentralMcagents(types),
    '006-central-network-data': migration006CentralNetworkData(types),
    '007-central-knowledge': migration007CentralKnowledge(types),
    '008-central-mcstory': migration008CentralMcstory(types),
    '009-mcstory-accounts': migration009McstoryAccounts(types),
    '010-central-universe': migration010CentralUniverse(types),
    '011-central-api-keys': migration011CentralApiKeys(types),
    '012-world-access': migration012WorldAccess(types),
    '013-account-membership': migration013AccountMembership(types),
    '014-realm-access': migration014RealmAccess(types),
    '015-realm-instances': migration015RealmInstances(types),
    '016-world-bundles': migration016WorldBundles(types),
    '017-skill-items': migration017SkillItems(types),
  };
}

class StaticProvider implements MigrationProvider {
  constructor(private readonly types: DialectTypes) {}
  getMigrations(): Promise<Record<string, Migration>> {
    return Promise.resolve(migrations(this.types));
  }
}

export interface MigrateResult {
  readonly applied: readonly string[];
}

/** Runs every pending migration. Idempotent: a second call applies nothing. */
export async function migrateToLatest(
  db: Kysely<Database>,
  types: DialectTypes,
): Promise<MigrateResult> {
  const migrator = new Migrator({ db, provider: new StaticProvider(types) });
  const { error, results } = await migrator.migrateToLatest();

  if (error) {
    const failed = results?.find((r) => r.status === 'Error')?.migrationName;
    throw new Error(
      `Migration failed${failed ? ` at ${failed}` : ''}: ${
        error instanceof Error ? error.message : String(error)
      }`,
    );
  }

  return { applied: (results ?? []).map((r) => r.migrationName) };
}
