<script lang="ts">
	import OrderSummary from './OrderSummary.svelte';
	import { tick, untrack } from 'svelte';
	import { replaceState } from '$app/navigation';
	import { page } from '$app/state';
	import { assert } from '$lib/utils';
	import Plan from './Plan.svelte';
	import Billing from './Billing.svelte';
	import { watch } from 'runed';
	import { plan as planSchema } from '$lib/components/form/schemas';
	import { identity } from 'lodash-es';
	import PaymentForm from '$lib/components/form/PaymentForm.svelte';
	import { useConvexClient } from 'convex-svelte';
	import { api } from '../../../convex/_generated/api';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import type { PageData } from './$types';
	import { awaitStripeTask } from '$lib/components/form/FormManager.svelte';
	import { useStableQuery } from '$lib/convexClient';
	import * as CheckoutState from './checkoutState';
	import Stepper from './Stepper.svelte';
	import { slide } from 'svelte/transition';
	import { quintOut } from 'svelte/easing';
	import { createCheckout, getStripe } from '$lib/checkout';

	const stripeClient = getStripe();

	let forceReset = $state(false);
	const checkoutState = $derived.by(() => {
		identity(forceReset);

		const plan = planSchema.safeParse({
			maxConcurrentViewers: page.url.searchParams.get('max-concurrent-viewers'),
			maxConcurrentStreams: page.url.searchParams.get('max-concurrent-streams'),
			maxBitrate: page.url.searchParams.get('max-bitrate')
		}).data ?? {
			maxConcurrentViewers: 80 as const,
			maxConcurrentStreams: 1 as const,
			maxBitrate: '3000 kbps' as const
		};

		return CheckoutState.create(plan);
	});
	watch(
		() => page.state.checkoutSession,
		(pageCheckoutSession) => {
			if (
				checkoutState.current.name !== 'plan' &&
				checkoutState.current.state.checkoutSession.session.id !== pageCheckoutSession
			) {
				replaceState('', {
					checkoutSession: undefined
				});

				forceReset = !forceReset;
			}
		}
	);

	const session = definedSessionContext.get();
	const convexClient = useConvexClient();

	const onRequiresApproval = async (checkoutSessionId: string) => {
		const taskId = await convexClient.mutation(
			api.user.customer.subscription.approveCheckoutSession,
			{
				sessionToken: session.token,
				checkoutSessionId
			}
		);

		await awaitStripeTask(convexClient, session.token, taskId);
	};

	let { initialCountries }: { initialCountries: PageData['countries'] } = $props();

	const componentId = $props.id();

	const countries = useStableQuery(
		api.countryAddressLayouts.index.layouts,
		() => ({ sessionToken: session.token }),
		initialCountries
	);
</script>

<main class="flex grow items-stretch" aria-labelledby="checkout-heading-{componentId}">
	<div class="grow p-4">
		<h2 id="checkout-heading-{componentId}">Checkout</h2>
		<div class="flex max-xl:flex-col max-xl:items-stretch max-xl:gap-8 xl:justify-center xl:gap-24">
			<Stepper step={checkoutState.current.name} />

			<div class="md:basis-2xl grid grid-cols-1 grid-rows-1 max-xl:px-4">
				{#if checkoutState.current.name === 'plan'}
					{@const next = checkoutState.current.next}

					<section
						class="col-start-1 row-start-1"
						aria-labelledby="heading-plan-${componentId}"
						transition:slide={{ easing: quintOut, duration: 300 }}
					>
						<h3 class="mb-6 text-xl font-medium tracking-tight" id="heading-plan-${componentId}">
							Build Your Plan
						</h3>

						<Plan
							plan={checkoutState.current.state.plan}
							onComplete={async (clientSecret) => {
								const stripe = await stripeClient;
								assert(stripe !== null);

								const checkout = await createCheckout(stripe, async () => clientSecret);

								next(clientSecret, checkout);

								await tick();
							}}
						/>
					</section>
				{:else if checkoutState.current.name === 'billing'}
					<section
						class="col-start-1 row-start-1"
						aria-labelledby="heading-billing-${componentId}"
						transition:slide={{ easing: quintOut, duration: 300 }}
					>
						<h3 class="mb-6 text-xl font-medium tracking-tight" id="heading-billing-${componentId}">
							Enter Your Billing Information
						</h3>

						<Billing
							checkoutSession={checkoutState.current.state.checkoutSession}
							countries={countries.current}
							onComplete={checkoutState.current.next}
						/>
					</section>
				{:else if checkoutState.current.name === 'payment'}
					<section
						class="col-start-1 row-start-1"
						aria-labelledby="heading-payment-${componentId}"
						transition:slide={{ easing: quintOut, duration: 300 }}
					>
						<h3 class="mb-6 text-xl font-medium tracking-tight" id="heading-payment-${componentId}">
							Confirm Your Payment
						</h3>

						{#key checkoutState.current.state.checkoutSession.session.id}
							{@const checkoutSession = checkoutState.current.state.checkoutSession}
							{@const checkout = untrack(() => checkoutSession.checkout)}

							<PaymentForm {checkout} {onRequiresApproval} />
						{/key}
					</section>
				{/if}
			</div>
		</div>
	</div>

	<div>
		<OrderSummary
			checkoutSession={checkoutState.current.name === 'plan'
				? undefined
				: checkoutState.current.state.checkoutSession}
			isPreAddress={checkoutState.current.name !== 'payment'}
			plan={checkoutState.current.state.plan}
		/>
	</div>
</main>
