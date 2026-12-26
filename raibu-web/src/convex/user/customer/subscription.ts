import { userRateLimiter } from '..';
import {
	maxConcurrentViewers,
	maxConcurrentStreams,
	maxBitrate
} from '../../../lib/components/form/schemas';
import {
	action,
	internalMutation,
	mutation,
	type MutationCtx,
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
import { withCustomer } from '.';
import { baseActionMod } from '../../dbUtils';
import { overwrite, type Overwrite } from '../../dbUtils/overwrite';
import { ConvexError, v } from 'convex/values';
import type { Doc, Id } from '../../_generated/dataModel';
import { assert } from '../../utils';
import type { MaybePromise } from '../../utils';
import type { Expand, BetterOmit } from 'convex-helpers';
import { createPrice } from '../../stripe/';
import { getStripe } from '../../stripe/schema';
import { internal } from '../../_generated/api';
import { succeed } from '../../utils';
import { enqueueUserTask } from '../../stripe/userTasks';
import Stripe from 'stripe';
import { getWebsiteUrl } from '../../env';

const planSchema = {
	maxConcurrentViewers,
	maxConcurrentStreams,
	maxBitrate
};

export const withSubscription = <
	Ctx extends QueryCtx | MutationCtx,
	ArgsValidator extends FunctionArgs<any, any>,
	ReturnValue
>(
	args: ArgsValidator,
	handler: (
		ctx: Expand<BetterOmit<Ctx, 'auth'>>,
		args: Overwrite<
			Overwrite<
				Overwrite<
					FunctionArgsOutput<
						FunctionArgsOverwriteConvex<ArgsValidator, { sessionToken: VSessionToken }>
					>,
					{ session: Doc<'sessions'>; user: Doc<'users'> }
				>,
				{ customer: Doc<'customers'> }
			>,
			{ subscription: Doc<'subscriptions'> }
		>
	) => MaybePromise<ReturnValue>
) =>
	withCustomer<Ctx, ArgsValidator, ReturnValue>(args, async (ctx, args) => {
		const subscription = await ctx.db
			.query('subscriptions')
			.withIndex('by_customer_id', (q) => q.eq('customerId', args.customer._id))
			.unique();

		if (subscription === null) {
			throw new ConvexError('You must already be subscribed');
		}

		return await handler(ctx, overwrite(args, { subscription }));
	});

export const cancelSubscription = mutation(
	withSubscription(createArgs({}), async (ctx, { user }) => {
		await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

		return await enqueueUserTask(ctx, user._id, { type: 'cancelSubscription' });
	})
);

export const uncancelSubscription = mutation(
	withSubscription(createArgs({}), async (ctx, { user }) => {
		await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

		return await enqueueUserTask(ctx, user._id, { type: 'uncancelSubscription' });
	})
);

export const updateSubscription = mutation(
	withSubscription(
		createZodArgs(planSchema),
		async (ctx, { user, maxConcurrentViewers, maxConcurrentStreams, maxBitrate }) => {
			await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

			return succeed(
				await enqueueUserTask(ctx, user._id, {
					type: 'updateSubscription',
					plan: {
						maxConcurrentViewers,
						maxConcurrentStreams,
						maxBitrate
					}
				})
			);
		}
	)
);

export const createCheckoutSession = action(
	baseActionMod(
		createZodArgs(planSchema).overwriteConvex({ sessionToken: vSessionToken }),
		async (ctx, { sessionToken, maxConcurrentViewers, maxConcurrentStreams, maxBitrate }) => {
			const plan = {
				maxConcurrentViewers,
				maxConcurrentStreams,
				maxBitrate
			};

			const checkResult:
				{
					customerId: string;
					userDetails: { email: string; userId: Id<'users'> };
				} = await ctx.runMutation(
					internal.user.customer.subscription.createCheckoutSessionPreCheck,
					{ ...plan, sessionToken }
				);

			const stripe = getStripe();

			const priceId = await createPrice(plan);
			// @ts-ignore
			const checkoutSession = await stripe.checkout.sessions.create({
				customer: checkResult.customerId,
				ui_mode: 'custom',
				mode: 'subscription',
				approval_method: 'manual',
				return_url: `${getWebsiteUrl()}/user/checkout?session_id={CHECKOUT_SESSION_ID}`,
				line_items: [
					{
						price: priceId,
						quantity: 1
					}
				],
				automatic_tax: {
					enabled: true
				},
				customer_update: {
					address: 'auto',
					name: 'auto',
					shipping: 'never'
				},
				locale: 'en',
				billing_address_collection: 'required'
			} satisfies Stripe.Checkout.SessionCreateParams & { approval_method?: 'manual' | 'auto' });
			assert(checkoutSession.client_secret !== null);

			return succeed(checkoutSession.client_secret);
		}
	)
);
export const createCheckoutSessionPreCheck = internalMutation(
	withUser(createArgs(createZodArgs(planSchema).toConvexValidator()), async (ctx, { user }) => {
		await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

		const customer = await ctx.db
			.query('customers')
			.withIndex('by_user_id', (q) => q.eq('userId', user._id))
			.unique();
		if (customer === null)
			throw new ConvexError('You must already be a customer');

		const subscription = await ctx.db.query('subscriptions')
			.withIndex('by_customer_id', (q) => q.eq('customerId', customer._id))
			.unique();
		if (subscription !== null)
			throw new ConvexError('You are already subscribed');

		return {
			customerId: customer.customerId,
			userDetails: {
				email: user.email,
				userId: user._id
			}
		};
	})
);

export const approveCheckoutSession = mutation(
	withCustomer(createArgs({
		checkoutSessionId: v.string()
	}), async (ctx, { user, checkoutSessionId }) => {
		await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

		return await enqueueUserTask(ctx, user._id, { type: 'approveCheckoutSession', checkoutSessionId });
	})
);
