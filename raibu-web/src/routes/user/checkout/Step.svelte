<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import type { Snippet } from 'svelte';
	import { backOut, quintOut } from 'svelte/easing';
	import type { ClassValue } from 'svelte/elements';
	import { fade, fly, scale } from 'svelte/transition';
	import type { HTMLLiAttributes } from 'svelte/elements';

	const {
		complete,
		label,
		children,
		last = false,
		class: classes
	}: {
		complete: boolean;
		label: string;
		children: Snippet;
		last?: boolean;
		class?: ClassValue;
	} & HTMLLiAttributes = $props();
</script>

<li class={['relative flex max-xl:flex-col max-xl:gap-2 xl:gap-4', classes]}>
	<div class="isolate flex items-center xl:flex-col" aria-hidden="true">
		<div class="shadow-md/15 relative z-10 size-12 overflow-hidden rounded-full bg-[#3e3035]">
			<div
				class={[
					'bg-primary-300 h-full transition-[width] duration-150 xl:hidden',
					!complete && 'delay-450 w-0 ease-out',
					complete && 'w-full ease-in'
				]}
			></div>
			<div
				class={[
					'bg-primary-300 transition-[height] duration-150 max-xl:hidden',
					!complete && 'delay-450 h-0 ease-out',
					complete && 'h-full ease-in'
				]}
			></div>

			<div
				class="absolute inset-0 grid grid-cols-1 grid-rows-1 place-items-center text-base font-black leading-none"
			>
				{#if complete}
					<div
						class="flex-center col-start-1 row-start-1 text-lg text-[#3e3035]"
						in:scale={{ easing: backOut, duration: 300, opacity: 1 }}
						out:fly={{ duration: 1, delay: 450, opacity: 1, x: 0, y: 0 }}
					>
						<Icon class="fa-solid fa-check" />
					</div>
				{:else}
					<div
						class="flex-center col-start-1 row-start-1 text-neutral-100/75"
						in:fade={{ easing: quintOut, duration: 100, delay: 450 }}
						out:fade={{ easing: quintOut, duration: 100 }}
					>
						{@render children()}
					</div>
				{/if}
			</div>
		</div>

		{#if !last}
			<div
				class="xl:h-42 relative grow overflow-hidden bg-[#3e3035] max-xl:-left-2 max-xl:h-2 xl:-top-2 xl:w-2"
			>
				<div
					class={[
						'bg-primary-300 duration-450 h-full transition-[width] ease-linear xl:hidden',
						!complete && 'w-0 ease-in',
						complete && 'w-full delay-150 ease-out'
					]}
				></div>
				<div
					class={[
						'bg-primary-300 duration-450 transition-[height] ease-linear max-xl:hidden',
						!complete && 'h-0 ease-in',
						complete && 'h-full delay-150 ease-out'
					]}
				></div>
			</div>
		{/if}
	</div>

	<div class="max-xl:flex-center flex items-center max-xl:w-12 xl:h-12">
		<span class="text-0.5sm font-bold tracking-tight text-neutral-100/75">{label}</span>
	</div>
</li>
