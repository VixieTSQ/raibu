<script lang="ts">
	import { Tween } from 'svelte/motion';
	import Step from './Step.svelte';

	let { step }: { step: 'plan' | 'billing' | 'payment' } = $props();

	const componentId = $props.id();
	const headingId = `heading-${componentId}`;

	const tweenedStepNumber = Tween.of(() => (step === 'plan' ? 0 : step === 'billing' ? 1 : 2), {
		duration: (from, to) => Math.abs(from - to) * 600
	});
	const tweenedStep: typeof step = $derived(
		tweenedStepNumber.target >= tweenedStepNumber.current
			? tweenedStepNumber.current > 1
				? 'payment'
				: tweenedStepNumber.current > 0
					? 'billing'
					: 'plan'
			: tweenedStepNumber.current < 1
				? 'plan'
				: tweenedStepNumber.current < 2
					? 'billing'
					: 'payment'
	);
</script>

<section aria-labelledby={headingId}>
	<h3 class="sr-only" id={headingId}>
		Form stepper (Step {step === 'plan' ? 1 : step === 'billing' ? 2 : 3} of 3)
	</h3>

	<ol class="relative justify-center max-xl:-right-4 max-xl:flex max-xl:w-full">
		<Step
			complete={tweenedStep === 'billing' || tweenedStep === 'payment'}
			aria-current={step === 'plan' ? 'step' : 'false'}
			class="max-xl:grow"
			label="Plan"
		>
			1
		</Step>
		<Step
			complete={tweenedStep === 'payment'}
			aria-current={step === 'billing' ? 'step' : 'false'}
			class="max-xl:-left-4 max-xl:grow xl:-top-4"
			label="Billing"
		>
			2
		</Step>
		<Step
			complete={false}
			aria-current={step === 'payment' ? 'step' : 'false'}
			class="max-xl:-left-8 max-xl:w-12 xl:-top-8"
			last
			label="Payment"
		>
			3
		</Step>
	</ol>
</section>
