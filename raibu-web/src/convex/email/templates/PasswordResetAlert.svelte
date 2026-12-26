<script lang="ts">
	import Section from './Components/Section.svelte';
	import Text from './Components/Text.svelte';
	import EmailLayout from './EmailLayout.svelte';

	const { location }: { location: string | undefined } = $props();
</script>

<EmailLayout previewText="Your password was reset. Was that you?">
	<Section padding="12px" paddingBottom="0px" paddingTop="16px">
		<Text fontSize="16px" fontWeight="600">
			<h2 style="margin: 0;">Your password at Raibu was changed</h2>
		</Text>
	</Section>

	<Section padding="12px" paddingTop="10px">
		<Text fontSize="14px">
			<p style="margin: 0;">
				Someone changed the password to your Raibu account. If that someone was you, then you don't
				need to do anything! If that wasn't you, please contact
				<a
					href="mailto:contact@raibu.stream"
					style="text-decoration: none; font-weight: bolder; color: #fcf8f9;"
				>
					contact@raibu.stream
				</a>
				immediately.
			</p>
		</Text>
	</Section>

	{#if location !== undefined}
		<Section padding="12px" paddingTop="2px" paddingBottom="18px">
			<Text fontSize="12px">
				<p style="margin: 0;">
					Your password was reset from {location} approximately.
				</p>
			</Text>
		</Section>
	{/if}
</EmailLayout>
