import type { Express } from 'express';
import type { Kysely } from 'kysely';
import type { Database } from '../../db/schema.js';
import type { Clock } from '../../lib/clock.js';
import type { Storage } from '../../storage/index.js';
import { requireCentralKey } from './guard.js';
import { createWindowLimiter, rateLimitCentral } from './rateLimit.js';
import {
  createApiKeyRepository,
  createApiKeyService,
  createCentralAuthenticator,
  createReplayGuard,
  type ApiKeyService,
  type CentralScope,
} from './keys/index.js';
import { createCentralIdentityRepository, createCentralIdentityRouter, type CentralIdentityRepository } from './identity/index.js';
import { createCentralEconomyRepository, createCentralEconomyRouter, type CentralEconomyRepository } from './economy/index.js';
import { createCentralMcagentsRepository, createCentralMcagentsRouter, type CentralMcagentsRepository } from './mcagents/index.js';
import { createCentralMembershipRepository, createCentralMembershipRouter, type CentralMembershipRepository } from './membership/index.js';
import { createCentralChatRepository, createCentralChatRouter, type CentralChatRepository } from './chat/index.js';
import { createCentralPackageRepository, createCentralPackageRouter, type CentralPackageRepository } from './packages/index.js';
import { createCentralLogRepository, createCentralLogRouter, type CentralLogRepository } from './mclog/index.js';
import { createCentralStoryRepository, createCentralStoryRouter, type CentralStoryRepository } from './mcstory/index.js';
import {
  createCentralMultiverseRouter,
  createCentralMultiverseServices,
  type CentralMultiverseServices,
} from './mcmultiverse/index.js';
import { createCentralRealmRouterFor, createCentralRealmServices, type CentralRealmServices } from './mcrealm/index.js';
import {
  createBrainRouter,
  createBrainService,
  createKnowledgeRepository,
  createLlmClient,
  type BrainService,
  type BrainSettings,
  type KnowledgeRepository,
  type LlmClient,
} from './brain/index.js';

export { requireCentralKey } from './guard.js';
export { CENTRAL_SCOPES, parseScopes, type ApiKeyService } from './keys/index.js';

/**
 * What the central plugin routes need: one repository per plugin family, and
 * the clock their timestamps come from.
 */
export interface CentralServices {
  readonly clock: Clock;
  readonly keys: ApiKeyService;
  readonly identity: CentralIdentityRepository;
  readonly economy: CentralEconomyRepository;
  readonly mcagents: CentralMcagentsRepository;
  readonly membership: CentralMembershipRepository;
  readonly chat: CentralChatRepository;
  readonly packages: CentralPackageRepository;
  readonly logs: CentralLogRepository;
  readonly stories: CentralStoryRepository;
  readonly multiverse: CentralMultiverseServices;
  readonly realm: CentralRealmServices;
  readonly knowledge: KnowledgeRepository;
  readonly brain: BrainService;
}

export interface CentralOptions {
  /** Where MCRealm world bundles are stored. */
  readonly storage: Storage;
  /** The largest world bundle accepted, in bytes. */
  readonly worldBundleMaxBytes?: number;
  readonly brain?: Partial<BrainSettings>;
  /** The AI API client; a test passes a fake. */
  readonly llm?: LlmClient;
}

const DEFAULT_BRAIN: BrainSettings = {
  agentModel: 'openrouter/free',
  embeddingModel: 'openai/text-embedding-3-small',
  apiUrl: 'https://openrouter.ai/api/v1',
  maxSteps: 5,
};

const DEFAULT_WORLD_BUNDLE_MAX_BYTES = 1024 * 1024 * 1024;

export function createCentralServices(db: Kysely<Database>, clock: Clock, options: CentralOptions): CentralServices {
  const logs = createCentralLogRepository(db);
  const knowledge = createKnowledgeRepository(db);
  const brain = createBrainService(
    options.llm ?? createLlmClient(),
    knowledge,
    logs,
    { ...DEFAULT_BRAIN, ...options.brain },
    clock,
  );
  return {
    clock,
    keys: createApiKeyService(createApiKeyRepository(db), clock),
    identity: createCentralIdentityRepository(db),
    economy: createCentralEconomyRepository(db),
    mcagents: createCentralMcagentsRepository(db),
    membership: createCentralMembershipRepository(db),
    chat: createCentralChatRepository(db),
    packages: createCentralPackageRepository(db),
    logs,
    stories: createCentralStoryRepository(db),
    multiverse: createCentralMultiverseServices(db),
    realm: createCentralRealmServices(db, {
      storage: options.storage,
      maxBytes: options.worldBundleMaxBytes ?? DEFAULT_WORLD_BUNDLE_MAX_BYTES,
    }),
    knowledge,
    brain,
  };
}

/** How the central routes are guarded. */
export interface CentralGuardSettings {
  /** `MCCENTRAL_SERVER_API_KEY`: accepted on every route family. */
  readonly masterKey: string;
  /** Requests one caller may send per minute, across every family. */
  readonly ratePerMinute: number;
}

/**
 * Mounts every central plugin route behind the key guard and the rate limit.
 *
 * Each family is mounted at its own exact prefix rather than under one shared
 * parent, because the released plugins already call these paths and one of
 * them -- `/v1` -- sits beside this service's own `/api/v1`. The guard is
 * attached per prefix with that family's scope, so it never sees a request
 * meant for anything else and a key scoped to one family opens no other.
 */
export function mountCentral(app: Express, central: CentralServices, settings: CentralGuardSettings): void {
  const auth = createCentralAuthenticator(settings.masterKey, central.keys, createReplayGuard(60_000, central.clock));
  const limit = rateLimitCentral(createWindowLimiter(settings.ratePerMinute, 60_000, central.clock));
  const guard = (scope: CentralScope) => [requireCentralKey(auth, scope), limit];
  app.use('/v1', guard('identity'), createCentralIdentityRouter(central.identity, central.clock));
  app.use('/api/economy', guard('economy'), createCentralEconomyRouter(central.economy, central.clock));
  app.use('/api/mcagents', guard('mcagents'), createBrainRouter(central.brain, central.knowledge));
  app.use('/api/mcagents', guard('mcagents'), createCentralMcagentsRouter(central.mcagents, central.clock));
  app.use('/api/mcmembership', guard('mcmembership'), createCentralMembershipRouter(central.membership, central.clock));
  app.use('/api/mcagents-chat', guard('mcagents-chat'), createCentralChatRouter(central.chat, central.clock));
  app.use('/api/mcpackage', guard('mcpackage'), createCentralPackageRouter(central.packages, central.clock));
  app.use('/api/mclog', guard('mclog'), createCentralLogRouter(central.logs, central.clock));
  app.use('/api/mcstory', guard('mcstory'), createCentralStoryRouter(central.stories, central.clock));
  app.use('/api/mcmultiverse', guard('mcmultiverse'), createCentralMultiverseRouter(central.multiverse, central.clock));
  app.use('/api/mcrealm', guard('mcrealm'), createCentralRealmRouterFor(central.realm, central.clock));
}
