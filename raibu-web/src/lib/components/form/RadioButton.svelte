<script lang="ts">
	import { RadioGroup, type WithoutChildrenOrChild } from 'bits-ui';

	const { ...rest }: WithoutChildrenOrChild<RadioGroup.ItemProps> = $props();

	const componentId = $props.id();
</script>

<RadioGroup.Item
	{...rest}
	id="radio-button-{componentId}"
	class="button data-[state=unchecked]:button-invert group flex h-12 min-w-max max-w-max items-center gap-4 {rest.class ??
		''}"
>
	<div class="bg-secondary-300 flex aspect-square size-5 items-center justify-center rounded-full">
		<div class="bg-primary-300 hidden size-2.5 rounded-full group-data-[state=checked]:block"></div>
	</div>
	<label
		class="pointer-events-none select-none font-medium capitalize leading-none"
		for="radio-button-{componentId}"
		id="{componentId}-label"
	>
		{rest.value}
	</label>
</RadioGroup.Item>
