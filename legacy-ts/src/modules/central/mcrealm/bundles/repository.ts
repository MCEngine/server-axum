import type { Kysely } from 'kysely';
import type { Database } from '../../../../db/schema.js';
import type { StoredObject } from '../../../../storage/index.js';

/** The current zipped folder of a world, as the routes show it. */
export interface Bundle {
  world_id: string;
  size_bytes: number;
  sha256: string;
  uploaded_by: string;
  updated_at: string;
}

/** Which stored object is each world's current bundle. */
export interface BundleRepository {
  current(worldId: string): Promise<(Bundle & { storage_key: string }) | undefined>;
  /** Makes `stored` the world's bundle and returns the storage key it replaced, if any. */
  replace(worldId: string, stored: StoredObject, serverId: string, at: string): Promise<string | undefined>;
}

export function createBundleRepository(db: Kysely<Database>): BundleRepository {
  return {
    current: async (worldId) => {
      const row = await db
        .selectFrom('mcrealm_world_bundles')
        .select(['world_id', 'storage_key', 'size_bytes', 'sha256', 'uploaded_by', 'updated_at'])
        .where('world_id', '=', worldId)
        .executeTakeFirst();
      return row === undefined ? undefined : { ...row, size_bytes: Number(row.size_bytes) };
    },

    replace: (worldId, stored, serverId, at) =>
      db.transaction().execute(async (trx) => {
        const held = await trx.selectFrom('mcrealm_world_bundles').select('storage_key').where('world_id', '=', worldId).executeTakeFirst();
        const values = { storage_key: stored.key, size_bytes: stored.sizeBytes, sha256: stored.sha256, uploaded_by: serverId, updated_at: at };
        if (held === undefined) {
          await trx.insertInto('mcrealm_world_bundles').values({ world_id: worldId, ...values, created_at: at }).execute();
        } else {
          await trx.updateTable('mcrealm_world_bundles').set(values).where('world_id', '=', worldId).execute();
        }
        return held?.storage_key;
      }),
  };
}
