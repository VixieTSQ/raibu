import { error } from '@sveltejs/kit';
import type { PageLoad } from './$types';

export const load = (() => {
	error(404, {
		message: "This page doesn't exist"
	});
}) satisfies PageLoad;
