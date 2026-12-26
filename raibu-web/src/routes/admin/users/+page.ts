import z from 'zod/v4';
import type { PageLoad } from './$types';
import { redirect } from '@sveltejs/kit';
import { getConvexHttpClient } from '$lib/convexClient';
import { api } from '../../../convex/_generated/api';

export const load = (async ({ url, parent }) => {
	const pageMetaTags = {
		title: 'Users | Admin'
	};

	const query = (() => {
		const userPage = z.coerce
			.number()
			.pipe(z.int().nonnegative())
			.safeParse(url.searchParams.get('user_page')).data;

		const userSearch = url.searchParams.get('user_search');

		if (userSearch !== null) {
			return { type: 'search' as const, search: userSearch };
		} else if (userPage !== undefined) {
			return { type: 'page' as const, page: userPage };
		} else {
			const newUrl = new URL(url);
			newUrl.searchParams.set('user_page', '0');

			redirect(303, newUrl);
		}
	})();

	const convexClient = getConvexHttpClient();

	const { session } = await parent();
	const users = await convexClient.query(api.user.index.users, { sessionToken: session.token, query });

	return {
		pageMetaTags,
		users
	};
}) satisfies PageLoad;
