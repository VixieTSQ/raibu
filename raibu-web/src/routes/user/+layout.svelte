<script lang="ts">
	import RouteWithValidSession from '$lib/session/RouteWithValidSession.svelte';
	import LayoutInner from './LayoutInner.svelte';

	let { children, data } = $props();
</script>

<RouteWithValidSession session={data.session}>
	<LayoutInner>
		{@render children()}
	</LayoutInner>
</RouteWithValidSession>
