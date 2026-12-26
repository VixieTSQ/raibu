<script lang="ts">
	import type { Snippet } from 'svelte';
	import { definedSessionContext } from './session.svelte';
	import type { VSessionToken } from '../../convex/user/session';
	import type { Infer } from 'convex/values';
	import type { Session } from '$lib/convexClient';
	import { useQuery } from 'convex-svelte';
	import { api } from '../../convex/_generated/api';
	import { watch } from 'runed';

	const {
		children,
		session
	}: {
		children?: Snippet;
		session: {
			token: Infer<VSessionToken>;
		} & Session;
	} = $props();

	const sessionState = $state($state.snapshot(session));
	definedSessionContext.set(sessionState);

	const query = useQuery(
		api.user.session.session,
		() => ({
			sessionToken: session.token
		}),
		{ keepPreviousData: true }
	);
	watch(
		() => $state.snapshot(query.data),
		(data) => {
			if (data === undefined || data.session === null) return;

			sessionState._id = data.session._id;
			sessionState.token = session.token;
			sessionState.canRefresh = data.session.canRefresh;
			sessionState.user = data.session.user;
		}
	);
</script>

{@render children?.()}
