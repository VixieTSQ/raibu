<script lang="ts">
	import { AlertDialog } from 'bits-ui';
	import type { Snippet } from 'svelte';
	import StandardDialogOverlay from './StandardDialogOverlay.svelte';
	import { scale } from 'svelte/transition';
	import { backOut } from 'svelte/easing';
	import Icon from '../Icon.svelte';

	let {
		children,
		open = $bindable(false),

		description,
		title,

		cancelLabel = 'Cancel',
		confirmLabel = 'Confirm',

		confirm,
		cancel,

		...props
	}: {
		children?: Snippet;
		open?: boolean;

		description: string;
		title: string;

		cancelLabel?: string;
		confirmLabel?: string;

		confirm: () => Promise<void>;
		cancel?: () => void;
	} & AlertDialog.TriggerProps = $props();

	let isLoading = $state(false);
</script>

<AlertDialog.Root bind:open>
	{#if children !== undefined}
		<AlertDialog.Trigger {...props}>
			{@render children()}
		</AlertDialog.Trigger>
	{/if}

	<AlertDialog.Portal>
		<AlertDialog.Overlay forceMount>
			{#snippet child({ props, open })}
				<StandardDialogOverlay {open} {...props} />
			{/snippet}
		</AlertDialog.Overlay>

		<AlertDialog.Content forceMount>
			{#snippet child({ props, open: isContentOpen })}
				{#if isContentOpen}
					<div
						{...props}
						class="bg-secondary-400 animate-opacity-in opacity-0.9 fixed top-[50%] left-[50%] h-full w-full max-w-xl -translate-1/2 rounded p-6 shadow-lg/30 outline-0 [animation-duration:150ms]! max-sm:transform-none! sm:h-auto"
						in:scale={{ easing: backOut, duration: 150, start: 0.9, opacity: 1 }}
					>
						<AlertDialog.Title
							class="mb-4 min-w-64 border-b border-neutral-100/10 pb-0.5 text-xl font-medium tracking-tight"
						>
							{title}
						</AlertDialog.Title>

						<AlertDialog.Description class="mb-6 max-w-prose pr-4 text-sm">
							{description}
						</AlertDialog.Description>

						<div class="flex justify-end gap-4 text-sm">
							<AlertDialog.Cancel class="button button-invert" onclick={cancel}>
								{cancelLabel}
							</AlertDialog.Cancel>
							<AlertDialog.Action
								class="button"
								onclick={async () => {
									if (isLoading) return;
									isLoading = true;

									await confirm();

									open = false;
									isLoading = false;
								}}
							>
								{#if isLoading}
									<Icon class="fa-solid fa-circle-notch animate-spin" label="Loading" />
								{:else}
									{confirmLabel}
								{/if}
							</AlertDialog.Action>
						</div>
					</div>
				{/if}
			{/snippet}
		</AlertDialog.Content>
	</AlertDialog.Portal>
</AlertDialog.Root>
