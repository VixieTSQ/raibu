<script lang="ts">
	import { api } from '../../../convex/_generated/api';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { useConvexClient } from 'convex-svelte';
	import { page } from '$app/state';
	import StandardDialogOverlay from '$lib/components/dialog/StandardDialogOverlay.svelte';
	import { quintOut } from 'svelte/easing';
	import { fade } from 'svelte/transition';
	import { goto } from '$app/navigation';
	import { Dialog, Tabs } from 'bits-ui';
	import Icon from '$lib/components/Icon.svelte';
	import Player from './player/Player.svelte';
	import Select from '$lib/components/form/Select.svelte';
	import PlayerPreview from './player/PlayerPreview.svelte';
	import Publish from './Publish.svelte';
	import Play from './Play.svelte';
	import { tick } from 'svelte';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import AlertDialog from '$lib/components/dialog/AlertDialog.svelte';
	import { getHlsVideoPlaybackUrl } from './urls';
	import type { Stream } from '../../../convex/user/stream';
	import type { Server } from '../../../convex/servers';
	import StreamTitle from './StreamTitle.svelte';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	const {
		stream,
		servers,
		disabled = false
	}: {
		stream: Stream;
		servers: Server[];
		disabled?: boolean;
	} = $props();

	$effect(() => {
		$inspect(stream);
	});

	const dialogKey = `userStreamsStreamDialog-${stream._id}`;

	let currentServerId: (typeof servers)[number]['_id'] = $state(servers[0]._id);
	let server = $derived(servers.find((server) => server._id === currentServerId)!);

	let currentPublishServer = $derived.by(() => {
		if (stream.current === null) return null;
		const currentServerId = stream.current.server;

		return servers.find((server) => server._id === currentServerId) ?? null;
	});

	let isDeleteActiveStreamAlertOpen = $state(false);
	const deleteStream = () => {
		if (stream.current !== null) {
			isDeleteActiveStreamAlertOpen = true;

			return;
		}

		convexClient
			.mutation(
				api.user.stream.index.deleteStream,
				{ sessionToken: session.token, streamId: stream._id },
				{
					optimisticUpdate: (localStore) => {
						const currentStreams =
							localStore.getQuery(api.user.stream.index.getStreams, {
								sessionToken: session.token
							}) ?? [];

						localStore.setQuery(
							api.user.stream.index.getStreams,
							{ sessionToken: session.token },
							currentStreams.filter((queryStream) => queryStream._id !== stream._id)
						);
					}
				}
			)
			.catch(() => toast.error('An unexpected error occurred', {}));
	};

	const setOpen = (newOpen: boolean) => {
		goto(page.url, {
			noScroll: true,
			keepFocus: true,
			state: {
				...page.state,
				currentOpenModal: newOpen ? dialogKey : undefined
			}
		});
	};
</script>

