import { getValidSessionOrRedirect } from '$lib/convexClient';
import { redirect } from '@sveltejs/kit';
import type { PageLoad } from './$types';

export const load = (async ({ fetch }) => {
	const pageMetaTags = {
		title: 'Billing'
	};

	const session = await getValidSessionOrRedirect(fetch);

	if (session.user.customer === null || session.user.customer.subscription === null) {
		redirect(303, '/user/checkout')
	}

	return {
		pageMetaTags
	};
}) satisfies PageLoad;
