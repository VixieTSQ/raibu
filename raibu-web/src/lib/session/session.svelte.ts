import { goto, invalidateAll } from '$app/navigation';
import { dayMiliseconds } from '$lib/utils';
import { Context } from 'runed';
import type { Infer } from 'convex/values';
import type { VSessionToken } from '../../convex/user/session';
import type { Session } from '$lib/convexClient';
import { browser } from '$app/environment';

export const definedSessionContext = new Context<
	{
		token: Infer<VSessionToken>;
	} & Session
>('definedSession');

export const setSessionToken = async (sessionToken: string | undefined, redirectTo?: string) => {
	if (sessionToken === undefined) {
		document.cookie = `sessionToken=DELETED; Max-Age=0; Path=/; SameSite=lax; Secure`;
	} else {
		document.cookie = `sessionToken=${sessionToken}; Max-Age=${(dayMiliseconds * 30) / 1000}; Path=/; SameSite=lax; Secure`;
	}

	if (redirectTo === undefined) {
		await invalidateAll();
	} else {
		await goto(redirectTo, {
			invalidateAll: true
		});
	}
};

export const setSessionTokenInLoad = async (kitFetch: typeof fetch, sessionToken: string) => {
	if (browser) {
		document.cookie = `sessionToken=${sessionToken}; Max-Age=${(dayMiliseconds * 30) / 1000}; Path=/; SameSite=lax; Secure`;
	} else {
		await kitFetch('/internal-session-token', {
			method: "POST",
			body: sessionToken
		});
	}
}

export const deleteSessionToken = async (kitFetch: typeof fetch) => {
	if (browser) {
		document.cookie = `sessionToken=DELETED; Max-Age=0; Path=/; SameSite=lax; Secure`;
	} else {
		await kitFetch('/internal-session-token', {
			method: "DELETE"
		});
	}
}

export const getSessionToken = async (kitFetch: typeof fetch) => {
	if (browser) {
		return readCookie('sessionToken') as Infer<VSessionToken> | undefined;
	} else {
		const result = await kitFetch('/internal-session-token', {
			method: "GET"
		}).then((res) => res.json());

		return (result ?? undefined) as Infer<VSessionToken> | undefined;
	}
};

export const getSeedCookie = async (kitFetch: typeof fetch) => {
	if (browser) {
		return readCookie('seed') as Infer<VSessionToken> | undefined;
	} else {
		const result = await kitFetch('/internal-seed', {
			method: "GET"
		}).then((res) => res.json());

		return (result ?? undefined) as string | undefined;
	}
};

const readCookie = (name: string) => {
	const cookies = document.cookie.split(';');

	for (let cookie of cookies) {
		while (cookie.startsWith(' ')) cookie = cookie.substring(1, cookie.length);

		if (cookie.startsWith(`${name}=`)) return cookie.substring(name.length + 1, cookie.length);
	}
};
