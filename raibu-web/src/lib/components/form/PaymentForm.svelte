<script lang="ts">
	import { type StripeCheckout } from '@stripe/stripe-js';
	import FormError from './FormError.svelte';
	import type { Attachment } from 'svelte/attachments';
	import Form from './Form.svelte';
	import FormManager from './FormManager.svelte';
	import z from 'zod/v4';
	import SubmissionButton from './SubmissionButton.svelte';
	import { slide } from 'svelte/transition';
	import { quintOut } from 'svelte/easing';

	const emptySchema = z.strictObject({});

	let {
		checkout,
		onRequiresApproval
	}: {
		checkout: StripeCheckout | undefined;
		onRequiresApproval?: (checkoutSessionId: string) => Promise<void>;
	} = $props();

	const componentId = $props.id();
	const paymentElementId = `payment-element-${componentId}`;

	let isLoading = $state(true);

	const attachPaymentElement: Attachment<HTMLElement> = (node) => {
		if (checkout === undefined) return;

		const paymentElement = checkout.createPaymentElement({
			layout: 'accordion',
			fields: {
				billingDetails: {
					name: 'never',
					address: 'never'
				}
			}
		});

		const onReady = () => {
			isLoading = false;
		};
		paymentElement.on('ready', onReady);

		paymentElement.mount(node);

		return () => {
			paymentElement.off('ready', onReady);
			isLoading = true;

			paymentElement.unmount();
			paymentElement.destroy();
		};
	};

	class PaymentFormManager extends FormManager<typeof emptySchema> {
		constructor() {
			super(emptySchema);
		}

		protected onSuccessfulSubmit = async () => {
			if (checkout === undefined) return;

			const result = await checkout.confirm({
				// @ts-ignore
				onRequiresApproval:
					onRequiresApproval === undefined
						? undefined
						: () => onRequiresApproval(checkout.session().id)
			});

			if (result.type === 'error') {
				return { errors: [result.error.message] };
			}
		};
	}
</script>

<div>
	<Form manager={new PaymentFormManager()} class="max-w-2xl">
		{#snippet formChildren({ formErrors, isLoading: isProcessing })}
			<div class="mb-8 grid h-fit grid-cols-1 grid-rows-1">
				{#if isLoading}
					<div
						class="col-start-1 row-start-1 flex flex-col gap-4"
						transition:slide={{ easing: quintOut, duration: 500 }}
						aria-hidden="true"
					>
						<div class="h-72 animate-pulse rounded-xl bg-neutral-100/25"></div>
						<div class="h-12 animate-pulse rounded-xl bg-neutral-100/25"></div>
						<div class="h-12 animate-pulse rounded-xl bg-neutral-100/25"></div>
					</div>
					<span class="sr-only">Loading</span>
				{/if}

				<div
					class="col-start-1 row-start-1"
					id={paymentElementId}
					{@attach attachPaymentElement}
				></div>
			</div>

			<SubmissionButton
				isLoading={isProcessing}
				disabled={isLoading}
				class="button mt-4 w-full text-lg"
			>
				Confirm
			</SubmissionButton>
			<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
		{/snippet}
	</Form>
</div>
