import * as $ from 'svelte/internal/server';
import Section from './Components/Section';
import Text from './Components/Text';
import EmailLayout from './EmailLayout';

export default function VerifyEmail($$payload, $$props) {
	const { verifyCode, type } = $$props;

	EmailLayout($$payload, {
		previewText: `Use your verification code ${$.stringify(verifyCode)} to ${$.stringify(type === 'changeEmail' ? 'update your email' : 'start using your account')}`,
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
							$$payload.out += `<h2 style="margin: 0;">Verify your email</h2>`;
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
							$$payload.out += `<p style="margin: 0;">`;

							if (type === 'changeEmail') {
								$$payload.out += '<!--[-->';
								$$payload.out += `In order to update your email, we need to confirm your email address`;
							} else {
								$$payload.out += '<!--[!-->';
								$$payload.out += `In order to start using your account, we need to confirm your email address`;
							}

							$$payload.out += `<!--]--></p>`;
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
					Text($$payload, {
						fontSize: '24px',
						align: 'center',
						children: ($$payload) => {
							$$payload.out += `<!---->${$.escape(verifyCode)}`;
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
