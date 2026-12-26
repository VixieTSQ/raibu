<script lang="ts">
	import Streams from './Streams.svelte';

	let { data } = $props();
</script>

<Streams initialServers={data.servers} initialStreams={data.streams} />
