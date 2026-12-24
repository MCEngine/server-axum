import type { Router } from 'express';
import type { Clock } from '../../../lib/clock.js';
import { createCentralRealmRouter } from './routes.js';
import type { CentralRealmServices } from './services.js';

export type { CentralRealmRepository, Realm, RealmType } from './repository.js';
export { createCentralRealmServices, type CentralRealmServices } from './services.js';

export function createCentralRealmRouterFor(services: CentralRealmServices, clock: Clock): Router {
  return createCentralRealmRouter(services, clock);
}
