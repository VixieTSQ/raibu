<script lang="ts">
	import Dialog from '$lib/components/dialog/Dialog.svelte';
	import AddressForm from '$lib/components/form/AddressForm.svelte';
	import Form from '$lib/components/form/Form.svelte';
	import FormError from '$lib/components/form/FormError.svelte';
	import {
		ActionForm,
		awaitStripeTask,
		MutationForm,
		waitOnInvalidation
	} from '$lib/components/form/FormManager.svelte';
	import FormTextInput from '$lib/components/form/FormTextInput.svelte';
	import {
		address,
		formSchemaRegistry,
		loginPassword,
		updateNameSchema,
		updatePasswordSchema
	} from '$lib/components/form/schemas';
	import SubmissionButton from '$lib/components/form/SubmissionButton.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import { useConvexClient, useQuery } from 'convex-svelte';
	import type { PageProps } from '../$types';
	import { api } from '../../../convex/_generated/api';
	import { definedSessionContext, setSessionToken } from '../../../lib/session/session.svelte';
	import { z } from 'zod/v4';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import ChangeEmailForm from './ChangeEmailForm.svelte';
	import { getGeolocationJwt } from '$lib/convexClient';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	const countries = useQuery(api.countryAddressLayouts.index.layouts, () => ({
		sessionToken: session.token
	}));

	let deleteAccountConfirmationValue = $state('');
</script>

