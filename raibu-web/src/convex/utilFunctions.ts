import { v, type VString } from 'convex/values';
import type { Id, TableNames } from './_generated/dataModel';
import { internalMutation, mutation } from './_generated/server';
import { baseDatabaseMod } from './dbUtils';
import { createArgs } from './dbUtils/args';

export const deleteRow = internalMutation(
	baseDatabaseMod(
		createArgs({
			rowId: v.string() as VString<Id<TableNames>, 'required'>
		}),
		async (ctx, { rowId }) => {
			await ctx.db.delete(rowId);
		}
	)
);

export const getServerTime = mutation(
	baseDatabaseMod(createArgs({}), () => {
		return Date.now();
	})
);
