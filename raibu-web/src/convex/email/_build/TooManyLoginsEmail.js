import * as $ from 'svelte/internal/server';
import Section from './Components/Section';
import Text from './Components/Text';
import EmailLayout from './EmailLayout';

export default function TooManyLoginsEmail($$payload, $$props) {
	const { unlockLink } = $$props;

	EmailLayout($$payload, {
		previewText: "You've made too many login attempts with the wrong password",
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
							$$payload.out += `<h2 style="margin: 0;">Too many login attempts</h2>`;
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
							$$payload.out += `<p style="margin: 0;">You've made too many attempts to login to your account with the wrong password. Please click
				below to unlock and login to your account. You can request a password reset by clicking on
				"Forgot password?" when logging in.</p>`;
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
					$$payload.out += `<mj-button align="left" inner-padding="16px" padding-top="0px" width="100px" background-color="#f495b5" color="#fcf8f9" font-size="14px" border-radius="4px"${$.attr('href', unlockLink)}>Login</mj-button>`;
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
							$$payload.out += `<p style="margin: 0;">If this wasn't you and your account keeps getting locked, contact us at <a href="mailto:contact@raibu.stream" style="color: #fcf8f9;">contact@raibu.stream</a></p>`;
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
