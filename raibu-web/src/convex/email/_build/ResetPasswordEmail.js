import * as $ from 'svelte/internal/server';
import Section from './Components/Section';
import Text from './Components/Text';
import EmailLayout from './EmailLayout';

export default function ResetPasswordEmail($$payload, $$props) {
	const { resetLink } = $$props;

	EmailLayout($$payload, {
		previewText: "You've requested a password reset. Click here to reset your password",
		children: ($$payload) => {
			Section($$payload, {
				padding: '12px',
				paddingTop: '16px',
				paddingBottom: '0px',
				children: ($$payload) => {
					Text($$payload, {
						fontSize: '16px',
						fontWeight: '600',
						children: ($$payload) => {
							$$payload.out += `<h2 style="margin: 0;">Reset your password</h2>`;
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
							$$payload.out += `<p style="margin: 0;">If you requested a password reset, click the button below.</p>`;
						},
						$$slots: { default: true }
					});
				},
				$$slots: { default: true }
			});

			$$payload.out += `<!----> `;

			Section($$payload, {
				padding: '12px',
				paddingTop: '0px',
				paddingBottom: '0px',
				children: ($$payload) => {
					$$payload.out += `<mj-button align="left" inner-padding="16px" padding-top="0px" width="150px" background-color="#f495b5" color="#fcf8f9" font-size="14px" border-radius="4px"${$.attr('href', resetLink)}>Reset password</mj-button>`;
				},
				$$slots: { default: true }
			});

			$$payload.out += `<!----> `;

			Section($$payload, {
				padding: '12px',
				paddingTop: '2px',
				paddingBottom: '18px',
				children: ($$payload) => {
					Text($$payload, {
						fontSize: '12px',
						children: ($$payload) => {
							$$payload.out += `<p style="margin: 0;">If you didn't request a password reset, you're safe to ignore this email.</p>`;
						},
						$$slots: { default: true }
					});
				},
				$$slots: { default: true }
			});

			$$payload.out += `<!---->`;
		},
		$$slots: { default: true }
	});
}
