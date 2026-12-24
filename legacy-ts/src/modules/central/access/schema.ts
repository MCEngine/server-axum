import { z } from 'zod';
import { strictObject, uuidSchema } from '../http.js';
import { accountTypeSchema } from '../accountParams.js';

/** A membership type: lower-case snake_case, up to 50 characters. */
export const membershipTypeSchema = z.string().regex(/^[a-z][a-z0-9_]{0,49}$/, 'Not a membership type.');

/** One access rule as a request body carries it. */
export const accessRuleSchema = z.discriminatedUnion('rule', [
  strictObject({ rule: z.literal('require'), membership_type: membershipTypeSchema }),
  strictObject({ rule: z.enum(['allow', 'deny']), account_type: accountTypeSchema, account_uuid: uuidSchema }),
]);

export const accessRulesSchema = strictObject({ rules: z.array(accessRuleSchema).max(200) });
