<script lang="ts">
	import Form from '$lib/components/form/Form.svelte';
	import type { MaybePromise } from '../../../convex/utils';
	import z from 'zod/v4';
	import FormManager from '$lib/components/form/FormManager.svelte';
	import FormInlineTextInput from './FormInlineTextInput.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import { watch } from 'runed';
	import type { Server } from '../../../convex/servers';

	type ServerWithoutId = Omit<Server, '_id'>;
	let {
		initial,
		onSave,
		onCancel,
		isLoading = $bindable(false)
	}: {
		initial: Record<keyof ServerWithoutId, string>;
		onSave: (
			result: ServerWithoutId
		) => MaybePromise<void | z.core.$ZodErrorTree<z.output<typeof schema>>>;
		onCancel: () => MaybePromise<void>;
		isLoading?: boolean;
	} = $props();

	const schema = z.strictObject({
		domain: z.string().min(1, 'This is required'),

		locationName: z.string().min(1, 'This is required'),
		latitude: z
			.string()
			.min(1, 'This is required')
			.pipe(z.coerce.number<string>('Must a valid coordinate')),
		longitude: z
			.string()
			.min(1, 'This is required')
			.pipe(z.coerce.number<string>('Must a valid coordinate'))
	});
	class ServerEditorManager extends FormManager<typeof schema> {
		constructor() {
			super(schema);
		}

		protected onSuccessfulSubmit = async (data: z.output<typeof schema>) => {
			return await onSave(data);
		};
	}

	const manager = new ServerEditorManager();
	watch(
		() => manager.isLoading,
		(current) => {
			isLoading = current;
		}
	);
</script>

<Form {manager}>
	{#snippet formChildren({ inputs })}
		<div class="absolute right-2 top-2 flex gap-2">
			<button
				class="bg-secondary-300 flex-center not-active:shadow-sm active:inset-shadow-xs/40 size-8 rounded-sm"
				type="submit"
			>
				<Icon class="fa-solid fa-check" label="Save" />
			</button>
			<button
				class="bg-secondary-300 flex-center not-active:shadow-sm active:inset-shadow-xs/40 size-8 rounded-sm"
				type="button"
				onclick={onCancel}
			>
				<Icon class="fa-solid fa-xmark" label="Cancel" />
			</button>
		</div>

		<FormInlineTextInput
			name={inputs.domain}
			label="Domain"
			value={initial.domain}
			class="mr-18 -mt-1 mb-1 block h-7 text-xl font-medium tracking-tight"
			errorSide="top"
		/>

		<fieldset class="mr-2 flex h-4 min-w-0 gap-2 text-xs text-neutral-100/75">
			<legend class="sr-only">Location</legend>

			<FormInlineTextInput
				name={inputs.locationName}
				label="Location"
				value={initial.locationName}
				class="min-w-0 shrink text-xs"
				errorSide="bottom"
			/>

			<span class="inline-block w-3 min-w-0 shrink-0 text-center" aria-hidden="true">•</span>

			<FormInlineTextInput
				name={inputs.latitude}
				label="Latitude"
				value={initial.latitude}
				class="min-w-0 shrink-0 text-xs"
				toVisual={(value) => {
					const degrees = Number(value);
					if (Number.isNaN(degrees)) {
						return `${value}°,`;
					} else {
						return `${Number(degrees).toFixed(4)}°,`;
					}
				}}
				errorSide="bottom"
			/>
			<FormInlineTextInput
				name={inputs.longitude}
				label="Longitude"
				value={initial.longitude}
				class="min-w-0 shrink-0  text-xs"
				toVisual={(value) => {
					const degrees = parseFloat(value);
					if (Number.isNaN(degrees)) {
						return `${value}°`;
					} else {
						return `${Number(value).toFixed(4)}°`;
					}
				}}
				errorSide="bottom"
			/>
		</fieldset>
	{/snippet}
</Form>
