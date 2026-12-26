<script lang="ts">
	import type { FunctionReturnType } from 'convex/server';
	import { api } from '../../../convex/_generated/api';
	import ApiKey from './ApiKey.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import DropdownItem from '$lib/components/dropdown/DropdownItem.svelte';
	import Dropdown from '$lib/components/dropdown/Dropdown.svelte';
	import DropdownSeparator from '$lib/components/dropdown/DropdownSeparator.svelte';
	import AlertDialog from '$lib/components/dialog/AlertDialog.svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import { knownApiKeysContext } from './+page.svelte';
	import { useConvexClient } from 'convex-svelte';
	import { tick } from 'svelte';
	import ServerEditor from './ServerEditor.svelte';
	import type { Server } from '../../../convex/servers';

	const convexClient = useConvexClient();
	const knownApiKeys = knownApiKeysContext.get();
	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	const { server }: { server: Server } = $props();

	let isLoading = $state(false);
	let isDeleteServerAlertOpen = $state(false);
	let isEditing = $state(false);
</script>

<section class="bg-secondary-400 relative isolate size-full rounded-lg p-4">
	{#if isLoading}
		<div class="flex-center absolute inset-0 z-10 bg-neutral-900/40">
			<Icon class="fa-solid fa-circle-notch animate-spin" label="Saving" />
		</div>
	{/if}

	<Dropdown class="absolute right-5 top-4">
		<Icon class="fa-solid fa-ellipsis-vertical" label="Server options" />

		{#snippet items()}
			<DropdownItem onSelect={() => (isEditing = true)}>
				<Icon class="fa-solid fa-pen-to-square flex-center! w-4" />
				Edit
			</DropdownItem>

			<DropdownSeparator />

			<DropdownItem onSelect={() => (isDeleteServerAlertOpen = true)}>
				<Icon class="fa-solid fa-trash flex-center! w-4" />
				Delete
			</DropdownItem>
		{/snippet}
	</Dropdown>

	{#if isEditing}
		<div class="mb-5">
			<ServerEditor
				bind:isLoading
				initial={{
					domain: server.domain,
					locationName: server.locationName,
					latitude: Number(server.latitude).toFixed(4),
					longitude: Number(server.longitude).toFixed(4)
				}}
				onSave={async (data) => {
					const result = await convexClient.mutation(api.servers.index.patchServer, {
						sessionToken: session.token,
						serverId: server._id,
						...data
					});

					if (result === null) {
						isEditing = false;
						isLoading = false;
					} else {
						return result;
					}
				}}
				onCancel={async () => {
					isEditing = false;
				}}
			/>
		</div>
	{:else}
		<hgroup class="mb-5 mr-4">
			<h4 class="-mt-1 mb-1 truncate text-xl font-medium tracking-tight">{server.domain}</h4>
			<p class="flex gap-2 whitespace-nowrap text-xs text-neutral-100/75">
				<span class="min-w-0 shrink truncate">{server.locationName}</span>
				<span class="inline-block w-3 shrink-0 text-center">•</span>
				<span class="min-w-0 shrink-0">{Number(server.latitude).toFixed(4)}°,</span>
				<span class="min-w-0 shrink-0">{Number(server.longitude).toFixed(4)}°</span>
			</p>
		</hgroup>
	{/if}

	<ApiKey serverId={server._id} />
</section>

<AlertDialog
	title="Delete Server"
	description="You are about to delete the server with the domain {server.domain}. This will instantly revoke API access which could cause service disruptions if you don't know what you're doing. Are you sure?"
	bind:open={isDeleteServerAlertOpen}
	confirm={async () => {
		await convexClient
			.mutation(api.servers.index.deleteServer, {
				sessionToken: session.token,
				serverId: server._id
			})
			.then(() => {
				knownApiKeys.delete(server._id);
				toast.success('Deleted!', {});

				return tick();
			})
			.catch((err) => {
				console.warn(err);

				toast.error('An unexpected error occurred', {});
			});
	}}
/>
