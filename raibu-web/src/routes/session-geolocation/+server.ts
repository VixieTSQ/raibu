import { z } from 'zod/v4';
import type { RequestHandler } from './$types';
import { error, json, text } from '@sveltejs/kit';
import { getConvexHttpClient } from '$lib/convexClient';
import { api } from '../../convex/_generated/api';
import type { vSessionToken } from '../../convex/user/session';
import type { Infer } from 'convex/values';
import { RAIBU_WEB_JWT_KEY } from '$env/static/private';
import { dev } from '$app/environment';
import { getGeolocationFromHeaders, signGeolocationData } from '$lib/geolocation';

export const _getGeolocationJwtSchema = z.strictObject({
    sessionToken: z.nullable(z.string())
});

export const POST: RequestHandler = async ({ request, fetch }) => {
    const parseResult = _getGeolocationJwtSchema.safeParse(await request.json());
    if (!parseResult.success) {
        error(400);
    }

    const { sessionToken } = parseResult.data as { sessionToken: Infer<typeof vSessionToken> | null };

    const geolocation = getGeolocationFromHeaders(request, dev);

    const sessionId = await (async () => {
        if (sessionToken === null) {
            return;
        } else {
            const convexClient = getConvexHttpClient();
            const result = await convexClient.query(api.user.session.session, {
                sessionToken
            });

            if (result.session === null) {
                error(400)
            } else {
                return result.session._id;
            }
        }
    })();

    return text(
        sessionId === undefined ? await signGeolocationData(geolocation, RAIBU_WEB_JWT_KEY) :
            await signGeolocationData({ ...geolocation, sessionId }, RAIBU_WEB_JWT_KEY)
    );
};
