import { createSession, withUser } from './session';
import { sendAccountLockNotificationEmail, sendEmailVerificationEmail } from '../email';
import type { Id } from '../_generated/dataModel';
import { assert, deleteAllIn, succeed } from '../utils';
import type { ReaderCtx, RunMutationCtx, SchedulerCtx, WriterCtx } from '../dbUtils';
import { components } from '../_generated/api';
import { RateLimiter, MINUTE, SECOND } from '@convex-dev/rate-limiter';
import { hash, verify } from './password';
import { aggregateUsers, type UserAttributes } from './schema';
import { mutation, query } from '../_generated/server';
import { createArgs, createZodArgs } from '../dbUtils/args';
import { ConvexError, v } from 'convex/values';
import { email as zEmail, password as zPassword } from '../../lib/components/form/schemas';
import { z } from 'zod/v4';
import { enqueueUserTask } from '../stripe/userTasks';

export const createUser = async (
	ctx: WriterCtx,
	email: string,
	password: string,
	attributes: UserAttributes = {}
) => {
	email = email.toLowerCase();

	const hashedPassword = hash(password);

	{
		const existing = await ctx.db
			.query('users')
			.withIndex('by_email', (q) => q.eq('email', email))
			.unique();

		if (existing !== null) {
			return { error: 'alreadyExists' as const };
		}
	}

	return await ctx.db.insert('users', {
		email,
		hashedPassword,
		attributes: {
			isEmailVerified: false,
			isLocked: false,
			isAdmin: false,
			...(attributes ?? {})
		}
	});
};

export const signupUser = async (
	ctx: WriterCtx & SchedulerCtx & RunMutationCtx,
	email: string,
	password: string
) => {
	const user = await createUser(ctx, email, password);
	if (typeof user === 'object') return user;

	const [session, _] = await Promise.all([
		createSession(ctx, user),
		sendEmailVerificationEmail(ctx, {
			type: 'verifyCurrentEmail',
			userId: user
		})
	]);

	return { user, session };
};

export const verifyPassword = async (ctx: ReaderCtx, userId: Id<'users'>, password: string) => {
	const user = await ctx.db.get(userId);
	assert(user !== null);

	const isPasswordValid = verify(user.hashedPassword, password);

	if (user.attributes.isLocked) {
		if (isPasswordValid) {
			return { error: 'User is locked' as const, user };
		} else {
			return { error: 'User does not exist' as const };
		}
	}

	if (!isPasswordValid) {
		return { error: 'Password is invalid' as const, user };
	}

	return user;
};

export const verifyLogin = async (ctx: ReaderCtx, email: string, password: string) => {
	const user = await ctx.db
		.query('users')
		.withIndex('by_email', (q) => q.eq('email', email.toLowerCase()))
		.unique();

	if (user === null) {
		// For security, we hash the password anyways so that our response times
		// are the same with invalid username && invalid password.
		hash(password);

		return { error: 'User does not exist' as const };
	}

	return await verifyPassword(ctx, user._id, password);
};

export const lockAccount = async (
	ctx: WriterCtx & RunMutationCtx & SchedulerCtx,
	userId: Id<'users'>
) => {
	const user = await ctx.db.get(userId);
	assert(user !== null);

	await ctx.db.patch(userId, {
		attributes: {
			...user.attributes,
			isLocked: true
		}
	});

	await deleteAllIn(
		ctx,
		ctx.db.query('sessions').withIndex('by_user_id', (q) => q.eq('userId', userId))
	);

	await sendAccountLockNotificationEmail(ctx, user._id);
};

