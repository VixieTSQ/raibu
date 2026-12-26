<script module lang="ts">
	import { Context } from 'runed';
	import { SvelteMap } from 'svelte/reactivity';

	export const knownApiKeysContext = new Context<SvelteMap<Id<'servers'>, string>>('knownApiKeys');
</script>

<script lang="ts">
	import type { PageData } from './$types';
	import { api } from '../../../convex/_generated/api';
	import Server from './Server.svelte';
	import ServerAdder from './ServerAdder.svelte';
	import type { Id } from '../../../convex/_generated/dataModel';
	import { useStableQuery } from '$lib/convexClient';

	let { data }: { data: PageData } = $props();

	const servers = useStableQuery(api.servers.index.getServers, {}, data.servers);

	knownApiKeysContext.set(new SvelteMap());
</script>

<ul
	class="auto-rows-1fr grid-cols-[repeat(auto-fill,minmax(20rem,24rem)))] grid auto-rows-fr gap-5"
>
	{#each servers.current as server (server.domain)}
		<li>
			<Server {server} />
		</li>
	{/each}

	<li>
		<ServerAdder />
	</li>
</ul>
