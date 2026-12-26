<script lang="ts">
	import type { Snippet } from 'svelte';
	import RouteWithSession from './RouteWithSession.svelte';
	import type { Infer } from 'convex/values';
	import type { VSessionToken } from '../../convex/user/session';
	import type { Session } from '$lib/convexClient';
	import WithValidSession from './WithValidSession.svelte';

	const {
		children,
		session
	}: {
		children?: Snippet;
		session: {
			token: Infer<VSessionToken>;
		} & Session;
	} = $props();
</script>

<RouteWithSession {session}>
	<WithValidSession>
		{@render children?.()}
	</WithValidSession>
</RouteWithSession>
