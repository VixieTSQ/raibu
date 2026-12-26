<script lang="ts">
	import { DropdownMenu } from 'bits-ui';
	import type { Snippet } from 'svelte';
	import { quintOut } from 'svelte/easing';
	import { scale } from 'svelte/transition';

	const {
		children,
		items,
		alt = false,
		...props
	}: { children: Snippet; items: Snippet; alt?: boolean } & DropdownMenu.TriggerProps = $props();
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger {...props}>
		{@render children()}
	</DropdownMenu.Trigger>
	<DropdownMenu.Portal>
		<DropdownMenu.Content sideOffset={12} collisionPadding={12} forceMount>
			{#snippet child({ wrapperProps, props, open })}
				{#if open}
					<div {...wrapperProps}>
						<div
							{...props}
							class={[
								'flex origin-[var(--bits-dropdown-menu-content-transform-origin)] flex-col gap-1 overflow-hidden rounded-md py-2 shadow/20 outline-0',
								!alt && 'bg-secondary-400 w-48 text-sm',
								alt && 'bg-secondary-300 w-42 text-xs'
							]}
							in:scale={{ easing: quintOut, duration: 100, start: 0.85, opacity: 0.75 }}
						>
							{@render items()}
						</div>
					</div>
				{/if}
			{/snippet}
		</DropdownMenu.Content>
	</DropdownMenu.Portal>
</DropdownMenu.Root>
