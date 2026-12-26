<script lang="ts">
	import Form from '$lib/components/form/Form.svelte';
	import { MutationForm } from '$lib/components/form/FormManager.svelte';
	import { updateEmailSchema } from '$lib/components/form/schemas';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import { api } from '../../../convex/_generated/api';
	import FormTextInput from '$lib/components/form/FormTextInput.svelte';
	import SubmissionButton from '$lib/components/form/SubmissionButton.svelte';
	import FormError from '$lib/components/form/FormError.svelte';
	import type { Attachment } from 'svelte/attachments';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { useConvexClient } from 'convex-svelte';
	import EmailVerificationForm from '$lib/components/form/EmailVerificationForm.svelte';
	import { fly } from 'svelte/transition';
	import { quintOut } from 'svelte/easing';
	import { page } from '$app/state';
	import { pushState } from '$app/navigation';
	import Icon from '$lib/components/Icon.svelte';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	const { openWithAutoFocusAttachment }: { openWithAutoFocusAttachment: Attachment<HTMLElement> } =
		$props();

	let newEmail = $state('');
</script>

<div class="h-74 grid grid-cols-1 grid-rows-1">
	{#if page.state.changeEmailDialogEmail === undefined}
		<div
			class="col-start-1 row-start-1 size-full"
			transition:fly={{ x: '-100%', easing: quintOut, opacity: 0, duration: 350 }}
		>
			<Form
				class="flex size-full flex-col justify-between"
				manager={new MutationForm(api.user.account.updateEmail, updateEmailSchema, {
					extraArgs: {
						sessionToken: session.token
					},
					onSuccess: async () => {
						pushState('', {
							...page.state,
							changeEmailDialogEmail: newEmail
						});
					}
				})}
			>
				{#snippet formChildren({ isLoading, inputs, formErrors })}
					<div>
						<FormTextInput
							{@attach openWithAutoFocusAttachment}
							name={inputs.newEmail}
							label="New email"
							class="w-full"
							bind:value={newEmail}
						/>
						<FormTextInput
							name={inputs.password}
							label="Password"
							type="password"
							passwordType="current"
							class="mb-8 w-full"
						/>
					</div>

					<div>
						<SubmissionButton {isLoading}>Submit</SubmissionButton>
						<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
					</div>
				{/snippet}
			</Form>
		</div>
	{:else}
		{@const newEmail = page.state.changeEmailDialogEmail}

		<div
			transition:fly={{ x: '100%', easing: quintOut, opacity: 0, duration: 350 }}
			class="flex flex-col items-center"
		>
			<div
				class="bg-primary-500 mb-6 flex w-[calc(100%_+_var(--spacing)_*_2)] flex-col gap-2 rounded p-2 pl-3 pr-4 text-xs"
			>
				<p>
					<Icon class="fa-solid fa-circle-check" />
					We sent a verification code to
					<i class=" font-bold not-italic">{newEmail}</i>.
				</p>
				<p>
					If the email doesn't show up, check your spam folder. We sent it from
					noreply@raibu.stream.
				</p>
			</div>

			<EmailVerificationForm
				resend={async () => {
					const result = await convexClient.mutation(
						api.user.account.resendChangeEmailVerificationEmail,
						{
							sessionToken: session.token,
							email: newEmail
						}
					);

					if (result.status === 'expired') {
						history.back();

						toast.error('Email update request expired. Please try again.', {});
					}
				}}
				alt
			/>
		</div>
	{/if}
</div>
