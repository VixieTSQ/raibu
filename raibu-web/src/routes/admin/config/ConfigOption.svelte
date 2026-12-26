<script lang="ts">
	import Form from '$lib/components/form/Form.svelte';
	import FormError from '$lib/components/form/FormError.svelte';
	import { MutationForm } from '$lib/components/form/FormManager.svelte';
	import FormTextInput from '$lib/components/form/FormTextInput.svelte';
	import SubmissionButton from '$lib/components/form/SubmissionButton.svelte';
	import Switch from '$lib/components/Switch.svelte';
	import { definedSessionContext } from '../../../lib/session/session.svelte';
	import type { OptimisticUpdate } from 'convex/browser';
	import type { FunctionReference } from 'convex/server';
	import type { Infer } from 'convex/values';
	import type { Snippet } from 'svelte';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import { quintOut } from 'svelte/easing';
	import { fade } from 'svelte/transition';
	import { z } from 'zod/v4';
	import type { VSessionToken } from '../../../convex/user/session';
	import { useConvexClient } from 'convex-svelte';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	const schema = z.strictObject({
		value: z.string().min(1, 'This is required').nullable()
	});

	let {
		optionSetter,
		optimisticUpdate,
		label,
		description,
		preview,
		inputLabel = 'Value',
		inputInfo,
		disabled,
		value
	}: {
		optionSetter: FunctionReference<
			'mutation',
			'public',
			{ sessionToken: Infer<VSessionToken>; value: string | null }
		>;
		optimisticUpdate: OptimisticUpdate<{ sessionToken: string; value: string | null }>;
		value: string;
		label: string;
		description: string;
		preview: Snippet<[{ value: string }]>;
		inputLabel?: string;
		inputInfo?: string;
		disabled: boolean;
	} = $props();

	const disable = async () => {
		await convexClient.mutation(
			optionSetter,
			{
				value: null,
				sessionToken: session.token
			},
			{
				optimisticUpdate
			}
		);
	};
</script>

<li
	class={[
		'bg-secondary-300 relative isolate h-full overflow-hidden rounded p-6',
		!disabled && 'shadow-lg',
		disabled && 'inset-shadow-sm/25'
	]}
>
	{#if disabled}
		<div
			class="absolute inset-0 z-10 bg-neutral-900/25"
			transition:fade={{ easing: quintOut, duration: 200 }}
		></div>
	{/if}

	<section>
		<div class="mb-4 flex items-center justify-between">
			<h4 class="text-lg font-semibold">{label}</h4>
			<div class="z-20">
				<span class="sr-only">Enable/disable</span>
				<Switch
					bind:checked={
						() => !disabled,
						(isChecked) => {
							if (isChecked) disabled = false;
						}
					}
					onCheckedChange={(checked) => {
						if (checked) return;

						toast.promise(disable(), { loading: 'Loading...', success: 'Disabled!' });
					}}
				/>
			</div>
		</div>

		<div class="grid gap-6 max-sm:grid-rows-2 sm:grid-cols-2">
			<div class="flex flex-col items-center sm:mb-4 sm:items-start">
				<div class="max-w-2xs mb-4 w-full" aria-hidden="true">
					{@render preview({ value })}
				</div>
				<p class="text-sm text-neutral-100/75">{description}</p>
			</div>

			<Form
				manager={new MutationForm(optionSetter, schema, {
					extraArgs: {
						sessionToken: session.token
					}
				})}
				inert={disabled}
			>
				{#snippet formChildren({ isLoading, inputs, formErrors })}
					<FormTextInput
						name={inputs.value}
						bind:value
						label={inputLabel}
						info={inputInfo}
						class="-mb-2"
						inputClasses="bg-secondary-400!"
					/>

					<SubmissionButton {isLoading} {disabled} class="button">Save</SubmissionButton>
					<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
				{/snippet}
			</Form>
		</div>
	</section>
</li>
