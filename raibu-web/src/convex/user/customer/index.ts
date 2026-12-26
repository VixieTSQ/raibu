import type { BetterOmit } from 'convex-helpers';
import { userRateLimiter } from '..';
import { updateNameSchema } from '../../../lib/components/form/schemas';
import {
	action,
	internalMutation,
	mutation,
	type MutationCtx,
	query,
	type QueryCtx
} from '../../_generated/server';
import {
	createArgs,
	createZodArgs,
	type FunctionArgs,
	type FunctionArgsOutput,
	type FunctionArgsOverwriteConvex
} from '../../dbUtils/args';
import { vSessionToken, type VSessionToken, withUser } from '../session';
import { overwrite, type Overwrite } from '../../dbUtils/overwrite';
import { ConvexError, v } from 'convex/values';
import type { MaybePromise } from '../../utils';
import type { Doc, Id } from '../../_generated/dataModel';
import type { Expand } from 'convex/server';
import { enqueueUserTask } from '../../stripe/userTasks';
import { invalidate as invalidateUser } from '../../stripe/invalidation';
import { getStripe } from '../../stripe/schema';
import { aggregateInvoices } from '../../stripe/schema';
import { getBoundsCheckedAggregatePage, succeed, unreachable } from '../../utils';
import { baseAddressSchema, validateAddress } from '../../countryAddressLayouts';
import { baseActionMod, baseDatabaseMod } from '../../dbUtils';
import { internal } from '../../_generated/api';
import Stripe from 'stripe';
import { assert } from '../../utils';

export const withCustomer = <
	Ctx extends QueryCtx | MutationCtx,
	ArgsValidator extends FunctionArgs<any, any>,
	ReturnValue
>(
	args: ArgsValidator,
	handler: (
		ctx: Expand<BetterOmit<Ctx, 'auth'>>,
		args: Overwrite<
			Overwrite<
				FunctionArgsOutput<
					FunctionArgsOverwriteConvex<ArgsValidator, { sessionToken: VSessionToken }>
				>,
				{ session: Doc<'sessions'>; user: Doc<'users'> }
			>,
			{ customer: Doc<'customers'> }
		>
	) => MaybePromise<ReturnValue>
) =>
	withUser<Ctx, ArgsValidator, ReturnValue>(args, async (ctx, args) => {
		const customer = await ctx.db
			.query('customers')
			.withIndex('by_user_id', (q) => q.eq('userId', args.user._id))
			.unique();

		if (customer === null) {
			throw new ConvexError('You must be a customer');
		}

		return await handler(ctx, overwrite(args, { customer }));
	});

export const waitOnInvalidation = mutation(
	withUser(createArgs({}), async (ctx, { user }) => {
		return await enqueueUserTask(ctx, user._id, {
			type: 'noOp'
		});
	})
);

export const createCustomer = mutation(
	withUser(createArgs({}), async (ctx, { user }) => {
		await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

		return await enqueueUserTask(ctx, user._id, {
			type: 'createCustomer'
		});
	})
);

export const updateBillingAddress = mutation(
	withCustomer(createArgs(baseAddressSchema), async (ctx, { user, ...rest }) => {
		const result = await validateAddress(ctx, {
			country: rest.country,
			address1: rest.address1,
			address2: rest.address2,
			city: rest.city,
			zone: rest.zone,
			postalCode: rest.postalCode
		});
		if (result.status !== 'success') {
			return result.error;
		}

		await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

		return succeed(
			await enqueueUserTask(ctx, user._id, {
				type: 'updateBillingAddress',
				newAddress: result.address
			})
		);
	})
);

export const updateName = mutation(
	withCustomer(createZodArgs(updateNameSchema.shape), async (ctx, { user, name }) => {
		await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

		return succeed(await enqueueUserTask(ctx, user._id, { type: 'updateName', name }));
	})
);

export const checkCheckoutSession = action(
	baseActionMod(
		createArgs({
			sessionToken: vSessionToken,
			checkoutSessionId: v.string()
		}),
		async (ctx, { sessionToken, checkoutSessionId }) => {
			const { userId, stripeCustomerId } = await ctx.runMutation(
				internal.user.customer.index.checkCheckoutSessionPreCheck,
				{ sessionToken }
			);

			const stripe = getStripe();

			let session;
			try {
				session = await stripe.checkout.sessions.retrieve(checkoutSessionId);
			} catch (error) {
				if (error instanceof Stripe.errors.StripeError && error.statusCode === 404) {
					return { status: 'requiresPayment' as const };
				}

				throw error;
			}

			assert(typeof session.customer === 'string');
			if (session.customer === stripeCustomerId && session.status === 'complete') {
				const taskId: Id<'stripeUserTasks'> = await ctx.runMutation(
					internal.user.customer.index.invalidate,
					{ customerId: stripeCustomerId, userId }
				);

				return { status: 'success' as const, taskId };
			}

			return { status: 'requiresPayment' as const };
		}
	)
);
export const checkCheckoutSessionPreCheck = internalMutation(
	withCustomer(createArgs({}), async (ctx, { user, customer }) => {
		await userRateLimiter.limit(ctx, 'checkCheckoutSessionCustomer', {
			key: user._id,
			throws: true
		});

		return { userId: user._id, stripeCustomerId: customer.customerId };
	})
);
export const invalidate = internalMutation(
	baseDatabaseMod(createArgs({ customerId: v.string(), userId: v.id('users') }), async (ctx, { customerId, userId }) => {
		const customer = await ctx.db
			.query('customers')
			.withIndex('by_user_id', (q) => q.eq('userId', userId))
			.unique();
		if (customer === null) {
			throw new ConvexError('You must be a customer');
		}

		await invalidateUser(ctx, "customer", customerId, userId);

		return await enqueueUserTask(ctx, userId, { type: "noOp" });
	})
);

export const getInvoices = query(
	withCustomer(
		createArgs({
			page: v.number()
		}),
		async (ctx, { customer, page }) => {
			const { count, results } = await getBoundsCheckedAggregatePage(
				ctx,
				aggregateInvoices,
				(key) => ctx.db
					.query('invoices')
					.withIndex('by_customer_id', (q) => key === undefined ?
						q.eq('customerId', customer.customerId) :
						q.eq('customerId', customer.customerId).lte('_creationTime', key)
					),
				customer.customerId,
				15,
				page
			);

			return {
				page: results.map((invoice) => ({
					status: invoice.status,
					currency: invoice.currency,
					total: invoice.total,
					invoiceId: invoice.invoiceId,
					invoicePdfUrl: invoice.invoicePdfUrl,
					created: invoice.created
				})),
				count,
				pageIndex: page
			};
		}
	)
);

export const getTask = query(
	withUser(
		createArgs({
			taskId: v.id('stripeUserTasks')
		}),
		async (ctx, { user, taskId }) => {
			const task = await ctx.db.get(taskId);
			if (task === null || (task.userId !== user._id && !user.attributes.isAdmin)) {
				return;
			}

			if (task.task.status === "inProgress") {
				return { status: 'loading' as const };
			} else if (task.task.status === 'error') {
				return { status: 'error' as const, error: task.task.error };
			} else if (task.task.status === 'success') {
				return { status: 'success' as const };
			} else {
				unreachable(task.task);
			}
		}
	)
);
