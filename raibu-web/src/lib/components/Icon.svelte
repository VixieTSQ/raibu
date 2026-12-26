<script lang="ts">
	const { class: classes = '', label }: { class?: string; label?: string } = $props();
</script>

<i class={classes} aria-hidden="true"></i>
<span class="sr-only">{label}</span>
