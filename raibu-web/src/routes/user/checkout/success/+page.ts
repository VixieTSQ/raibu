import { redirect } from '@sveltejs/kit';
import type { PageLoad } from './$types';
import { getValidSessionOrRedirect } from '$lib/convexClient';
import type { Id } from '../../../../convex/_generated/dataModel';

export const load = (async ({ url, fetch }) => {
	const pageMetaTags = {
		title: 'Loading...'
	};

	const taskId = url.searchParams.get('task_id');
	if (taskId === null) redirect(303, '/user/checkout');

	return {
		pageMetaTags,
		session: await getValidSessionOrRedirect(fetch),
		taskId: taskId as Id<'stripeUserTasks'>
	};
}) satisfies PageLoad;
