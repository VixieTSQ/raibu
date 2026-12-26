<script lang="ts">
	import { Switch, type WithoutChildrenOrChild } from 'bits-ui';

	let {
		checked = $bindable(false),
		...rest
	}: { checked?: boolean } & WithoutChildrenOrChild<Switch.RootProps> = $props();
</script>

<Switch.Root
	{...rest}
	class="group h-6 w-11 rounded-full bg-neutral-700 p-1 transition-colors data-[state=checked]:bg-neutral-900"
	bind:checked
>
	<Switch.Thumb
		class="bg-primary-300 block size-4 rounded-full transition-transform group-data-[state=checked]:translate-x-5"
	/>
</Switch.Root>
