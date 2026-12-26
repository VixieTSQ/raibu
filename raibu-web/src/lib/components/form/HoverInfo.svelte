<script lang="ts">
	import { Popover } from 'bits-ui';
	import PopoverContent from '../PopoverContent.svelte';
	import Icon from '../Icon.svelte';

	const { info, contentClasses }: { info: string; contentClasses?: string } = $props();

	let infoIsHovered = $state(false);
	let infoIsOpen = $state(false);
</script>

<Popover.Root bind:open={() => infoIsHovered || infoIsOpen, (newValue) => (infoIsOpen = newValue)}>
	<Popover.Trigger
		class="focus-visible:text-primary-300 hover:text-primary-300 outline-0"
		onmouseenter={() => (infoIsHovered = true)}
		onmouseleave={() => (infoIsHovered = false)}
	>
		<Icon class="fa-solid fa-circle-info text-sm" label="Info" />
	</Popover.Trigger>
	<PopoverContent
		class={['max-w-42 text-xs [--popover-color:var(--color-neutral-800)]!', contentClasses]}
	>
		{info}
	</PopoverContent>
</Popover.Root>
