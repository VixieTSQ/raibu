<script lang="ts">
	import { formatPricing, getPricing, type Plan } from '$lib/plan';
	import { assert, currency } from '$lib/utils';
	import { slide } from 'svelte/transition';
	import { quintOut } from 'svelte/easing';
	import { Collapsible } from 'bits-ui';
	import Icon from '$lib/components/Icon.svelte';
	import type { CheckoutSession } from './checkoutState';

	let {
		checkoutSession,
		isPreAddress,
		plan
	}: { checkoutSession: CheckoutSession | undefined; isPreAddress: boolean; plan: Plan } = $props();

	const componentId = $props.id();

	const currencySelection = currency.get();

	const pricing = $derived.by(() => {
		const sessionCurrency = checkoutSession?.session?.currency?.toUpperCase();
		assert(sessionCurrency === undefined || sessionCurrency === 'USD' || sessionCurrency === 'EUR');

		const currency = sessionCurrency ?? currencySelection.currency;

		return formatPricing(getPricing(plan), currency);
	});

	const total = $derived(
		checkoutSession === undefined ? pricing.total : checkoutSession.session.total.total.amount
	);
</script>

<div class="animate-fade-in min-md:block w-sm hidden p-4">
	<section
		class="bg-secondary-400 shadow-lg/20 sticky top-0 flex h-full w-full flex-col justify-between gap-4 rounded-lg p-4"
		aria-labelledby="checkout-order-summary-heading-large-{componentId}"
	>
		<div>
			<h3
				id="checkout-order-summary-heading-large-{componentId}"
				class="px-2 pb-3 text-lg font-semibold"
			>
				Order Summary
			</h3>
			{@render table()}
		</div>
	</section>
</div>

<Collapsible.Root class="animate-fade-in xs:inset-4 min-md:hidden group fixed inset-2 !top-auto">
	<Collapsible.Content forceMount>
		{#snippet child({ open, props })}
			{#if open}
				<div {...props} class="w-full" transition:slide={{ easing: quintOut, duration: 400 }}>
					<section
						class="bg-secondary-400 shadow-lg/20 w-full rounded-lg p-4"
						aria-labelledby="checkout-order-summary-heading-small-{componentId}"
					>
						<h3
							id="checkout-order-summary-heading-small-{componentId}"
							class="pb-4 text-xl font-semibold"
						>
							Order summary
						</h3>

						{@render table()}
					</section>
				</div>
			{/if}
		{/snippet}
	</Collapsible.Content>
	<Collapsible.Trigger
		class="bg-secondary-400 shadow-lg/20 mt-4 flex w-full items-center justify-between whitespace-nowrap rounded-lg p-2 px-4 -outline-offset-2"
	>
		<span class="flex-center gap-3 text-sm font-semibold tracking-wide">
			<Icon class="fa-solid fa-list" />

			<span>
				Order summary
				<span class="text-neutral-100/50">
					<span role="separator">•</span>
					{total} monthly
				</span>
			</span>
		</span>
		<Icon class="fa-solid fa-chevron-up transition-transform group-data-[state=open]:rotate-180" />
	</Collapsible.Trigger>
</Collapsible.Root>

{#snippet table()}
	<div>
		<ul class="bg-neutral-100/4 flex flex-col gap-4 rounded-md text-xs">
			<li>
				<ul class="bg-neutral-100/4 flex flex-col gap-1 rounded-md p-4">
					<li class="flex justify-between gap-8 whitespace-nowrap">
						<span class="text-neutral-100/75">Max viewers</span>
						<span>{pricing.featuresCost.viewers}</span>
					</li>
					<li class="flex justify-between gap-8 whitespace-nowrap">
						<span class="text-neutral-100/75">Max streams</span>
						<span>{pricing.featuresCost.streams}</span>
					</li>
					<li class="flex justify-between gap-8 whitespace-nowrap">
						<span class="text-neutral-100/75">Max bitrate</span>
						<span>{pricing.featuresCost.bitrate}</span>
					</li>
					<!-- <hr class="h-px w-full text-neutral-100/25" /> -->
					<li class="text-0.5sm flex justify-between gap-8 whitespace-nowrap pt-2 font-medium">
						<span>Subtotal</span>
						<span>{pricing.subtotal}</span>
					</li>
				</ul>
			</li>

			<ul class="flex flex-col gap-2 px-2 last:pb-4">
				{#if pricing.discount !== undefined}
					<li class="flex justify-between gap-8 whitespace-nowrap px-2">
						<span class="text-neutral-100/75">Preset discount</span>
						<span>{pricing.discount}</span>
					</li>
				{/if}
				{#if checkoutSession === undefined || isPreAddress}
					<li class="flex items-center justify-between whitespace-nowrap px-2">
						<span class="text-neutral-100/75">Tax</span>
						<span class=" text-xs">Enter address to calculate</span>
					</li>
				{:else if checkoutSession.session.taxAmounts !== null}
					{#each checkoutSession.session.taxAmounts as tax (tax.displayName)}
						<li class="flex justify-between gap-8 whitespace-nowrap px-2 text-neutral-100/75">
							<span>{tax.displayName}</span>
							<span>{tax.amount}</span>
						</li>
					{/each}
				{/if}
			</ul>
		</ul>

		<div class="min-[42rem]:pt-8 flex justify-end px-2 pt-4 text-2xl">
			<span>
				<span class="font-semibold">
					{total}
				</span>
				<span class="text-lg font-normal text-neutral-100/75">monthly</span>
			</span>
		</div>
	</div>
{/snippet}
