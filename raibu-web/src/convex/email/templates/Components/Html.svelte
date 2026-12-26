<script lang="ts">
	/* eslint-disable svelte/no-at-html-tags */
	/* eslint-disable svelte/no-raw-special-elements */

	import type { Snippet } from 'svelte';

	const { title, children }: { title: string; children?: Snippet } = $props();

	const htmlProps = {
		xmlns: 'http://www.w3.org/1999/xhtml',
		'xmlns:v': 'urn:schemas-microsoft-com:vml',
		'xmlns:o': 'urn:schemas-microsoft-com:office:office'
	} as any;
</script>

{@html '<!doctype html>'}
<html lang="en" dir="ltr" {...htmlProps}>
	<head>
		<title>{title}</title>
		<!--[if !mso]><!-- -->
		<meta http-equiv={'X-UA-Compatible' as any} content="IE=edge" />
		<!--<![endif]-->
		<meta http-equiv={'Content-Type' as any} content="text/html; charset=UTF-8" />
		<meta name="viewport" content="width=device-width, initial-scale=1.0" />
		<style type="text/css">
			#outlook a {
				padding: 0;
			}

			.ReadMsgBody {
				width: 100%;
			}

			.ExternalClass {
				width: 100%;
			}

			.ExternalClass * {
				line-height: 100%;
			}

			body {
				margin: 0;
				padding: 0;
				-webkit-text-size-adjust: 100%;
				-ms-text-size-adjust: 100%;
			}

			table,
			td {
				border-collapse: collapse;
				mso-table-lspace: 0pt;
				mso-table-rspace: 0pt;
			}

			img {
				border: 0;
				height: auto;
				line-height: 100%;
				outline: none;
				text-decoration: none;
				-ms-interpolation-mode: bicubic;
			}

			p {
				display: block;
				margin: 13px 0;
			}
		</style>
		<!--[if !mso]><!-->
		<style type="text/css">
			@media only screen and (max-width: 480px) {
				@-ms-viewport {
					width: 320px;
				}
				@viewport {
					width: 320px;
				}
			}
		</style>
		<!--<![endif]-->
		<!--[if mso]>
            <xml>
                <o:OfficeDocumentSettings>
                    <o:AllowPNG/>
                    <o:PixelsPerInch>96</o:PixelsPerInch>
                </o:OfficeDocumentSettings>
            </xml>
        <![endif]-->
		<!--[if lte mso 11]>
            <style type="text/css">
                .outlook-group-fix {
                    width:100% !important;
                }
            </style>
        <![endif]-->
	</head>
	<body>
		{@render children?.()}
	</body>
</html>
