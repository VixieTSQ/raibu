<script lang="ts">
	import { api } from '../../../convex/_generated/api';
	import { useConvexClient } from 'convex-svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import Stream from './Stream.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import { backOut, quintOut } from 'svelte/easing';
	import { fade, scale, slide } from 'svelte/transition';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import { getNewStreamName } from '$lib/streams';
	import type { Stream as StreamType } from '../../../convex/user/stream';
	import type { Server } from '../../../convex/servers';
	import { useStableQuery } from '$lib/convexClient';

	const session = definedSessionContext.get();
	const convexClient = useConvexClient();

	const toast = toasterContext.get();

	let {
		initialServers,
		initialStreams
	}: {
		initialStreams: StreamType[];
		initialServers: Server[];
	} = $props();

	const subscription = $derived(session.user.customer?.subscription ?? null);

	const streams = useStableQuery(
		api.user.stream.index.getStreams,
		() => ({ sessionToken: session.token }),
		initialStreams
	);

	const servers = useStableQuery(api.servers.index.getServers, {}, initialServers);

	let isCreateStreamLoading = $state(false);
	const createStream = () => {
		if (isCreateStreamLoading) return;
		isCreateStreamLoading = true;

		convexClient
			.mutation(api.user.stream.index.createStream, { sessionToken: session.token })
			.catch(() => toast.error('An unexpected error occurred', {}))
			.finally(() => (isCreateStreamLoading = false));
	};
</script>

<section class="bg-secondary-400 max-w-5xl rounded p-4">
	<hgroup class="mb-4 flex items-center gap-4">
		<h4 class="text-lg font-semibold leading-none">My Streams</h4>
		<p
			class="bg-neutral-100/8 rounded p-1.5 px-2.5 text-xs font-bold leading-none text-neutral-100/75"
		>
			{#if subscription === null}
				Unsubscribed
			{:else}
				Max {streams.current.length} of {subscription.plan.maxConcurrentStreams}
			{/if}
		</p>
	</hgroup>

	<ul
		class="auto-rows-1fr grid-cols-[repeat(auto-fill,minmax(min-content,24rem)))] grid auto-rows-fr gap-5 p-2"
	>
		{#each streams.current as stream (stream._id)}
			<li>
				<Stream {stream} servers={servers.current} disabled={subscription === null} />
			</li>
		{/each}

		{#if subscription !== null && streams.current.length < subscription.plan.maxConcurrentStreams}
			<li class="grid grid-cols-1 grid-rows-1">
				{#if isCreateStreamLoading}
					<section
						class="flex-center relative col-start-1 row-start-1 aspect-video size-full rounded-lg bg-neutral-800"
						in:scale={{ easing: backOut, duration: 200 }}
					>
						<h4
							class="absolute inset-x-0 top-0 mr-3.5 flex h-14 items-center truncate p-4 text-lg leading-none tracking-tight"
						>
							{getNewStreamName(streams.current)}
						</h4>

						<Icon class="fa-solid fa-circle-notch animate-spin text-2xl" label="Loading" />
					</section>
				{:else}
					<button
						class="flex-center inset-shadow-sm/25 inset-shadow-transparent active:inset-shadow-neutral-900 col-start-1 row-start-1 aspect-video size-full gap-4 rounded-lg bg-neutral-100/5 text-neutral-100/75 shadow outline-0 transition hover:bg-neutral-100/10 focus-visible:bg-neutral-100/10 active:shadow-transparent"
						transition:fade={{ easing: quintOut, duration: 400 }}
						onclick={createStream}
					>
						<Icon class="fa-solid fa-plus w-5 text-xl" />
						<span class="text-0.5sm font-medium">Add stream</span>
					</button>
				{/if}
			</li>
		{/if}
	</ul>

	<div class="flex-center text-center text-xs text-neutral-100/75">
		<div class="grid grid-cols-1 grid-rows-1">
			{#if subscription === null}
				<p
					class="col-start-1 row-start-1 mt-3 max-w-md"
					transition:slide={{ duration: 150, easing: quintOut }}
				>
					<Icon class="fa-solid fa-info-circle" />
					You are currently unsubscribed.
					<a href="/user/checkout" class="link">Checkout</a>
					to be able to create and use your streams.
				</p>
			{:else if streams.current.length >= subscription.plan.maxConcurrentStreams}
				<p
					class="col-start-1 row-start-1 mt-3 max-w-md"
					transition:slide={{ duration: 150, easing: quintOut }}
				>
					<Icon class="fa-solid fa-info-circle" />
					You already have the maximum number of streams your subscription plan allows. Delete one or
					<a href="/user/billing" class="link">upgrade your plan</a>
					to add more.
				</p>
			{/if}
		</div>
	</div>
</section>
