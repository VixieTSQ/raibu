import { getConvexHttpClient, getValidSessionOrRedirect } from '$lib/convexClient';
import type { PageLoad } from './$types';
import { api } from '../../../convex/_generated/api';
import { redirect } from '@sveltejs/kit';

export const load = (async ({ url, fetch }) => {
	const pageMetaTags = {
		title: 'Checkout'
	};

	const session = await getValidSessionOrRedirect(fetch);

	const convexClient = getConvexHttpClient();

	const [countries] = await Promise.all([
		convexClient.query(api.countryAddressLayouts.index.layouts, { sessionToken: session.token }),
		(async () => {
			const sessionId = url.searchParams.get('session_id');

			if (sessionId !== null) {
				const result = await convexClient.action(api.user.customer.index.checkCheckoutSession, {
					sessionToken: session.token,
					checkoutSessionId: sessionId
				});

				if (result.status === 'success') {
					redirect(303, `/user/checkout/success?task_id=${result.taskId}`);
				}
			}
		})()
	]);

	return {
		pageMetaTags,
		countries,
		session
	};
}) satisfies PageLoad;
