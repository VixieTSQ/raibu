<script lang="ts">
	import FormField, { type FormFieldProps } from '$lib/components/form/FormField.svelte';
	import { RadioGroup } from 'bits-ui';
	import type { Snippet } from 'svelte';

	let {
		children,
		value = $bindable(''),

		...fieldProps
	}: {
		children?: Snippet;
		value?: string;
	} & FormFieldProps = $props();
</script>

<FormField {...fieldProps}>
	{#snippet child({ id, name, required, isInvalid, errorMessageId, onInput })}
		<RadioGroup.Root
			class="mt-4 flex gap-4 max-sm:flex-col"
			bind:value={
				() => onInput(value),
				(newValue) => {
					onInput(newValue);
					value = newValue;
				}
			}
		>
			{@render children?.()}
		</RadioGroup.Root>

		<input
			{id}
			{name}
			{required}
			aria-invalid={isInvalid}
			aria-errormessage={errorMessageId}
			class="hidden"
			bind:value={
				() => onInput(value),
				(newValue) => {
					onInput(newValue);
					value = newValue;
				}
			}
		/>
	{/snippet}
</FormField>
