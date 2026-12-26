import type { LayoutLoad } from './$types';
import { deleteSessionToken, getSeedCookie, getSessionToken } from '$lib/session/session.svelte';
import { redirect } from '@sveltejs/kit';
import { api } from '../convex/_generated/api';
import { getConvexHttpClient } from '$lib/convexClient';
import { countries } from 'country-data-list';

export const load = (async ({ fetch, data }) => {
	const defaultMetaTags = {
		title: 'Low-latency Affordable Streaming',
		titleTemplate: '%s | Raibu',
		description: 'Low-latency affordable streaming for VRChat, personal websites, and businesses',
		canonical: 'https://raibu.stream/',
		keywords: ['streaming', 'vrchat', 'rtmp', 'saas']
	};

	const session = await (async () => {
		const sessionToken = await getSessionToken(fetch);

		if (sessionToken === undefined) {
			return;
		} else {
			const convexClient = getConvexHttpClient();

			const { session } = await convexClient.query(api.user.session.session, { sessionToken });

			if (session === null) {
				await deleteSessionToken(fetch);

				return;
			} else {
				if (session.user.attributes.isLocked) {
					await deleteSessionToken(fetch);

					redirect(303, '/?login=true');
				}

				return {
					...session,
					sessionToken
				};
			}
		}
	})();

	const estimatedCountry = countries[data.geolocation.countryCode.toUpperCase() as keyof typeof countries] as unknown as (typeof countries)[keyof typeof countries][number];

	return {
		defaultMetaTags,
		session,
		seed: Number((await getSeedCookie(fetch)) ?? 0),
		currency: estimatedCountry.currencies.includes("EUR") ? "EUR" as const : "USD" as const,
		estimatedCountry: estimatedCountry.alpha2,
		...data
	};
}) satisfies LayoutLoad;
