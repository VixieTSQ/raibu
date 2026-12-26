<script lang="ts">
	import type { ClassValue, FullAutoFill } from 'svelte/elements';
	import Icon from '../Icon.svelte';
	import FormField, { type FormFieldProps } from './FormField.svelte';
	import { emailRegex } from './schemas';

	let hidePassword = $state(true);
	let hiderIsHovered = $state(false);

	let {
		value = $bindable(''),
		type = 'text',
		autocomplete,
		inputClasses,
		isLoading,
		passwordType,
		placeholder,

		...fieldProps
	}: {
		inputClasses?: ClassValue;
		value?: string;
		autocomplete?: FullAutoFill;
		placeholder?: string;
	} & (
		| {
				type: 'search';
				isLoading: boolean;
				passwordType?: undefined;
		  }
		| {
				type: 'password';
				passwordType: 'new' | 'current';
				isLoading?: undefined;
		  }
		| {
				type: 'pseudoNumber';
				passwordType?: undefined;
				isLoading?: undefined;
		  }
		| {
				type?: 'text' | 'email' | 'tel' | 'url';
				isLoading?: undefined;
				passwordType?: undefined;
		  }
	) &
		FormFieldProps = $props();
</script>

<FormField {...fieldProps}>
	{#snippet child({ id, name, required, isInvalid, errorMessageId, onInput })}
		{#if type === 'password'}
			<div class="input flex w-full items-center p-0 pr-3">
				<input
					class={['grow p-3 pr-4 !outline-0', inputClasses ?? '']}
					type={!hidePassword || hiderIsHovered ? 'text' : 'password'}
					aria-invalid={isInvalid}
					aria-errormessage={errorMessageId}
					{required}
					{id}
					{name}
					{placeholder}
					bind:value={
						() => onInput(value),
						(newValue) => {
							onInput(newValue);
							value = newValue;
						}
					}
					autocomplete={autocomplete ??
						(passwordType === 'new' ? 'new-password' : 'current-password')}
				/>
				<button
					type="button"
					onclick={() => (hidePassword = !hidePassword)}
					onmouseenter={() => (hiderIsHovered = true)}
					onmouseleave={() => (hiderIsHovered = false)}
				>
					<Icon
						class="fa-solid {hidePassword ? 'fa-eye' : 'fa-eye-slash mr-px'} w-4"
						label={hidePassword ? 'Show password' : 'Hide password'}
					/>
				</button>
			</div>
		{:else if type === 'search'}
			<div class="input flex w-full items-center p-0 pl-3">
				<button type="submit">
					{#if isLoading}
						<Icon class="fa-solid fa-circle-notch w-4 animate-spin" label="Loading" />
					{:else}
						<Icon class="fa-solid fa-magnifying-glass w-4" label="Search" />
					{/if}
				</button>
				<input
					class={['grow appearance-none p-3 !outline-0', inputClasses ?? '']}
					type="search"
					aria-invalid={isInvalid}
					aria-errormessage={errorMessageId}
					{required}
					{id}
					{name}
					{placeholder}
					bind:value={
						() => onInput(value),
						(newValue) => {
							onInput(newValue);
							value = newValue;
						}
					}
					{autocomplete}
				/>
			</div>
		{:else}
			<input
				class={['input w-full', inputClasses ?? '']}
				aria-invalid={isInvalid}
				aria-errormessage={errorMessageId}
				{required}
				{id}
				{name}
				{placeholder}
				bind:value={
					() => onInput(value),
					(newValue) => {
						value = onInput(newValue);
					}
				}
				inputmode={type === 'pseudoNumber' ? 'numeric' : undefined}
				pattern={type === 'email'
					? emailRegex.toString()
					: type === 'pseudoNumber'
						? '\d*'
						: undefined}
				autocomplete={type === 'email' ? (autocomplete ?? 'email') : autocomplete}
				{type}
			/>
		{/if}
	{/snippet}
</FormField>
