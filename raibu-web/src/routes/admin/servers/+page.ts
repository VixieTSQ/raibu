import { getConvexHttpClient } from '$lib/convexClient';
import { api } from '../../../convex/_generated/api';
import type { PageLoad } from './$types';

export const load = (async () => {
	const pageMetaTags = {
		title: 'Servers | Admin'
	};

	const convexClient = getConvexHttpClient();

	return {
		pageMetaTags,
		servers: await convexClient.query(api.servers.index.getServers, {})

	};
}) satisfies PageLoad;
