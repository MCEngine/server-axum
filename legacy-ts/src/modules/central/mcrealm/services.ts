import type { Kysely } from 'kysely';
import type { Database } from '../../../db/schema.js';
import {
  createPageStore,
  createUniverseRepository,
  createWorldAccess,
  type PageStore,
  type UniverseRepository,
  type WorldAccess,
} from '../universe/index.js';
import { createAccessRuleStore, type AccessRuleStore } from '../access/index.js';
import { createCentralRealmRepository, type CentralRealmRepository } from './repository.js';
import { createInstanceServices, type InstanceServices } from './instances/index.js';
import { createBundleRepository, type BundleServices } from './bundles/index.js';
import type { Storage } from '../../../storage/index.js';

/** MCRealm's central storage: the shared tables, its realms, and its pages kept per realm. */
export interface CentralRealmServices {
  readonly universe: UniverseRepository;
  readonly realms: CentralRealmRepository;
  readonly pages: PageStore;
  readonly worldAccess: WorldAccess;
  readonly realmRules: AccessRuleStore;
  readonly instances: InstanceServices;
  readonly bundles: BundleServices;
}

/** Where world bundles go and how large one may be. */
export interface BundleStorage {
  storage: Storage;
  maxBytes: number;
}

export function createCentralRealmServices(db: Kysely<Database>, bundleStorage: BundleStorage): CentralRealmServices {
  const instances = createInstanceServices(db);
  return {
    universe: createUniverseRepository(db),
    realms: createCentralRealmRepository(db),
    pages: createPageStore(db, {
      inventory: 'mcrealm_account_inventory',
      enderchest: 'mcrealm_account_enderchest',
      equipment: 'mcrealm_account_equipment',
    }),
    worldAccess: createWorldAccess(db),
    realmRules: createAccessRuleStore(db, { table: 'mcrealm_realm_access', subjectColumn: 'realm_id' }),
    instances,
    bundles: { bundles: createBundleRepository(db), leases: instances.leases, ...bundleStorage },
  };
}
