<script lang="ts">
	import { Dialog } from 'bits-ui';
	import { type Snippet } from 'svelte';
	import StandardDialogOverlay from './StandardDialogOverlay.svelte';
	import { page } from '$app/state';
	import Icon from '../Icon.svelte';
	import { goto } from '$app/navigation';
	import { scale } from 'svelte/transition';
	import { backOut } from 'svelte/easing';
	import type { Attachment } from 'svelte/attachments';

	let openFocusElement: HTMLElement | undefined = $state();

	const openWithAutoFocusAttachment: Attachment<HTMLElement> = (node: HTMLElement) => {
		openFocusElement = node;
	};

	let {
		children,
		content,
		title,
		description,
		key,
		searchParam,
		dialogClasses = '',
		onOpenChange,
		...props
	}: {
		children?: Snippet;
		content: Snippet<[typeof openWithAutoFocusAttachment, () => Promise<void>]>;
		title: string;
		description?: string;
		dialogClasses?: string;
		onOpenChange?: (isOpen: boolean) => void;
		key: string;
		searchParam?: string;
	} & Dialog.TriggerProps = $props();
</script>

<Dialog.Root
	bind:open={
		() =>
			page.state.currentOpenModal === key ||
			(searchParam !== undefined && page.url.searchParams.get(searchParam) !== null),
		(newOpen) => {
			const url = new URL(page.url);

			if (newOpen) {
				if (searchParam !== undefined) url.searchParams.set(searchParam, 'true');

				goto(url, {
					noScroll: true,
					keepFocus: true,
					state: {
						...page.state,
						currentOpenModal: key
					}
				});
			} else {
				if (searchParam !== undefined) url.searchParams.delete(searchParam);

				goto(url, {
					noScroll: true,
					keepFocus: true,
					state: {
						...page.state,
						currentOpenModal: undefined
					}
				});
			}
		}
	}
>
	{#if children !== undefined}
		<Dialog.Trigger {...props}>
			{@render children()}
		</Dialog.Trigger>
	{/if}

	<Dialog.Portal>
		<Dialog.Overlay forceMount class="z-10">
			{#snippet child({ props, open })}
				<StandardDialogOverlay {open} {...props} />
			{/snippet}
		</Dialog.Overlay>

		<Dialog.Content
			onOpenAutoFocus={openFocusElement === undefined
				? undefined
				: (event) => {
						event.preventDefault();
						openFocusElement?.focus();
					}}
			forceMount
		>
			{#snippet child({ props, open: show })}
				{#if show}
					<div
						{...props}
						class="bg-secondary-400 animate-fade-in opacity-0.9 -translate-1/2 shadow-lg/30 [animation-duration:150ms]! max-sm:transform-none! fixed left-[50%] top-[50%] z-10 h-full w-full max-w-none rounded p-6 outline-0 sm:h-auto {dialogClasses}"
						in:scale={{ easing: backOut, duration: 150, start: 0.9, opacity: 1 }}
					>
						<div class="flex items-start justify-between">
							<hgroup class="mb-4">
								<Dialog.Title
									class="min-w-64 border-b border-neutral-100/10 pb-0.5 text-2xl font-medium tracking-tight"
								>
									{title}
								</Dialog.Title>
								{#if description !== undefined}
									<p class="mt-1 text-sm text-neutral-200/75">
										<Dialog.Description>
											{description}
										</Dialog.Description>
									</p>
								{/if}
							</hgroup>

							<Dialog.Close
								class="hover:text-primary-300 focus-visible:text-primary-300 text-2xl outline-0 transition-colors duration-100 hover:cursor-pointer"
							>
								<Icon class="fa-solid fa-xmark" label="Close" />
							</Dialog.Close>
						</div>

						{@render content(openWithAutoFocusAttachment, () => {
							const url = new URL(page.url);
							if (searchParam !== undefined) url.searchParams.delete(searchParam);

							return goto(url, {
								noScroll: true,
								keepFocus: true,
								state: {
									...page.state,
									currentOpenModal: undefined
								}
							});
						})}
					</div>
				{/if}
			{/snippet}
		</Dialog.Content>
	</Dialog.Portal>
</Dialog.Root>
