<script lang="ts">
	/* eslint-disable svelte/require-each-key */

	import { browser } from '$app/environment';
	import Icon from '$lib/components/Icon.svelte';
	import { quintOut } from 'svelte/easing';
	import { slide } from 'svelte/transition';
	import type { FunctionReturnType } from 'convex/server';
	import type { api } from '../../convex/_generated/api';

	const dismissedAlertsKey = 'dismissedTopAlerts';

	let {
		topAlert
	}: {
		topAlert: NonNullable<
			FunctionReturnType<typeof api.siteConfig.index.topAlertMessage>['option']
		>;
	} = $props();

	const linkRegex = /(\[([^\]]+)])\(([^)]+)\)/g;
	const parseMarkdownLinks = (input: string) => {
		let message: (string | { href: string; display: string })[] = [];
		let link: RegExpExecArray | null;

		while ((link = linkRegex.exec(input)) != null) {
			message.push(input.slice(0, link.index));

			let display = link[2];
			let href = link[3];
			message.push({ display, href });

			input = input.slice(link.index + href.length + display.length + 4);
		}
		message.push(input);

		return message;
	};

	let isDismissed = $derived.by(() => {
		if (!browser) return true;

		let dismissedAlerts: string[] = JSON.parse(localStorage.getItem(dismissedAlertsKey) ?? '[]');
		return dismissedAlerts.includes(topAlert.alertId);
	});

	const dismiss = () => {
		let dismissedAlerts: string[] = JSON.parse(localStorage.getItem(dismissedAlertsKey) ?? '[]');
		dismissedAlerts.push(topAlert.alertId);

		localStorage.setItem(dismissedAlertsKey, JSON.stringify(dismissedAlerts));

		isDismissed = true;
	};
</script>

{#if !isDismissed}
	<section
		class="flex-center bg-primary-500 h-8 border-b border-neutral-100/10 px-6 shadow-lg/20"
		transition:slide|global={{ easing: quintOut, duration: 250 }}
	>
		<h2 class="sr-only">Alert</h2>

		<p class="ml-auto">
			{#each parseMarkdownLinks(topAlert.message) as item}
				{#if typeof item === 'string'}
					{item}
				{:else}
					<a href={item.href} target="_blank" class="link underline">{item.display}</a>
				{/if}
			{/each}
		</p>

		<button class="ml-auto" onclick={dismiss}>
			<Icon class="fa-solid fa-xmark" label="dismiss" />
		</button>
	</section>
{/if}
