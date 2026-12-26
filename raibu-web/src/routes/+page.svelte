<script lang="ts">
	import Background from './home/Background.svelte';
	import ResetPasswordDialog from './home/ResetPasswordDialog.svelte';
	import ServerMap from './home/ServerMap.svelte';
	import TeamCarousel from './home/TeamCarousel.svelte';
</script>

<ResetPasswordDialog />

<main class="isolate">
	<section
		class="min-h-[calc(100svh_-_--spacing(18)))] relative isolate flex w-full items-center overflow-hidden border-b border-neutral-100/10 bg-neutral-800 text-center"
	>
		<div class="mb-18 z-10 max-w-5xl px-16 text-left">
			<h2 class="mb-5 text-balance text-7xl">Super cool hero section here</h2>
		</div>

		<div class="absolute inset-0">
			<Background />
		</div>
	</section>

	<section id="about" class="z-10 flex w-full justify-center bg-neutral-700 py-12">
		<div class="max-w-3xl px-4 text-left">
			<h3 class="mb-4 text-balance text-4xl font-bold uppercase tracking-tight">About Us</h3>
			<p class="mb-4 text-xl italic text-neutral-100/50">
				Lorem ipsum, dolor sit amet consectetur adipisicing elit. Accusamus sequi, voluptatem atque
				rem quam deserunt numquam. Non nulla quia culpa labore laboriosam, ipsum eaque ipsa,
				repellendus modi quod accusantium obcaecati. Lorem ipsum dolor, sit amet consectetur
				adipisicing.
			</p>
		</div>
	</section>

	<section class="bg-secondary-400 flex w-full justify-center py-8 text-left">
		<div class="w-full max-w-5xl px-4">
			<h3 class="mb-4 text-balance text-4xl font-bold tracking-tight" id="team-carousel-heading">
				The Team
			</h3>
			<TeamCarousel />
		</div>
	</section>

	<section class=" flex w-full justify-center bg-neutral-700 py-8 text-left">
		<div class="w-full max-w-5xl px-4">
			<h3 class="mb-4 text-balance text-4xl font-bold tracking-tight" id="team-carousel-heading">
				Locations
			</h3>
			<ServerMap />
		</div>
	</section>
</main>
