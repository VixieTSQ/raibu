import { internalMutation } from './_generated/server';
import { baseDatabaseMod } from './dbUtils';
import { createArgs } from './dbUtils/args';
import { faker } from '@faker-js/faker';
import { createUser } from './user';
import schema from './schema';
import { deleteAllIn } from './utils';
import { internal } from './_generated/api';
import { getAdminPassword, getIsDev } from './env';

export const init = internalMutation(
	baseDatabaseMod(createArgs({}), async (ctx) => {
		if (getIsDev()) {
			for (const table of Object.keys(schema.tables) as (keyof typeof schema.tables)[]) {
				await deleteAllIn(ctx, ctx.db.query(table));
			}

			for (let i = 0; i < 50; i++) {
				ctx.scheduler.runAfter(0, internal.init.createFakeUser)
			}
		}

		await createUser(ctx, 'contact@raibu.stream', getAdminPassword(), {
			isEmailVerified: true,
			isLocked: false,
			isAdmin: true
		});
	})
);

export const createFakeUser = internalMutation(
	baseDatabaseMod(createArgs({}), async (ctx) => {
		faker.seed();

		await createUser(ctx, faker.internet.email(), faker.internet.password());
	})
);