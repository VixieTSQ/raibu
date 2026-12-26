<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import { useDebounce } from 'runed';
	import { quintOut } from 'svelte/easing';
	import { fade } from 'svelte/transition';

	let {
		volume = $bindable(),
		muted = $bindable(),
		isLoading
	}: {
		volume: number;
		muted: boolean;
		isLoading: boolean;
		onForceStop: () => void;
	} = $props();

	let focused = $state(false);
	const unfocus = useDebounce(() => {
		focused = false;
	}, 7000);

	volume = 1;
</script>

<div class="relative isolate size-full">
	<button
		class="absolute inset-0 -z-10"
		onclick={() => {
			focused = !focused;
			if (focused) unfocus();
		}}
	>
		<span class="sr-only">Show controls</span>
	</button>

	{#if isLoading}
		<div
			class="flex-center pointer-events-none absolute inset-0"
			transition:fade={{ easing: quintOut, duration: 250 }}
		>
			<div class="bg-radial from-neutral-900/25 via-40% to-transparent to-75% p-8">
				<Icon class="fa-solid fa-circle-notch animate-spin text-3xl" label="Loading" />
			</div>
		</div>
	{/if}

	{#if focused}
		<div
			class="flex-center pointer-events-none h-full bg-neutral-900/15 p-4"
			transition:fade={{ duration: 150, easing: quintOut }}
		>
			<div class="absolute right-4 top-4">
				<button
					class="focus-visible:text-primary-300 pointer-events-auto outline-0"
					onclick={() => {
						unfocus();
					}}
				>
					<Icon class="fa-solid fa-stop w-8 text-3xl" label="Force stop stream" />
				</button>
			</div>

			<div class="absolute bottom-4 left-4">
				<button
					class="focus-visible:text-primary-300 pointer-events-auto outline-0"
					onclick={() => (muted = !muted)}
				>
					{#if muted}
						<Icon class="fa-solid fa-volume-xmark text-xl" label="Unmute" />
					{:else}
						<Icon class="fa-solid fa-volume-high text-xl" label="Mute" />
					{/if}
				</button>
			</div>
		</div>
	{/if}
</div>
