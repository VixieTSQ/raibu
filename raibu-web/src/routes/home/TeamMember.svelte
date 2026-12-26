<script lang="ts">
	import type { Snippet } from 'svelte';

	let {
		imageUrl,
		name,
		titles,
		children
	}: { imageUrl: string; name: string; titles: string[]; children: Snippet } = $props();
</script>

<div class="flex min-h-80 items-center">
	<div
		class="bg-secondary-300 flex h-72 w-full flex-col items-center justify-center overflow-hidden rounded p-4 text-center shadow transition-transform ease-out"
	>
		<img src={imageUrl} alt="" class="aspect-square h-28 rounded-full object-cover" />
		<div class="flex h-full flex-col items-center justify-between p-4">
			<div>
				<h4 class="mb-1 text-xl font-bold !leading-tight">{name}</h4>
				{#each titles as title (title)}
					<p class="!text-base font-medium !leading-tight tracking-tight text-neutral-200/50">
						{title}
					</p>
				{/each}
			</div>
			<div class="flex gap-4">
				{@render children()}
			</div>
		</div>
	</div>
</div>
