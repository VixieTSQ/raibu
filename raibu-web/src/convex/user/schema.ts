import { literals } from 'convex-helpers/validators';
import { v, type Infer } from 'convex/values';
import type { DataModel } from '../_generated/dataModel';
import { assert, deleteAllIn, minuteMilliseconds } from '../utils';
import { components, internal } from '../_generated/api';
import { TableTriggers } from '../dbUtils/triggers';
import { defineTable } from 'convex/server';
import { TableAggregate } from '@convex-dev/aggregate';

const userAttributesSchema = v.object({
	isEmailVerified: v.boolean(),
	isLocked: v.boolean(),
	isAdmin: v.boolean()
});
export type UserAttributes = Partial<Infer<typeof userAttributesSchema>>;

export const aggregateUsers = new TableAggregate<{
	Key: number;
	DataModel: DataModel;
	TableName: 'users';
}>(components.aggregateUsers, {
	sortKey: (doc) => doc._creationTime
});
export const userTableSchema = defineTable({
	email: v.string(),
	hashedPassword: v.string(),
	attributes: userAttributesSchema
})
	.index('by_email', ['email'])
	.searchIndex('search_email', {
		searchField: 'email'
	})
export const userTableTriggers = new TableTriggers('users')
	.addTransformTrigger('email', (email) => email.toLowerCase())
	.addDeleteTrigger(async ({ ctx, id: userId }) => {
		await deleteAllIn(
			ctx,
			ctx.db.query('streams').withIndex('by_user_id', (q) => q.eq('userId', userId))
		);

		await deleteAllIn(
			ctx,
			ctx.db.query('sessions').withIndex('by_user_id', (q) => q.eq('userId', userId))
		);

		{
			const task = await ctx.db
				.query('stripeUserTasks')
				.withIndex('by_user_id_and_status', (q) => q.eq('userId', userId).eq('task.status', "inProgress"))
				.unique();

			if (task !== null) {
				assert(task.task.status === 'inProgress')

				const expireFunctionId = await ctx.scheduler.runAfter(
					minuteMilliseconds / 2,
					internal.utilFunctions.deleteRow,
					{ rowId: task._id }
				);

				if (task.task.args.type === "noOp") {
					await ctx.db.patch(task._id, {
						task: {
							status: "success",
							expireFunction: expireFunctionId
						}
					});
				} else {
					await ctx.db.patch(task._id, {
						task: {
							status: "error",
							error: "User does not exist",
							expireFunction: expireFunctionId
						}
					});
				}
			}
		}

		await ctx.scheduler.runAfter(
			0,
			internal.stripe.invalidation.deleteInvalidationTasks,
			{ userId }
		);

		{
			const customer = await ctx.db
				.query('customers')
				.withIndex('by_user_id', (q) => q.eq('userId', userId))
				.unique();
			assert(customer === null, "Customer must be deleted before deleting customer");
		}
	})
	.addAggregateTrigger(aggregateUsers);

export const emailVerificationCodesTableSchema = defineTable({
	userId: v.id('users'),
	code: v.string(),
	data: v.union(
		v.object({
			type: v.literal('new')
		}),
		v.object({
			type: v.literal('replace'),
			newEmail: v.string()
		})
	),
	expireFunction: v.optional(v.id('_scheduled_functions'))
})
	.index('by_user_and_type', ['userId', 'data.type'])
	.index('by_user_and_type_and_new_email', ['userId', 'data.type', 'data.newEmail'])
	.index('by_code_and_user', ['code', 'userId'])
export const emailVerificationCodesTableTriggers = new TableTriggers('emailVerificationCodes')
	.addDeleteTrigger(async ({ ctx, id }) => {
		const code = await ctx.db.get(id);

		if (code !== null && code.expireFunction !== undefined) {
			await ctx.scheduler.cancel(code.expireFunction);
		}
	});

export const authenticationTokensTableSchema = defineTable({
	userId: v.id('users'),
	token: v.string(),
	type: literals('passwordReset', 'accountLocked'),
	expireFunction: v.optional(v.id('_scheduled_functions'))
})
	.index('by_user_and_type', ['userId', 'type'])
	.index('by_token_and_type', ['token', 'type'])
export const authenticationTokensTableTriggers = new TableTriggers('authenticationTokens')
	.addDeleteTrigger(async ({ ctx, id }) => {
		const token = await ctx.db.get(id);

		if (token !== null && token.expireFunction !== undefined) {
			await ctx.scheduler.cancel(token.expireFunction);
		}
	});

export const sessionTableSchema = defineTable({
	userId: v.id('users'),
	hashedToken: v.string(),
	expirationState: v.union(
		v.object({
			state: v.literal('cannotYetRefresh'),
			setCanRefreshFunction: v.optional(v.id('_scheduled_functions')),
			expireFunction: v.optional(v.id('_scheduled_functions'))
		}),
		v.object({
			state: v.literal('canRefresh'),
			expireFunction: v.id('_scheduled_functions')
		}),
		v.object({
			state: v.literal('reauthenticationVestige'),
			expireFunction: v.id('_scheduled_functions')
		})
	)
})
	.index('by_token', ['hashedToken'])
	.index('by_user_id', ['userId'])
export const sessionTableTriggers = new TableTriggers('sessions')
	.addDeleteTrigger(async ({ ctx, id }) => {
		const session = await ctx.db.get(id);
		if (session === null) return;

		if (session.expirationState.expireFunction !== undefined) {
			await ctx.scheduler.cancel(session.expirationState.expireFunction);
		}

		if (session.expirationState.state === "cannotYetRefresh" && session.expirationState.setCanRefreshFunction !== undefined) {
			await ctx.scheduler.cancel(session.expirationState.setCanRefreshFunction);
		}
	});

export const streamsTableSchema = defineTable({
	userId: v.id('users'),
	name: v.string(),
	publicStreamKey: v.string(),
	privateStreamKey: v.string()
})
	.index('by_user_id', ['userId'])
	.index('by_public_stream_key', ['publicStreamKey'])
	.index('by_private_stream_key', ['privateStreamKey']);
export const streamsTableTriggers = new TableTriggers('streams')
	.addDeleteTrigger(async ({ ctx, id }) => {
		const activeStream = await ctx.db.query("activeStreams")
			.withIndex('by_stream_id', (q) => q.eq('streamId', id))
			.unique();

		if (activeStream !== null) {
			await ctx.db.delete(activeStream._id);
		}
	});

export const activeStreamsTableSchema = defineTable({
	streamId: v.id('streams'),
	heartbeat: v.object({
		lastHeartbeatTimestamp: v.int64(),
		expireFunction: v.optional(v.id('_scheduled_functions'))
	}),
	server: v.id("servers"),
	isReady: v.boolean()
}).index('by_stream_id', ['streamId']);
export const activeStreamsTableTriggers = new TableTriggers('activeStreams')
	.addDeleteTrigger(async ({ ctx, id }) => {
		const activeStream = await ctx.db.get(id);

		if (activeStream !== null && activeStream.heartbeat.expireFunction !== undefined) {
			await ctx.scheduler.cancel(activeStream.heartbeat.expireFunction);
		}
	});