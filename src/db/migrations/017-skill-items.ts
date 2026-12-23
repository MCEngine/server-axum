import { sql, type Kysely } from 'kysely';
import type { Migration } from 'kysely/migration';
import type { DialectTypes } from '../types.js';

const TABLE = 'mcidentity_equipped_skills';
const OLD = `${TABLE}_old`;

/**
 * Gives an equipped skill room for a whole serialized item.
 *
 * MCIdentitySkills stores the item itself in the slot, not a code, and that is
 * far longer than the 255 characters migration 003 allowed. Runes hold a code
 * and keep their column. The table is rebuilt because SQLite cannot change a
 * column's type.
 */
export function migration017SkillItems(t: DialectTypes): Migration {
  return {
    async up(db: Kysely<unknown>): Promise<void> {
      await rebuild(db, t, t.longText, 'pk_mcidentity_equipped_skill_items');
    },

    async down(db: Kysely<unknown>): Promise<void> {
      // An item the narrow column cannot hold has no home there.
      await sql`delete from ${sql.table(TABLE)} where length(item_code) > 255`.execute(db);
      await rebuild(db, t, 'varchar(255)', 'pk_mcidentity_equipped_skills');
    },
  };
}

/**
 * Copies the table into one whose item column has the given type. The key name
 * differs per layout: on PostgreSQL it must be unique while both tables exist.
 */
async function rebuild(db: Kysely<unknown>, t: DialectTypes, itemType: string, keyName: string): Promise<void> {
  await db.schema.alterTable(TABLE).renameTo(OLD).execute();
  await db.schema
    .createTable(TABLE)
    .addColumn('player_uuid', 'varchar(36)', (c) => c.notNull())
    .addColumn('slot', 'integer', (c) => c.notNull())
    .addColumn('item_code', sql.raw(itemType), (c) => c.notNull())
    .addColumn('updated_at', sql.raw(t.timestamp), (c) => c.notNull())
    .addPrimaryKeyConstraint(keyName, ['player_uuid', 'slot'])
    .execute();
  await sql`
    insert into ${sql.table(TABLE)} (player_uuid, slot, item_code, updated_at)
    select player_uuid, slot, item_code, updated_at from ${sql.table(OLD)}
  `.execute(db);
  await db.schema.dropTable(OLD).execute();
}
