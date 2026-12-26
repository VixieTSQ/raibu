import { getConvexHttpClient, getValidSessionOrRedirect } from '$lib/convexClient';
import { api } from '../../../convex/_generated/api';
import type { PageLoad } from './$types';

export const load = (async ({ fetch }) => {
	const pageMetaTags = {
		title: 'Streams'
	};

	const session = await getValidSessionOrRedirect(fetch);

	const convexClient = getConvexHttpClient();
	const [streams, servers] = await Promise.all([
		convexClient.query(api.user.stream.index.getStreams, {
			sessionToken: session.token
		}),
		convexClient.query(api.servers.index.getServers, {})
	]);


	return {
		pageMetaTags,
		session,
		streams,
		servers
	};
}) satisfies PageLoad;
