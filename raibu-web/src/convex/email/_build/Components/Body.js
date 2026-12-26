import * as $ from 'svelte/internal/server';

export default function Body($$payload, $$props) {
	const { children } = $$props;
	const bodyProps = { 'xml:lang': 'en' };

	$$payload.out += `<body${$.spread_attributes({ style: 'word-spacing:normal;', ...bodyProps }, null)} onload="this.__e=event" onerror="this.__e=event"><div style="">`;
	children?.($$payload);
	$$payload.out += `<!----></div></body>`;
}
