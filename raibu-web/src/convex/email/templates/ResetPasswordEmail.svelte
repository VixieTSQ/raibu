<script lang="ts">
	import Section from './Components/Section.svelte';
	import Text from './Components/Text.svelte';
	import EmailLayout from './EmailLayout.svelte';

	const { resetLink }: { resetLink: string } = $props();
</script>

<EmailLayout previewText="You've requested a password reset. Click here to reset your password">
	<Section padding="12px" paddingTop="16px" paddingBottom="0px">
		<Text fontSize="16px" fontWeight="600">
			<h2 style="margin: 0;">Reset your password</h2>
		</Text>
	</Section>

	<Section padding="12px" paddingTop="10px">
		<Text fontSize="14px">
			<p style="margin: 0;">If you requested a password reset, click the button below.</p>
		</Text>
	</Section>

	<Section padding="12px" paddingTop="0px" paddingBottom="0px">
		<mj-button
			align="left"
			inner-padding="16px"
			padding-top="0px"
			width="150px"
			background-color="#f495b5"
			color="#fcf8f9"
			font-size="14px"
			border-radius="4px"
			href={resetLink}>Reset password</mj-button
		>
	</Section>

	<Section padding="12px" paddingTop="2px" paddingBottom="18px">
		<Text fontSize="12px">
			<p style="margin: 0;">
				If you didn't request a password reset, you're safe to ignore this email.
			</p>
		</Text>
	</Section>
</EmailLayout>
