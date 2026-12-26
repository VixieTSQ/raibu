<script lang="ts">
	import { Select } from 'bits-ui';
	import Icon from '../Icon.svelte';
	import { cubicOut, quintOut } from 'svelte/easing';
	import { scale } from 'svelte/transition';
	import type { FullAutoFill } from 'svelte/elements';
	import FormField, { type FormFieldProps } from './FormField.svelte';

	let {
		placeholder,
		autocomplete,
		value = $bindable(),
		items,
		alt = false,

		...fieldProps
	}: {
		value?: string;
		placeholder?: string;
		autocomplete?: FullAutoFill;
		items: NonNullable<Select.RootProps['items']>;
		alt?: boolean;
	} & FormFieldProps = $props();

	const selectedLabel = $derived(items.find((item) => item.value === value)?.label);

	const autoScrollDelay = (tick: number) => {
		const maxDelay = 200;
		const minDelay = 25;
		const steps = 30;

		const progress = Math.min(tick / steps, 1);
		return maxDelay - (maxDelay - minDelay) * cubicOut(progress);
	};
</script>

<FormField {...fieldProps}>
	{#snippet child({ id, name, required, isInvalid, errorMessageId, onInput })}
		<Select.Root
			type="single"
			{items}
			bind:value={
				() => {
					onInput(value ?? '');

					return value;
				},
				(newValue) => {
					onInput(newValue ?? '');
					value = newValue;
				}
			}
		>
			<Select.Trigger
				class={[
					'input group mt-2 flex w-full min-w-40 items-center justify-between gap-1 whitespace-nowrap',
					alt && 'bg-secondary-200!'
				]}
			>
				<span class="truncate pr-4 text-left">{selectedLabel ?? placeholder ?? ''}</span>
				<Icon
					class="fa-solid fa-chevron-down transition-transform group-data-[state=open]:-rotate-180"
				/>
			</Select.Trigger>
			<Select.Portal>
				<Select.Content sideOffset={16} forceMount>
					{#snippet child({ wrapperProps, props, open })}
						{#if open}
							<div {...wrapperProps}>
								<div
									{...props}
									class={[
										'shadow-lg/40 z-20 max-h-72 w-[var(--bits-select-anchor-width)] origin-[var(--bits-select-content-transform-origin)] overflow-y-auto rounded-sm text-neutral-200',
										alt && 'bg-secondary-200',
										!alt && 'bg-secondary-300'
									]}
									in:scale={{ easing: quintOut, duration: 150, start: 0.9, opacity: 0.8 }}
								>
									<div class="flex-center min-h-5 text-xs">
										<Select.ScrollUpButton delay={autoScrollDelay} class="flex-center">
											<Icon class="fa-solid fa-angles-up" />
										</Select.ScrollUpButton>
									</div>

									<Select.Viewport class="px-1">
										{#each items as item (item.value)}
											<Select.Item {...item}>
												{#snippet children({ selected })}
													<div
														class="data-highlighted:bg-neutral-100/10 flex cursor-pointer select-none rounded-sm py-2 pr-4 text-sm hover:bg-neutral-100/10 focus:z-10"
													>
														<div class="flex-center min-w-8">
															{#if selected}
																<Icon class="fa-solid fa-check" label="Check" />
															{/if}
														</div>
														<span class="truncate">{item.label}</span>
													</div>
												{/snippet}
											</Select.Item>
										{/each}
									</Select.Viewport>
									<div class="flex-center min-h-5 text-xs">
										<Select.ScrollDownButton delay={autoScrollDelay} class="flex-center">
											<Icon class="fa-solid fa-angles-down" />
										</Select.ScrollDownButton>
									</div>
								</div>
							</div>
						{/if}
					{/snippet}
				</Select.Content>
			</Select.Portal>
		</Select.Root>

		{#if name !== undefined}
			<select
				class="hidden"
				{autocomplete}
				{id}
				{name}
				{required}
				aria-invalid={isInvalid}
				aria-errormessage={errorMessageId}
				bind:value={
					() => {
						onInput(value ?? '');

						return value;
					},
					(newValue) => {
						onInput(newValue ?? '');
						value = newValue;
					}
				}
			>
				{#each items as item (item.value)}
					<option value={item.value} disabled={item.disabled}>{item.label}</option>
				{/each}
			</select>
		{/if}
	{/snippet}
</FormField>
