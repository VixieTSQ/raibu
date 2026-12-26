<script lang="ts">
	import TeamMember from './TeamMember.svelte';
	// TODO: This is a placeholder where actual portraits would go, for the sake of the demo
	import placeHolder from '$lib/img/placeholder.svg';
	// TODO: Really we should transition away from splide. Really we shouldn't use a carousel at all.
	import { Splide, SplideSlide, SplideTrack } from '@splidejs/svelte-splide';
	import '@splidejs/svelte-splide/css';
	import { slide } from 'svelte/transition';
	import { quintOut } from 'svelte/easing';
	import Icon from '$lib/components/Icon.svelte';
	import { prefersReducedMotion } from 'svelte/motion';

	let splide: Splide;
	let splideId = $state('');

	let carouselLength = $state(0);
	let currentCarouselIndex = $state(0);

	let currentCarouselAutoplayPercent = $state(0);
	let currentCarouselIsPlaying = $derived(!prefersReducedMotion.current);
</script>

<Splide
	options={{
		type: 'loop',
		padding: '1rem',
		snap: false,
		perPage: 1,
		gap: '1.5rem',
		perMove: 1,
		autoplay: !prefersReducedMotion.current,
		focus: 'center',
		mediaQuery: 'min',
		breakpoints: {
			750: {
				perPage: 3
			},
			450: {
				perPage: 2
			}
		},
		interval: 3500
	}}
	hasTrack={false}
	aria-labelled-by="team-carousel-heading"
	bind:this={splide}
	on:mounted={(e: { detail: { splide: { root: { id: string }; length: number } } }) => {
		splideId = e.detail.splide.root.id;
		carouselLength = e.detail.splide.length;
	}}
	on:move={(e: { detail: { index: number } } | undefined) =>
		e !== undefined ? (currentCarouselIndex = e.detail.index) : undefined}
	on:autoplayPause={() => (currentCarouselIsPlaying = false)}
	on:autoplayPlay={() => (currentCarouselIsPlaying = true)}
	on:autoplayPlaying={(e: { detail: { rate: number } } | undefined) =>
		e !== undefined ? (currentCarouselAutoplayPercent = e.detail.rate) : undefined}
>
	<SplideTrack>
		<SplideSlide>
			<TeamMember imageUrl={placeHolder} name="Jane Doe" titles={['Founder', 'Project Lead']}>
				<a href="https://twitter.com/example" target="_blank">
					<Icon class="fa-brands fa-twitter text-lg" label="Twitter" />
				</a>
				<a href="https://github.com/example" target="_blank">
					<Icon class="fa-brands fa-github text-lg" label="Github" />
				</a>
				<a href="https://example.com/" target="_blank">
					<Icon class="fa-solid fa-globe text-lg" label="Website" />
				</a>
			</TeamMember>
		</SplideSlide>
		<SplideSlide>
			<TeamMember imageUrl={placeHolder} name="John Doe" titles={['Lead Developer']}>
				<a href="https://twitter.com/example" target="_blank">
					<Icon class="fa-brands fa-twitter text-lg" label="Twitter" />
				</a>
				<a href="https://github.com/example" target="_blank">
					<Icon class="fa-brands fa-github text-lg" label="Github" />
				</a>
			</TeamMember>
		</SplideSlide>
		<SplideSlide>
			<TeamMember imageUrl={placeHolder} name="Jane Doe" titles={['Brand Designer']}>
				<a href="https://twitter.com/example" target="_blank">
					<Icon class="fa-brands fa-twitter text-lg" label="Twitter" />
				</a>
			</TeamMember>
		</SplideSlide>
		<SplideSlide>
			<TeamMember imageUrl={placeHolder} name="John Doe" titles={['Alpha Tester']}>
				<a href="https://twitter.com/example" target="_blank">
					<Icon class="fa-brands fa-twitter text-lg" label="Twitter" />
				</a>
				<a href="https://soundcloud.com/example" target="_blank">
					<Icon class="fa-brands fa-soundcloud text-lg" label="SoundCloud" />
				</a>
			</TeamMember>
		</SplideSlide>
		<SplideSlide>
			<TeamMember imageUrl={placeHolder} name="Jane Doe" titles={['Alpha Tester']}>
				<a href="https://twitter.com/example" target="_blank">
					<Icon class="fa-brands fa-twitter text-lg" label="Twitter" />
				</a>
				<a href="https://soundcloud.com/example" target="_blank">
					<Icon class="fa-brands fa-soundcloud text-lg" label="SoundCloud" />
				</a>
			</TeamMember>
		</SplideSlide>
		<SplideSlide>
			<TeamMember imageUrl={placeHolder} name="John Doe" titles={['Alpha Tester']}>
				<a href="https://twitter.com/example" target="_blank">
					<Icon class="fa-brands fa-twitter text-lg" label="Twitter" />
				</a>
			</TeamMember>
		</SplideSlide>
	</SplideTrack>

	<div class="splide__arrows">
		<button
			class="splide__arrow splide__arrow--prev hover:bg-opacity-75 ml-2 bg-neutral-100/50 hover:bg-neutral-200"
		>
			<Icon class="fa-solid fa-chevron-left text-neutral-800" label="Previous" />
		</button>
		<button
			class="splide__arrow splide__arrow--next hover:bg-opacity-75 mr-2 bg-neutral-100/50 hover:bg-neutral-200"
		>
			<Icon class="fa-solid fa-chevron-right text-neutral-800" label="Next" />
		</button>
	</div>

	<ul class="splide__pagination !hidden"></ul>

	<div class="absolute -bottom-6 flex w-full items-center justify-center gap-3">
		{#if !prefersReducedMotion.current}
			<button class="splide__toggle mr-4">
				<span class="splide__toggle__play">
					<Icon class="fa-solid fa-play" label="Play" />
				</span>
				<span class="splide__toggle__pause">
					<Icon class="fa-solid fa-pause" label="Pause" />
				</span>
			</button>
		{/if}

		<ul class="flex-center w-47 gap-3" role="tablist" aria-label="Select a slide to show">
			{#each { length: carouselLength }, i (i)}
				<li class="flex h-3 min-w-3 rounded-full bg-neutral-100/50">
					<button
						role="tab"
						aria-label="Go to slide {i + 1}"
						aria-controls="{splideId}-slide{(i + '').padStart(2, '0')}"
						aria-selected={i === currentCarouselIndex}
						onclick={() =>
							i === currentCarouselIndex ? (currentCarouselAutoplayPercent = 0) : splide.go(i)}
						class="min-h-full min-w-full"
					>
						{#if i === currentCarouselIndex && currentCarouselIsPlaying}
							<div
								class="h-3 w-8 overflow-hidden rounded-full"
								transition:slide={{ axis: 'x', duration: 250, easing: quintOut }}
								aria-hidden="true"
							>
								<div
									class="h-full rounded-r-full bg-neutral-200"
									style:width={`${currentCarouselAutoplayPercent * 100}%`}
								></div>
							</div>
						{/if}
					</button>
				</li>
			{/each}
		</ul>
	</div>
</Splide>

<style lang="postcss">
	:global(.splide__slide.is-active .team-member) {
		@apply scale-105;
	}
</style>