<section class="bg-secondary-400 w-full max-w-5xl rounded">
	<div class="flex h-16 items-center border-b border-neutral-100/10 p-4 px-6">
		<h4 class="flex items-center justify-start gap-4 whitespace-nowrap">
			<Icon class="fa-solid fa-user" />
			Account Information
		</h4>
	</div>
	<ul>
		<li>
			<Dialog
				title="Edit Email"
				key="userDashboardChangeEmail"
				description="You can update your email here"
				class="group w-full outline-0"
				dialogClasses="sm:max-w-md overflow-hidden"
			>
				{@render editTrigger('Email', session.user.email)}
				{#snippet content(openWithAutoFocusAttachment)}
					<ChangeEmailForm {openWithAutoFocusAttachment} />
				{/snippet}
			</Dialog>
		</li>
		<li>
			<Dialog
				title="Change Password"
				key="userDashboardChangePassword"
				description="You can change your password here"
				class="group w-full outline-0"
				dialogClasses="sm:max-w-md"
			>
				{@render editTrigger('Password', '*********')}
				{#snippet content(openWithAutoFocusAttachment, close)}
					<Form
						class="h-74 flex w-full flex-col justify-between"
						manager={new ActionForm(api.user.account.updatePassword, updatePasswordSchema, {
							extraArgs: {
								sessionToken: session.token,
								geolocationJwt: () => getGeolocationJwt(session.token)
							},
							onSuccess: async (sessionToken) => {
								await setSessionToken(sessionToken);

								await close();

								toast.success('Password updated!', {});
							}
						})}
					>
						{#snippet formChildren({ isLoading, inputs, formErrors })}
							<div>
								<FormTextInput
									{@attach openWithAutoFocusAttachment}
									name={inputs.oldPassword}
									label="Old password"
									type="password"
									passwordType="current"
									class="w-full"
								/>
								<FormTextInput
									name={inputs.newPassword}
									label="New password"
									type="password"
									passwordType="new"
									class="mb-8 w-full"
								/>
							</div>

							<div>
								<SubmissionButton {isLoading}>Submit</SubmissionButton>
								<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
							</div>
						{/snippet}
					</Form>
				{/snippet}
			</Dialog>
		</li>
		<li>
			{#if session.user.customer === null}
				<button class="group w-full outline-0" disabled>
					{@render editTrigger('Name', null, true)}
				</button>
			{:else}
				{@const customerData = session.user.customer}

				<Dialog
					title="Update Name"
					key="userDashboardUpdateName"
					description="You can edit your name here"
					class="group w-full outline-0"
					dialogClasses="sm:max-w-md"
				>
					{@render editTrigger('Name', customerData.fullName)}
					{#snippet content(openWithAutoFocusAttachment, close)}
						<Form
							class="h-54 flex w-full flex-col justify-between"
							manager={new MutationForm(api.user.customer.index.updateName, updateNameSchema, {
								extraArgs: {
									sessionToken: session.token
								},
								onSuccess: async (taskId) => {
									const result = await awaitStripeTask(convexClient, session.token, taskId);

									if (result === undefined) {
										await waitOnInvalidation(convexClient, session.token);

										await close();

										toast.success('Updated!', {});
									} else {
										toast.error(result.errors[0], {});
									}
								}
							})}
						>
							{#snippet formChildren({ isLoading, inputs, formErrors })}
								<FormTextInput
									{@attach openWithAutoFocusAttachment}
									name={inputs.name}
									label="Full name"
									class="w-full"
									autocomplete="billing name"
									value={customerData.fullName ?? ''}
								/>

								<div>
									<SubmissionButton {isLoading}>Update</SubmissionButton>
									<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
								</div>
							{/snippet}
						</Form>
					{/snippet}
				</Dialog>
			{/if}
		</li>
		<li>
			{#if session.user.customer === null}
				<button class="group w-full outline-0" disabled>
					{@render editTrigger('Billing Address', null, true)}
				</button>
			{:else}
				{@const customerData = session.user.customer}

				<Dialog
					title="Update Billing Address"
					key="userDashboardEditBillingAddress"
					description="You can edit your billing address here"
					class="group w-full outline-0"
					dialogClasses="sm:max-w-2xl"
				>
					{@render editTrigger('Billing Address', customerData.billingAddress?.address1 ?? null)}
					{#snippet content(_, close)}
						{#if countries.data === undefined}
							<span class="sr-only">Loading</span>

							<div aria-hidden="true" class="pt-1">
								<div class="mb-2.5 h-4 w-32 animate-pulse rounded-lg bg-neutral-100/10"></div>
								<div class="mb-6 h-11 animate-pulse rounded-lg bg-neutral-100/10"></div>

								<div class="mb-2.5 h-4 w-28 animate-pulse rounded-lg bg-neutral-100/10"></div>
								<div class="mb-6 h-11 animate-pulse rounded-lg bg-neutral-100/10"></div>

								<div class="mb-2.5 h-4 w-52 animate-pulse rounded-lg bg-neutral-100/10"></div>
								<div class="mb-6 h-11 animate-pulse rounded-lg bg-neutral-100/10"></div>

								<div class="mb-12 flex gap-4 max-sm:flex-col">
									<div class="sm:grow">
										<div class="mb-2.5 h-4 w-16 animate-pulse rounded-lg bg-neutral-100/10"></div>
										<div class="h-11 animate-pulse rounded-lg bg-neutral-100/10"></div>
									</div>
									<div class="sm:grow">
										<div class="w-18 mb-2.5 h-4 animate-pulse rounded-lg bg-neutral-100/10"></div>
										<div class="h-11 animate-pulse rounded-lg bg-neutral-100/10"></div>
									</div>
									<div class="sm:grow">
										<div class="mb-2.5 h-4 w-20 animate-pulse rounded-lg bg-neutral-100/10"></div>
										<div class="h-11 animate-pulse rounded-lg bg-neutral-100/10"></div>
									</div>
								</div>

								<div class="h-12 animate-pulse rounded-lg bg-neutral-100/10"></div>
							</div>
						{:else if countries.data !== undefined}
							<Form
								class="w-full"
								manager={new MutationForm(
									api.user.customer.index.updateBillingAddress,
									address(countries.data),
									{
										extraArgs: {
											sessionToken: session.token
										},
										onSuccess: async (taskId) => {
											const result = await awaitStripeTask(convexClient, session.token, taskId);

											if (result === undefined) {
												await waitOnInvalidation(convexClient, session.token);

												await close();

												toast.success('Updated!', {});
											} else {
												toast.error(result.errors[0], {});
											}
										}
									}
								)}
							>
								{#snippet formChildren({ isLoading, inputs, formErrors })}
									<AddressForm
										countries={countries.data}
										{inputs}
										defaultAddress={customerData.billingAddress ?? {}}
									/>

									<SubmissionButton {isLoading} class="button mt-8 w-full text-lg">
										Update
									</SubmissionButton>
									<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
								{/snippet}
							</Form>
						{/if}
					{/snippet}
				</Dialog>
			{/if}
		</li>
		<li>
			<div class="text-0.5sm flex h-16 w-full items-center p-4 pr-8 text-left">
				<Dialog
					title="Delete Account"
					key="userDashboardDeleteAccount"
					class="button ml-auto"
					dialogClasses="sm:max-w-md"
				>
					Delete account
					{#snippet content(openWithAutoFocusAttachment, close)}
						<Form
							class="flex w-full flex-col justify-between gap-6"
							manager={new MutationForm(
								api.user.account.deleteAccount,
								z.strictObject({
									confirmation: z
										.pipe(z.string().toLowerCase(), z.literal('delete my raibu account'))
										.register(formSchemaRegistry, {
											ignoreUnlessSubmit: [{ code: 'invalid_value' }]
										}),
									password: loginPassword
								}),
								{
									extraArgs: {
										sessionToken: session.token
									},
									onSuccess: async (taskId) => {
										const result = await awaitStripeTask(convexClient, session.token, taskId);

										if (result === undefined) {
											await waitOnInvalidation(convexClient, session.token);

											await setSessionToken(undefined, '/');

											await close();

											toast.success('Account deleted', {});
										} else {
											toast.error(result.errors[0], {});
										}
									}
								}
							)}
						>
							{#snippet formChildren({ isLoading, inputs, formErrors })}
								<div>
									<div class="bg-primary-500 mb-6 rounded p-2 pl-3 pr-4 text-xs leading-relaxed">
										<p class="flex items-baseline gap-2">
											<Icon class="fa-solid fa-circle-exclamation" />
											<span>
												Type <i class="font-semibold">"delete my raibu account"</i> to confirm. This
												action cannot be undone.
											</span>
										</p>
									</div>
									<FormTextInput
										{@attach openWithAutoFocusAttachment}
										name={inputs.confirmation}
										label="Confirmation"
										placeholder="Delete my Raibu account"
										class="-mb-4 w-full"
										autocomplete="off"
										bind:value={deleteAccountConfirmationValue}
									/>
									<FormTextInput
										name={inputs.password}
										type="password"
										passwordType="current"
										class="-mb-4 w-full"
									/>
								</div>

								<div>
									<SubmissionButton
										{isLoading}
										disabled={deleteAccountConfirmationValue.toLowerCase() !==
											'delete my raibu account'}
									>
										Delete
									</SubmissionButton>
									<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
								</div>
							{/snippet}
						</Form>
					{/snippet}
				</Dialog>
			</div>
		</li>
	</ul>
</section>

{#snippet editTrigger(infoName: string, info: string | null, disabled: boolean = false)}
	<div
		class={[
			'grid w-full grid-cols-[minmax(max-content,1fr)_minmax(0,1fr)] grid-rows-1 gap-4 border-b border-neutral-100/10 p-4 pl-6 pr-8 text-left text-sm',
			!disabled && 'hover:bg-neutral-100/10 group-focus-visible:bg-neutral-100/10',
			disabled && 'bg-neutral-800/15 text-neutral-100/75'
		]}
	>
		<div class="whitespace-nowrap text-neutral-100/75">{infoName}</div>
		<div class="flex items-center justify-between gap-4">
			<div class="truncate">
				{info ?? '-'}
			</div>
			{#if !disabled}
				<Icon class="fa-solid fa-chevron-right" label="Edit" />
			{/if}
		</div>
	</div>
{/snippet}
