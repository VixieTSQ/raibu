<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import { currency } from '$lib/utils';
	import { Popover, RadioGroup } from 'bits-ui';
	import PopoverContent from './PopoverContent.svelte';

	const currencyContainer = currency.get();
</script>

<Popover.Root>
	<Popover.Trigger class="focus-visible:text-primary-300 outline-0">
		<Icon class="fa-solid fa-globe w-8" label="Change localization" />
	</Popover.Trigger>
	<PopoverContent>
		<RadioGroup.Root
			bind:value={currencyContainer.currency}
			class="flex gap-2"
			orientation="horizontal"
		>
			<RadioGroup.Item
				value="USD"
				class="flex-center bg-secondary-300 gap-2 rounded p-3 text-sm whitespace-nowrap outline-0 data-[state=checked]:-translate-x-[0.5px] data-[state=checked]:-translate-y-[0.5px] data-[state=checked]:bg-neutral-900/15 data-[state=checked]:inset-shadow-sm/30 data-[state=unchecked]:shadow-lg/20 data-[state=unchecked]:hover:shadow-md/20 data-[state=unchecked]:hover:brightness-90 data-[state=unchecked]:focus:shadow-md/20 data-[state=unchecked]:focus:brightness-90"
			>
				<Icon class="fa-solid fa-dollar-sign text-lg" />
				USD
			</RadioGroup.Item>
			<RadioGroup.Item
				value="EUR"
				class="flex-center bg-secondary-300 gap-2 rounded p-3 text-sm whitespace-nowrap outline-0 data-[state=checked]:-translate-x-[0.5px] data-[state=checked]:-translate-y-[0.5px] data-[state=checked]:bg-neutral-900/15 data-[state=checked]:inset-shadow-sm/30 data-[state=unchecked]:shadow-lg/20 data-[state=unchecked]:hover:shadow-md/20 data-[state=unchecked]:hover:brightness-90 data-[state=unchecked]:focus:shadow-md/20 data-[state=unchecked]:focus:brightness-90"
			>
				<Icon class="fa-solid fa-euro-sign text-lg" />
				EUR
			</RadioGroup.Item>
		</RadioGroup.Root>
	</PopoverContent>
</Popover.Root>
