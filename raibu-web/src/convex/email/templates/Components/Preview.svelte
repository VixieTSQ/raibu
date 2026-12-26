<script lang="ts">
	import type { Snippet } from 'svelte';

	const { children }: { children?: Snippet } = $props();
</script>

<div
	style="display:none;font-size:1px;color:#ffffff;line-height:1px;max-height:0px;max-width:0px;opacity:0;overflow:hidden;"
	id="__raibu-preview-text"
>
	{@render children?.()}{#each { length: 200 }}
		&#8199;&#847;{/each}{#each { length: 200 }}&shy;{/each}&nbsp;
</div>
