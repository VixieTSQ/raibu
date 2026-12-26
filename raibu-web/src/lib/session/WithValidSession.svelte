<script lang="ts">
	import type { Snippet } from 'svelte';
	import { definedSessionContext } from './session.svelte';
	import { goto } from '$app/navigation';

	const session = definedSessionContext.get();

	$effect(() => {
		if (!session.user.attributes.isEmailVerified) {
			void goto('/', {
				invalidateAll: true
			});
		}
	});

	const { children }: { children?: Snippet } = $props();
</script>

{@render children?.()}
