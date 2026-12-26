<script lang="ts">
	/* eslint-disable svelte/require-each-key */

	import { slide } from 'svelte/transition';
	import { quintOut } from 'svelte/easing';
	import Icon from '../Icon.svelte';
	import type { SvelteHTMLElements } from 'svelte/elements';

	const {
		errors,
		type = 'first',
		...rest
	}: { errors: string[]; type?: 'all' | 'first' } & SvelteHTMLElements['div'] = $props();
</script>

{#if errors.length !== 0}
	<div
		{...rest}
		class="text-primary-300 text-xs {rest.class}"
		transition:slide={{ duration: 300, easing: quintOut }}
	>
		<Icon class="fa-solid fa-circle-exclamation" label="Error:" />
		{#if type === 'all'}
			<ul class="inline">
				{#each errors as error}
					<li class="inline">{error}</li>
					<br />
				{/each}
			</ul>
		{:else}
			<span>{errors[0]}</span>
		{/if}
	</div>
{/if}
