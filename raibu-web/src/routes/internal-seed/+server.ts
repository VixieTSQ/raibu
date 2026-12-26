import { error, json } from '@sveltejs/kit';
import type { RequestHandler } from './$types';

export const GET: RequestHandler = ({ isSubRequest, cookies }) => {
    if (!isSubRequest) error(404);

    return json(cookies.get("seed") ?? null);
};
