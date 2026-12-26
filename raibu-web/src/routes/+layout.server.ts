import { dev } from '$app/environment';
import { getGeolocationFromHeaders } from '$lib/geolocation';
import type { LayoutServerLoad } from './$types';

export const load = (async ({ request }) => {
    return {
        geolocation: getGeolocationFromHeaders(request, dev)
    };
}) satisfies LayoutServerLoad;