import { getSessionWithUnverifiedUserOrRedirect } from '$lib/convexClient';
import type { PageLoad } from './$types';

export const load = (async ({ fetch }) => {
	const pageMetaTags = {
		title: 'Sign Up'
	};

	return {
		pageMetaTags,
		session: await getSessionWithUnverifiedUserOrRedirect(fetch)
	};
}) satisfies PageLoad;
