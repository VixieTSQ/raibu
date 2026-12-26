<script lang="ts">
	import type { HTMLButtonAttributes } from 'svelte/elements';
	import Icon from '../Icon.svelte';
	import type { Snippet } from 'svelte';

	const {
		isLoading,
		children,
		class: classes,
		...rest
	}: { isLoading: boolean; children?: Snippet } & HTMLButtonAttributes = $props();
</script>

<button {...rest} class={classes ?? 'button w-full text-lg'}>
	{#if isLoading}
		<Icon class="fa-solid fa-circle-notch animate-spin" label="Loading" />
	{:else}
		{@render children?.()}
	{/if}
</button>
