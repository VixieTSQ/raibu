<script lang="ts">
	import AddressForm from '$lib/components/form/AddressForm.svelte';
	import FormError from '$lib/components/form/FormError.svelte';
	import type { Country } from '$lib/addressLayout';
	import { addressWithName } from '$lib/components/form/schemas';
	import Form from '$lib/components/form/Form.svelte';
	import FormManager from '$lib/components/form/FormManager.svelte';
	import z from 'zod/v4';
	import { page } from '$app/state';
	import { tick } from 'svelte';
	import SubmissionButton from '$lib/components/form/SubmissionButton.svelte';
	import type { CheckoutSession } from './checkoutState';

	let {
		checkoutSession,
		countries,
		onComplete
	}: {
		checkoutSession: CheckoutSession;
		onComplete: () => void;
		countries: Country[];
	} = $props();

	const schema = addressWithName(countries);
	class BillingFormManager extends FormManager<typeof schema> {
		constructor() {
			super(schema);
		}

		protected onSuccessfulSubmit = async (data: z.output<typeof schema>) => {
			const result = await checkoutSession.checkout.updateBillingAddress({
				name: data.name,
				address: {
					country: data.country,
					line1: data.address1,
					line2: data.address2,
					city: data.city,
					postal_code: data.postalCode,
					state: data.zone
				}
			});

			if (result.type === 'success') {
				onComplete();

				await tick();
			} else {
				return { errors: [result.error.message] };
			}
		};
	}
</script>

<div>
	<Form manager={new BillingFormManager()}>
		{#snippet formChildren({ formErrors, inputs, isLoading })}
			<AddressForm
				{countries}
				{inputs}
				defaultAddress={{
					country: page.data.estimatedCountry
				}}
			/>

			<SubmissionButton {isLoading} class="button w-3xs mt-4 text-lg">Submit</SubmissionButton>
			<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
		{/snippet}
	</Form>
</div>
