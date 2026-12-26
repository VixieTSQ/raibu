<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import { api } from '../../../convex/_generated/api';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { useQuery } from 'convex-svelte';
	import Stream from '../streams/Stream.svelte';
	import { fade, slide } from 'svelte/transition';
	import { quintOut } from 'svelte/easing';

	const session = definedSessionContext.get();

	const streams = useQuery(
		api.user.stream.index.getStreams,
		() => ({ sessionToken: session.token }),
		{ keepPreviousData: true }
	);

	const servers = useQuery(api.servers.index.getServers, {}, { keepPreviousData: true });
</script>

<section class="bg-secondary-400 w-full max-w-5xl rounded">
	<div class="flex h-16 items-center border-b border-neutral-100/10 p-4 px-6">
		<h4 class="flex items-center justify-start gap-4 whitespace-nowrap">
			<Icon class="fa-solid fa-video" />
			Online Streams
		</h4>
	</div>

	<div class="grid grid-cols-1 grid-rows-1">
		{#if streams.data === undefined || servers.data === undefined}
			<span class="sr-only">Loading</span>

			<ul
				class="auto-rows-1fr grid-cols-[repeat(auto-fill,minmax(min-content,24rem)))] col-start-1 row-start-1 grid auto-rows-fr gap-5 p-6 pb-9"
				aria-hidden="true"
				transition:slide={{ easing: quintOut, duration: 400 }}
			>
				{#each { length: 2 }}
					<li class="aspect-video size-full animate-pulse rounded-lg bg-neutral-100/10 shadow"></li>
				{/each}
			</ul>
		{:else}
			{@const activeStreams = streams.data.filter((stream) => stream.current !== null)}

			<div
				class="col-start-1 row-start-1 flex flex-col gap-3 p-6"
				transition:fade={{ easing: quintOut, duration: 400 }}
			>
				{#if activeStreams.length !== 0}
					<ul
						class="auto-rows-1fr grid-cols-[repeat(auto-fill,minmax(min-content,24rem)))] grid auto-rows-fr gap-5"
					>
						{#each activeStreams as stream (stream._id)}
							<li>
								<Stream
									{stream}
									servers={servers.data!}
									disabled={session.user.customer === null ||
										session.user.customer.subscription === null}
								/>
							</li>
						{/each}
					</ul>
				{/if}

				<div class="flex-center text-center text-xs text-neutral-100/75">
					<div class="grid grid-cols-1 grid-rows-1">
						{#if session.user.customer === null || session.user.customer.subscription === null}
							<p
								class="col-start-1 row-start-1 max-w-md"
								transition:slide={{ duration: 150, easing: quintOut }}
							>
								<Icon class="fa-solid fa-info-circle" />
								You aren't subscribed yet.
								<a href="/user/checkout" class="link">Let's change that!</a>
							</p>
						{:else if activeStreams.length === 0}
							<p
								class="col-start-1 row-start-1 max-w-md"
								transition:slide={{ duration: 150, easing: quintOut }}
							>
								<Icon class="fa-solid fa-info-circle" />
								No streams currently active.
								<a href="/user/streams" class="link">Let's change that!</a>
							</p>
						{/if}
					</div>
				</div>
			</div>
		{/if}
	</div>
</section>
