<script module lang="ts">
	import type { Component, ComponentProps, Snippet } from 'svelte';

	class RenderComponentConfig<TComponent extends Component> {
		public component: TComponent;
		public props: ComponentProps<TComponent> | Record<string, never> = {};

		constructor(
			component: TComponent,
			props: ComponentProps<TComponent> | Record<string, never> = {}
		) {
			this.component = component;
			this.props = props;
		}
	}

	class RenderSnippetConfig<TProps> {
		public snippet: Snippet<[TProps]>;
		public params: TProps;

		constructor(snippet: Snippet<[TProps]>, params: TProps) {
			this.snippet = snippet;
			this.params = params;
		}
	}

	export const renderComponent = <
		TComponent extends Component<any>,
		TProps extends ComponentProps<TComponent>
	>(
		component: TComponent,
		props: TProps
	) => new RenderComponentConfig(component, props);

	export const renderSnippet = <TProps,>(snippet: Snippet<[TProps]>, params: TProps) =>
		new RenderSnippetConfig(snippet, params);
</script>

<script lang="ts" generics="Data, Context">
	import type { CellContext, ColumnDefTemplate, HeaderContext } from '@tanstack/svelte-table';

	const {
		content,
		context
	}:
		| {
				content: ColumnDefTemplate<HeaderContext<Data, Context>> | undefined;
				context: HeaderContext<Data, Context>;
		  }
		| {
				content: ColumnDefTemplate<CellContext<Data, Context>> | undefined;
				context: CellContext<Data, Context>;
		  } = $props();
</script>

{#if typeof content === 'string'}
	{content}
{:else if content instanceof Function}
	{@const result = content(context as any)}

	{#if result instanceof RenderComponentConfig}
		{@const { component: Component, props } = result}

		<Component {...props} />
	{:else if result instanceof RenderSnippetConfig}
		{@const { snippet, params } = result}

		{@render snippet(params)}
	{:else}
		{result}
	{/if}
{/if}
