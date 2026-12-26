<script lang="ts" generics="Ticks extends (number | string)[]">
	import { Slider } from 'bits-ui';
	import FormField, { type FormFieldProps } from './FormField.svelte';
	import { assert } from '$lib/utils';

	let {
		ticks,
		value = $bindable(ticks[0]),

		...fieldProps
	}: { ticks: Ticks; value?: Ticks[number] } & FormFieldProps = $props();

	let tickIndex: number = $derived.by(() => {
		const index = ticks.findIndex((tick) => tick === value);
		assert(index !== -1);

		return index;
	});
</script>

<FormField {...fieldProps}>
	{#snippet child({ id, name, required, isInvalid, errorMessageId, onInput })}
		<Slider.Root
			type="single"
			max={ticks.length - 1}
			class={['relative flex h-5 items-center', fieldProps.id !== undefined && 'mt-4']}
			bind:value={
				() => {
					onInput(ticks[tickIndex].toString());

					return tickIndex;
				},
				(newIndex) => {
					tickIndex = newIndex;
					value = ticks[newIndex];

					onInput(value.toString());
				}
			}
		>
			{#snippet children({ thumbs, ticks: tickIndexes })}
				<div class="h-1 w-full rounded bg-neutral-800/40">
					<Slider.Range class="bg-secondary-300 h-1 rounded" />
				</div>

				{#each thumbs as index (index)}
					<Slider.Thumb
						class="bg-primary-300 !ring-primary-300/25 h-5 w-5 rounded-full outline-none focus:ring-4"
						{index}
					/>
				{/each}

				{#each tickIndexes as index (index)}
					<Slider.Tick {index} class="relative flex flex-col items-center justify-start gap-1 pt-3">
						<div
							class="h-4 w-0.5 rounded-full bg-neutral-100/10"
							class:rounded-tl-none={index !== 0}
							class:rounded-tr-none={index !== tickIndexes.length - 1}
						></div>
						<span
							class={[
								'absolute -bottom-5 text-xs text-neutral-100/25',
								tickIndex === index && 'text-neutral-200'
							]}
						>
							{ticks[index]}
						</span>
					</Slider.Tick>
				{/each}
			{/snippet}
		</Slider.Root>

		{#if name !== undefined}
			<input
				{id}
				{name}
				{required}
				aria-invalid={isInvalid}
				aria-errormessage={errorMessageId}
				class="hidden"
				bind:value={
					() => onInput(value.toString()),
					(newValue) => {
						onInput(newValue.toString());
						value = newValue;
					}
				}
			/>
		{/if}
	{/snippet}
</FormField>
