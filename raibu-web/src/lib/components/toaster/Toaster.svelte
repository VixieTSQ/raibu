<script lang="ts">
	import { PressedKeys } from 'runed';
	import Toast from './Toast.svelte';
	import { toasterContext } from './ToastState.svelte';
	import type { FocusEventHandler } from 'svelte/elements';

	const toastState = toasterContext.get();

	let listElement: HTMLOListElement | undefined = $state();

	let isExpanded = $state(false);
	const setIsExpanded = (to: boolean) => {
		isExpanded = to;

		if (to) {
			toastState.pauseExpirations();
		} else {
			toastState.playExpirations();
		}
	};

	let focusState: undefined | { lastFocusedElement: HTMLElement | null } = $state(undefined);
	const onFocusIn: FocusEventHandler<HTMLOListElement> = (event) => {
		if (
			event.target instanceof HTMLElement &&
			event.target.dataset['dismissable-toast'] === 'false'
		) {
			return;
		}

		if (focusState !== undefined) return;

		focusState = {
			lastFocusedElement: event.relatedTarget as HTMLElement | null
		};
	};
	const onFocusOut: FocusEventHandler<HTMLOListElement> = (event) => {
		if (
			focusState === undefined ||
			event.currentTarget.contains(event.relatedTarget as HTMLElement)
		) {
			return;
		}

		setIsExpanded(false);

		focusState.lastFocusedElement?.focus?.({ preventScroll: true });
		focusState = undefined;
	};
	$effect(() => {
		return () => {
			if (listElement === undefined || focusState === undefined) return;

			focusState.lastFocusedElement?.focus?.({ preventScroll: true });
			focusState = undefined;
		};
	});

	const keys = new PressedKeys();

	keys.onKeys(['alt', 't'], () => {
		setIsExpanded(true);

		listElement?.focus();
	});
	keys.onKeys(['Escape'], () => {
		if (
			listElement !== undefined &&
			(document.activeElement === listElement || listElement.contains(document.activeElement))
		) {
			setIsExpanded(false);
		}
	});
</script>

<!-- TODO: The gap between toasts should still count as hovering -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<section
	aria-label="Notifications alt+t"
	tabindex={-1}
	aria-live="polite"
	aria-relevant="additions text"
	aria-atomic="false"
>
	<ol
		tabindex={-1}
		class={[
			'duration-400 sm:w-sm fixed bottom-4 right-4 z-50 list-none outline-0 transition-transform max-sm:left-4 sm:bottom-6 sm:right-6'
		]}
		bind:this={listElement}
		onmouseenter={() => setIsExpanded(true)}
		onmousemove={() => setIsExpanded(true)}
		onmouseleave={() => setIsExpanded(false)}
		ondragend={() => setIsExpanded(false)}
		onfocusin={onFocusIn}
		onfocusout={onFocusOut}
	>
		{#each toastState.toasts as toast, index (toast.id.valueOf())}
			<Toast {toast} {index} isToasterExpanded={isExpanded || toastState.toasts.length <= 1} />
		{/each}
	</ol>
</section>
