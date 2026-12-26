import type { PageLoad } from './$types';

export const load = (() => {
	const pageMetaTags = {
		title: 'Low-latency Affordable Streaming'
	};

	return {
		pageMetaTags
	};
}) satisfies PageLoad;
