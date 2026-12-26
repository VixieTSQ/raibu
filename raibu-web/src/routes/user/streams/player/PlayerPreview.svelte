<script lang="ts">
	import type { Attachment } from 'svelte/attachments';
	import Hls from 'hls.js';

	let { src }: { src: string } = $props();

	const isSupported = Hls.isSupported();

	// let hls: undefined | Hls = undefined;
	const onAttach: Attachment<HTMLVideoElement> = (node) => {
		// const thisHls = new Hls({
		// 	maxBufferLength: 10,
		// 	backBufferLength: 10
		// });
		// hls = thisHls;
		// hls.loadSource(src);
		// hls.attachMedia(node);
		// hls.on(Hls.Events.ERROR, (_, err) => {
		// 	if (err.fatal) {
		// 		console.warn('Got error while previewing stream: ', err);
		// 	}
		// });
		// return () => {
		// 	thisHls.destroy();
		// };
	};
</script>

<div class="flex-center relative isolate size-full overflow-hidden bg-neutral-800">
	{#if isSupported}
		<video
			{@attach onAttach}
			class="size-full object-contain"
			onloadeddata={() => {
				// if (hls !== u1qndefined) hls.stopLoad();
			}}
		>
			<track kind="captions" />
		</video>
	{/if}
</div>
