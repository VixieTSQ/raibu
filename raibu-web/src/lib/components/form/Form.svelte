<script module lang="ts">
	import type { MaybePromise } from '../../../convex/utils';
	import { Context } from 'runed';
	import z from 'zod/v4';

	export type FieldProps = {
		id: string;
		optional: boolean;
		state: {
			value: string;
			errors: string[];
			onSubmit?: () => MaybePromise<
				{ result: 'success'; value: string } | { result: 'failure'; error?: string[] }
			>;
		};
	};
	export type FieldNames<Schema extends z.ZodObject<Record<string, any>, z.core.$strict>> = {
		[Key in keyof z.output<Schema>]-?: Key;
	};

	export const fieldsContext = new Context<Record<string, FieldProps>>('fields');
</script>

<script
	lang="ts"
	generics="Manager extends FormManager<z.ZodObject<{ [Key in keyof z.output<Manager['schema']>]-?: z.ZodType<z.output<Manager['schema']>[Key], string | unknown>; }, z.core.$strict>>"
>
	import type { Snippet } from 'svelte';
	import type { EventHandler, HTMLFormAttributes } from 'svelte/elements';
	import FormManager from './FormManager.svelte';

	type Schema = Manager extends FormManager<infer Schema> ? Schema : never;

	const {
		manager,
		formChildren,
		...rest
	}: {
		manager: Manager;
		formChildren?: Snippet<
			[
				{
					inputs: FieldNames<Schema>;
					formErrors: string[];
					isLoading: boolean;
				}
			]
		>;
	} & Omit<HTMLFormAttributes, 'action'> = $props();

	const onsubmit: EventHandler<SubmitEvent, HTMLFormElement> = (event) => {
		event.preventDefault();

		manager.onSubmit();
	};

	const inputs = (Object.keys(manager.schema.shape) as (keyof z.output<Schema>)[]).reduce(
		(fields, key) => {
			fields[key] = key;

			return fields;
		},
		{} as FieldNames<Schema>
	);

	const inputProps = (
		Object.keys(manager.schema.shape) as (keyof z.output<Schema> & string)[]
	).reduce(
		(fields, key) => {
			fields[key] = {
				id: key,
				optional: manager.schema.shape[key].safeParse(undefined).success,
				state: manager.fieldStates[key] as any
			};

			return fields;
		},
		{} as Record<string, FieldProps>
	);
	fieldsContext.set(inputProps);
</script>

<form novalidate method="post" {onsubmit} {...rest}>
	{@render formChildren?.({
		inputs,
		formErrors: manager.formErrors,
		isLoading: manager.isLoading
	})}
</form>
