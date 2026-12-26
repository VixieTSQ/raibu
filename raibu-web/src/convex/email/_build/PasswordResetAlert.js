import * as $ from 'svelte/internal/server';
import Section from './Components/Section';
import Text from './Components/Text';
import EmailLayout from './EmailLayout';

export default function PasswordResetAlert($$payload, $$props) {
	const { location } = $$props;

	EmailLayout($$payload, {
		previewText: 'Your password was reset. Was that you?',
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
							$$payload.out += `<h2 style="margin: 0;">Your password at Raibu was changed</h2>`;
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
						children: ($$payload) => {
							$$payload.out += `<p style="margin: 0;">Someone changed the password to your Raibu account. If that someone was you, then you don't
				need to do anything! If that wasn't you, please contact <a href="mailto:contact@raibu.stream" style="text-decoration: none; font-weight: bolder; color: #fcf8f9;">contact@raibu.stream</a> immediately.</p>`;
						},
						$$slots: { default: true }
					});
				},
				$$slots: { default: true }
			});

			$$payload.out += `<!----> `;

			if (location !== undefined) {
				$$payload.out += '<!--[-->';

				Section($$payload, {
					padding: '12px',
					paddingTop: '2px',
					paddingBottom: '18px',
					children: ($$payload) => {
						Text($$payload, {
							fontSize: '12px',
							children: ($$payload) => {
								$$payload.out += `<p style="margin: 0;">Your password was reset from ${$.escape(location)} approximately.</p>`;
							},
							$$slots: { default: true }
						});
					},
					$$slots: { default: true }
				});
			} else {
				$$payload.out += '<!--[!-->';
			}

			$$payload.out += `<!--]-->`;
		},
		$$slots: { default: true }
	});
}
