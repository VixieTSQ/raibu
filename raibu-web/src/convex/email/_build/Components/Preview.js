import * as $ from 'svelte/internal/server';

export default function Preview($$payload, $$props) {
	const { children } = $$props;
	const each_array = $.ensure_array_like({ length: 200 });
	const each_array_1 = $.ensure_array_like({ length: 200 });

	$$payload.out += `<div style="display:none;font-size:1px;color:#ffffff;line-height:1px;max-height:0px;max-width:0px;opacity:0;overflow:hidden;" id="__raibu-preview-text">`;
	children?.($$payload);
	$$payload.out += `<!----><!--[-->`;

	for (let $$index = 0, $$length = each_array.length; $$index < $$length; $$index++) {
		$$payload.out += `<!----> ͏`;
	}

	$$payload.out += `<!--]--><!--[-->`;

	for (let $$index_1 = 0, $$length = each_array_1.length; $$index_1 < $$length; $$index_1++) {
		$$payload.out += `<!---->­`;
	}

	$$payload.out += `<!--]--> </div>`;
}
