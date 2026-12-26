import { error, json } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { dayMiliseconds } from '$lib/utils';

export const GET: RequestHandler = ({ isSubRequest, cookies }) => {
    if (!isSubRequest) error(404);

    return json(cookies.get("sessionToken") ?? null);
};

export const POST: RequestHandler = async ({ isSubRequest, cookies, request }) => {
    if (!isSubRequest) error(404);

    cookies.set(
        'sessionToken',
        await request.text(),
        {
            path: '/',
            sameSite: "lax",
            secure: true,
            maxAge: (dayMiliseconds * 30) / 1000,
            httpOnly: false
        }
    );

    return new Response();
};

export const DELETE: RequestHandler = ({ isSubRequest, cookies }) => {
    if (!isSubRequest) error(404);

    cookies.delete('sessionToken', {
        path: '/',
        sameSite: "lax",
        secure: true,
        httpOnly: false
    });

    return new Response();
};