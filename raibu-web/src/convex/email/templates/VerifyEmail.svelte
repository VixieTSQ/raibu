<script lang="ts">
	import Section from './Components/Section.svelte';
	import Text from './Components/Text.svelte';
	import EmailLayout from './EmailLayout.svelte';

	const { verifyCode, type }: { verifyCode: string; type: 'verifyCurrentEmail' | 'changeEmail' } =
		$props();
</script>

<EmailLayout
	previewText="Use your verification code {verifyCode} to {type === 'changeEmail'
		? 'update your email'
		: 'start using your account'}"
>
	<Section padding="12px" paddingTop="16px" paddingBottom="0px">
		<Text fontSize="16px" fontWeight="600">
			<h2 style="margin: 0;">Verify your email</h2>
		</Text>
	</Section>

	<Section padding="12px" paddingTop="10px">
		<Text fontSize="14px">
			<p style="margin: 0;">
				{#if type === 'changeEmail'}
					In order to update your email, we need to confirm your email address
				{:else}
					In order to start using your account, we need to confirm your email address
				{/if}
			</p>
		</Text>
	</Section>

	<Section padding="12px" paddingTop="0px" paddingBottom="0px">
		<Text fontSize="24px" align="center">
			{verifyCode}
		</Text>
	</Section>
</EmailLayout>
