import { PUBLIC_RAIBU_CONVEX_URL } from '$env/static/public';
import { ConvexHttpClient } from 'convex/browser';
import { assert, NOT_FOUND_ERROR_MESSAGE } from './utils';
import { error, redirect } from '@sveltejs/kit';
import type { FunctionArgs, FunctionReference, FunctionReturnType } from 'convex/server';
import { api } from '../convex/_generated/api';
import type { VSessionToken } from '../convex/user/session';
import { type Infer } from 'convex/values';
import { getSessionToken } from './session/session.svelte';
import { useQuery } from 'convex-svelte';
import type { z } from 'zod/v4';
import type { _getGeolocationJwtSchema } from '../routes/session-geolocation/+server';
import type { GeolocationWithoutSessionJwt, GeolocationWithSessionJwt, GeolocationWithoutSession } from './geolocation';

export const getConvexHttpClient = () => new ConvexHttpClient(PUBLIC_RAIBU_CONVEX_URL);

export type Session = NonNullable<FunctionReturnType<typeof api.user.session.session>['session']>;
export type SessionWithToken = Session & { token: Infer<VSessionToken> };

function assertHasSessionOrRedirect(
	session: SessionWithToken | null
): asserts session is SessionWithToken {
	if (session === null) {
		redirect(303, '/?login=true');
	}
}

const getSession = async (kitFetch: typeof fetch) => {
	const sessionToken = await getSessionToken(kitFetch);
	if (sessionToken === undefined) return null;

	const convexClient = getConvexHttpClient();
	const result = await convexClient.query(api.user.session.session, {
		sessionToken
	});

	if (result.session === null) {
		return null;
	} else {
		return { ...result.session, token: sessionToken };
	}
};

export const getValidSessionOrRedirect = async (kitFetch: typeof fetch) => {
	const session = await getSession(kitFetch);
	assertHasSessionOrRedirect(session);

	if (!session.user.attributes.isEmailVerified) {
		redirect(303, '/user/email-verification');
	}

	return session;
};
export const getSessionWithUnverifiedUserOrRedirect = async (kitFetch: typeof fetch) => {
	const session = await getSession(kitFetch);
	assertHasSessionOrRedirect(session);

	if (session.user.attributes.isEmailVerified) {
		redirect(303, '/user');
	}

	return session;
};
export const getSessionWithAdminUserOrRedirect = async (kitFetch: typeof fetch) => {
	const session = await getSession(kitFetch);

	if (
		session === null ||
		session.user.attributes.isLocked ||
		!session.user.attributes.isEmailVerified ||
		!session.user.attributes.isAdmin
	) {
		error(404, NOT_FOUND_ERROR_MESSAGE);
	}

	return session;
};

export const useStableQuery = <Query extends FunctionReference<'query'>>(query: Query, args: FunctionArgs<Query> | (() => FunctionArgs<Query>), initialData: FunctionReturnType<Query>) => {
	const innerQuery = useQuery(
		query,
		args,
		{
			initialData,
			keepPreviousData: true
		}
	);

	return {
		get current() {
			if (innerQuery.data === undefined) {
				assert(innerQuery.error !== undefined);

				throw innerQuery.error;
			}

			return innerQuery.data;
		}
	};
}

export async function getGeolocationJwt(sessionToken: Infer<VSessionToken>): Promise<GeolocationWithSessionJwt>;
export async function getGeolocationJwt(): Promise<GeolocationWithoutSessionJwt>;
export async function getGeolocationJwt(sessionToken?: Infer<VSessionToken>): Promise<GeolocationWithSessionJwt | GeolocationWithoutSessionJwt> {
	const jwt = await fetch('/session-geolocation', {
		method: 'POST',
		headers: {
			'Content-Type': 'application/json'
		},
		body: JSON.stringify({
			sessionToken: sessionToken ?? null
		} satisfies z.input<typeof _getGeolocationJwtSchema>)
	}).then((res) => res.text());

	return jwt as GeolocationWithSessionJwt | GeolocationWithoutSessionJwt;
}