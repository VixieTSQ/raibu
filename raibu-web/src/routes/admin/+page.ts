import type { PageLoad } from './$types';
import { api } from '../../convex/_generated/api';
import { getConvexHttpClient } from '$lib/convexClient';

export const load = (async () => {
	const pageMetaTags = {
		title: 'Overview | Admin'
	};

	const convexClient = getConvexHttpClient();

	const [signupDisabledMessage, topAlertMessage] = await Promise.all([
		convexClient.query(api.siteConfig.index.signupDisabledMessage, {}),
		convexClient.query(api.siteConfig.index.topAlertMessage, {})
	]);

	return {
		pageMetaTags,
		siteConfig: {
			signupDisabledMessage,
			topAlertMessage
		}
	};
}) satisfies PageLoad;
