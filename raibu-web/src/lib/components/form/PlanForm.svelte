<script lang="ts">
	import Slider from '$lib/components/form/Slider.svelte';
	import type { Plan } from '$lib/plan';
	import RadioButton from './RadioButton.svelte';
	import RadioGroup from './RadioGroup.svelte';
	import type { plan as planSchema } from '$lib/components/form/schemas';
	import type { FieldNames } from './Form.svelte';

	let { plan = $bindable(), inputs }: { plan: Plan; inputs: FieldNames<typeof planSchema> } =
		$props();
</script>

<Slider
	class="mb-12 sm:max-w-xl"
	label="Max viewers"
	ticks={[80, 125, 200, 300, 500, 800]}
	bind:value={plan.maxConcurrentViewers}
	name={inputs.maxConcurrentViewers}
/>
<Slider
	class="mb-12 sm:max-w-xl"
	label="Max simultaneous streams"
	ticks={[1, 2, 3, 6]}
	bind:value={plan.maxConcurrentStreams}
	name={inputs.maxConcurrentStreams}
/>

<RadioGroup label="Max bitrate" bind:value={plan.maxBitrate} name={inputs.maxBitrate}>
	<RadioButton value="3000 kbps" />
	<RadioButton value="6000 kbps" />
	<RadioButton value="8000 kbps" />
</RadioGroup>
