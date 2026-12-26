<script lang="ts">
	import LocalizationButton from '$lib/components/LocalizationButton.svelte';
</script>

<footer class="bg-neutral-700">
	<div
		class="bg-secondary-400/25 flex items-center justify-center gap-6 px-6 py-4 tracking-tight sm:py-6"
	>
		<a href="/" class="link font-jp shrink-0 text-4xl font-semibold">ライブ</a>
		<ul
			class="flex flex-wrap items-center justify-center gap-6 gap-y-2 no-underline transition-colors duration-300 ease-in-out"
		>
			<li>
				<LocalizationButton />
			</li>
			<li><a class="link" href="/">Home</a></li>
			<li><a class="link" href="#About">About</a></li>
			<li><a class="link" href="#Team">Team</a></li>
			<li>
				<a class="link" href="https://twitter.com/raibustream" target="_blank"> Twitter/X </a>
			</li>
			<li>
				<a class="link" href="https://bsky.app/profile/raibu.stream" target="_blank"> Bluesky </a>
			</li>
		</ul>
	</div>
</footer>
