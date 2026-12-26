<script lang="ts">
	import { prefersReducedMotion, Spring } from 'svelte/motion';
	import { random } from '$lib/utils';

	type Speed = 'fastest' | 'fast' | 'slow' | 'slowest';

	const randomGenerator = random.get();

	let innerHeight: number | undefined = $state();
	let innerWidth: number | undefined = $state();

	const LN50 = Math.log(50);
	const logOffset = (offset: number) => ((Math.log1p(Math.abs(offset) * 3) - 1) * LN50) / 3 + 0.5;

	const springSettings = {
		stiffness: 0.15,
		damping: 0.3
	};
	const mouseX = new Spring(0, springSettings);
	const mouseY = new Spring(0, springSettings);

	let xOffset = $derived(logOffset(mouseX.current / (innerWidth ?? 1)));
	let yOffset = $derived(logOffset(mouseY.current / (innerHeight ?? 1)));
</script>

<svelte:window
	bind:innerWidth
	bind:innerHeight
	onmousemove={(event) => {
		if (prefersReducedMotion.current) {
			return;
		}

		mouseX.target = event.clientX;
		mouseY.target = event.clientY;
	}}
/>

<div class="relative isolate size-full" aria-hidden="true">
	{@render starGroup('fastest', 25)}
	{@render starGroup('fast', 20)}
	{@render starGroup('slow', 15)}
	{@render starGroup('slowest', 10)}
</div>

{#snippet starGroup(speed: Speed, offsetMultiplier: number)}
	<div
		class="absolute inset-0"
		style:transform="translate({xOffset * (offsetMultiplier + 5)}px, {yOffset *
			offsetMultiplier}px)"
	>
		<div
			class={[
				'animate-star-fly absolute inset-0',
				speed === 'fastest' && 'animation-duration-10000!',
				speed === 'fast' && 'animation-duration-20000!',
				speed === 'slow' && 'animation-duration-30000!',
				speed === 'slowest' && 'animation-duration-40000!'
			]}
		>
			{#each { length: 25 }}
				{@render star(speed)}
			{/each}
		</div>

		<div
			class={[
				'animate-star-fly-alt absolute inset-y-0 left-full w-full',
				speed === 'fastest' && 'animation-duration-10000!',
				speed === 'fast' && 'animation-duration-20000!',
				speed === 'slow' && 'animation-duration-30000!',
				speed === 'slowest' && 'animation-duration-40000!'
			]}
		>
			{#each { length: 25 }}
				{@render star(speed)}
			{/each}
		</div>
	</div>
{/snippet}

{#snippet star(speed: Speed)}
	<div
		class={[
			'absolute size-0.5 rounded-full bg-neutral-200 shadow-[0_0_2px_var(--color-neutral-200)]',
			speed === 'fastest' &&
				'before:absolute before:right-0 before:top-0 before:h-0.5 before:w-24 before:origin-left before:bg-gradient-to-l before:from-neutral-200 before:to-transparent'
		]}
		style:top="{randomGenerator.float(0, 100)}%"
		style:left="{randomGenerator.float(0, 100)}%"
	></div>
{/snippet}

<style lang="postcss">
	.animate-star-fly {
		animation: fly infinite linear;
	}
	.animate-star-fly-alt {
		animation: fly-alt infinite linear;
	}

	@keyframes fly {
		0% {
			transform: translateX(-105vw);
		}

		100% {
			transform: translateX(105vw);
		}
	}

	@keyframes fly-alt {
		0% {
			transform: translateX(-105vw);
		}

		50% {
			transform: translateX(0vw);
		}

		50.00001% {
			transform: translateX(-210vw);
		}

		100% {
			transform: translateX(-105vw);
		}
	}
</style>
