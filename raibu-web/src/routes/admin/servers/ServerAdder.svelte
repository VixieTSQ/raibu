<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import ApiKey from './ApiKey.svelte';
	import { useConvexClient } from 'convex-svelte';
	import { api } from '../../../convex/_generated/api';
	import { fade, scale } from 'svelte/transition';
	import { backOut, quintOut } from 'svelte/easing';
	import { knownApiKeysContext } from './+page.svelte';
	import ServerEditor from './ServerEditor.svelte';

	const knownApiKeys = knownApiKeysContext.get();

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	let isLoading = $state(false);
	let isCreating = $state(false);
</script>

<section class="min-h-47.5 grid size-full grid-cols-1 grid-rows-1">
	{#key undefined}
		{#if isCreating}
			<div
				class="bg-secondary-400 relative isolate col-start-1 row-start-1 size-full overflow-hidden rounded-lg p-4"
				in:scale={{ easing: backOut, duration: 200 }}
			>
				{#if isLoading}
					<div class="flex-center absolute inset-0 z-10 bg-neutral-900/40">
						<Icon class="fa-solid fa-circle-notch animate-spin" label="Saving" />
					</div>
				{/if}

				<div class="mb-5">
					<ServerEditor
						bind:isLoading
						initial={{
							domain: 'example.com',
							locationName: 'Location Name',
							latitude: '0.0',
							longitude: '0.0'
						}}
						onSave={async (data) => {
							const result = await convexClient.mutation(api.servers.index.createServer, {
								sessionToken: session.token,
								...data
							});

							if ('success' in result) {
								knownApiKeys.set(result.success.serverId, result.success.key);

								isCreating = false;
							} else {
								return result;
							}
						}}
						onCancel={async () => {
							isCreating = false;
						}}
					/>
				</div>

				<ApiKey serverId={undefined} />
			</div>
		{:else}
			<button
				class="flex-center inset-shadow-sm/25 inset-shadow-transparent active:inset-shadow-neutral-900 col-start-1 row-start-1 size-full gap-4 rounded-lg bg-neutral-100/5 text-neutral-100/75 shadow outline-0 transition hover:bg-neutral-100/10 focus-visible:bg-neutral-100/10 active:shadow-transparent"
				onclick={() => (isCreating = true)}
				transition:fade={{ easing: quintOut, duration: 400 }}
			>
				<Icon class="fa-solid fa-plus w-5 text-xl" />
				<span class="text-sm font-medium">Add server</span>
			</button>
		{/if}
	{/key}
</section>
