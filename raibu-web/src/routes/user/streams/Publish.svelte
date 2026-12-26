<script lang="ts">
	import { api } from '../../../convex/_generated/api';
	import CopyTextInput from './CopyTextInput.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import { useConvexClient } from 'convex-svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import type { Stream } from '../../../convex/user/stream';
	import type { Server } from '../../../convex/servers';
	import { getRtmpPublishUrl } from './urls';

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

	const reroll = () => {
		if (loadingReroll) return;
		loadingReroll = true;

		convexClient
			.mutation(api.user.stream.index.patchStream, {
				sessionToken: session.token,
				streamId: stream._id,
				rerollPrivateKey: true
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
</script>

<CopyTextInput label="Stream to" value={getRtmpPublishUrl(server.domain)} class="mb-4" />

<div>
	<CopyTextInput
		label="With stream key"
		value={'•'.repeat(25)}
		toCopy={stream.privateStreamKey}
		class="mb-1"
	/>
	<small>
		<button
			onclick={reroll}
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

			<span>Reroll your private stream key</span>
		</button>
	</small>
</div>
