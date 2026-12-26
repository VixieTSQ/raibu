<script lang="ts">
	import Section from './Components/Section.svelte';
	import Text from './Components/Text.svelte';
	import EmailLayout from './EmailLayout.svelte';

	const { unlockLink }: { unlockLink: string } = $props();
</script>

<EmailLayout previewText="You've made too many login attempts with the wrong password">
	<Section padding="12px" paddingTop="16px" paddingBottom="0px">
		<Text fontSize="16px" fontWeight="600">
			<h2 style="margin: 0;">Too many login attempts</h2>
		</Text>
	</Section>

	<Section padding="12px" paddingTop="10px">
		<Text fontSize="14px">
			<p style="margin: 0;">
				You've made too many attempts to login to your account with the wrong password. Please click
				below to unlock and login to your account. You can request a password reset by clicking on
				"Forgot password?" when logging in.
			</p>
		</Text>
	</Section>

	<Section padding="12px" paddingTop="0px" paddingBottom="0px">
		<mj-button
			align="left"
			inner-padding="16px"
			padding-top="0px"
			width="100px"
			background-color="#f495b5"
			color="#fcf8f9"
			font-size="14px"
			border-radius="4px"
			href={unlockLink}>Login</mj-button
		>
	</Section>

	<Section padding="12px" paddingTop="2px" paddingBottom="18px">
		<Text fontSize="12px">
			<p style="margin: 0;">
				If this wasn't you and your account keeps getting locked, contact us at <a
					href="mailto:contact@raibu.stream"
					style="color: #fcf8f9;"
				>
					contact@raibu.stream
				</a>
			</p>
		</Text>
	</Section>
</EmailLayout>
