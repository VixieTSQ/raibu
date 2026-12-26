<script lang="ts">
	import RouteWithValidSession from '$lib/session/RouteWithValidSession.svelte';
	import WithoutSubscription from '$lib/session/WithoutSubscription.svelte';
	import PageInner from './PageInner.svelte';

	let { data } = $props();
</script>

<RouteWithValidSession session={data.session}>
	<WithoutSubscription>
		<PageInner initialCountries={data.countries} />
	</WithoutSubscription>
</RouteWithValidSession>
