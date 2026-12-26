<script lang="ts">
	import { buildOrderedFields, type Country, type FieldName } from '$lib/addressLayout';
	import { slide, type TransitionConfig } from 'svelte/transition';
	import FormTextInput from './FormTextInput.svelte';
	import type { address, addressWithName } from './schemas';
	import Select from './Select.svelte';
	import { quintOut } from 'svelte/easing';
	import type { FullAutoFill } from 'svelte/elements';
	import type { z } from 'zod/v4';
	import type { FieldNames } from './Form.svelte';
	import { untrack } from 'svelte';

	type LayoutField = {
		name: Exclude<(typeof inputs)[keyof typeof inputs], undefined>;
		label: string;
		autocomplete: FullAutoFill;
		optional: boolean;
		isZone?: true;
		value: string | undefined;
	};
	const filterLayout = (lines: FieldName[][], defaults: typeof defaultAddress) => {
		// My soul is filled with hatred.
		const inputNames = untrack(() => $state.snapshot(inputs));

		return lines.reduce((filteredLines, line) => {
			const filteredLine = line.reduce((filteredLine, field) => {
				const newField: LayoutField | undefined =
					field === 'address1'
						? {
								name: inputNames.address1,
								label: country.labels.address1,
								optional: false,
								autocomplete: 'billing address-line1',
								value: defaults.address1
							}
						: field === 'address2'
							? {
									name: inputNames.address2,
									label: country.labels.address2,
									optional: true,
									autocomplete: 'billing address-line2',
									value: defaults.address2
								}
							: field === 'city'
								? {
										name: inputNames.city,
										label: country.labels.city,
										optional: false,
										autocomplete: 'billing address-level2',
										value: defaults.city
									}
								: field === 'firstName' && inputNames.name !== undefined
									? {
											name: inputNames.name,
											label: 'Full Name',
											optional: false,
											autocomplete: 'billing name',
											value: defaults.name
										}
									: field === 'province'
										? {
												name: inputNames.zone,
												label: country.labels.zone,
												optional: false,
												isZone: true as const,
												autocomplete: 'billing address-level2',
												value: defaults.zone
											}
										: field === 'zip'
											? {
													name: inputNames.postalCode,
													label: country.labels.postalCode,
													optional: false,
													autocomplete: 'billing postal-code',
													value: defaults.postalCode
												}
											: undefined;

				if (newField !== undefined) {
					filteredLine.push(newField);
				}

				return filteredLine;
			}, [] as LayoutField[]);
			if (filteredLine.length !== 0) {
				filteredLines.push(filteredLine);
			}

			return filteredLines;
		}, [] as LayoutField[][]);
	};

	let {
		countries,
		inputs,
		defaultAddress = {}
	}: {
		countries: Country[];
	} & (
		| {
				defaultAddress?: Partial<z.output<ReturnType<typeof addressWithName>>>;
				inputs: FieldNames<ReturnType<typeof addressWithName>>;
		  }
		| {
				defaultAddress?: Partial<z.output<ReturnType<typeof address>>> & { name?: undefined };
				inputs: FieldNames<ReturnType<typeof address>> & { name?: undefined };
		  }
	) = $props();

	let countryCode = $state(defaultAddress?.country ?? 'US');
	let country = $derived(countries.find((country) => country.code === countryCode)!);
	let layout = $derived(filterLayout(buildOrderedFields(country), defaultAddress));

	const flexSlide = (node: HTMLElement): TransitionConfig => {
		return {
			duration: 500,
			easing: quintOut,
			css: (t) => {
				const grow = Number(window.getComputedStyle(node).flexGrow);

				return `
					overflow: hidden;
					min-width: 0;
					flex: ${Math.round(t * 100 * grow) / 100} 1 0px;
				`;
			}
		};
	};
</script>

<div class="min-w-xs sm:min-w-lg max-w-2xl">
	<Select
		class="-mb-4 w-full max-w-none"
		label={country.labels.country}
		placeholder="Select a country"
		bind:value={countryCode}
		items={countries.map((country) => {
			return { value: country.code, label: country.name };
		})}
		autocomplete="billing country"
		name={inputs.country}
	/>
	{#each layout as line, index (index)}
		<div
			class="-ml-4 flex max-sm:flex-col max-sm:gap-0"
			transition:slide={{ axis: 'y', easing: quintOut, duration: 500 }}
		>
			{#each line as field (field.name)}
				<div class="group -mb-4 min-w-0 flex-1" transition:flexSlide>
					{#if field.isZone}
						<div class="w-full pl-4">
							<Select
								class="w-full"
								value={field.value}
								label={field.label}
								placeholder="Select 
									{'aeiou'.includes(field.label.toLocaleLowerCase()) ? 'an' : 'a'} 
									{field.label.toLocaleLowerCase()}"
								items={country.zones.map((zone) => {
									return { value: zone.code, label: zone.name };
								})}
								optional={field.optional}
								autocomplete={field.autocomplete}
								name={field.name}
							/>
						</div>
					{:else}
						<FormTextInput
							name={field.name}
							value={field.value}
							label={field.label}
							optional={field.optional}
							autocomplete={field.autocomplete}
							class="pl-4"
						/>
					{/if}
				</div>
			{/each}
		</div>
	{/each}
</div>
