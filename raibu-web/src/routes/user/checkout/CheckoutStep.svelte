<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import { Accordion } from 'bits-ui';
	import type { Snippet } from 'svelte';
	import { quintOut } from 'svelte/easing';
	import { slide } from 'svelte/transition';

	type SingleDigitInteger = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9;

	let {
		children,
		label,
		currentStep,
		step
	}: {
		children?: Snippet;
		label: string;
		currentStep: `${SingleDigitInteger}`;
		step: SingleDigitInteger;
	} = $props();
</script>

<Accordion.Item
	value={`${step}`}
	disabled={parseInt(currentStep) < step}
	class="group border-b border-neutral-100/25 px-2"
>
	<Accordion.Header class="py-5">
		<Accordion.Trigger class="flex w-full items-center justify-between gap-8">
			<div class="flex items-center gap-3">
				<div class="flex-center size-8 rounded-full border-2 text-sm font-bold text-neutral-100/50">
					{step}
				</div>
				<span
					class="text-0.5sm not-group-data-disabled:hover:text-neutral-200 font-semibold leading-none tracking-tight transition-colors group-data-[state=closed]:text-neutral-100/50"
				>
					{label}
				</span>
			</div>

			<Icon
				class="fa-solid fa-chevron-down group-data-disabled:hidden! transition-transform group-data-[state=open]:-rotate-180"
			/>
		</Accordion.Trigger>
	</Accordion.Header>
	<Accordion.Content forceMount>
		{#snippet child({ props, open })}
			{#if open}
				<div {...props} class="px-2 pb-4" transition:slide={{ easing: quintOut, duration: 300 }}>
					{@render children?.()}
				</div>
			{/if}
		{/snippet}
	</Accordion.Content>
</Accordion.Item>
