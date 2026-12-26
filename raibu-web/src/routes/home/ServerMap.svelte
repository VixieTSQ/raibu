<script lang="ts">
	import { api } from '../../convex/_generated/api';
	import { useQuery } from 'convex-svelte';
	import worldMap from '$lib/img/world-map.svg';
	import { fade } from 'svelte/transition';
	import { quintOut } from 'svelte/easing';
	import Icon from '$lib/components/Icon.svelte';
	import ServerMapNode from './ServerMapNode.svelte';

	const {}: {} = $props();

	const servers = useQuery(api.servers.index.getServers, {}, { keepPreviousData: true });
</script>

<div class="relative isolate">
	<div
		class="pointer-events-none absolute inset-0 z-10 [box-shadow:0_0_48px_28px_var(--color-neutral-700)_inset,0_0_24px_16px_var(--color-neutral-700)_inset]"
		aria-hidden="true"
	></div>
	<img
		src={worldMap}
		alt=""
		class="bg-radial pointer-events-none relative -z-10 w-full from-neutral-900/40 from-20% to-transparent to-80%"
		aria-hidden="true"
	/>

	{#if servers.data === undefined}
		<div
			class="flex-center absolute inset-0 bg-neutral-900/20 text-lg"
			transition:fade={{ easing: quintOut, duration: 500 }}
		>
			<Icon class="fa-solid fa-circle-notch animate-spin" label="Loading" />
		</div>
	{:else}
		<div class="absolute inset-0" transition:fade={{ easing: quintOut, duration: 350 }}>
			{#each servers.data as server (server.domain)}
				<ServerMapNode {server} />
			{/each}
		</div>
	{/if}
</div>
