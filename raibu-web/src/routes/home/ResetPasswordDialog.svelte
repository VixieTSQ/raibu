<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Dialog from '$lib/components/dialog/Dialog.svelte';
	import Form from '$lib/components/form/Form.svelte';
	import FormError from '$lib/components/form/FormError.svelte';
	import { MutationForm } from '$lib/components/form/FormManager.svelte';
	import FormTextInput from '$lib/components/form/FormTextInput.svelte';
	import SubmissionButton from '$lib/components/form/SubmissionButton.svelte';
	import { api } from '../../convex/_generated/api';
	import { setSessionToken } from '$lib/session/session.svelte';
	import { z } from 'zod/v4';
	import { password as zPassword } from '$lib/components/form/schemas';
	import { getGeolocationJwt } from '$lib/convexClient';
</script>

<Dialog
	key="resetPassword"
	searchParam="password-reset"
	title="Reset Password"
	dialogClasses="sm:max-w-md overflow-hidden"
>
	{#snippet content(openWithAutoFocusAttachment)}
		<div class="grid h-full min-h-72 w-full grid-cols-1 grid-rows-1">
			<Form
				class="w-full"
				manager={new MutationForm(
					api.user.account.resetPassword,
					z.strictObject({
						newPassword: zPassword,
						resetToken: z.string(),
						geolocationJwt: z.string()
					}),
					{
						extraArgs: {
							resetToken: page.url.searchParams.get('password-reset'),
							geolocationJwt: () => getGeolocationJwt()
						},
						onSuccess: ({ sessionToken }) => setSessionToken(sessionToken, '/user')
					}
				)}
			>
				{#snippet formChildren({ isLoading, inputs, formErrors })}
					<FormTextInput
						{@attach openWithAutoFocusAttachment}
						name={inputs.newPassword}
						type="password"
						passwordType="new"
						class="mb-12 w-full"
						label="New password"
					/>

					<SubmissionButton {isLoading}>Confirm</SubmissionButton>
					<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
				{/snippet}
			</Form>
		</div>
	{/snippet}
</Dialog>
