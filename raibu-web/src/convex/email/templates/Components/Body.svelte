<script lang="ts">
	/* eslint-disable svelte/no-raw-special-elements */

	import type { Snippet } from 'svelte';

	const { children }: { children?: Snippet } = $props();

	const bodyProps = {
		'xml:lang': 'en'
	} as any;
</script>

<body style="word-spacing:normal;" {...bodyProps}>
	<div style="">
		{@render children?.()}
	</div>
</body>
