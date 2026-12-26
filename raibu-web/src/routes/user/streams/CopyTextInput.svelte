<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import { Label } from 'bits-ui';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import type { ClassValue } from 'svelte/elements';

	const toast = toasterContext.get();

	let {
		label,
		value,
		toCopy = value,
		class: classes
	}: {
		label: string;
		value: string;
		toCopy?: string;
		class?: ClassValue;
	} = $props();

	const componentId = $props.id();

	const inputId = `api-key-${componentId}`;

	const copy = () => {
		void navigator.clipboard.writeText(toCopy).then(() => toast.success('Copied!', {}));
	};
</script>

<div class={classes}>
	<Label.Root for={inputId} class="text-0.5sm font-medium capitalize tracking-wide">
		{label}
	</Label.Root>

	<div class="input bg-secondary-200 p-0! pr-3! outline-0! mt-2 flex w-full items-center">
		<input
			type="text"
			class="outline-0! grow appearance-none p-2 px-3 placeholder:text-neutral-200"
			readonly
			placeholder={value}
			{value}
			onfocus={(event) => {
				event.currentTarget.select();
			}}
			id={inputId}
		/>

		<button
			class="flex-center focus-visible:text-primary-300 hover:text-primary-300 text-base outline-0"
			onclick={copy}
		>
			<Icon class="fa-solid fa-copy" label="Copy" />
		</button>
	</div>
</div>
