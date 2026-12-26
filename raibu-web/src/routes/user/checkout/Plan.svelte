<script lang="ts">
	import { plan as planSchema } from '$lib/components/form/schemas';
	import FormError from '$lib/components/form/FormError.svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Form from '$lib/components/form/Form.svelte';
	import {
		ActionForm,
		awaitStripeTask,
		waitOnInvalidation
	} from '$lib/components/form/FormManager.svelte';
	import type { Plan } from '$lib/plan';
	import SubmissionButton from '$lib/components/form/SubmissionButton.svelte';
	import PlanForm from '$lib/components/form/PlanForm.svelte';
	import { api } from '../../../convex/_generated/api';
	import { definedSessionContext } from '../../../lib/session/session.svelte';
	import { useConvexClient } from 'convex-svelte';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	let { plan, onComplete }: { plan: Plan; onComplete: (clientSecret: string) => Promise<void> } =
		$props();

	let planIntermediate = $state({
		get maxConcurrentViewers() {
			return plan.maxConcurrentViewers;
		},
		get maxConcurrentStreams() {
			return plan.maxConcurrentStreams;
		},
		get maxBitrate() {
			return plan.maxBitrate;
		},

		set maxConcurrentViewers(maxConcurrentViewers) {
			onUpdate({ ...plan, maxConcurrentViewers });
		},
		set maxConcurrentStreams(maxConcurrentStreams) {
			onUpdate({ ...plan, maxConcurrentStreams });
		},
		set maxBitrate(maxBitrate) {
			onUpdate({ ...plan, maxBitrate });
		}
	});

	const onUpdate = (newPlan: Plan) => {
		if (
			plan.maxConcurrentViewers === newPlan.maxConcurrentViewers &&
			plan.maxConcurrentStreams === newPlan.maxConcurrentStreams &&
			plan.maxBitrate === newPlan.maxBitrate
		)
			return;

		const url = new URL(page.url);

		url.searchParams.set('max-concurrent-viewers', String(newPlan.maxConcurrentViewers));
		url.searchParams.set('max-concurrent-streams', String(newPlan.maxConcurrentStreams));
		url.searchParams.set('max-bitrate', newPlan.maxBitrate);

		goto(url, {
			keepFocus: true,
			noScroll: true
		});
	};
</script>

<div>
	<Form
		manager={new ActionForm(api.user.customer.subscription.createCheckoutSession, planSchema, {
			beforeSuccessfulSubmit: async () => {
				{
					const taskId = await convexClient.mutation(api.user.customer.index.createCustomer, {
						sessionToken: session.token
					});

					const result = await awaitStripeTask(convexClient, session.token, taskId);
					if (result !== undefined && result.errors[0] !== 'You are already a customer') {
						throw new Error(result.errors[0]);
					}
				}

				await waitOnInvalidation(convexClient, session.token);
			},
			onSuccess: onComplete,
			extraArgs: {
				sessionToken: session.token
			}
		})}
	>
		{#snippet formChildren({ isLoading, inputs, formErrors })}
			<PlanForm bind:plan={planIntermediate} {inputs} />

			<SubmissionButton {isLoading} class="button w-3xs text-lg">Submit</SubmissionButton>
			<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
		{/snippet}
	</Form>
</div>
