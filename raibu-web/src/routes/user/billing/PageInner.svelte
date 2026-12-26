<script lang="ts">
	/* eslint-disable @typescript-eslint/no-empty-function */

	import { watch } from 'runed';
	import Invoices from './Invoices.svelte';
	import PaymentMethod from './PaymentMethod.svelte';
	import PaymentMethods from './PaymentMethods.svelte';
	import Subscription from './Subscription.svelte';
	import {
		closestCenter,
		DndContext,
		DragOverlay,
		type DragEndEvent,
		type DragOverEvent,
		type DragStartEvent,
		type DragCancelEvent,
		useSensors,
		useSensor,
		TouchSensor,
		KeyboardSensor,
		MouseSensor,
		type KeyboardSensorOptions
	} from '@dnd-kit-svelte/core';
	import { sortableKeyboardCoordinates } from '@dnd-kit-svelte/sortable';
	import AlertDialog from '$lib/components/dialog/AlertDialog.svelte';
	import { assert } from '$lib/utils';
	import { Portal } from 'bits-ui';
	import { getDndAccessibility, setPaymentMethodsStateContext } from './paymentMethodsState';
	import Icon from '$lib/components/Icon.svelte';
	import { useConvexClient, useQuery } from 'convex-svelte';
	import { api } from '../../../convex/_generated/api';
	import type { Id } from '../../../convex/_generated/dataModel';
	import { awaitStripeTask, waitOnInvalidation } from '$lib/components/form/FormManager.svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import z from 'zod/v4';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	const paymentMethodsState = setPaymentMethodsStateContext();
	const toast = toasterContext.get();

	let {
		subscription
	}: {
		subscription: NonNullable<NonNullable<(typeof session)['user']['customer']>['subscription']>;
	} = $props();

	const paymentMethodPageIndex = $derived(
		z.coerce
			.number()
			.pipe(z.int().nonnegative())
			.default(0)
			.parse(page.url.searchParams.get('payment_method_page'))
	);
	const paymentMethodsData = useQuery(api.user.customer.paymentMethods.getPaymentMethods, () => ({
		sessionToken: session.token,
		page: paymentMethodPageIndex
	}));

	watch(
		[
			() => $state.snapshot(paymentMethodsData.data),
			() => paymentMethodPageIndex,
			() => subscription.defaultPaymentMethod
		],
		([paymentMethodsData, paymentMethodPageIndex]) => {
			if (paymentMethodsData === undefined) return;

			if (paymentMethodPageIndex !== 0 && paymentMethodsData.page.length === 0) {
				const newUrl = new URL(page.url);
				newUrl.searchParams.set('payment_method_page', `${paymentMethodPageIndex}`);

				void goto(newUrl, {
					keepFocus: true,
					noScroll: true
				});
			} else {
				if (subscription.defaultPaymentMethod === null) {
					paymentMethodsState.current.load(
						paymentMethodsData.count,
						paymentMethodPageIndex,
						paymentMethodsData.page
					);
				} else {
					const defaultPaymentMethod = subscription.defaultPaymentMethod;

					paymentMethodsState.current.load(
						paymentMethodsData.count - 1,
						paymentMethodPageIndex,
						paymentMethodsData.page.filter(
							(paymentMethod) => paymentMethod._id !== defaultPaymentMethod._id
						)
					);
				}
			}
		}
	);

	// TODO: Upstream bug with keyboard coordinate getter
	const sensors = useSensors(
		useSensor(TouchSensor),
		useSensor<KeyboardSensorOptions>(KeyboardSensor, {
			coordinateGetter: sortableKeyboardCoordinates
		}),
		useSensor(MouseSensor)
	);

	const onDragStart = ({ active }: DragStartEvent) => {
		assert(paymentMethodsState.current.name === 'idle');

		paymentMethodsState.current.startDragging(active.id as Id<'paymentMethods'>);
	};

	const onDragEnd = (_: DragEndEvent) => {
		assert(
			paymentMethodsState.current.name === 'dragging' ||
				paymentMethodsState.current.name === 'draggingOverDefaultPaymentMethod'
		);

		paymentMethodsState.current.drop();
	};

	const onDragOver = ({ over }: DragOverEvent) => {
		assert(
			paymentMethodsState.current.name === 'dragging' ||
				paymentMethodsState.current.name === 'draggingOverDefaultPaymentMethod'
		);

		if (over !== null) {
			paymentMethodsState.current.dragOver(over.id as Id<'paymentMethods'>);
		}
	};

	const onDragCancel = (_: DragCancelEvent) => {
		assert(
			paymentMethodsState.current.name === 'dragging' ||
				paymentMethodsState.current.name === 'draggingOverDefaultPaymentMethod'
		);

		paymentMethodsState.current.drop(); // TODO: Probably deserves better behavior.
	};
</script>

<div
	class="grid max-w-5xl grid-rows-[auto_auto] gap-4 max-xl:max-w-2xl max-xl:grid-cols-1 xl:grid-cols-2"
>
	<DndContext
		{onDragStart}
		{onDragEnd}
		{onDragOver}
		{onDragCancel}
		collisionDetection={closestCenter}
		accessibility={getDndAccessibility(paymentMethodsState)}
		{sensors}
	>
		<div class="col-start-1 row-start-1">
			<PaymentMethods />
		</div>
		<div class="max-xl:col-start-1 max-xl:row-start-2 xl:col-start-2 xl:row-start-1">
			<Subscription {subscription} />
		</div>

		<Portal>
			<DragOverlay adjustScale>
				{#if paymentMethodsState.current.name === 'dragging' || paymentMethodsState.current.name === 'draggingOverDefaultPaymentMethod'}
					{@const currentlyDraggingId = paymentMethodsState.current.state.draggingId}
					{@const currentlyDragging = paymentMethodsState.current.state.paymentMethods.find(
						(method) => method._id === currentlyDraggingId
					)!}

					<div>
						<PaymentMethod paymentMethod={currentlyDragging} isDefault={false}>
							{#snippet grabHandle()}
								<div class="cursor-grabbing">
									<Icon class="fa-solid fa-grip-vertical" />
								</div>
							{/snippet}
							{#snippet options()}
								<div class="p-2">
									<Icon class="fa-solid fa-ellipsis-vertical" />
								</div>
							{/snippet}
						</PaymentMethod>
					</div>
				{/if}
			</DragOverlay>
		</Portal>
	</DndContext>

	<div class="xl:col-span-2 xl:row-start-2">
		<Invoices />
	</div>
</div>

<AlertDialog
	title="Set Default Payment Method"
	description="This payment method will be charged on the next renewal of your subscription. Are you sure?"
	bind:open={() => paymentMethodsState.current.name === 'awaitingSetDefaultPaymentMethod', () => {}}
	confirm={async () => {
		assert(paymentMethodsState.current.name === 'awaitingSetDefaultPaymentMethod');

		const taskId = await convexClient.mutation(
			api.user.customer.paymentMethods.setDefaultPaymentMethod,
			{ sessionToken: session.token, paymentMethodId: paymentMethodsState.current.state.draggingId }
		);

		const result = await awaitStripeTask(convexClient, session.token, taskId);
		if (result === undefined) {
			await waitOnInvalidation(convexClient, session.token);

			toast.success('Updated!', {});
		} else {
			toast.error(result.errors[0], {});
		}
	}}
	cancel={() => {
		assert(paymentMethodsState.current.name === 'awaitingSetDefaultPaymentMethod');

		paymentMethodsState.current.cancel();
	}}
/>
