<script lang="ts">
	import { quintOut } from 'svelte/easing';
	import type { SvelteHTMLElements } from 'svelte/elements';
	import { fade } from 'svelte/transition';

	const {
		classes = '',
		open,
		...props
	}: { classes?: string; open: boolean } & SvelteHTMLElements['div'] = $props();
</script>

{#if open}
	<div
		{...props}
		class={['fixed inset-0 bg-neutral-800/50', classes]}
		transition:fade={{
			duration: 150,
			easing: quintOut
		}}
	></div>
{/if}
