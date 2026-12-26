import { getSessionWithAdminUserOrRedirect } from '$lib/convexClient';
import type { LayoutLoad } from './$types';

export const load = (async ({ fetch }) => {
	return {
		session: await getSessionWithAdminUserOrRedirect(fetch)
	};
}) satisfies LayoutLoad;
