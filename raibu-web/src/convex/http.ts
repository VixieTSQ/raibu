import { httpRouter } from 'convex/server';
import { httpAction } from './_generated/server';
import { resend } from './email';
import { getStripe } from './stripe/schema';
import Stripe from 'stripe';
import { handleEvent } from './stripe/invalidation';
import { getStripeWebhookSecret } from './env';

const http = httpRouter();

http.route({
	path: '/resend-webhook',
	method: 'POST',
	handler: httpAction(async (ctx, req) => {
		return await resend.handleResendEventWebhook(ctx, req);
	})
});

http.route({
	path: '/stripe',
	method: 'POST',
	handler: httpAction(async (ctx, request) => {
		const signature = request.headers.get('stripe-signature');
		if (signature === null) {
			return new Response(null, {
				status: 400
			});
		}

		const stripeClient = getStripe();

		let event: Stripe.Event;
		try {
			event = await stripeClient.webhooks.constructEventAsync(
				await request.text(),
				signature,
				getStripeWebhookSecret()
			);
		} catch (_) {
			return new Response(null, {
				status: 400
			});
		}

		await handleEvent(ctx, event);

		return new Response(JSON.stringify({ received: true }), {
			status: 200
		});
	})
});

export default http;
