<script lang="ts">
	import Form from '$lib/components/form/Form.svelte';
	import FormError from '$lib/components/form/FormError.svelte';
	import { MutationForm } from '$lib/components/form/FormManager.svelte';
	import SubmissionButton from '$lib/components/form/SubmissionButton.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { Popover } from 'bits-ui';
	import { quintOut } from 'svelte/easing';
	import { fade } from 'svelte/transition';
	import { z } from 'zod/v4';
	import { email as zEmail, password as zPassword } from '$lib/components/form/schemas';
	import { api } from '../../../convex/_generated/api';
	import FormTextInput from '$lib/components/form/FormTextInput.svelte';
	import { tick } from 'svelte';
	import FormCheckbox from '$lib/components/form/FormCheckbox.svelte';

	const schema = z.strictObject({
		email: zEmail,
		password: zPassword,
		sendVerificationEmail: z.stringbool()
	});

	const session = definedSessionContext.get();

	let emailInput = $state<HTMLInputElement>();

	let isOpen = $state(false);
</script>

<Popover.Root bind:open={isOpen}>
	<Popover.Trigger
		class="hover:text-primary-300 focus-visible:text-primary-300 outline-0 transition-colors"
	>
		<Icon class="fa-solid fa-plus" label="Add user" />
	</Popover.Trigger>
	<Popover.Portal>
		<Popover.Content
			forceMount
			onOpenAutoFocus={(e) => {
				e.preventDefault();

				emailInput?.focus();
			}}
			sideOffset={18}
		>
			{#snippet child({ wrapperProps, props, open })}
				{#if open}
					<div {...wrapperProps}>
						<div
							{...props}
							transition:fade={{ duration: 200, easing: quintOut }}
							class="bg-secondary-400 w-sm shadow-lg/20 max-w-full p-6 outline-0"
						>
							<Popover.Arrow class="text-secondary-400" height={10} width={14} />
							<div class="mb-4 flex items-start justify-between">
								<h3 class="text-lg font-medium tracking-tight">Create User</h3>
								<Popover.Close
									class="hover:text-primary-300 text-2xl transition-colors duration-100"
								>
									<Icon class="fa-solid fa-xmark" label="Close" />
								</Popover.Close>
							</div>
							<div class="grid grid-cols-1 grid-rows-1 overflow-hidden">
								<Form
									class="w-full px-1"
									manager={new MutationForm(api.user.index.adminCreateUser, schema, {
										extraArgs: {
											sessionToken: session.token
										},
										onSuccess: async () => {
											isOpen = false;

											await tick();
										}
									})}
								>
									{#snippet formChildren({ isLoading, inputs, formErrors })}
										<FormTextInput
											{@attach (node: HTMLInputElement) => {
												emailInput = node;
											}}
											name={inputs.email}
											type="email"
											class="w-full"
										/>
										<FormTextInput
											name={inputs.password}
											type="password"
											passwordType="new"
											class="-mb-2 w-full"
										/>
										<FormCheckbox
											name={inputs.sendVerificationEmail}
											label="Send verification email?"
										/>

										<SubmissionButton {isLoading} class="button text-md mt-2 w-full">
											Create user
										</SubmissionButton>
										<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
									{/snippet}
								</Form>
							</div>
						</div>
					</div>
				{/if}
			{/snippet}
		</Popover.Content>
	</Popover.Portal>
</Popover.Root>
