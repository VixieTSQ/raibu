<script lang="ts">
	import type { Attachment } from 'svelte/attachments';
	import DesktopPlayerControls from './DesktopPlayerControls.svelte';
	import Hls from 'hls.js';
	import MobilePlayerControls from './MobilePlayerControls.svelte';
	import { api } from '../../../../convex/_generated/api';
	import { tick } from 'svelte';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { useConvexClient } from 'convex-svelte';
	import AlertDialog from '$lib/components/dialog/AlertDialog.svelte';
	import { getHlsMasterPlaybackUrl } from '../urls';
	import type { Stream } from '../../../../convex/user/stream';
	import type { Server } from '../../../../convex/servers';
	import { MediaQuery } from 'svelte/reactivity';

	const isSupported = Hls.isSupported();

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	const {
		stream,
		servers
	}: { stream: Stream & { current: Record<any, unknown> }; servers: Server[] } = $props();

	let isLoading = $state(true);
	let error: undefined | string = $state(isSupported ? undefined : 'Browser unsupported');

	const onAttach: Attachment<HTMLVideoElement> = (node) => {
		const hls = new Hls({
			debug: true
		});

		hls.loadSource(
			// `http://${servers.find((server) => server._id === stream.current.server)!.domain}/${stream.publicStreamKey}/audio.m3u8`
			getHlsMasterPlaybackUrl(
				servers.find((server) => server._id === stream.current.server)!.domain,
				stream
			)
		);
		hls.attachMedia(node);

		hls.on(Hls.Events.ERROR, (_, err) => {
			if (err.fatal) {
				console.warn('Got error while playing stream: ', err);

				error = 'Encountered an unexpected error';
			}
		});

		const abort = new AbortController();
		const addLoadingUpdateEvent = (type: keyof HTMLVideoElementEventMap, setTo: boolean) => {
			node.addEventListener(type, () => (isLoading = setTo), {
				signal: abort.signal
			});
		};

		addLoadingUpdateEvent('waiting', true);
		addLoadingUpdateEvent('stalled', true);
		addLoadingUpdateEvent('loadstart', true);

		addLoadingUpdateEvent('canplay', false);
		addLoadingUpdateEvent('canplaythrough', false);
		addLoadingUpdateEvent('playing', false);
		addLoadingUpdateEvent('loadeddata', false);

		return () => {
			abort.abort();

			hls.destroy();
		};
	};

	let volume = $state(1);
	let muted = $state(true);

	let isForceStopStreamAlertOpen = $state(false);

	let isMobile = new MediaQuery('pointer: coarse', false);
</script>

<div class="flex-center relative isolate size-full overflow-hidden bg-neutral-800">
	<div class="absolute inset-0 z-10">
		{#if isMobile.current}
			<MobilePlayerControls
				bind:volume
				bind:muted
				isLoading={isLoading && error === undefined}
				onForceStop={() => (isForceStopStreamAlertOpen = true)}
			/>
		{:else}
			<div
				class="absolute inset-0 -inset-x-16 -z-10 shadow-[inset_0px_32px_42px_0px,inset_0px_-32px_42px_0px] shadow-neutral-900/50"
			></div>

			<DesktopPlayerControls
				bind:volume
				bind:muted
				isLoading={isLoading && error === undefined}
				onForceStop={() => (isForceStopStreamAlertOpen = true)}
			/>
		{/if}
	</div>

	{#if error !== undefined}
		<button
			class="not-disabled:cursor-pointer z-20 rounded-md bg-neutral-100/5 p-2 px-4 text-sm font-semibold tracking-tight text-neutral-100/85"
			onclick={() => {
				error = undefined;
			}}
			disabled={!isSupported}
		>
			{error.endsWith('.') ? error : error + '.'}
			{#if isSupported}
				Retry?
			{/if}
		</button>
	{:else if stream.current.isReady}
		<video {@attach onAttach} class="size-full object-contain" bind:volume bind:muted autoplay>
			<track kind="captions" />
		</video>
	{/if}
</div>

<AlertDialog
	title="Force Stop Stream"
	description="This will forcibly unpublish this stream. Are you sure?"
	bind:open={isForceStopStreamAlertOpen}
	confirm={async () => {
		await convexClient
			.mutation(api.user.stream.index.forceStopStream, {
				sessionToken: session.token,
				streamId: stream._id
			})
			.then(() => {
				toast.success('Stream ended', {});

				return tick();
			})
			.catch((err) => {
				console.warn(err);

				toast.error('An unexpected error occurred', {});
			});
	}}
/>
