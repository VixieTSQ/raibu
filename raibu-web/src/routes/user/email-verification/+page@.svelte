<script lang="ts">
	import RouteWithSession from '$lib/session/RouteWithSession.svelte';
	import WithUnverifiedSession from '$lib/session/WithUnverifiedSession.svelte';
	import PageInner from './PageInner.svelte';

	let { data } = $props();
</script>

<RouteWithSession session={data.session}>
	<WithUnverifiedSession>
		<PageInner />
	</WithUnverifiedSession>
</RouteWithSession>
