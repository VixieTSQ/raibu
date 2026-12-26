<script lang="ts">
	import { getName } from '$lib/plan';
	import { useDroppable } from '@dnd-kit-svelte/core';
	import type { PageData } from './$types';
	import PaymentMethod from './PaymentMethod.svelte';
	import PaymentMethodOptions from './PaymentMethodOptions.svelte';
	import { paymentMethodsStateContext } from './paymentMethodsState';
	import DraggablePaymentMethod from './DraggablePaymentMethod.svelte';
	import AlertDialog from '$lib/components/dialog/AlertDialog.svelte';
	import {
		awaitStripeTask,
		MutationForm,
		waitOnInvalidation
	} from '$lib/components/form/FormManager.svelte';
	import Dialog from '$lib/components/dialog/Dialog.svelte';
	import Form from '$lib/components/form/Form.svelte';
	import PlanForm from '$lib/components/form/PlanForm.svelte';
	import SubmissionButton from '$lib/components/form/SubmissionButton.svelte';
	import FormError from '$lib/components/form/FormError.svelte';
	import { plan as planSchema } from '$lib/components/form/schemas';
	import { useConvexClient } from 'convex-svelte';
	import { api } from '../../../convex/_generated/api';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	let {
		subscription
	}: {
		subscription: NonNullable<NonNullable<(typeof session)['user']['customer']>['subscription']>;
	} = $props();

	const paymentMethodsState = paymentMethodsStateContext.get();

	const currencyFormatter = new Intl.NumberFormat('en', {
		style: 'currency',
		currency: subscription.currency ?? undefined
	});
	const dateFormatter = new Intl.DateTimeFormat('en', {
		dateStyle: 'medium'
	});

	const droppable = useDroppable({ id: 'default' });
</script>

