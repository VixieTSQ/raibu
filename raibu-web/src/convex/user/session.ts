import { ConvexError, type Infer, v } from 'convex/values';
import { internalMutation, mutation, type MutationCtx, query, type QueryCtx } from '../_generated/server';
import type { Doc, Id } from '../_generated/dataModel';
import { assert, dayMilliseconds, deleteAllIn, generateToken, hashToken } from '../utils';
import { baseDatabaseMod, type ReaderCtx } from '../dbUtils';
import {
	createArgs,
	type FunctionArgs,
	type FunctionArgsOutput,
	type FunctionArgsOverwriteConvex
} from '../dbUtils/args';
import type { SchedulerCtx, WriterCtx } from '../dbUtils';
import { overwrite, type Overwrite } from '../dbUtils/overwrite';
import { internal } from '../_generated/api';
import type { BetterOmit, Expand } from 'convex-helpers';
import { brandedString } from 'convex-helpers/validators';
import type { MaybePromise } from '../utils';

export const sessionDurationMilliseconds = dayMilliseconds * 30;
export const sessionReauthenticationWindowMilliseconds = 10 * 1000;

export const createSession = async (ctx: WriterCtx & SchedulerCtx, userId: Id<'users'>) => {
	const token = generateToken() as Infer<VSessionToken>;
	const hashedToken = hashToken(token);

	{
		const sessions = await ctx.db.query('sessions')
			.withIndex("by_user_id", (q) => q.eq('userId', userId))
			.order("desc")
			.take(20);

		const lastSession = sessions.at(19);
		if (lastSession !== undefined) {
			await ctx.db.delete(lastSession._id);
		}
	}

	const id = await ctx.db.insert('sessions', {
		hashedToken,
		userId,
		expirationState: {
			state: "cannotYetRefresh"
		}
	});

	const expireFunctionId = await ctx.scheduler.runAfter(
		sessionDurationMilliseconds,
		internal.utilFunctions.deleteRow,
		{ rowId: id }
	);
	const setCanRefreshFunctionId = await ctx.scheduler.runAfter(
		sessionDurationMilliseconds / 2,
		internal.user.session.setCanRefresh,
		{ sessionId: id }
	);
	await ctx.db.patch(id, {
		expirationState: {
			state: "cannotYetRefresh",
			expireFunction: expireFunctionId,
			setCanRefreshFunction: setCanRefreshFunctionId
		}
	});

	return { id, token };
};

/*
	@param sessionId - This document must exist
*/
export const reauthenticateSession = async (ctx: WriterCtx & SchedulerCtx, sessionId: Id<'sessions'>) => {
	const session = await ctx.db.get(sessionId);
	assert(session !== null, "Session passed to reauthenticateSession must exist");

	if (session.expirationState.state === "reauthenticationVestige")
		throw new ConvexError("Already being reauthenticated");

	await deleteAllIn(
		ctx,
		ctx.db.query('sessions')
			.withIndex('by_user_id', (q) => q.eq('userId', session.userId))
			.filter((q) => q.neq(q.field('_id'), session._id))
	);

	if (session.expirationState.expireFunction !== undefined) {
		await ctx.scheduler.cancel(session.expirationState.expireFunction);
	}
	if (session.expirationState.state === "cannotYetRefresh" && session.expirationState.setCanRefreshFunction !== undefined) {
		await ctx.scheduler.cancel(session.expirationState.setCanRefreshFunction);
	}

	{
		const expireFunctionId = await ctx.scheduler.runAfter(
			sessionReauthenticationWindowMilliseconds,
			internal.utilFunctions.deleteRow,
			{ rowId: session._id }
		);

		await ctx.db.patch(session._id, {
			expirationState: {
				state: "reauthenticationVestige",
				expireFunction: expireFunctionId
			}
		});
	}

	return await createSession(ctx, session.userId);
};

const getSession = async (ctx: ReaderCtx, sessionToken: Infer<VSessionToken>) => {
	const hashedSessionToken = hashToken(sessionToken);

	const session = await ctx.db
		.query('sessions')
		.withIndex('by_token', (q) => q.eq('hashedToken', hashedSessionToken))
		.unique();
	if (session === null || Date.now() >= sessionDurationMilliseconds + session._creationTime) {
		return null;
	}

	return session;
};

export const vSessionToken = brandedString('sessionToken');
export type VSessionToken = typeof vSessionToken;

type TriState = 'required' | 'indifferent' | 'requiredNot';
export const withUser = <
	Ctx extends QueryCtx | MutationCtx,
	ArgsValidator extends FunctionArgs<any, any>,
	ReturnValue
