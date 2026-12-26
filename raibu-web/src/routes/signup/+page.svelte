<script lang="ts">
	import Form from '$lib/components/form/Form.svelte';
	import FormError from '$lib/components/form/FormError.svelte';
	import FormTextInput from '$lib/components/form/FormTextInput.svelte';
	import { signUpSchema } from '$lib/components/form/schemas.js';
	import { ActionForm } from '$lib/components/form/FormManager.svelte.js';
	import SubmissionButton from '$lib/components/form/SubmissionButton.svelte';
	import { setSessionToken } from '$lib/session/session.svelte.js';
	import { api } from '../../convex/_generated/api.js';
	import TurnstileCaptcha from '$lib/components/form/TurnstileCaptcha.svelte';
	import { useStableQuery } from '$lib/convexClient.js';

	let { data } = $props();

	const signupDisabledMessage = useStableQuery(
		api.siteConfig.index.signupDisabledMessage,
		{},
		data.signupDisabledMessage
	);
</script>

<main class="flex grow">
	<div class="sm:w-sm md:w-md w-full px-6 py-8 sm:px-16">
		<h2 class="mb-6 border-b border-neutral-100/10 text-2xl font-bold tracking-tight">Sign up</h2>
		<Form
			class="w-full"
			manager={new ActionForm(api.user.account.signup, signUpSchema, {
				onSuccess: (sessionToken) => setSessionToken(sessionToken, '/user/email-verification')
			})}
		>
			{#snippet formChildren({ inputs, isLoading, formErrors })}
				<FormTextInput name={inputs.email} class="sm:max-w-md" type="email" />
				<FormTextInput
					name={inputs.password}
					type="password"
					passwordType="new"
					class="sm:max-w-md"
				/>

				<SubmissionButton
					{isLoading}
					class="button w-full text-lg sm:max-w-md"
					disabled={signupDisabledMessage.current.option !== null}
				>
					Sign up
				</SubmissionButton>
				<FormError
					class="mt-2"
					errors={signupDisabledMessage.current.option === null
						? formErrors
						: [signupDisabledMessage.current.option.message]}
					type="all"
					role="alert"
				/>

				<TurnstileCaptcha name={inputs.captchaToken} />
			{/snippet}
		</Form>
	</div>
	<div
		class="hidden grow bg-[url('$lib/img/raibu-pattern.svg')] bg-[length:86rem] bg-repeat object-cover sm:block"
		aria-hidden="true"
	></div>
</main>
