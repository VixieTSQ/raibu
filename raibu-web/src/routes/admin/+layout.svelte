<script lang="ts">
	import SecondaryNavLayout from '$lib/components/SecondaryNavLayout.svelte';
	import RouteWithValidSession from '$lib/session/RouteWithValidSession.svelte';
	import WithAdmin from '$lib/session/WithAdmin.svelte';

	let { children, data } = $props();

	const layout = {
		title: 'Admin',
		pages: [
			{ name: 'Overview', path: '/admin' },
			{ name: 'Users', path: '/admin/users' },
			{ name: 'Servers', path: '/admin/servers' },
			{ name: 'Streams', path: '/admin/streams' }
		]
	};
</script>

<RouteWithValidSession session={data.session}>
	<WithAdmin>
		<SecondaryNavLayout {layout}>
			{@render children()}
		</SecondaryNavLayout>
	</WithAdmin>
</RouteWithValidSession>
