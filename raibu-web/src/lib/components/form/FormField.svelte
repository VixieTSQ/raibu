<script lang="ts" module>
	import type { ClassValue } from 'svelte/elements';
	import type { Snippet } from 'svelte';

	export type FormFieldProps = {
		name?: string;
		id?: string;
		optional?: boolean;
		label?: string;
		rightOfLabel?: Snippet;
		class?: ClassValue;
		info?: string;
	};
</script>

<script lang="ts">
	import FormError from './FormError.svelte';
	import { Label } from 'bits-ui';
	import { fieldsContext } from './Form.svelte';
	import { untrack } from 'svelte';
	import HoverInfo from './HoverInfo.svelte';

	let {
		child,
		name,
		id = name === undefined ? undefined : fieldsContext.get()[name].id,
		optional = name === undefined ? undefined : fieldsContext.get()[name].optional,
		label = id,
		info,
		rightOfLabel,
		class: classes
	}: {
		child: Snippet<
			[
				{
					id: string;
					name: string | undefined;
					required: boolean;
					isInvalid: boolean;
					errorMessageId: string;
					onInput: (value: string) => string;
				}
			]
		>;
	} & FormFieldProps = $props();

	const componentId = $props.id();

	const fieldState = name === undefined ? undefined : fieldsContext.get()[name].state;

	const inputId = `field-${id ?? 'unnamed'}-input-${componentId}`;
	const errorId = `field-${id ?? 'unnamed'}-error-${componentId}`;
</script>

<div class={classes}>
	{#if label !== undefined && label !== ''}
		<div class="flex items-center justify-between">
			<div class="flex-center gap-2 whitespace-nowrap">
				<Label.Root for={inputId} class="text-0.5sm font-medium tracking-wide">
					<span class="capitalize">{label}</span>
					{optional ? '(optional)' : ''}
				</Label.Root>

				{#if info !== undefined}
					<HoverInfo {info} />
				{/if}
			</div>

			{@render rightOfLabel?.()}
		</div>
	{/if}

	<div class="peer mb-8 mt-2 w-full">
		{@render child({
			id: inputId,
			name: id,
			required: !optional,
			isInvalid: fieldState === undefined ? false : fieldState.errors.length !== 0,
			errorMessageId: errorId,
			onInput: (value) => {
				if (fieldState !== undefined) {
					untrack(() => (fieldState.value = value));
				}

				return value;
			}
		})}

		<FormError class="mt-2" id={errorId} errors={fieldState?.errors ?? []} />
	</div>
</div>
