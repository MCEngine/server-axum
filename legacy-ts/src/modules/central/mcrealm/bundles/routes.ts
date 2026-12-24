import type { Request, Router } from 'express';
import { errors } from '../../../../errors.js';
import { iso, type Clock } from '../../../../lib/clock.js';
import { StorageLimitError, type Storage, type StoredObject } from '../../../../storage/index.js';
import { CONTENT_SHA256_HEADER } from '../../guard.js';
import { uuidParam } from '../../http.js';
import type { LeaseRepository } from '../instances/leases.js';
import type { BundleRepository } from './repository.js';

/** What the bundle routes need: the rows, the bytes, who holds each world, and the size cap. */
export interface BundleServices {
  bundles: BundleRepository;
  storage: Storage;
  leases: LeaseRepository;
  maxBytes: number;
}

const UPLOAD_TYPES = new Set(['application/zip', 'application/octet-stream']);

/** The declared SHA-256 of an upload; refuses a request that names none. */
function declaredSha256(req: Request): string {
  const declared = req.get(CONTENT_SHA256_HEADER);
  if (declared === undefined || !/^[0-9a-f]{64}$/.test(declared)) {
    throw errors.badRequest('content_sha256_required', `Send the body's SHA-256 in ${CONTENT_SHA256_HEADER}.`);
  }
  return declared;
}

/** Streams the body into storage, turning a body past the cap into a 413. */
async function storeBody(req: Request, services: BundleServices): Promise<StoredObject> {
  try {
    return await services.storage.putStream(req, services.maxBytes);
  } catch (error) {
    if (error instanceof StorageLimitError) {
      throw errors.payloadTooLarge('bundle_too_large', 'The world bundle is larger than the server accepts.', { max_bytes: services.maxBytes });
    }
    throw error;
  }
}

/**
 * `GET /worlds/:worldId/bundle/info`, `GET /worlds/:worldId/bundle` and
 * `PUT /worlds/:worldId/bundle/:serverId`: the zipped world folder an
 * instance downloads before loading a world and uploads when it unloads it.
 * Only the instance holding the world's lease may upload. The bytes are
 * stored as given and never unpacked here.
 */
export function mountBundleRoutes(router: Router, services: BundleServices, clock: Clock): void {
  const { bundles, storage, leases } = services;

  router.get('/worlds/:worldId/bundle/info', async (req, res) => {
    const bundle = await bundles.current(uuidParam(req, 'worldId'));
    if (bundle === undefined) throw errors.notFound('bundle_not_found', 'This world has no uploaded bundle.');
    const { storage_key: _key, ...shown } = bundle;
    res.json({ bundle: shown });
  });

  router.get('/worlds/:worldId/bundle', async (req, res) => {
    const bundle = await bundles.current(uuidParam(req, 'worldId'));
    if (bundle === undefined) throw errors.notFound('bundle_not_found', 'This world has no uploaded bundle.');
    res.setHeader('Content-Type', 'application/zip');
    res.setHeader('Content-Length', String(bundle.size_bytes));
    res.setHeader(CONTENT_SHA256_HEADER, bundle.sha256);
    (await storage.open(bundle.storage_key)).pipe(res);
  });

  router.put('/worlds/:worldId/bundle/:serverId', async (req, res) => {
    const worldId = uuidParam(req, 'worldId');
    const serverId = uuidParam(req, 'serverId');
    if (!UPLOAD_TYPES.has((req.get('content-type') ?? '').split(';')[0]!.trim())) {
      throw errors.badRequest('invalid_content_type', 'Upload a bundle as application/zip.');
    }
    const declared = declaredSha256(req);
    const holder = await leases.locate(worldId, clock.now());
    if (holder?.server_id !== serverId) throw errors.conflict('lease_not_held', 'Only the instance holding this world\'s lease uploads its bundle.');

    const stored = await storeBody(req, services);
    if (stored.sha256 !== declared) {
      await storage.delete(stored.key);
      throw errors.badRequest('checksum_mismatch', 'The body does not match its declared SHA-256.');
    }
    const replaced = await bundles.replace(worldId, stored, serverId, iso(clock.now()));
    if (replaced !== undefined) await storage.delete(replaced);
    res.json({ bundle: { world_id: worldId, size_bytes: stored.sizeBytes, sha256: stored.sha256, uploaded_by: serverId } });
  });
}
