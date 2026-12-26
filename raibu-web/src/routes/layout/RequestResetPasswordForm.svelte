<script lang="ts">
	import FormError from '$lib/components/form/FormError.svelte';
	import FormTextInput from '$lib/components/form/FormTextInput.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import { resetPasswordRequestSchema } from '$lib/components/form/schemas';
	import Form from '$lib/components/form/Form.svelte';
	import { quintOut } from 'svelte/easing';
	import { fly } from 'svelte/transition';
	import { ActionForm } from '$lib/components/form/FormManager.svelte';
	import { tick } from 'svelte';
	import SubmissionButton from '$lib/components/form/SubmissionButton.svelte';
	import type { Attachment } from 'svelte/attachments';
	import { api } from '../../convex/_generated/api';
	import TurnstileCaptcha from '$lib/components/form/TurnstileCaptcha.svelte';

	const { openWithAutoFocusAttachment }: { openWithAutoFocusAttachment: Attachment<HTMLElement> } =
		$props();

	let email = $state('');
	let sent = $state();
</script>

<div
	class="col-start-1 row-start-1 grid w-full grid-cols-1 grid-rows-1"
	transition:fly={{ x: '100%', easing: quintOut, opacity: 0, duration: 350 }}
>
	{#if sent}
		<div
			class="col-start-1 row-start-1 flex w-full flex-col items-center"
			transition:fly={{ x: '100%', easing: quintOut, opacity: 0, duration: 350 }}
		>
			<div
				class="bg-primary-500 mb-2.5 w-[calc(100%_+_var(--spacing)_*_2)] rounded p-2 pl-3 pr-4 text-sm"
			>
				<p>
					<Icon class="fa-solid fa-circle-check" />
					We sent an email to {email} with instructions.
				</p>
			</div>
			<small class="text-xs leading-5 text-neutral-100/50">
				If the email doesn't show up, check your spam folder. We sent it from noreply@raibu.stream.
				If you still don't see it, your email address may not be verified.
			</small>
		</div>
	{:else}
		<div
			class="col-start-1 row-start-1 w-full"
			transition:fly={{ x: '-100%', easing: quintOut, opacity: 0, duration: 350 }}
		>
			<Form
				class="w-full"
				manager={new ActionForm(api.user.account.requestResetPassword, resetPasswordRequestSchema, {
					onSuccess: () => {
						sent = true;

						return tick();
					}
				})}
			>
				{#snippet formChildren({ isLoading, inputs, formErrors })}
					<div class="mb-12">
						<FormTextInput
							{@attach openWithAutoFocusAttachment}
							name={inputs.email}
							class="-mb-6 w-full"
							type="email"
						/>

						<p>
							<small>
								If the account exists, we'll email you instructions to reset the password.
							</small>
						</p>
					</div>

					<div>
						<SubmissionButton {isLoading}>Reset Password</SubmissionButton>
						<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
					</div>

					<TurnstileCaptcha name={inputs.captchaToken} />
				{/snippet}
			</Form>
		</div>
	{/if}
</div>
