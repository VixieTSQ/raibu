<script lang="ts">
	import Form from '$lib/components/form/Form.svelte';
	import FormError from '$lib/components/form/FormError.svelte';
	import { verifyEmailSchema } from '$lib/components/form/schemas';
	import { MutationForm } from '$lib/components/form/FormManager.svelte';
	import { SvelteDate } from 'svelte/reactivity';
	import { slide } from 'svelte/transition';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import CodeInput from '$lib/components/form/CodeInput.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import SubmissionButton from './SubmissionButton.svelte';
	import { api } from '../../../convex/_generated/api';
	import { definedSessionContext, setSessionToken } from '../../session/session.svelte';
	import { RateLimiter } from '$lib/RateLimiter.svelte';
	import { useConvexClient, useQuery } from 'convex-svelte';
	import { quintOut } from 'svelte/easing';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	let { resend, alt = false }: { resend: () => Promise<void>; alt?: boolean } = $props();

	let code = $state('');

	let now = new SvelteDate();
	$effect(() => {
		const interval = setInterval(() => {
			now.setTime(Date.now());
		}, 1000);

		return () => {
			clearInterval(interval);
		};
	});

	const rateLimiter = new RateLimiter(
		convexClient,
		useQuery(api.user.account.getSendVerificationEmailTimeout, () => ({
			sessionToken: session.token
		}))
	);

	let retryInDuration = $derived(
		rateLimiter.retryAt === undefined
			? 0
			: Math.max(Math.floor((rateLimiter.retryAt - now.getTime()) / 1000), 0)
	);

	let isResendLoading = $state(false);
	const requestResend = () => {
		isResendLoading = true;

		resend()
			.catch(() => {
				toast.error(
					'An unexpected error occurred while attempting to resend. Please try again.',
					{}
				);
			})
			.finally(() => {
				isResendLoading = false;
			});
	};
</script>

<Form
	class="flex w-full max-w-lg flex-col items-center gap-2"
	manager={new MutationForm(api.user.account.verifyEmail, verifyEmailSchema, {
		extraArgs: {
			sessionToken: session.token
		},
		onSuccess: (sessionToken) => setSessionToken(sessionToken, '/user')
	})}
>
	{#snippet formChildren({ isLoading, inputs, formErrors })}
		<CodeInput name={inputs.code} bind:value={code} class="-mb-4 w-full" {alt} />

		<div class="mb-1 mt-4 w-full">
			<SubmissionButton {isLoading} disabled={code.length !== 6}>Submit</SubmissionButton>
		</div>

		<div class="flex gap-2 text-sm">
			Email not received?
			<button
				class="font-semibold disabled:text-neutral-100/50"
				type="button"
				disabled={!rateLimiter.isOk}
				onclick={requestResend}
			>
				Resend email
			</button>

			{#if isResendLoading}
				<div in:slide={{ axis: 'x', duration: 150, easing: quintOut }}>
					<Icon class="fa-solid fa-circle-notch animate-spin" label="Loading" />
				</div>
			{:else if !rateLimiter.isOk}
				<div
					transition:slide={{ axis: 'x', duration: 150, easing: quintOut }}
					class="whitespace-nowrap"
				>
					- {retryInDuration}s
				</div>
			{/if}
		</div>

		<FormError class="text-sm! mt-4" errors={formErrors} type="all" role="alert" />
	{/snippet}
</Form>
