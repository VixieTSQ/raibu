<script lang="ts">
	import type { Snippet } from 'svelte';

	const { children }: { children?: Snippet } = $props();
</script>

<!--[if mso | IE]><table align="center" border="0" cellpadding="0" cellspacing="0" class="" style="width:600px;" width="600" bgcolor="#16080d" ><tr><td style="line-height:0px;font-size:0px;mso-line-height-rule:exactly;"><![endif]-->
<div style="background:#16080d;background-color:#16080d;margin:0px auto;max-width:600px;">
	<table
		align="center"
		border="0"
		cellpadding="0"
		cellspacing="0"
		role="presentation"
		style="background:#16080d;background-color:#16080d;width:100%;"
	>
		<tbody>
			<tr>
				<td style="direction:ltr;font-size:0px;padding:0px;text-align:center;">
					<!--[if mso | IE]><table role="presentation" border="0" cellpadding="0" cellspacing="0"><tr><td align="left" class="" width="600px" ><![endif]-->
					{@render children?.()}
					<!--[if mso | IE]></td></tr></table><![endif]-->
				</td>
			</tr>
		</tbody>
	</table>
</div>
<!--[if mso | IE]></td></tr></table><![endif]-->
