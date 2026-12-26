<script lang="ts">
	import { DropdownMenu } from 'bits-ui';

	const { ...props }: DropdownMenu.SeparatorProps = $props();
</script>

<DropdownMenu.Separator class="mx-2 h-px bg-neutral-100/10" {...props} />
