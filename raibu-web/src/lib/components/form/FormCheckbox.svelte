<script lang="ts">
	import { Checkbox, Label } from 'bits-ui';
	import FormField, { type FormFieldProps } from './FormField.svelte';
	import Icon from '../Icon.svelte';

	let {
		checked = $bindable(false),
		label,

		...fieldProps
	}: {
		checked?: boolean;
	} & FormFieldProps = $props();
</script>

<FormField {...fieldProps} label={''}>
	{#snippet child({ id, isInvalid, errorMessageId, onInput, required })}
		<div class="flex items-center gap-4">
			<Checkbox.Root
				aria-invalid={isInvalid}
				aria-errormessage={errorMessageId}
				{id}
				bind:checked={
					() => onInput(`${checked}`) === 'true',
					(newChecked) => {
						checked = onInput(`${newChecked}`) === 'true';
					}
				}
				class="flex-center bg-secondary-300 size-6 rounded-sm"
			>
				{#snippet children({ checked })}
					{#if checked}
						<Icon class="fa-solid fa-check text-sm" label="Checked" />
					{/if}
				{/snippet}
			</Checkbox.Root>

			{#if label !== undefined && label !== ''}
				<Label.Root for={id} class="text-sm">
					<span class="capitalize">{label}</span>
					{required ? '' : '(optional)'}
				</Label.Root>
			{/if}
		</div>
	{/snippet}
</FormField>
