<script lang="ts">
	/* eslint-disable svelte/no-at-html-tags */
	/* eslint-disable svelte/require-each-key */

	import type { Snippet } from 'svelte';
	import { assert } from '../../../utils';

	const {
		verticalAlign = 'top',
		borderBottom,
		borderTop,
		padding,
		paddingTop,
		paddingBottom,
		paddingLeft,
		paddingRight,
		...columns
	}: {
		[snippet: string]: Snippet | string | undefined;
		verticalAlign?: 'top' | 'middle';
		borderBottom?: string;
		borderTop?: string;
		padding?: string;
		paddingTop?: string;
		paddingBottom?: string;
		paddingLeft?: string;
		paddingRight?: string;
	} = $props();

	assert(
		Object.values(columns).every((snippet) => typeof snippet === 'function'),
		'Bug: excess properties found on Section email component'
	);

	const tdStyles = `
        ${padding === undefined ? '' : `padding: ${padding};`}
        ${paddingLeft === undefined ? '' : `padding-left: ${paddingLeft};`}
        ${paddingRight === undefined ? '' : `padding-right: ${paddingRight};`}
        ${paddingTop === undefined ? '' : `padding-top: ${paddingTop};`}
        ${paddingBottom === undefined ? '' : `padding-bottom: ${paddingBottom};`}
        `.replaceAll('\n', ''.replace(/\s+/g, ' ').replace(/^\s+|\s+$/, ''));

	const divStyles = `
        vertical-align: ${verticalAlign};
        width: ${100 / Object.values(columns).length}% !important;
        max-width: ${100 / Object.values(columns).length}% !important;
        ${borderBottom === undefined ? '' : `border-bottom: ${borderBottom};`}
        ${borderTop === undefined ? '' : `border-top: ${borderTop};`}
        `.replaceAll('\n', ''.replace(/\s+/g, ' ').replace(/^\s+|\s+$/, ''));
	const tableStyles = `
        vertical-align: ${verticalAlign};
        width: ${100 / Object.values(columns).length}% !important;
        `.replaceAll('\n', ''.replace(/\s+/g, ' ').replace(/^\s+|\s+$/, ''));
</script>

<!--[if mso | IE]><table align="center" border="0" cellpadding="0" cellspacing="0" class="" style="width:600px;" width="600" bgcolor="red" ><tr><td style="line-height:0px;font-size:0px;mso-line-height-rule:exactly;"><![endif]-->
<div style="margin:0px auto;max-width:600px;">
	<table
		align="center"
		border="0"
		cellpadding="0"
		cellspacing="0"
		role="presentation"
		style="width:100%;"
	>
		<!-- background:red;background-color:red; -->
		<tbody>
			<tr>
				<td style="direction:ltr;font-size:0px;text-align:center;{tdStyles}">
					<!--[if mso | IE]><table role="presentation" border="0" cellpadding="0" cellspacing="0"><tr><![endif]-->
					{#each Object.values(columns) as column}
						{@html `<!--[if mso | IE]><td class="" style="${tableStyles}" ><![endif]-->`}

						<div
							class="mj-outlook-group-fix"
							style="font-size:0px;text-align:left;direction:ltr;display:inline-block;{divStyles}"
						>
							<table
								border="0"
								cellpadding="0"
								cellspacing="0"
								role="presentation"
								style="vertical-align:top;"
								width="100%"
							>
								<tbody>
									<tr>
										<td align="left" style="font-size:0px;padding:10px 25px;word-break:break-word;">
											{@render (column as any)()}
										</td>
									</tr>
									<!-- Your first column -->
								</tbody>
							</table>
						</div>
						<!--[if mso | IE]></td><![endif]-->
					{/each}
					<!--[if mso | IE]></tr></table><![endif]-->
				</td>
			</tr>
		</tbody>
	</table>
</div>
<!--[if mso | IE]></td></tr></table><![endif]-->
