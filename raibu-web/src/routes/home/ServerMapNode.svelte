<script lang="ts">
	import { Popover } from 'bits-ui';
	import PopoverContent from '$lib/components/PopoverContent.svelte';
	import type { Server } from '../../convex/servers';

	const { server }: { server: Server } = $props();

	let isHovered = $state(false);
	let isOpen = $state(false);

	let top = $derived(((90 - server.latitude) / (90 * 2)) * 100);
	let left = $derived(((server.longitude + 180) / (180 * 2)) * 100);
</script>

<Popover.Root bind:open={() => isHovered || isOpen, (newValue) => (isOpen = newValue)}>
	<Popover.Trigger
		class="-translate-1/2 flex-center group absolute p-3 outline-0"
		onmouseenter={() => (isHovered = true)}
		onmouseleave={() => (isHovered = false)}
		style="top: {top}%; left: {left}%;"
	>
		<div
			class="group-hover:bg-primary-300 group-focus-visible:bg-primary-300 size-3 rounded-full bg-neutral-200/80"
		>
			<span class="sr-only">See details on server {server.domain}</span>
		</div>
	</Popover.Trigger>

	<PopoverContent class="[--popover-color:var(--color-neutral-600)]! p-3 pl-2.5 pr-16" side="right">
		<div class="flex gap-2">
			<div class="pt-1.25">
				<div class="bg-happy-400 size-2.5 rounded-full" aria-hidden="true"></div>
				<span class="sr-only">Status: online</span>
			</div>

			<hgroup>
				<h4 class="leading-0 h-5.25 pt-2.5 text-lg font-semibold tracking-tighter">
					{server.domain}
				</h4>
				<p class="text-xs tracking-wide text-neutral-100/75">{server.locationName}</p>
			</hgroup>
		</div>
	</PopoverContent>
</Popover.Root>
