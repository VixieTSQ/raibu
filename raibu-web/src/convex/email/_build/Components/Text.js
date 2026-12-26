import * as $ from 'svelte/internal/server';

export default function Text($$payload, $$props) {
	$.push();

	const {
		align,
		fontWeight,
		fontFamily = 'system-ui, sans-serif',
		fontSize = '13px',
		lineHeight = '1',
		color = '#fcf8f9',
		children
	} = $$props;

	const styles = `
        font-family: ${fontFamily};
        color: ${color};
        font-size: ${fontSize};
        line-height: ${lineHeight};
        ${align === undefined ? '' : `text-align: ${align};`}
        ${fontWeight === undefined ? '' : `font-weight: ${fontWeight};`}
        `.replaceAll('\n', ''.replace(/\s+/g, ' ').replace(/^\s+|\s+$/, ''));

	$$payload.out += `<div${$.attr_style(styles)}>`;
	children?.($$payload);
	$$payload.out += `<!----></div>`;
	$.pop();
}
