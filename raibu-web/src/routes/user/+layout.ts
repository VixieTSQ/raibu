import { getValidSessionOrRedirect } from '$lib/convexClient';
import type { LayoutLoad } from './$types';

export const load = (async ({ fetch }) => {
    const session = await getValidSessionOrRedirect(fetch);

    return {
        session
    };
}) satisfies LayoutLoad;
