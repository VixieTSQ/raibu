<script lang="ts">
	import type { PageData } from './$types';
	import SiteConfiguration from './config/SiteConfiguration.svelte';

	let { data }: { data: PageData } = $props();
</script>

<section class="bg-secondary-400 max-w-4xl gap-4 rounded p-6 shadow-lg/20">
	<hgroup class="mb-6">
		<h3 class="mb-1 border-b-0 text-3xl font-bold tracking-tight">Site Settings</h3>
		<small class="text-neutral-100/50">
			Here you can change various configuration options for the site as a whole
		</small>
	</hgroup>

	<SiteConfiguration siteConfig={data.siteConfig} />
</section>
