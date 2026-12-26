<script lang="ts">
	import '../app.css';
	import '$lib/fonts/fonts.css';
	import '@fortawesome/fontawesome-free/css/all.min.css';
	import '@stripe/stripe-js';
	import { deepMerge, MetaTags } from 'svelte-meta-tags';
	import { navigating, page } from '$app/state';
	import { assert, currency, dayMiliseconds, random } from '$lib/utils';
	import Header from './layout/Header.svelte';
	import Footer from './layout/Footer.svelte';
	import Toaster from '$lib/components/toaster/Toaster.svelte';
	import { Random } from 'random';
	import { browser } from '$app/environment';
	import { stripeContext } from '$lib/checkout';
	import { PUBLIC_CONVEX_URL } from '$env/static/public';
	import { setupConvex, useConvexClient } from 'convex-svelte';
	import { api } from '../convex/_generated/api';
	import { setSessionToken } from '$lib/session/session.svelte';
	import { turnstileCaptchaContext } from '$lib/components/form/TurnstileCaptcha.svelte';
	import { useStableQuery } from '$lib/convexClient';
	import type { VSessionToken } from '../convex/user/session';
	import type { Infer } from 'convex/values';
	import { setupToasts } from '$lib/components/toaster/ToastState.svelte';
	let { children, data } = $props();

	setupToasts();

	setupConvex(PUBLIC_CONVEX_URL);

	const sessionQuery = $derived(
		useStableQuery(
			api.user.session.session,
			() => ({
				sessionToken: data.session?.sessionToken ?? ('UNAUTHENTICATED' as Infer<VSessionToken>)
			}),
			data.session === undefined ? { session: null } : { session: data.session }
		)
	);

	{
		const convexClient = useConvexClient();
		$effect(() => {
			if (sessionQuery.current.session === null && data.session !== undefined) {
				void setSessionToken(undefined, '/');
			} else if (sessionQuery.current.session !== null) {
				if (sessionQuery.current.session.canRefresh) {
					assert(data.session !== undefined);

					void convexClient
						.mutation(api.user.session.refreshSession, {
							sessionToken: data.session.sessionToken
						})
						.then(setSessionToken);
				}
			}
		});
	}

	// I find this pretty funny. Don't know why, but I think it's pretty funny.
	random.set(new Random(data.seed));
	if (browser) {
		document.cookie = `seed=${Number.isSafeInteger(data.seed) ? data.seed + 1 : 0}; Max-Age=${(dayMiliseconds * 30) / 1000}; Path=/; SameSite=lax; Secure`;
	}

	{
		const currencyContainer = $state({ currency: data.currency });
		currency.set(currencyContainer);
	}

	stripeContext.set({ value: undefined });

	turnstileCaptchaContext.set({ current: undefined });

	let metaTags = $derived.by(() => {
		const pageMetaTags =
			page.error === null ? page.data.pageMetaTags : { title: page.error.message };
		assert(pageMetaTags !== undefined);

		return deepMerge(data.defaultMetaTags, pageMetaTags);
	});
</script>

<MetaTags {...metaTags} />
<Toaster />

<div
	class={['min-h-full', navigating.type !== null && 'cursor-progress']}
	aria-labelledby="top-heading"
>
	<div class="flex min-h-full flex-col">
		<Header
			session={sessionQuery.current.session ?? undefined}
			sessionToken={data.session?.sessionToken}
		/>
		{@render children()}
	</div>

	<Footer />
</div>
