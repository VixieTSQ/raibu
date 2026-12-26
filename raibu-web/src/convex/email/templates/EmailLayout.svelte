<script lang="ts">
	import type { Snippet } from 'svelte';
	import Html from './Components/Html.svelte';
	import Preview from './Components/Preview.svelte';
	import Wrapper from './Components/Wrapper.svelte';
	import Body from './Components/Body.svelte';
	import Section from './Components/Section.svelte';
	import Text from './Components/Text.svelte';

	const { previewText, children }: { previewText: string; children: Snippet } = $props();
</script>

<Html title="Raibu">
	<Body>
		<Preview>
			{previewText}
		</Preview>
		<Wrapper>
			<Section verticalAlign="middle" borderBottom="1px solid #ffffff1a">
				{#snippet title()}
					<Text fontSize="20px">
						<h1 style="margin: 0;">ライブ</h1>
					</Text>
				{/snippet}
			</Section>

			{@render children()}

			<Section verticalAlign="middle" borderTop="1px solid #ffffff1a">
				{#snippet title()}
					<Text align="center" lineHeight="20px">
						<span style="font-size: 16px; text-decoration: none; color: #fcf8f9;">ライブ</span
						>&nbsp;<i
							style="letter-spacing:16px;mso-font-width:-100%;display:inline-block;width:16px"
							>&#8202;</i
						>
						<a
							href="https://twitter.com/raibustream"
							style="font-size: 12px; text-decoration: none; color: #fcf8f9;">•&nbsp;Twitter/X</a
						>&nbsp;<i style="letter-spacing:8px;mso-font-width:-100%;display:inline-block;width:8px"
							>&#8202;</i
						>
						<a
							href="https://bsky.app/profile/raibu.stream"
							style="font-size: 12px; text-decoration: none; color: #fcf8f9;">•&nbsp;Bluesky</a
						>&nbsp;<i style="letter-spacing:8px;mso-font-width:-100%;display:inline-block;width:8px"
							>&#8202;</i
						>
						<a
							href="https://raibu.stream/"
							style="font-size: 12px; text-decoration: none; color: #fcf8f9;">•&nbsp;raibu.stream</a
						>
					</Text>
				{/snippet}
			</Section>
		</Wrapper>
	</Body>
</Html>
