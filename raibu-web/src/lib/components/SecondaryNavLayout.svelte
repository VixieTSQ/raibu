<script lang="ts">
	import { page } from '$app/state';
	import type { Snippet } from 'svelte';
	import { crossfade } from 'svelte/transition';
	import Icon from './Icon.svelte';

	let {
		children,
		layout
	}: { children: Snippet; layout: { title: string; pages: { name: string; path: string }[] } } =
		$props();

	export const [sendIndicator, receiveIndicator] = crossfade({
		duration: (d) => Math.sqrt(d * 200)
	});

	const componentId = $props.id();
</script>

<div class="flex grow" aria-labelledby="parent-page-title-${componentId}">
	<div class="bg-secondary-400/25 w-56 max-sm:hidden">
		<nav class="sticky top-0 w-full p-6 px-8" aria-labelledby="secondary-nav-title-${componentId}">
			<h2 class="mb-4 text-2xl" id="parent-page-title-${componentId}">{layout.title}</h2>
			<h3 class="sr-only" id="secondary-nav-title-${componentId}">
				{layout.title} Page Navigation
			</h3>

			<ul class="flex flex-col gap-4 pl-4">
				{#each layout.pages as subPage (subPage.path)}
					{@const isSelected = page.url.pathname === subPage.path}

					<li class="relative">
						<div class="flex-center absolute -left-4">
							{#if isSelected}
								<div in:receiveIndicator={{ key: '' }} out:sendIndicator={{ key: '' }}>
									<Icon class="fa-solid fa-caret-right" label="Selected: " />
								</div>
							{/if}
						</div>
						<a
							href={subPage.path}
							class={[
								'transition-colors',
								!isSelected && 'link text-neutral-100/50',
								isSelected && 'text-neutral-200'
							]}
						>
							{subPage.name}
						</a>
					</li>
				{/each}
			</ul>
		</nav>
	</div>
	<main aria-labelledby="sub-page-title-${componentId}" class="min-w-0 grow p-8 max-sm:px-4">
		<h3 id="sub-page-title-${componentId}" class="mb-4 text-xl font-semibold text-neutral-100/75">
			{layout.pages.find(({ path }) => page.url.pathname === path)?.name}
		</h3>

		<div class="p-2">
			{@render children()}
		</div>
	</main>
</div>
