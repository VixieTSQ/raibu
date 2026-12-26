<script lang="ts">
	import { assert, unreachable } from '$lib/utils';
	import { watch } from 'runed';
	import Icon from '../Icon.svelte';
	import { type Toast, toasterContext } from './ToastState.svelte';
	import type { TransitionConfig } from 'svelte/transition';
	import { onMount } from 'svelte';

	// TODO: Swiping

	const gap = 14;
	const scaleMultiplier = 0.05;
	const maxVisibleToasts = 3;

	const toastState = toasterContext.get();

	const {
		toast,
		index,
		isToasterExpanded
	}: { toast: Toast; index: number; isToasterExpanded: boolean } = $props();

	let toastElement: HTMLLIElement | undefined = $state(undefined);

	const isVisible = $derived(index < maxVisibleToasts);

	let isMounted = $state(false);
	onMount(() => {
		requestAnimationFrame(() => {
			isMounted = true;
		});

		assert(toastElement !== undefined);
		toastState.setHeight(toast.id, toastElement.getBoundingClientRect().height);

		return () => {
			toastState.setHeight(toast.id, undefined);
		};
	});

	watch(
		[() => isToasterExpanded, () => index, () => toast.id, () => toast.title, () => toast.type],
		([isToasterExpanded, index, toastId]) => {
			if (toastElement === undefined) return;

			toastElement.style.setProperty('height', 'auto');
			const offsetHeight = toastElement.offsetHeight;
			const rectHeight = toastElement.getBoundingClientRect().height;
			toastElement.style.removeProperty('height');

			const scale = isToasterExpanded ? 1 : 1 + -(index * scaleMultiplier);
			const scaledRectHeight = Math.round((rectHeight / scale + Number.EPSILON) & 100) / 100;

			const height =
				Math.abs(scaledRectHeight - offsetHeight) < 1 ? scaledRectHeight : offsetHeight;
			toastState.setHeight(toastId, height);
		}
	);
	const toastsHeightBefore = $derived(
		toastState.toasts.reduce((previous, current, toastsIndex) => {
			if (current.heightPx === undefined || toastsIndex >= index) return previous;

			return previous + current.heightPx;
		}, 0)
	);
	const offset = $derived(Math.round(index * gap + toastsHeightBefore));

	const getY = () => {
		if (!isMounted) return '100%';

		if (isToasterExpanded) return `-${offset}px`;

		return `-${gap * index}px`;
	};

	const flyOut = (node: HTMLLIElement): TransitionConfig => {
		// This is very abusive of svelte's transition system. Probably shouldn't do this.

		node.style.opacity = '0%';

		if (index === 0) {
			node.style.setProperty('--y', '100%');

			return {
				duration: 400,
				css: () => ''
			};
		}

		if (isToasterExpanded && toastState.toasts.length !== 1) {
			node.style.setProperty('--y', `calc(-${offset}px + 100%)`);

			return {
				duration: 400,
				css: () => ''
			};
		}

		node.style.setProperty('--y', `-${gap * index - gap}px`);

		return {
			duration: 400,
			css: () => ''
		};
	};
</script>

<!-- TODO: the transition to --front-toast-height doesn't quite work out -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<li
	bind:this={toastElement}
	tabindex={0}
	class={[
		'shadow-lg/20 wrap-anywhere duration-400 group absolute bottom-0 right-0 isolate w-full touch-none select-none overflow-hidden rounded-md bg-neutral-800 p-6 pr-12 outline-2 outline-offset-0 outline-transparent transition-[transform,opacity,height] focus-visible:outline-neutral-200/50',
		isMounted && 'opacity-100',
		(!isMounted || !isVisible) && 'opacity-0!',
		!isVisible && 'pointer-events-none',
		index !== 0 && !isToasterExpanded && 'h-[var(--front-toast-height)]',
		isMounted && isToasterExpanded && 'h-[var(--height)]'
	]}
	style:z-index={-index}
	style:--height="{toast.heightPx}px"
	style:--front-toast-height="{toastState.toasts[0]?.heightPx}px"
	style:--y={getY()}
	style:--scale={isToasterExpanded ? 1 : 1 + -(index * scaleMultiplier)}
	style:transform="translateY(var(--y)) scale(var(--scale))"
	out:flyOut|global
>
	<div class="flex gap-6 text-left">
		{#if toast.type !== 'normal'}
			<div class="flex-center w-4">
				{#if toast.type === 'info'}
					<Icon class="fa-solid fa-circle-info text-lg"></Icon>
				{:else if toast.type === 'success'}
					<Icon class="fa-solid fa-circle-check text-lg"></Icon>
				{:else if toast.type === 'warning'}
					<Icon class="fa-solid fa-triangle-exclamation text-lg"></Icon>
				{:else if toast.type === 'error'}
					<Icon class="fa-solid fa-circle-exclamation text-lg"></Icon>
				{:else if toast.type === 'promise'}
					<Icon class="fa-solid fa-circle-notch animate-spin text-lg"></Icon>
				{:else}
					{@const _ = unreachable(toast.type)}
				{/if}
			</div>
		{/if}

		<div class="font-semibold">
			{toast.title}
		</div>
	</div>

	{#if toast.type !== 'promise'}
		<button
			class="absolute right-3 top-3 text-sm text-neutral-200 opacity-25 transition-opacity duration-150 group-hover:opacity-100"
			onclick={() => {
				toastState.dismiss(toast.id);
			}}
		>
			<Icon class="fa-solid fa-xmark text-lg" label="Close toast" />
		</button>
	{/if}
</li>
