<script lang="ts">
	import Dialog from '$lib/components/dialog/Dialog.svelte';
	import PaymentForm from '$lib/components/form/PaymentForm.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import { type StripeCheckout } from '@stripe/stripe-js';
	import { assert } from '$lib/utils';
	import { createCheckout, getStripe } from '$lib/checkout';
	import { resource } from 'runed';
	import { Pagination } from 'bits-ui';
	import { SortableContext, verticalListSortingStrategy } from '@dnd-kit-svelte/sortable';
	import DraggablePaymentMethod from './DraggablePaymentMethod.svelte';
	import { paymentMethodsStateContext } from './paymentMethodsState';
	import { flip } from 'svelte/animate';
	import { useDroppable } from '@dnd-kit-svelte/core';
	import { useConvexClient } from 'convex-svelte';
	import { api } from '../../../convex/_generated/api';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { getGeolocationJwt } from '$lib/convexClient';

	const addPaymentMethodDialogKey = 'billingAddPaymentMethod';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();
	const paymentMethodsState = paymentMethodsStateContext.get();

	let stripeClient = getStripe();

	let checkout = resource(
		[() => page.state.currentOpenModal === addPaymentMethodDialogKey],
		async ([isAddPaymentMethodDialogOpen], _): Promise<StripeCheckout | undefined> => {
			if (!isAddPaymentMethodDialogOpen) return;

			const geolocationJwt = await getGeolocationJwt(session.token);

			const stripe = await stripeClient;
			assert(stripe !== null, 'Resource fetched during SSR');

			return await createCheckout(
				stripe,
				async () => {
					return await convexClient.action(
						api.user.customer.paymentMethods.createSetupCheckoutSession,
						{ sessionToken: session.token, geolocationJwt }
					);
				},
				true
			);
		}
	);

	const droppable = useDroppable({ id: 'additional' });
</script>

<section class="bg-secondary-400 shadow-lg/20 min-h-full max-w-xl rounded-lg p-4 pt-3">
	<h4 class="mb-4 text-lg font-semibold">Payment Methods</h4>

	<div class="px-2" bind:this={droppable.node.current}>
		{#if paymentMethodsState.current.name === 'loading'}
			<div class="mb-3 h-14 animate-pulse rounded-lg bg-neutral-100/10 shadow"></div>
			<div class="h-14 animate-pulse rounded-lg bg-neutral-100/10 shadow"></div>
			<span class="sr-only">Loading</span>
		{:else}
			{@const { send, receive } = paymentMethodsState.current.state.crossfade}
			{@const paymentMethods = paymentMethodsState.current.state.paymentMethods}
			{@const filteredPaymentMethods = (() => {
				if (
					paymentMethodsState.current.name === 'draggingOverDefaultPaymentMethod' ||
					paymentMethodsState.current.name === 'awaitingSetDefaultPaymentMethod'
				) {
					const draggingId = paymentMethodsState.current.state.draggingId;
					return paymentMethods.filter((method) => method._id !== draggingId);
				} else {
					return paymentMethods;
				}
			})()}

			<SortableContext
				strategy={verticalListSortingStrategy}
				items={filteredPaymentMethods.map((method) => method._id)}
			>
				<ol class="not-empty:mb-3 grid list-none gap-3">
					{#each filteredPaymentMethods as paymentMethod (paymentMethod._id)}
						<!-- TODO: Crossfade causes some issues, like when you move back and forth too fast -->
						<li
							animate:flip={{ duration: 200 }}
							in:receive={{ key: paymentMethod._id }}
							out:send={{ key: paymentMethod._id }}
						>
							<DraggablePaymentMethod {paymentMethod} />
						</li>
					{/each}
				</ol>
			</SortableContext>

			<Dialog
				title="Add Payment Method"
				key={addPaymentMethodDialogKey}
				class="pl-10.5 inset-shadow-sm/25 inset-shadow-transparent active:inset-shadow-neutral-900 flex h-14 w-full items-center gap-4 rounded-lg bg-neutral-100/5 p-2 px-4 text-neutral-100/75 shadow outline-0 transition hover:bg-neutral-100/10 focus-visible:bg-neutral-100/10 active:shadow-transparent"
				dialogClasses="sm:max-w-2xl"
			>
				<Icon class="fa-solid fa-plus w-5 text-xl" />
				<span class="text-sm font-medium">Add payment method</span>

				{#snippet content()}
					<PaymentForm checkout={checkout.current} />
				{/snippet}
			</Dialog>

			<Pagination.Root
				count={paymentMethodsState.current.state.count}
				page={paymentMethodsState.current.state.pageIndex + 1}
				perPage={5}
				onPageChange={(paymentMethodsPage) => {
					const newUrl = new URL(page.url);
					newUrl.searchParams.set('payment_method_page', `${paymentMethodsPage - 1}`);

					void goto(newUrl, {
						invalidate: ['data:billingPages'],
						keepFocus: true,
						noScroll: true
					});
				}}
			>
				{#snippet child({ range, pages })}
					{#if pages.length > 1}
						<div class="mt-3 flex items-center justify-between text-xs">
							<p class="px-1 text-neutral-100/75">Showing {range.start} - {range.end}</p>

							<div>
								<Pagination.PrevButton class="button button-invert">Previous</Pagination.PrevButton>
								<Pagination.NextButton class="button button-invert">Next</Pagination.NextButton>
							</div>
						</div>
					{/if}
				{/snippet}
			</Pagination.Root>
		{/if}
	</div>
</section>
