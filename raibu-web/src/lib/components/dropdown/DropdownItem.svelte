<script lang="ts">
	import { DropdownMenu } from 'bits-ui';
	import type { Snippet } from 'svelte';

	const { children, ...props }: { children: Snippet } & DropdownMenu.ItemProps = $props();
</script>

<DropdownMenu.Item
	{...props}
	class={[
		'flex cursor-pointer items-center gap-2 p-3 py-2 whitespace-nowrap select-none focus-visible:outline-none data-highlighted:bg-neutral-100/20',
		props.class ?? ''
	]}
>
	{@render children()}
</DropdownMenu.Item>
