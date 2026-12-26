<script lang="ts">
	import type { Snippet } from 'svelte';
	import { definedSessionContext } from './session.svelte';
	import { api } from '../../convex/_generated/api';
	import { watch } from 'runed';
	import { goto } from '$app/navigation';
	import { useStableQuery } from '$lib/convexClient';
	import { assert } from '$lib/utils';

	const session = definedSessionContext.get();

	type Subscription = NonNullable<
		NonNullable<(typeof session)['user']['customer']>['subscription']
	>;
	const {
		children,
		redirectTo = '/'
	}: {
		children?: Snippet<[Subscription]>;
		redirectTo?: string;
	} = $props();

	if (session.user.customer === null || session.user.customer.subscription === null) {
		throw new Error('Subscription must be asserted to exist during page load');
	}
	let lastGoodSubscription = $state.snapshot(session.user.customer.subscription);

	let subscription = $derived.by(() => {
		if (session.user.customer === null || session.user.customer.subscription === null) {
			void goto(redirectTo, {
				invalidateAll: true
			});

			return lastGoodSubscription;
		}

		lastGoodSubscription = $state.snapshot(session.user.customer.subscription);

		return session.user.customer.subscription;
	});
</script>

{@render children?.(subscription)}
