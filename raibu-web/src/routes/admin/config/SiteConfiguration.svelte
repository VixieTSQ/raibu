<script lang="ts">
	import { slide } from 'svelte/transition';
	import type { PageData } from '../$types';
	import ConfigOption from './ConfigOption.svelte';
	import { quintOut } from 'svelte/easing';
	import { api } from '../../../convex/_generated/api';
	import { assert } from '$lib/utils';
	import { useStableQuery } from '$lib/convexClient';

	let { siteConfig }: { siteConfig: PageData['siteConfig'] } = $props();

	const topAlertMessage = useStableQuery(
		api.siteConfig.index.topAlertMessage,
		{},
		siteConfig.topAlertMessage
	);

	const signupDisabledMessage = useStableQuery(
		api.siteConfig.index.signupDisabledMessage,
		{},
		siteConfig.signupDisabledMessage
	);
</script>

<ul class="flex flex-col gap-4">
	<ConfigOption
		optionSetter={api.siteConfig.index.setTopAlertMessage}
		optimisticUpdate={(localStore, { value }) => {
			const current = localStore.getQuery(api.siteConfig.index.topAlertMessage, {});
			assert(current !== undefined);

			localStore.setQuery(
				api.siteConfig.index.topAlertMessage,
				{},
				{
					option:
						value === null || current.option === null
							? null
							: {
									...current.option,
									message: value
								}
				}
			);
		}}
		value={topAlertMessage.current.option?.message ?? ''}
		disabled={topAlertMessage.current.option === null}
		label="Top Alert"
		description="Display a top alert on all pages"
		inputLabel="Alert"
		inputInfo="Hint: you can use markdown style links"
	>
		{#snippet preview({ value })}
			<div class="relative flex aspect-video w-full flex-col items-center overflow-hidden rounded">
				{#if topAlertMessage.current.option !== null}
					<div
						class="bg-primary-500 absolute inset-x-0 top-0 flex h-6 max-w-full items-center justify-between gap-8 px-2 text-[0.55rem]"
						transition:slide={{ duration: 300, easing: quintOut }}
					>
						<p class="truncate text-clip">
							<span class="bg-primary-300 text-transparent">
								{'█'.repeat(value.length)}
							</span>
						</p>
						<i class="fa-solid fa-xmark"></i>
					</div>
				{/if}

				<div class="border-secondary-300 absolute inset-0 rounded border-2"></div>
				<div class="absolute inset-0 rounded border-2 border-neutral-100/10"></div>

				<div class="mb-2 h-10 w-full bg-neutral-800"></div>
				<div class="flex h-1/2 w-2/3 gap-2">
					<div class="h-full grow rounded bg-neutral-100/10"></div>
					<div>
						<div class="mb-2 size-8 rounded bg-neutral-100/10"></div>
						<div class="size-8 rounded bg-neutral-100/10"></div>
					</div>
				</div>
			</div>
		{/snippet}
	</ConfigOption>

	<ConfigOption
		optionSetter={api.siteConfig.index.setSignupDisabledMessage}
		optimisticUpdate={(localStore, { value }) => {
			const current = localStore.getQuery(api.siteConfig.index.signupDisabledMessage, {});
			assert(current !== undefined);

			localStore.setQuery(
				api.siteConfig.index.signupDisabledMessage,
				{},
				{
					option:
						value === null || current.option === null
							? null
							: {
									...current.option,
									message: value
								}
				}
			);
		}}
		value={signupDisabledMessage.current.option?.message ?? ''}
		disabled={signupDisabledMessage.current.option === null}
		label="Disable Sign Up"
		description="Disallow any new sign ups with a message"
		inputLabel="Message"
	>
		{#snippet preview({ value })}
			<div class="relative aspect-video w-full overflow-hidden rounded">
				<div class="border-secondary-300 absolute inset-0 rounded border-2"></div>
				<div class="absolute inset-0 rounded border-2 border-neutral-100/10"></div>

				<div class="max-w-18 leading-0 size-full bg-neutral-100/10 p-2">
					<div class="mb-2">
						<div class="mb-1 h-1 w-1/2 bg-neutral-100/10"></div>
						<div class="h-3 w-full rounded-sm bg-neutral-100/10"></div>
					</div>
					<div class="mb-2">
						<div class="mb-1 h-1 w-2/3 bg-neutral-100/10"></div>
						<div class="h-3 w-full rounded-sm bg-neutral-100/10"></div>
					</div>
					<div class="mb-1 flex w-full justify-center">
						<div class="h-2 w-2/3 rounded-sm bg-neutral-100/10"></div>
					</div>
					<span class="bg-primary-300 leading-0 break-words text-[0.25rem] text-transparent">
						{'█'.repeat(Math.min(value.length, 33))}
					</span>
				</div>
			</div>
		{/snippet}
	</ConfigOption>
</ul>
