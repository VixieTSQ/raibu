<script lang="ts">
	import { useConvexClient } from 'convex-svelte';
	import { awaitStripeTask, waitOnInvalidation } from '$lib/components/form/FormManager.svelte';
	import { goto } from '$app/navigation';
	import Icon from '$lib/components/Icon.svelte';

	const convexClient = useConvexClient();

	let { data } = $props();

	void awaitStripeTask(convexClient, data.session.token, data.taskId)
		.then(() => waitOnInvalidation(convexClient, data.session.token))
		.then(() => goto('/user/billing'))
		.catch((err) => {
			console.error(err);

			goto('/user/checkout');
		});
</script>

<div class="flex-center grow p-4">
	<Icon class="fa-solid fa-circle-notch animate-spin text-2xl" label="Loading" />
</div>
