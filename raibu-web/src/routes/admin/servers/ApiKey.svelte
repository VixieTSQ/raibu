<script lang="ts">
	import HoverInfo from '$lib/components/form/HoverInfo.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import { useConvexClient } from 'convex-svelte';
	import { knownApiKeysContext } from './+page.svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { api } from '../../../convex/_generated/api';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import type { Id } from '../../../convex/_generated/dataModel';

	const convexClient = useConvexClient();
	const knownApiKeys = knownApiKeysContext.get();
	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	const { serverId }: { serverId: Id<'servers'> | undefined } = $props();

	const componentId = $props.id();

	let apiKey: string | undefined = $derived(
		serverId === undefined ? undefined : knownApiKeys.get(serverId)
	);

	let isLoading = $state();
	const reroll = () => {
		if (isLoading || serverId === undefined) return;

		isLoading = true;

		convexClient
			.mutation(api.servers.index.rerollServerApiKey, {
				serverId,
				sessionToken: session.token
			})
			.then((result) => {
				knownApiKeys.set(serverId, result);

				toast.success(
					'Rerolled API Key! This key will only be visible until you refresh or navigate away.',
					{}
				);
			})
			.catch((err) => {
				console.warn(err);

				toast.error('An unexpected error occurred', {});
			})
			.finally(() => (isLoading = false));
	};
</script>

<section class="bg-secondary-300 relative overflow-hidden rounded-lg p-4 shadow-sm">
	{#if serverId === undefined}
		<div class="flex-center bg-neutral-900/43 absolute inset-0"></div>
	{/if}

	<div aria-hidden={serverId === undefined} inert={serverId === undefined}>
		<div class="text-0.5sm -mt-1 mb-2 font-bold text-neutral-100/75">
			<label for={`api-key-${componentId}`}>API Key</label>
			<HoverInfo
				info="The key can only be viewed once after creation. You can reroll the key to view it again."
				contentClasses="max-w-56"
			/>
		</div>

		<div class="input bg-secondary-200 p-0! pr-3! outline-0! flex w-full items-center">
			<input
				type="text"
				class={[
					'outline-0! grow appearance-none p-2 px-3 placeholder:text-neutral-200',
					apiKey === undefined && 'pointer-events-none'
				]}
				readonly
				placeholder={serverId === undefined ? '' : '•'.repeat(25)}
				value={apiKey ?? ''}
				onfocus={(event) => {
					event.currentTarget.select();
				}}
				id={`api-key-${componentId}`}
			/>

			<button
				class="flex-center focus-visible:text-primary-300 hover:text-primary-300 text-base outline-0"
				onclick={reroll}
			>
				{#if isLoading}
					<Icon class="fa-solid fa-circle-notch animate-spin" label="Loading" />
				{:else}
					<Icon class="fa-solid fa-arrow-rotate-right" label="Reroll key" />
				{/if}
			</button>
		</div>
	</div>
</section>