<Dialog.Root bind:open={() => page.state.currentOpenModal === dialogKey, setOpen}>
	<section
		class={[
			'group relative isolate aspect-video w-full overflow-hidden rounded-lg bg-neutral-800 after:absolute after:inset-0',
			!disabled && 'has-focus-visible:after:bg-neutral-100/4 hover:after:bg-neutral-100/5'
		]}
	>
		<div
			class="pointer-events-none absolute inset-x-0 top-0 z-20 flex w-full items-baseline justify-between gap-8 p-4"
		>
			<h4 class="pointer-events-auto truncate text-lg leading-none tracking-tight">
				{stream.name}
			</h4>

			<button
				class="hover:text-primary-300 scale-25 focus-visible:text-primary-300 pointer-events-auto opacity-0 outline-0 transition-[opacity,transform] duration-100 ease-out focus-visible:scale-100 focus-visible:opacity-100 group-hover:scale-100 group-hover:opacity-100"
				onclick={deleteStream}
			>
				<Icon class="fa-solid fa-trash" label="Delete" />
			</button>
		</div>

		<Dialog.Trigger class="relative z-10 size-full outline-0" {disabled}>
			{#if currentPublishServer === null}
				<span class="text-neutral-200/82 text-lg font-semibold uppercase tracking-tight">
					Offline
				</span>
			{:else}
				<div class="flex-center absolute inset-0 z-10">
					<Icon class="fa-solid fa-play text-2xl" label="Play" />
				</div>

				{#if stream.current !== null && stream.current.isReady}
					<div class="size-full">
						<PlayerPreview src={getHlsVideoPlaybackUrl(currentPublishServer.domain, stream)} />
					</div>
				{/if}
			{/if}
		</Dialog.Trigger>
	</section>

	<Dialog.Portal>
		<Dialog.Overlay forceMount>
			{#snippet child({ props, open })}
				<StandardDialogOverlay {open} {...props} />
			{/snippet}
		</Dialog.Overlay>

		<Dialog.Content forceMount>
			{#snippet child({ props, open: show })}
				{#if show}
					<div
						onmousedown={(event) => {
							if (event.target === event.currentTarget) {
								setOpen(false);
							}
						}}
						{...props}
						class="animate-fade-in opacity-0.9 -translate-1/2 [animation-duration:150ms]! max-sm:transform-none! flex-center fixed left-[50%] top-[50%] z-10 h-full w-full outline-0 sm:h-auto"
						in:fade={{ easing: quintOut, duration: 300 }}
					>
						<div
							class="shadow-lg/30 flex h-full max-w-[min(100svmax_-_var(--margin),var(--height))] grow items-stretch overflow-hidden [--height:calc(220svmin_-_var(--margin))] [--margin:calc(var(--spacing)_*_8)] max-sm:flex-col sm:max-h-[min(var(--height),calc(100svh_-_var(--margin)))] sm:rounded-lg"
						>
							<div class="flex-center aspect-video bg-neutral-800 sm:grow">
								{#if stream.current === null}
									<div class="text-neutral-200/82 text-lg font-semibold uppercase tracking-tight">
										Offline
									</div>
								{:else}
									<Player
										stream={stream as typeof stream & { current: Record<any, unknown> }}
										{servers}
									/>
								{/if}
							</div>
							<div
								class="sm:w-xs bg-secondary-400 flex shrink-0 flex-col overflow-y-auto max-sm:grow"
							>
								<div class="p-4 pb-0">
									<StreamTitle {stream} />

									<Select
										label="Choose a server"
										bind:value={currentServerId}
										items={servers.map((server) => {
											return { value: server._id, label: server.locationName };
										})}
										class="-mb-2 mt-4"
									></Select>
								</div>

								<Tabs.Root value="publish" class="flex grow flex-col">
									<Tabs.List class="flex text-sm font-bold tracking-tight text-neutral-100/75">
										<Tabs.Trigger
											value="publish"
											class="data-[state=inactive]:bg-secondary-300/75 data-[state=active]:bg-secondary-300 focus-visible:bg-secondary-200! p-2 px-4 outline-0"
										>
											Publish
										</Tabs.Trigger>
										<Tabs.Trigger
											value="play"
											class="data-[state=inactive]:bg-secondary-300/75 data-[state=active]:bg-secondary-300 focus-visible:bg-secondary-200! rounded-tr-lg p-2 px-4 outline-0"
										>
											Play
										</Tabs.Trigger>
									</Tabs.List>
									<div class="bg-secondary-300 w-full grow p-4">
										<Tabs.Content value="publish">
											<Publish {server} {stream} />
										</Tabs.Content>

										<Tabs.Content value="play">
											<Play {server} {stream} />
										</Tabs.Content>
									</div>
								</Tabs.Root>
							</div>
						</div>
					</div>
				{/if}
			{/snippet}
		</Dialog.Content>
	</Dialog.Portal>
</Dialog.Root>

<AlertDialog
	title="Delete Stream"
	description="This will immediately forcibly stop publishing on this stream. Are you sure you want to delete it?"
	bind:open={isDeleteActiveStreamAlertOpen}
	confirm={async () => {
		await convexClient
			.mutation(api.user.stream.index.deleteStream, {
				sessionToken: session.token,
				streamId: stream._id
			})
			.then(tick)
			.catch((err) => {
				console.warn(err);

				toast.error('An unexpected error occurred', {});
			});
	}}
/>