<section class="bg-secondary-400 shadow-lg/20 min-h-full max-w-xl rounded-lg p-4 pt-3">
	<h4 class="mb-4 text-lg font-semibold">Current Subscription</h4>

	<section class="bg-secondary-300/25 shadow-lg/20 mx-2 rounded-lg p-4">
		<div class="mb-6">
			<div class="-mb-0.5 flex items-center gap-3">
				<h5 class="text-base font-medium capitalize tracking-tight">
					{getName(subscription.plan)} ({currencyFormatter.format(subscription.monthlySubtotal)} per
					month)
				</h5>
				<small>
					{#if subscription.status === 'past_due'}
						<span
							class="bg-pending-300 text-pending-500 py-0.75 rounded px-1.5 text-xs font-semibold tracking-tight"
						>
							Past due
						</span>
					{:else if subscription.status === 'active'}
						<span
							class="bg-happy-300 text-happy-500 py-0.75 rounded px-1.5 text-xs font-semibold tracking-tight"
						>
							Active
						</span>
					{/if}
				</small>
			</div>

			<div class="max-w-prose">
				<small class="test-xs text-neutral-100/75">
					{#if subscription.isCancelOnNextRenewal}
						Your subscription is scheduled to be cancelled on {dateFormatter.format(
							subscription.nextRenewalDate
						)}.
					{:else if subscription.status === 'active'}
						Your subscription renews on {dateFormatter.format(subscription.nextRenewalDate)}.
					{:else}
						<!-- TODO: Retry payment method? -->
						Your subscription is currently past due, due to insufficient payment. Please add a new payment
						method to reactivate your subscription.
					{/if}
				</small>
			</div>
		</div>

		<div class="mb-8 grid grid-cols-1 grid-rows-1" bind:this={droppable.node.current}>
			{#if paymentMethodsState.current.name === 'draggingOverDefaultPaymentMethod' || paymentMethodsState.current.name === 'awaitingSetDefaultPaymentMethod'}
				{@const { send, receive } = paymentMethodsState.current.state.crossfade}
				{@const draggingId = paymentMethodsState.current.state.draggingId}
				{@const paymentMethod = paymentMethodsState.current.state.paymentMethods.find(
					(method) => method._id === draggingId
				)!}

				<div
					in:receive={{ key: paymentMethod._id }}
					out:send={{ key: paymentMethod._id }}
					class="col-start-1 row-start-1"
				>
					<DraggablePaymentMethod {paymentMethod} />
				</div>
			{:else if subscription.defaultPaymentMethod === null}
				<div
					class="flex-center col-start-1 row-start-1 h-14 rounded-lg bg-neutral-100/5 text-sm font-medium text-neutral-100/75 shadow"
				>
					No payment method in use
				</div>
			{:else}
				{@const paymentMethod = subscription.defaultPaymentMethod}

				<div class="col-start-1 row-start-1">
					<PaymentMethod isDefault {paymentMethod}>
						{#snippet options()}
							<PaymentMethodOptions isDefault {paymentMethod} />
						{/snippet}
					</PaymentMethod>
				</div>
			{/if}
		</div>

		<div class="grid grid-cols-2 gap-4">
			<Dialog
				title="Update Subscription Plan"
				key="userBillingUpdatePlan"
				description="You can edit your subscription plan here"
				class="button"
				dialogClasses="sm:max-w-2xl"
			>
				Update
				{#snippet content(openWithAutoFocusAttachment, close)}
					<Form
						class="flex w-full flex-col justify-between"
						manager={new MutationForm(
							api.user.customer.subscription.updateSubscription,
							planSchema,
							{
								extraArgs: {
									sessionToken: session.token
								},
								onSuccess: async (taskId) => {
									const result = await awaitStripeTask(convexClient, session.token, taskId);

									if (result === undefined) {
										await waitOnInvalidation(convexClient, session.token);
										await close();

										toast.success('Updated!', {});
									} else {
										toast.error(result.errors[0], {});
									}
								}
							}
						)}
					>
						{#snippet formChildren({ isLoading, inputs, formErrors })}
							<PlanForm plan={subscription.plan} {inputs} />

							<div>
								<SubmissionButton {isLoading}>Update</SubmissionButton>
								<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
								<div class="mt-2 max-w-prose">
									<small class="text-xs text-neutral-100/75">
										Your next bill will have a credit or debit applied for the difference in cost
										between your current and new plan, proportional to how far along you are in your
										current billing cycle.
									</small>
								</div>
							</div>
						{/snippet}
					</Form>
				{/snippet}
			</Dialog>

			{#if subscription.isCancelOnNextRenewal && subscription.status !== 'past_due'}
				<AlertDialog
					class="button button-invert"
					title="Uncancel your subscription"
					description="Your subscription will no longer be cancelled. It will renew on {dateFormatter.format(
						subscription.nextRenewalDate
					)} as normal."
					confirm={async () => {
						const taskId = await convexClient.mutation(
							api.user.customer.subscription.uncancelSubscription,
							{ sessionToken: session.token }
						);

						const result = await awaitStripeTask(convexClient, session.token, taskId);
						if (result === undefined) {
							await waitOnInvalidation(convexClient, session.token);

							toast.success('Uncancelled!', {});
						} else {
							toast.error(result.errors[0], {});
						}
					}}
				>
					Uncancel
				</AlertDialog>
			{:else}
				<AlertDialog
					class="button button-invert"
					title="Cancel your subscription"
					description={subscription.status === 'past_due'
						? 'This will immediately cancel your subscription. You can resubscribe at any time. Are you sure?'
						: 'This will stop automatically renewing your subscription. You can uncancel at any time before the end of this billing cycle. Are you sure?'}
					confirm={async () => {
						const taskId = await convexClient.mutation(
							api.user.customer.subscription.cancelSubscription,
							{ sessionToken: session.token }
						);

						const result = await awaitStripeTask(convexClient, session.token, taskId);
						if (result === undefined) {
							await waitOnInvalidation(convexClient, session.token);

							toast.success('Done!', {});
						} else {
							toast.error(result.errors[0], {});
						}
					}}
				>
					Cancel
				</AlertDialog>
			{/if}
		</div>
	</section>
</section>
