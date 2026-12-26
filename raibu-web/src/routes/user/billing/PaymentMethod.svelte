<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import { unreachable } from '$lib/utils';
	import type { Snippet } from 'svelte';
	import type { PaymentMethodType } from './paymentMethodsState';

	let {
		paymentMethod,
		isDefault,
		grabHandle,
		options
	}: {
		paymentMethod: PaymentMethodType;
		isDefault: boolean;
		grabHandle?: Snippet;
		options?: Snippet;
	} = $props();
</script>

<div class="bg-secondary-300 h-14 rounded-lg p-2 px-4 shadow">
	<div class="flex h-full items-center gap-6">
		<div class="-mr-2 min-w-2.5 text-neutral-100/75">
			{@render grabHandle?.()}
		</div>

		<h5 class="flex items-center gap-4">
			<span class="w-5 text-2xl">
				{#if paymentMethod.data.type === 'card'}
					{@const brand = paymentMethod.data.brand}

					{#if brand === 'amex'}
						<Icon class="fa-brands fa-cc-amex" label="American Express credit card" />
					{:else if brand === 'diners'}
						<Icon class="fa-diners fa-cc-diners-club" label="Diners Club credit card" />
					{:else if brand === 'discover'}
						<Icon class="fa-brands fa-cc-discover" label="Discover credit card" />
					{:else if brand === 'jcb'}
						<Icon class="fa-brands fa-cc-jcb" label="JCB credit card" />
					{:else if brand === 'mastercard'}
						<Icon class="fa-brands fa-cc-mastercard" label="Mastercard credit card" />
					{:else if brand === 'visa'}
						<Icon class="fa-brands fa-cc-visa" label="Visa credit card" />
					{:else}
						<Icon class="fa-solid fa-credit-card" label="Credit card" />
					{/if}
				{:else if paymentMethod.data.type === 'paypal'}
					<Icon class="fa-brands fa-paypal" label="PayPal" />
				{:else if paymentMethod.data.type === 'sepaDebit'}
					<Icon class="fa-solid fa-money-check" label="SEPA" />
				{:else}
					{@const _ = unreachable(paymentMethod.data)}
				{/if}
			</span>

			<span class="min-w-0 truncate text-sm">
				{#if paymentMethod.data.type === 'card'}
					•••• •••• •••• {paymentMethod.data.last4}
				{:else if paymentMethod.data.type === 'paypal'}
					{#if paymentMethod.data.email !== null}
						{paymentMethod.data.email}
					{/if}
				{:else if paymentMethod.data.type === 'sepaDebit'}
					•••• •••• •••• •••• ••{paymentMethod.data.last4?.slice(0, 2) ?? '••'}
					{paymentMethod.data.last4?.slice(3) ?? '••'}
				{:else}
					{@const _ = unreachable(paymentMethod.data)}
				{/if}
			</span>
		</h5>

		<div class="flex-center w-16 max-sm:hidden">
			{#if isDefault}
				<small
					class="rounded bg-neutral-100/40 px-2 py-0.5 text-xs font-semibold tracking-tight text-neutral-800/65"
				>
					Default
				</small>
			{/if}
		</div>

		<div class="ml-auto w-5">
			{@render options?.()}
		</div>
	</div>
</div>
