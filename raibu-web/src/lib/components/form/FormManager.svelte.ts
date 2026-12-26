import z from 'zod/v4';
import { Debounced, watch } from 'runed';
import { formSchemaRegistry, removeIssues } from '$lib/components/form/schemas';
import type { FunctionReference, FunctionReturnType } from 'convex/server';
import { useConvexClient } from 'convex-svelte';
import type { ConvexClient } from 'convex/browser';
import { withResolvers } from '$lib/utils';
import { type MaybePromise } from '../../../convex/utils';
import { cloneDeep } from 'lodash-es';
import type { Id } from '../../../convex/_generated/dataModel';
import { api } from '../../../convex/_generated/api';
import type { VSessionToken } from '../../../convex/user/session';
import type { Infer } from 'convex/values';
import type { Success } from '../../../convex/utils';

type ErrorsType<Schema extends z.ZodObject<any, z.core.$strict>> = {
	errors: string[];
	properties?: { [Key in keyof z.output<Schema>]?: { errors: string[] } };
};
type Failure<Schema extends z.ZodObject<any, z.core.$strict>> =
	z.core.$ZodErrorTree<z.output<Schema>> extends ErrorsType<Schema> ? ErrorsType<Schema> : never;

export default abstract class FormManager<
	Schema extends z.ZodObject<
		{
			[Key in keyof z.output<Schema>]-?: z.ZodType<z.output<Schema>[Key], unknown>;
		},
		z.core.$strict
	>
> {
	public readonly schema: Schema;

	public fieldStates: {
		[Key in keyof z.output<Schema>]-?: {
			value: string;
			errors: string[];
			onSubmit?: () => MaybePromise<{ result: "success", value: z.output<Schema>[Key] } | { result: "failure", error?: string[] }>
		};
	};

	public formErrors = $state([]) as string[];
	public isLoading = $state(false);

	protected constructor(schema: Schema) {
		this.schema = schema;

		this.fieldStates = (Object.keys(schema.shape) as (keyof typeof this.fieldStates)[]).reduce(
			(fields, key) => {
				const debouncedValue = new Debounced(() => {
					if (this.fieldStates?.[key] === undefined) return '';

					return this.fieldStates[key].value;
				});
				watch(() => debouncedValue.current, (value) => {
					if (this.fieldStates?.[key] === undefined) return;

					if (value === '') {
						this.fieldStates[key].errors = [];

						return;
					}

					const result = this.schema.shape[key].safeParse(debouncedValue.current);
					if (result.success) {
						this.fieldStates[key].errors = [];
					} else {
						const entry = formSchemaRegistry.get(schema.shape[key]);
						if (entry !== undefined) {
							removeIssues(result.error, entry.ignoreUnlessSubmit);
						}

						this.fieldStates[key].errors = z.treeifyError(result.error).errors;
					}
				})

				const state = $state({
					value: '',
					errors: []
				});
				fields[key] = state;

				return fields;
			},
			{} as typeof this.fieldStates
		);
	}

	public onSubmit = () => {
		if (this.isLoading) return;

		const input: Record<string, string> = {};
		for (const [field, { value }] of Object.entries(this.fieldStates)) {
			input[field] = value;
		}

		const validationResult = this.schema.safeParse(input);
		if (!validationResult.success) {
			this.updateErrors(z.treeifyError(validationResult.error));

			return;
		}

		this.isLoading = true;
		this.updateErrors({ errors: [] });

		this.onSuccessfulSubmit(validationResult.data)
			.then((errors) => {
				if (errors !== undefined) this.updateErrors(errors);
			})
			.catch((err) => {
				console.warn(err);

				this.formErrors = ['An unexpected error occurred. Please try again.'];
			})
			.finally(() => {
				this.isLoading = false;
			})
	};

	protected abstract onSuccessfulSubmit: (
		data: z.output<Schema>
	) => Promise<Failure<Schema> | void>;

	private updateErrors = (error: Failure<Schema>) => {
		{
			const newFormErrors = $state(error.errors);
			this.formErrors = newFormErrors;
		}

		{
			const properties = error.properties ?? ({} as NonNullable<typeof error.properties>);
			for (const key of Object.keys(this.fieldStates)) {
				this.fieldStates[key as keyof typeof this.fieldStates].errors = properties[key]?.errors ?? [];
			}
		}
	};
}

type MaybeGetter<T> = T | (() => MaybePromise<T>);

type AsArgs<MaybeGetters extends Record<string, MaybeGetter<any>>> = {
	[Key in keyof MaybeGetters]: MaybeGetters[Key] extends (...args: any) => any
	? Awaited<ReturnType<MaybeGetters[Key]>>
	: MaybeGetters[Key];
};
type FunctionSuccess<T extends FunctionReference<any, any>> =
	FunctionReturnType<T> extends infer U ? (U extends Success<any> ? U : never) : never;

export abstract class ConvexForm<
	Function extends FunctionReference<
		'mutation' | 'action',
		'public',
		z.output<Schema> & AsArgs<ExtraArgs>,
		Failure<Schema> | Success<any> | null
	>,
	Schema extends z.ZodObject<
		{
			[Key in keyof z.output<Schema>]-?: z.ZodType<z.output<Schema>[Key], unknown>;
		},
		z.core.$strict
	>,
	ExtraArgs extends Record<string, MaybeGetter<any>>
