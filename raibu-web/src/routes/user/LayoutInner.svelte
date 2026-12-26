<script lang="ts">
	import SecondaryNavLayout from '$lib/components/SecondaryNavLayout.svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import type { Snippet } from 'svelte';

	const session = definedSessionContext.get();

	let {
		children
	}: {
		children: Snippet;
	} = $props();

	const layout = $derived({
		title: 'User',
		pages: [
			{ name: 'Dashboard', path: '/user' },
			{ name: 'Streams', path: '/user/streams' },
			session.user.customer === null || session.user.customer.subscription === null
				? { name: 'Checkout', path: '/user/checkout' }
				: { name: 'Billing', path: '/user/billing' }
		]
	});
</script>

<SecondaryNavLayout {layout}>
	{@render children()}
</SecondaryNavLayout>
