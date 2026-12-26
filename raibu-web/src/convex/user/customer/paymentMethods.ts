import { userRateLimiter } from '..';
import { action, internalMutation, mutation, query } from '../../_generated/server';
import { createArgs } from '../../dbUtils/args';
import { withCustomer } from '.';
import { withSubscription } from './subscription';
import { enqueueUserTask } from '../../stripe/userTasks';
import { getStripe } from '../../stripe/schema';
import { baseActionMod } from '../../dbUtils';
import { internal } from '../../_generated/api';
import { assert, getBoundsCheckedAggregatePage } from '../../utils';
import { vSessionToken } from '../session';
import { ConvexError, v } from 'convex/values';
import { aggregatePaymentMethods } from '../../stripe/schema';
import Stripe from 'stripe';
import { countries } from 'country-data-list';
import { geolocationWithSessionJwt, verifyGeolocationJwt } from '../../../lib/geolocation';
import { getWebJwtKey } from '../../siteConfig';
import { getWebsiteUrl } from '../../env';

export const createSetupCheckoutSession = action(
	baseActionMod(createArgs({ sessionToken: vSessionToken, geolocationJwt: geolocationWithSessionJwt }),
		async (ctx, { sessionToken, geolocationJwt }) => {
			const { customerId, currency }: {
				customerId: string,
				currency: string
			} = await ctx.runMutation(
				internal.user.customer.paymentMethods.createSetupCheckoutSessionPreCheck,
				{ sessionToken, geolocationJwt }
			);

			const stripe = getStripe();

			const checkoutSession: Stripe.Response<Stripe.Checkout.Session> = await stripe.checkout.sessions.create({
				customer: customerId,
				currency,
				ui_mode: 'custom',
				mode: 'setup',
				return_url: `${getWebsiteUrl()}/user/billing?session_id={CHECKOUT_SESSION_ID}`,
				customer_update: {
					address: 'auto',
					name: 'auto',
					shipping: 'never'
				},
				locale: 'en'
			});
			assert(checkoutSession.client_secret !== null);

			return checkoutSession.client_secret;
		})
);
export const createSetupCheckoutSessionPreCheck = internalMutation(
	withSubscription(createArgs({ geolocationJwt: geolocationWithSessionJwt }), async (ctx, { session, user, customer, geolocationJwt }) => {
		await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

		const jwtKey = await getWebJwtKey(ctx);
		assert(jwtKey !== null);

		const geolocation = await verifyGeolocationJwt(geolocationJwt, jwtKey.webJwtKey);
		if (geolocation === undefined || geolocation.sessionId !== session._id) {
			throw new ConvexError("An unexpected error occurred. Please try again.");
		}

		const subscription = await ctx.db.query('subscriptions')
			.withIndex("by_customer_id", (q) => q.eq('customerId', customer._id))
			.unique();

		const currency = (() => {
			if (subscription === null || subscription.currency === null) {
				const estimatedCountry = countries[geolocation.countryCode as keyof typeof countries] as unknown as (typeof countries)[keyof typeof countries][number];
				const estimatedCurrency = estimatedCountry.currencies.includes("EUR") ? "eur" : "usd";

				return estimatedCurrency;
			} else {
				return subscription?.currency;
			}
		})();

		return { customerId: customer.customerId, currency };
	})
);

export const setDefaultPaymentMethod = mutation(
	withSubscription(
		createArgs({
			paymentMethodId: v.id('paymentMethods')
		}),
		async (ctx, { user, customer, paymentMethodId }) => {
			await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

			return await enqueueUserTask(ctx, user._id, {
				type: 'setDefaultPaymentMethod',
				paymentMethodId
			});
		}
	)
);

export const deletePaymentMethod = mutation(
	withCustomer(
		createArgs({
			paymentMethodId: v.id('paymentMethods')
		}),
		async (ctx, { user, customer, paymentMethodId }) => {
			await userRateLimiter.limit(ctx, 'updateUserInformation', { key: user._id, throws: true });

			return await enqueueUserTask(ctx, user._id, {
				type: 'deletePaymentMethod',
				paymentMethodId
			});
		}
	)
);

export const getPaymentMethods = query(
	withSubscription(
		createArgs({
			page: v.number()
		}),
		async (ctx, { customer, page }) => {
			const { count, results } = await getBoundsCheckedAggregatePage(
				ctx,
				aggregatePaymentMethods,
				(key) => ctx.db
					.query('paymentMethods')
					.withIndex('by_customer_id', (q) => key === undefined ?
						q.eq('customerId', customer.customerId) :
						q.eq('customerId', customer.customerId).lte('_creationTime', key)
					),
				customer.customerId,
				4,
				page
			);

			return {
				page: results.map((paymentMethod) => ({
					_id: paymentMethod._id,
					data: paymentMethod.data,
					paymentMethodId: paymentMethod.paymentMethodId,
					created: paymentMethod.created
				})),
				count,
				pageIndex: page
			};
		}
	)
);
