import * as $ from 'svelte/internal/server';
import Html from './Components/Html';
import Preview from './Components/Preview';
import Wrapper from './Components/Wrapper';
import Body from './Components/Body';
import Section from './Components/Section';
import Text from './Components/Text';

export default function EmailLayout($$payload, $$props) {
	const { previewText, children } = $$props;

	Html($$payload, {
		title: 'Raibu',
		children: ($$payload) => {
			Body($$payload, {
				children: ($$payload) => {
					Preview($$payload, {
						children: ($$payload) => {
							$$payload.out += `<!---->${$.escape(previewText)}`;
						},
						$$slots: { default: true }
					});

					$$payload.out += `<!----> `;

					Wrapper($$payload, {
						children: ($$payload) => {
							{
								function title($$payload) {
									Text($$payload, {
										fontSize: '20px',
										children: ($$payload) => {
											$$payload.out += `<h1 style="margin: 0;">ライブ</h1>`;
										},
										$$slots: { default: true }
									});
								}

								Section($$payload, {
									verticalAlign: 'middle',
									borderBottom: '1px solid #ffffff1a',
									title,
									$$slots: { title: true }
								});
							}

							$$payload.out += `<!----> `;
							children($$payload);
							$$payload.out += `<!----> `;

							{
								function title($$payload) {
									Text($$payload, {
										align: 'center',
										lineHeight: '20px',
										children: ($$payload) => {
											$$payload.out += `<span style="font-size: 16px; text-decoration: none; color: #fcf8f9;">ライブ</span> <i style="letter-spacing:16px;mso-font-width:-100%;display:inline-block;width:16px"> </i> <a href="https://twitter.com/raibustream" style="font-size: 12px; text-decoration: none; color: #fcf8f9;">• Twitter/X</a> <i style="letter-spacing:8px;mso-font-width:-100%;display:inline-block;width:8px"> </i> <a href="https://bsky.app/profile/raibu.stream" style="font-size: 12px; text-decoration: none; color: #fcf8f9;">• Bluesky</a> <i style="letter-spacing:8px;mso-font-width:-100%;display:inline-block;width:8px"> </i> <a href="https://raibu.stream/" style="font-size: 12px; text-decoration: none; color: #fcf8f9;">• raibu.stream</a>`;
										},
										$$slots: { default: true }
									});
								}

								Section($$payload, {
									verticalAlign: 'middle',
									borderTop: '1px solid #ffffff1a',
									title,
									$$slots: { title: true }
								});
							}

							$$payload.out += `<!---->`;
						},
						$$slots: { default: true }
					});

					$$payload.out += `<!---->`;
				},
				$$slots: { default: true }
			});
		},
		$$slots: { default: true }
	});
}
