<script lang="ts">
	import { api } from '../../../convex/_generated/api';

	import CopyTextInput from './CopyTextInput.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import Select from '$lib/components/form/Select.svelte';
	import { unreachable } from '$lib/utils';
	import { useConvexClient } from 'convex-svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import { getHlsMasterPlaybackUrl, getRtmpPlaybackUrl, getRtspPlaybackUrl } from './urls';
	import type { Stream } from '../../../convex/user/stream';
	import type { Server } from '../../../convex/servers';
	import AlertDialog from '$lib/components/dialog/AlertDialog.svelte';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	let {
		server,
		stream
	}: {
		stream: Stream;
		server: Server;
	} = $props();

	let loadingReroll = $state(false);
	let isRerollActiveStreamAlertOpen = $state(false);

	const reroll = async () => {
		if (loadingReroll) return;
		loadingReroll = true;

		return convexClient
			.mutation(api.user.stream.index.patchStream, {
				sessionToken: session.token,
				streamId: stream._id,
				rerollPublicKey: true
			})
			.then(() => {
				toast.success('Rerolled stream key!', {});
			})
			.catch((err) => {
				console.warn(err);

				toast.error('Encountered an unexpected error while rerolling stream key', {});
			})
			.finally(() => {
				loadingReroll = false;
			});
	};

	let currentPlayProtocol: 'RTMP' | 'RTSP' | 'HLS' = $state('HLS');
</script>

<Select
	label="Choose a protocol"
	bind:value={currentPlayProtocol}
	items={[
		{ value: 'HLS', label: 'HLS' },
		{ value: 'RTSP', label: 'RTSP' },
		{ value: 'RTMP', label: 'RTMP' }
	] as const}
	alt
	class="-mb-2"
></Select>

{#if currentPlayProtocol === 'HLS'}
	<CopyTextInput
		label="Stream from"
		value={getHlsMasterPlaybackUrl(server.domain, stream)}
		class="mb-1"
	/>
	{@render reroller()}
{:else if currentPlayProtocol === 'RTSP'}
	<CopyTextInput label="Stream from" value={getRtspPlaybackUrl(server.domain)} class="mb-4" />

	<CopyTextInput label="With stream key" value={stream.publicStreamKey} class="mb-1" />
	{@render reroller()}
{:else if currentPlayProtocol === 'RTMP'}
	<!-- TODO: Wah? -->
	<CopyTextInput label="Stream from" value={getRtmpPlaybackUrl(server.domain)} class="mb-4" />

	<CopyTextInput label="With stream key" value={stream.publicStreamKey} class="mb-1" />
	{@render reroller()}
{:else}
	{@const _ = unreachable(currentPlayProtocol)}
{/if}

{#snippet reroller()}
	<small>
		<button
			onclick={() => {
				if (stream.current === null) {
					void reroll();
				} else {
					isRerollActiveStreamAlertOpen = true;
				}
			}}
			class={[
				'flex-center gap-2 font-medium tracking-tight text-neutral-100/75 hover:text-neutral-200',
				loadingReroll && 'text-neutral-200'
			]}
		>
			{#if loadingReroll}
				<Icon class="fa-solid fa-circle-notch animate-spin" />
			{:else}
				<Icon class="fa-solid fa-arrow-rotate-right" />
			{/if}

			<span>Reroll your public stream key</span>
		</button>
	</small>
{/snippet}

<AlertDialog
	title="Reroll Public Stream Key"
	description="You are about to generate a new public stream key for this stream while it's currently online. This will forcibly unpublish the stream. Are you sure?"
	bind:open={isRerollActiveStreamAlertOpen}
	confirm={reroll}
/>
