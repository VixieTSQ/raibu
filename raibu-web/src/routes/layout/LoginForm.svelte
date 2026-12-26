<script lang="ts">
	import FormError from '$lib/components/form/FormError.svelte';
	import FormTextInput from '$lib/components/form/FormTextInput.svelte';
	import { logInSchema } from '$lib/components/form/schemas';
	import Form from '$lib/components/form/Form.svelte';
	import { quintOut } from 'svelte/easing';
	import { pushState } from '$app/navigation';
	import { page } from '$app/state';
	import { fly } from 'svelte/transition';
	import { ActionForm } from '$lib/components/form/FormManager.svelte';
	import SubmissionButton from '$lib/components/form/SubmissionButton.svelte';
	import type { Attachment } from 'svelte/attachments';
	import { setSessionToken } from '$lib/session/session.svelte';
	import { api } from '../../convex/_generated/api';
	import TurnstileCaptcha from '$lib/components/form/TurnstileCaptcha.svelte';

	const { openWithAutoFocusAttachment }: { openWithAutoFocusAttachment: Attachment<HTMLElement> } =
		$props();
</script>

<div
	class="col-start-1 row-start-1 w-full"
	transition:fly={{ x: '-100%', easing: quintOut, opacity: 0, duration: 350 }}
>
	<Form
		class="w-full"
		manager={new ActionForm(api.user.account.login, logInSchema, {
			onSuccess: (sessionToken) => setSessionToken(sessionToken, '/user')
		})}
	>
		{#snippet formChildren({ isLoading, inputs, formErrors })}
			<FormTextInput
				{@attach openWithAutoFocusAttachment}
				name={inputs.email}
				class="w-full"
				type="email"
			>
				{#snippet rightOfLabel()}
					<small class=" text-neutral-100/60">
						New to Raibu?
						<a class="link font-semibold text-neutral-100/60" href="/signup">Sign up</a>
					</small>
				{/snippet}
			</FormTextInput>
			<FormTextInput
				name={inputs.password}
				type="password"
				passwordType="current"
				class="mb-12 w-full"
			>
				{#snippet rightOfLabel()}
					<small>
						<button
							type="button"
							class="link font-semibold text-neutral-100/60"
							onclick={() => {
								pushState('', {
									...page.state,
									loginDialogState: 'resetPassword'
								});
							}}
						>
							Forgot password?
						</button>
					</small>
				{/snippet}
			</FormTextInput>

			<SubmissionButton {isLoading}>Login</SubmissionButton>
			<FormError class="mt-2" errors={formErrors} type="all" role="alert" />

			<TurnstileCaptcha name={inputs.captchaToken} />
		{/snippet}
	</Form>
</div>
