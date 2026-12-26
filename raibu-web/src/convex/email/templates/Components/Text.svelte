<script lang="ts">
	import type { Snippet } from 'svelte';

	const {
		align,
		fontWeight,
		fontFamily = 'system-ui, sans-serif',
		fontSize = '13px',
		lineHeight = '1',
		color = '#fcf8f9',
		children
	}: {
		align?: 'left' | 'right' | 'center' | 'justify';
		fontSize?: string;
		fontWeight?: string;
		lineHeight?: string;
		fontFamily?: string;
		color?: string;
		children?: Snippet;
	} = $props();

	const styles = `
        font-family: ${fontFamily};
        color: ${color};
        font-size: ${fontSize};
        line-height: ${lineHeight};
        ${align === undefined ? '' : `text-align: ${align};`}
        ${fontWeight === undefined ? '' : `font-weight: ${fontWeight};`}
        `.replaceAll('\n', ''.replace(/\s+/g, ' ').replace(/^\s+|\s+$/, ''));
</script>

<div style={styles}>
	{@render children?.()}
</div>
