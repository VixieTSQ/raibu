<script lang="ts">
	/* eslint-disable svelte/require-each-key */

	import type { FormFieldProps } from '$lib/components/form/FormField.svelte';
	import FormField from '$lib/components/form/FormField.svelte';
	import { PinInput, REGEXP_ONLY_DIGITS } from 'bits-ui';

	let {
		value = $bindable(''),
		alt = false,
		...fieldProps
	}: { value?: string; alt?: boolean } & FormFieldProps = $props();
</script>

<FormField {...fieldProps} label="">
	{#snippet child({ id, name, required, isInvalid, errorMessageId, onInput })}
		<PinInput.Root
			maxlength={6}
			autocomplete="off"
			class="flex w-full min-w-0 justify-center gap-2 text-xl text-neutral-200 sm:gap-4 sm:text-2xl"
			pattern={REGEXP_ONLY_DIGITS}
			textalign="center"
			inputmode="numeric"
			bind:value={
				() => onInput(value),
				(newValue) => {
					onInput(newValue);
					value = newValue;
				}
			}
			aria-invalid={isInvalid}
			aria-errormessage={errorMessageId}
			{required}
			{id}
			{name}
		>
			{#snippet children({ cells })}
				{#each cells as cell}
					<PinInput.Cell
						{cell}
						class={[
							'flex-center relative aspect-[7/8] min-w-0 max-w-14 grow rounded-xl text-center',
							!alt && 'bg-secondary-400',
							alt && 'bg-secondary-300'
						]}
					>
						{#if cell.char !== null && cell.char !== undefined}
							{cell.char}
						{/if}
						{#if cell.hasFakeCaret}
							<div class="flex-center animate-caret-blink pointer-events-none absolute inset-0">
								<div class="h-8 w-0.5 bg-neutral-100/50"></div>
							</div>
						{/if}
					</PinInput.Cell>
				{/each}
			{/snippet}
		</PinInput.Root>
	{/snippet}
</FormField>

<style lang="postcss">
	.animate-caret-blink {
		animation: 1750ms caret-blink infinite step-end;
	}

	@keyframes caret-blink {
		from {
			opacity: 1;
		}

		50% {
			opacity: 0;
		}
	}
</style>
