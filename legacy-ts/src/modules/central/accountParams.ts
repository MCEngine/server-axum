import type { Request } from 'express';
import { z } from 'zod';
import { errors } from '../../errors.js';
import { pathParam } from '../../http/params.js';
import { uuidParam } from './http.js';

/** An account as the central plugin families key it: a type and a UUID. */
export interface AccountKey {
  accountType: string;
  accountUuid: string;
}

/**
 * An account type: `player`, `clan`, `guild`, or any type another plugin
 * defines, in lower-case snake_case up to the 50 characters the plugins store.
 */
export const accountTypeSchema = z.string().regex(/^[a-z][a-z0-9_]{0,49}$/, 'Not an account type.');

/** Reads the `:accountType/:accountUuid` pair every account route starts with. */
export function accountParam(req: Request): AccountKey {
  const type = accountTypeSchema.safeParse(pathParam(req, 'accountType'));
  if (!type.success) throw errors.badRequest('invalid_account_type', 'accountType is not an account type.');
  return { accountType: type.data, accountUuid: uuidParam(req, 'accountUuid') };
}
