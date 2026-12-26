import * as $ from 'svelte/internal/server';
import Section from './Components/Section';
import Text from './Components/Text';
import EmailLayout from './EmailLayout';

export default function EmailUpdateAlert($$payload) {
	EmailLayout($$payload, {
		previewText: 'Your email was updated. Was that you?',
		children: ($$payload) => {
			Section($$payload, {
				padding: '12px',
				paddingBottom: '0px',
				paddingTop: '16px',
				children: ($$payload) => {
					Text($$payload, {
						fontSize: '16px',
						fontWeight: '600',
						children: ($$payload) => {
							$$payload.out += `<h2 style="margin: 0;">Your email at Raibu was changed</h2>`;
						},
						$$slots: { default: true }
					});
				},
				$$slots: { default: true }
			});

			$$payload.out += `<!----> `;

			Section($$payload, {
				padding: '12px',
				paddingTop: '10px',
				children: ($$payload) => {
					Text($$payload, {
						fontSize: '14px',
						fontWeight: '600',
						children: ($$payload) => {
							$$payload.out += `<p style="margin: 0;">Someone changed the email associated with your Raibu account. If that someone was you, then
				you don't need to do anything! If that wasn't you, please contact <a href="mailto:contact@raibu.stream" style="text-decoration: none; font-weight: bolder; color: #fcf8f9;">contact@raibu.stream</a> immediately.</p>`;
						},
						$$slots: { default: true }
					});
				},
				$$slots: { default: true }
			});

			$$payload.out += `<!----> <!-- {#if location !== undefined}
	 	<Section padding="12px" paddingTop="2px" paddingBottom="18px">
			<Text fontSize="12px">
				<p style="margin: 0;">
					Your password was reset from {location} approximately.
				</p>
			</Text>
		</Section>
	{/if} -->`;
		},
		$$slots: { default: true }
	});
}