> extends FormManager<Schema> {
	protected convexClient: ConvexClient;

	public constructor(
		protected functionReference: Function,
		schema: Schema,
		private options: {
			onSuccess?: FunctionSuccess<Function> extends never
			? () => MaybePromise<void | Failure<Schema>>
			: (result: FunctionSuccess<Function>['success']) => MaybePromise<void | Failure<Schema>>;
			beforeSuccessfulSubmit?: (form: z.output<Schema> & AsArgs<ExtraArgs>) => Promise<void>
			extraArgs?: ExtraArgs;
		} = {}
	) {
		super(schema);

		this.convexClient = useConvexClient();
	}

	protected onSuccessfulSubmit = async (data: z.output<Schema>) => {
		Object.keys(data).forEach((key) => {
			if (data[key] === undefined) delete data[key];
		});

		let extraArgs: Partial<z.output<Schema> & AsArgs<ExtraArgs>>;
		if (this.options.extraArgs === undefined) {
			extraArgs = {};
		} else {
			extraArgs = cloneDeep(this.options.extraArgs);

			for (const key of Object.keys(extraArgs) as (keyof typeof extraArgs)[]) {
				if (typeof extraArgs[key] === 'function') {
					extraArgs[key] = await extraArgs[key]();
				}
			}
		}

		for (const key of Object.keys(this.fieldStates) as (keyof typeof this.fieldStates)[]) {
			if (this.fieldStates[key].onSubmit !== undefined) {
				const result = await this.fieldStates[key].onSubmit();

				if (result.result === "success") {
					extraArgs[key] = result.value
				} else {
					if (result.error === undefined) return;

					this.fieldStates[key].errors = result.error;

					return;
					// return {
					// 	errors: [] as string[],
					// 	properties: {
					// 		[key]: { errors: result.error }
					// 	}
					// } as Failure<Schema>;
				}
			}
		}

		const submissionValue = { ...data, ...extraArgs };

		if (this.options.beforeSuccessfulSubmit !== undefined) {
			await this.options.beforeSuccessfulSubmit(submissionValue);
		}

		const result = await this.callFunction(submissionValue);


		if (result !== null) {
			if ('success' in result && this.options.onSuccess !== undefined) {
				const maybeErrors = await this.options.onSuccess(result.success);

				if (maybeErrors !== undefined) {
					return maybeErrors;
				}
			} else if ('errors' in result) {
				return result as Failure<Schema>;
			}
		} else if (this.options.onSuccess !== undefined) {
			const onSuccess = this.options.onSuccess;
			const maybeErrors = await (onSuccess as () => ReturnType<typeof onSuccess>)();

			if (maybeErrors !== undefined) {
				return maybeErrors;
			}
		}
	};

	protected abstract callFunction: (
		data: z.output<Schema>
	) => Promise<FunctionReturnType<Function>>;
}

export class MutationForm<
	Function extends FunctionReference<
		'mutation',
		'public',
		z.output<Schema> & AsArgs<ExtraArgs>,
		Failure<Schema> | Success<any> | null
	>,
	Schema extends z.ZodObject<
		{
			[Key in keyof z.output<Schema>]-?: z.ZodType<z.output<Schema>[Key], unknown>;
		},
		z.core.$strict
	>,
	ExtraArgs extends Record<string, any>
> extends ConvexForm<Function, Schema, ExtraArgs> {
	protected callFunction = (data: z.output<Schema> & ExtraArgs) =>
		this.convexClient.mutation(this.functionReference, data);
}

export class ActionForm<
	Function extends FunctionReference<
		'action',
		'public',
		z.output<Schema> & AsArgs<ExtraArgs>,
		Failure<Schema> | Success<any> | null
	>,
	Schema extends z.ZodObject<
		{
			[Key in keyof z.output<Schema>]-?: z.ZodType<z.output<Schema>[Key], unknown>;
		},
		z.core.$strict
	>,
	ExtraArgs extends Record<string, any>
> extends ConvexForm<Function, Schema, ExtraArgs> {
	protected callFunction = (data: z.output<Schema> & ExtraArgs) =>
		this.convexClient.action(this.functionReference, data);
}

export const awaitStripeTask = (
	convexClient: ConvexClient,
	sessionToken: Infer<VSessionToken>,
	taskId: Id<'stripeUserTasks'>
) => {
	const { promise, resolve, reject } = withResolvers<{ errors: string[] } | void>();

	let unsubscribe: (() => void) | undefined;
	try {
		unsubscribe = convexClient.onUpdate(
			api.user.customer.index.getTask,
			{ taskId, sessionToken },
			(result) => {
				if (result === null) {
					resolve({ errors: ['Request timed out'] });
				} else if (result.status === 'error') {
					resolve({ errors: [result.error] });
				} else if (result.status === 'success') {
					resolve(undefined);
				} else if (result.status === 'loading') {
					// Non-terminal status, keep waiting
				}
			}
		);
	} catch (err) {
		if (unsubscribe !== undefined) unsubscribe();

		reject(err);
	}

	return promise.finally(() => {
		if (unsubscribe !== undefined) unsubscribe();
	});
};

export const waitOnInvalidation = async (convexClient: ConvexClient, sessionToken: Infer<VSessionToken>) => {
	const taskId = await convexClient.mutation(api.user.customer.index.waitOnInvalidation, {
		sessionToken
	});

	const result = await awaitStripeTask(convexClient, sessionToken, taskId);
	if (result !== undefined) throw new Error(result.errors[0]);
}
