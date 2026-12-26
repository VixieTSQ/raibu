<script lang="ts">
	import { page } from '$app/state';
</script>

<div class="flex-center grow flex-col gap-2 p-4">
	<h2 class="-mb-2 text-6xl font-bold">{page.status}</h2>
	<p class="max-w-2xl italic text-neutral-200">{page.error?.message}</p>
</div>
