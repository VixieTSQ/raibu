import type { PageLoad } from './$types';
import { getConvexHttpClient } from '$lib/convexClient';
import { error, redirect } from '@sveltejs/kit';
import { api } from '../../../../convex/_generated/api';
import { setSessionTokenInLoad } from '$lib/session/session.svelte';

export const load = (async ({ params, fetch }) => {
    const convexClient = getConvexHttpClient();

    const result = await convexClient.mutation(
        api.user.account.unlock,
        { unlockToken: params.token }
    );

    if (result.result === "doesNotExist") {
        error(404);
    }

    await setSessionTokenInLoad(fetch, result.sessionToken);

    redirect(303, '/user');
}) satisfies PageLoad;