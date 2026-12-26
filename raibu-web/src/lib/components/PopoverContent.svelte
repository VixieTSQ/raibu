<script lang="ts">
	import { Popover, type WithoutChildrenOrChild } from 'bits-ui';
	import type { Snippet } from 'svelte';
	import { quintOut } from 'svelte/easing';
	import { scale } from 'svelte/transition';

	let { children, ...rest }: { children?: Snippet } & WithoutChildrenOrChild<Popover.ContentProps> =
		$props();
</script>

<Popover.Portal>
	<Popover.Content side="top" sideOffset={8} {...rest} forceMount>
		{#snippet child({ wrapperProps, props, open })}
			{#if open}
				<div {...wrapperProps}>
					<div
						{...props}
						class={[
							'origin-[var(--bits-popover-content-transform-origin)] rounded-md bg-[var(--popover-color)] p-2 shadow-neutral-900/30 outline-0 [--popover-color:var(--color-secondary-400)]',
							rest.class
						]}
						in:scale={{ easing: quintOut, duration: 100, start: 0.85, opacity: 0.75 }}
					>
						<Popover.Arrow
							class="leading-loose text-[var(--popover-color)] shadow-neutral-900/30"
							height={8}
							width={14}
						/>

						{@render children?.()}
					</div>
				</div>
			{/if}
		{/snippet}
	</Popover.Content>
</Popover.Portal>
