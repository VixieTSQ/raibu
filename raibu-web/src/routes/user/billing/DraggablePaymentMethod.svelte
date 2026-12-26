<script lang="ts">
	import { useSortable } from '@dnd-kit-svelte/sortable';
	import PaymentMethod from './PaymentMethod.svelte';
	import PaymentMethodOptions from './PaymentMethodOptions.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import type { PaymentMethodType } from './paymentMethodsState';

	let {
		paymentMethod
	}: {
		paymentMethod: PaymentMethodType;
	} = $props();

	const { attributes, listeners, node, activatorNode, isDragging } = useSortable({
		id: paymentMethod._id,
		data: paymentMethod
	});
</script>

<section class="grid grid-cols-1 grid-rows-1" bind:this={node.current}>
	{#if isDragging.current}
		<div class="col-start-1 row-start-1 rounded-lg bg-neutral-100/5 shadow"></div>
	{/if}

	<div class={['col-start-1 row-start-1', isDragging.current && 'invisible']}>
		<PaymentMethod isDefault={false} {paymentMethod}>
			{#snippet grabHandle()}
				<button
					class="focus-visible:text-primary-300 cursor-grab outline-0"
					bind:this={activatorNode.current}
					{...attributes.current}
					{...listeners.current}
				>
					<Icon class="fa-solid fa-grip-vertical" />
				</button>
			{/snippet}
			{#snippet options()}
				<PaymentMethodOptions isDefault={false} {paymentMethod} />
			{/snippet}
		</PaymentMethod>
	</div>
</section>
