<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import { Slider } from 'bits-ui';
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

	let volumeValue = $derived(muted ? 0 : volume * 100);
</script>

<div class="relative flex h-full flex-col justify-between p-4">
	<div class="flex justify-end">
		<div>
			<button class="focus-visible:text-primary-300 outline-0">
				<Icon class="fa-solid fa-stop w-8 text-3xl" label="Force stop stream" />
			</button>
		</div>
	</div>

	{#if isLoading}
		<div class="flex-center" transition:fade={{ easing: quintOut, duration: 250 }}>
			<div class="bg-radial from-neutral-900/25 via-40% to-transparent to-75% p-8">
				<Icon class="fa-solid fa-circle-notch animate-spin text-3xl" label="Loading" />
			</div>
		</div>
	{/if}

	<div class="flex pb-1">
		<div class="flex items-center gap-4">
			<div class="group flex items-center gap-4">
				<span class="sr-only">Volume:</span>

				<button
					onclick={() => (muted = !muted)}
					class="focus-visible:text-primary-300 flex-center w-8 outline-0"
				>
					{#if muted}
						<Icon class="fa-solid fa-volume-xmark text-xl" label="Unmute" />
					{:else if volume > 0.66}
						<Icon class="fa-solid fa-volume-high text-xl" label="Mute" />
					{:else if volume > 0.33}
						<Icon class="fa-solid fa-volume-low text-xl" label="Mute" />
					{:else}
						<Icon class="fa-solid fa-volume-off text-xl" label="Mute" />
					{/if}
				</button>

				<Slider.Root
					type="single"
					class="relative flex w-0 items-center opacity-0 transition-[width,opacity] duration-100 ease-out group-hover:w-20 group-hover:opacity-100 group-has-[:focus-visible]:w-20 group-has-[:focus-visible]:opacity-100"
					bind:value={
						() => volumeValue,
						(newValue) => {
							volume = newValue / 100;
							volumeValue = newValue;
						}
					}
				>
					{#snippet children()}
						<span
							class="relative h-1 w-full cursor-pointer overflow-hidden rounded-full bg-neutral-100/20"
						>
							<Slider.Range class="absolute h-full bg-neutral-200" />
						</span>
						<Slider.Thumb
							index={0}
							class="focus-visible:bg-primary-300 size-2.5 cursor-pointer rounded-full bg-neutral-200 outline-0"
						/>
					{/snippet}
				</Slider.Root>
			</div>
		</div>
	</div>
</div>