>(
	args: ArgsValidator,
	handler: (
		ctx: Expand<BetterOmit<Ctx, 'auth'>>,
		args: Overwrite<
			FunctionArgsOutput<
				FunctionArgsOverwriteConvex<ArgsValidator, { sessionToken: VSessionToken }>
			>,
			{ session: Doc<'sessions'>; user: Doc<'users'> }
		>
	) => MaybePromise<ReturnValue>,
	requirements: { isVerified?: TriState; isAdmin?: TriState } = {}
) =>
	baseDatabaseMod<
		Ctx,
		FunctionArgsOverwriteConvex<ArgsValidator, { sessionToken: VSessionToken }>,
		ReturnValue
	>(args.overwriteConvex({ sessionToken: vSessionToken }), async (ctx, args) => {
		const session = await getSession(ctx, args.sessionToken);
		if (session === null) {
			throw new ConvexError('You are not signed in');
		}

		const user = await ctx.db.get(session.userId);
		if (user === null) throw new ConvexError('You are not signed in');

		if (user.attributes.isLocked) throw new ConvexError('You are not signed in');

		const defaultedRequirements = {
			isVerified: 'required',
			isAdmin: 'indifferent',
			...requirements
		} as const;

		if (defaultedRequirements.isVerified === 'required' && !user.attributes.isEmailVerified) {
			throw new ConvexError('Your email must be verified');
		}
		if (defaultedRequirements.isVerified === 'requiredNot' && user.attributes.isEmailVerified) {
			throw new ConvexError('Your email must not be already verified');
		}

		if (defaultedRequirements.isAdmin === 'required' && !user.attributes.isAdmin) {
			throw new ConvexError('You are not signed in');
		}
		if (defaultedRequirements.isAdmin === 'requiredNot' && user.attributes.isAdmin) {
			throw new ConvexError('You must not be an admin');
		}

		return await handler(ctx, overwrite(args, { session, user }));
	});

export const session = query(
	baseDatabaseMod(createArgs({ sessionToken: vSessionToken }), async (ctx, { sessionToken }) => {
		const session = await getSession(ctx, sessionToken);
		if (session === null) return { session: null };

		const user = await ctx.db.get(session.userId);
		if (user === null) return { session: null };

		const customer = await (async () => {
			const customer = await ctx.db
				.query('customers')
				.withIndex('by_user_id', (q) => q.eq('userId', user._id))
				.unique();
			if (customer === null) return null;

			const subscription = await (async () => {
				const subscription = await ctx.db
					.query('subscriptions')
					.withIndex('by_customer_id', (q) => q.eq('customerId', customer._id))
					.unique();
				if (subscription === null) return null;

				const defaultPaymentMethod = await (async () => {
					if (subscription.defaultPaymentMethodId === null) {
						return null;
					} else {
						const defaultPaymentMethodId = subscription.defaultPaymentMethodId;

						return await ctx.db.query('paymentMethods')
							.withIndex('by_payment_method_id', (q) => q.eq('paymentMethodId', defaultPaymentMethodId))
							.unique();
					}
				})();

				return {
					status: subscription.status,
					currency: subscription.currency,
					monthlySubtotal: subscription.monthlySubtotal,
					nextRenewalDate: subscription.nextRenewalDate,
					isCancelOnNextRenewal: subscription.isCancelOnNextRenewal,
					defaultPaymentMethod,
					plan: subscription.plan
				}
			})();


			return {
				billingAddress: customer.billingAddress,
				fullName: customer.fullName,
				subscription
			}
		})();

		return {
			session: {
				_id: session._id,
				canRefresh: session.expirationState.state === "canRefresh",
				user: {
					attributes: user.attributes,
					email: user.email,
					customer
				}
			}
		};
	})
);

export const setCanRefresh = internalMutation(
	baseDatabaseMod(
		createArgs({
			sessionId: v.id('sessions')
		}),
		async (ctx, { sessionId }) => {
			const session = await ctx.db.get(sessionId);
			if (session === null || session.expirationState.state !== "cannotYetRefresh") return;

			assert(session.expirationState.expireFunction !== undefined);

			await ctx.db.patch(sessionId, {
				expirationState: {
					state: "canRefresh",
					expireFunction: session.expirationState.expireFunction
				}
			});
		}
	)
);

export const refreshSession = mutation(
	withUser(
		createArgs({}),
		async (ctx, { session }) => {
			if (session.expirationState.state !== "canRefresh")
				throw new ConvexError('This session is not yet able to be refreshed');

			await ctx.db.delete(session._id);
			const { token: newSessionToken } = await createSession(ctx, session.userId);

			return newSessionToken;
		},
		{ isAdmin: 'indifferent', isVerified: 'indifferent' }
	)
);