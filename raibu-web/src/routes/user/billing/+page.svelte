<script lang="ts">
	import WithSubscription from '$lib/session/WithSubscription.svelte';
	import PageInner from './PageInner.svelte';
</script>

<WithSubscription redirectTo="/user/checkout">
	{#snippet children(subscription)}
		<PageInner {subscription} />
	{/snippet}
</WithSubscription>
