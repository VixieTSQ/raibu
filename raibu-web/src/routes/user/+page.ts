import { getValidSessionOrRedirect } from '$lib/convexClient';
import type { PageLoad } from './$types';

export const load = (async ({ fetch }) => {
	const pageMetaTags = {
		title: 'Dashboard'
	};

	return {
		pageMetaTags,
	};
}) satisfies PageLoad;