export const userRateLimiter = new RateLimiter(components.rateLimiter, {
	accountLockNotificationEmail: {
		kind: 'token bucket',
		rate: 30,
		period: MINUTE,
		maxReserved: 1
	},
	userWrongPassword: { kind: 'token bucket', rate: 15, period: MINUTE, maxReserved: 10 },
	passwordResetRequest: { kind: 'token bucket', rate: 15, period: MINUTE, maxReserved: 1 },
	emailVerificationAttempt: { kind: 'token bucket', rate: 10, period: SECOND, maxReserved: 10 },
	currentEmailVerificationSend: { kind: 'token bucket', rate: 1, period: MINUTE, maxReserved: 10 },
	updateEmailVerificationSend: { kind: 'token bucket', rate: 1, period: MINUTE, maxReserved: 10 },
	updateUserInformation: { kind: 'token bucket', rate: 15, period: SECOND, maxReserved: 10 },
	checkCheckoutSessionCustomer: {
		kind: 'token bucket',
		rate: 20,
		period: SECOND,
		maxReserved: 3
	}
});

export const users = query(
	withUser(createArgs({
		query: v.union(
			v.object({
				type: v.literal("page"),
				page: v.number()
			}),
			v.object({
				type: v.literal("search"),
				search: v.string()
			})
		)
	}), async (ctx, { query }) => {
		const count = await aggregateUsers.count(ctx);

		const results = await (async () => {
			if (query.type === "page") {
				const offset = (query.page * -20) + -1;

				if (count < Math.abs(offset)) return [];

				const { key } = await aggregateUsers.at(ctx, offset);

				return await ctx.db
					.query('users')
					.withIndex('by_creation_time', (q) =>
						q.lte('_creationTime', key)
					)
					.order('desc')
					.take(20);
			} else {
				{
					const userId = ctx.db.normalizeId('users', query.search);
					if (userId !== null) {
						const user = await ctx.db.get(userId)
						if (user !== null) return [user];
					}
				}

				return await ctx.db
					.query('users')
					.withSearchIndex('search_email', (q) => q.search('email', query.search))
					.take(20);
			}
		})()

		return {
			page: results.map((user) => ({
				_id: user._id,
				_creationTime: user._creationTime,
				email: user.email,
				attributes: user.attributes
			})),
			count,
			query
		};
	}, { isAdmin: "required" })
);

export const adminCreateUser = mutation(
	withUser(createZodArgs({
		email: zEmail,
		password: zPassword,
		sendVerificationEmail: z.boolean()
	}), async (ctx, { email, password, sendVerificationEmail }) => {
		const user = await createUser(ctx, email, password);
		if (typeof user === 'object') {
			return {
				errors: [],
				properties: {
					email: {
						errors: ['A user with this email already exists']
					}
				}
			};
		}

		if (sendVerificationEmail) {
			await sendEmailVerificationEmail(ctx, {
				type: 'verifyCurrentEmail',
				userId: user
			});
		}

		return succeed(null);
	}, { isAdmin: "required" })
);

export const adminPatchUserAttributes = mutation(
	withUser(createArgs({
		userToPatchId: v.id('users'),
		isEmailVerified: v.optional(v.boolean()),
		isLocked: v.optional(v.boolean()),
		isAdmin: v.optional(v.boolean())
	}), async (ctx, { userToPatchId, isEmailVerified, isLocked, isAdmin }) => {
		const userToPatch = await ctx.db.get(userToPatchId);
		if (userToPatch === null) throw new ConvexError("User does not exist");

		const newAttributes = userToPatch.attributes;
		if (isAdmin !== undefined) newAttributes.isAdmin = isAdmin;
		if (isEmailVerified !== undefined) newAttributes.isEmailVerified = isEmailVerified;
		if (isLocked !== undefined) newAttributes.isLocked = isLocked;

		await ctx.db.patch(userToPatch._id, {
			attributes: newAttributes
		});
	}, { isAdmin: "required" })
);

export const adminDeleteUser = mutation(
	withUser(createArgs({
		userToDeleteId: v.id('users'),
	}), async (ctx, { userToDeleteId }) => {
		const userToDelete = await ctx.db.get(userToDeleteId);
		if (userToDelete === null) throw new ConvexError("User does not exist");

		return await enqueueUserTask(ctx, userToDelete._id, { type: "deleteUser", cancelling: true });
	}, { isAdmin: "required" })
);