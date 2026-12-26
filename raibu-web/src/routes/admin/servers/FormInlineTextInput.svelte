<script lang="ts">
	import { fieldsContext } from '$lib/components/form/Form.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import PopoverContent from '$lib/components/PopoverContent.svelte';
	import { Popover } from 'bits-ui';
	import { onClickOutside, PressedKeys } from 'runed';
	import { tick, untrack } from 'svelte';

	let {
		value = $bindable(''),
		name,
		label = name,
		class: classes,
		toVisual = (value) => value,
		errorSide,
		exclusive
	}: {
		value?: string;
		name: string;
		label?: string;
		class?: string;
		toVisual?: (value: string) => string;
		errorSide?: 'top' | 'right' | 'bottom' | 'left';
		exclusive?: {
			onClose: () => void;
			onCancel: () => void;
		};
	} = $props();

	const componentId = $props.id();

	const errorMessageId = `error-${componentId}`;

	const field = fieldsContext.get()[name];
	const fieldState = field.state;
	const onInput = (value: string) => {
		untrack(() => (fieldState.value = value));

		return value;
	};
	onInput(value);

	const inputId = `field-${field.id ?? 'unnamed'}-input-${componentId}`;

	let inputElement: HTMLInputElement | undefined = $state();
	let containerElement: HTMLSpanElement | null = $state(null);

	let valueBeforeEdit: string | undefined = $state(value);
	let isEditing = $derived(exclusive !== undefined);
	const stopEditing = (cancel: boolean = false) => {
		if (exclusive === undefined) {
			valueBeforeEdit = value;
			isEditing = false;
		} else {
			if (cancel) {
				exclusive.onCancel();
			} else {
				exclusive.onClose();
			}
		}
	};
	const startEditing = () => {
		isEditing = true;
		valueBeforeEdit = value;

		tick().then(() => {
			if (isEditing && inputElement !== undefined) {
				inputElement.focus();
			}
		});
	};

	onClickOutside(
		() => inputElement,
		() => {
			fieldState.errors = [];

			stopEditing();
		}
	);

	const keys = new PressedKeys();
	keys.onKeys(['Escape'], () => {
		fieldState.errors = [];

		if (isEditing) {
			if (valueBeforeEdit !== undefined) value = valueBeforeEdit;

			stopEditing(true);
		}
	});

	$effect(() => {
		if (exclusive !== undefined && inputElement !== undefined) {
			inputElement.focus();
		}
	});
</script>

<span class={['relative', classes]} bind:this={containerElement}>
	{#if isEditing}
		<span
			aria-hidden="true"
			class="pointer-events-none inline-block h-[calc(1lh+1px)] min-w-4 select-none border-b border-dashed text-transparent"
		>
			{toVisual(valueBeforeEdit!)}
		</span>
	{:else}
		<button
			class="focus-visible:text-primary-300 group relative inline-block h-[calc(1lh+1px)] min-w-4 max-w-full select-none truncate border-b border-dashed outline-0"
			onclick={startEditing}
			aria-expanded="false"
		>
			<div
				aria-hidden="true"
				class="absolute -inset-1 rounded-sm group-hover:bg-neutral-100/5"
			></div>
			{toVisual(valueBeforeEdit!)}
		</button>
	{/if}

	{#if isEditing}
		<label for={inputId} class="sr-only">{label}</label>

		<input
			class="bg-secondary-300 absolute left-0 top-0 z-10 rounded-[1.25px] shadow-sm outline-0 [--tw-ring-shadow:0px_-0.5px_0px_4px_var(--color-secondary-300)]"
			required={!field.optional}
			aria-errormessage={errorMessageId}
			aria-invalid={fieldState.errors.length !== 0}
			id={inputId}
			{name}
			bind:value={
				() => onInput(value),
				(newValue) => {
					value = onInput(newValue);
				}
			}
			bind:this={inputElement}
			onkeydown={(event) => {
				if (event.key === 'Enter') {
					event.preventDefault();

					if (isEditing) stopEditing();
				}
			}}
		/>
	{/if}
</span>

<Popover.Root bind:open={() => fieldState.errors.length !== 0, () => {}}>
	<PopoverContent
		customAnchor={containerElement}
		class="[--popover-color:var(--color-neutral-700)]! flex items-center gap-2 text-xs"
		side={errorSide}
		trapFocus={false}
	>
		<div id={errorMessageId}>
			<Icon class="fa-solid fa-circle-exclamation text-sm" label="Error:" />

			{fieldState.errors[0]}
		</div>
	</PopoverContent>
</Popover.Root>
