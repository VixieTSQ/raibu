import type { PageLoad } from './$types';

export const load = (() => {
	const pageMetaTags = {
		title: 'Streams | Admin'
	};

	return {
		pageMetaTags
	};
}) satisfies PageLoad;
