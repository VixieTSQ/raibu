import { getConvexHttpClient } from '$lib/convexClient';
import type { PageLoad } from './$types';
import { api } from '../../convex/_generated/api';
import { getSessionToken } from '$lib/session/session.svelte';
import { redirect } from '@sveltejs/kit';

export const load = (async ({ fetch }) => {
	if (await getSessionToken(fetch) !== undefined) redirect(303, '/user');

	const pageMetaTags = {
		title: 'Sign Up'
	};

	const convexClient = getConvexHttpClient();

	return {
		pageMetaTags,
		signupDisabledMessage: await convexClient.query(api.siteConfig.index.signupDisabledMessage, {})
	};
}) satisfies PageLoad;
